//! The one starter's attempt protocol (`specs/137` §4.2, slice S2a): the lock by path, readiness by attempt id, the attempt secret
//! and the handoff file. Each test names the acceptance criterion it closes.

use delphi_core::client::Client;
use delphi_core::handoff::{self, Handoff};
use delphi_core::server::{Daemon, DaemonConfig};
use delphi_core::spawn::{layout, start, Start, SpawnOptions, Want};
use serde_json::json;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const DAEMON_EXE: &str = env!("CARGO_BIN_EXE_delphi-core");

/// A scratch home and workspace under `/tmp` (short socket paths), stopped on drop.
struct Scratch {
    _dir: tempfile::TempDir,
    home: PathBuf,
    ws: PathBuf,
}

impl Scratch {
    fn new() -> Scratch {
        let dir = tempfile::Builder::new().prefix("ds").tempdir_in("/tmp").unwrap();
        let root = std::fs::canonicalize(dir.path()).unwrap();
        let (home, ws) = (root.join("h"), root.join("w"));
        std::fs::create_dir_all(ws.join("local")).unwrap();
        std::fs::write(ws.join("config.toml"), "").unwrap();
        Scratch { _dir: dir, home, ws }
    }

    fn opts(&self) -> SpawnOptions<'_> {
        SpawnOptions { home: &self.home, workspace: &self.ws, daemon_exe: Path::new(DAEMON_EXE), extra_args: vec![], prefix_args: vec![], own_version: None }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let Ok(l) = layout(&self.home, &self.ws) else { return };
        if let Some(p) = delphi_core::presence::read(&l.presence) {
            unsafe { libc::kill(p.pid as i32, libc::SIGKILL) };
        }
    }
}

fn started(s: Start) -> delphi_core::spawn::Started {
    match s {
        Start::Started(s) => s,
        Start::Running => panic!("a daemon already answered"),
    }
}

/// specs/137 AC-9: a daemon started with no inherited descriptor takes the workspace lock by path; a second one for the same
/// workspace exits 4 and touches neither the first one's sockets nor its presence file.
#[test]
fn specs_137_ac9_a_second_daemon_exits_4_and_touches_nothing_of_the_first() {
    let s = Scratch::new();
    let l = layout(&s.home, &s.ws).unwrap();
    let first = started(start(&s.opts(), &delphi_core::daemon_env::launcher_env(), Want::Ready).expect("the first daemon starts"));
    let presence_before = std::fs::read(&l.presence).unwrap();
    let sock_before = std::fs::metadata(&l.sock).unwrap().ino();

    // A second attempt, started by hand past the start lock, as an old launcher or a race would.
    let (id, secret) = handoff::new_attempt().unwrap();
    handoff::write(&handoff::path(&l, &id), &Handoff { attempt: id.clone(), secret, env: None }).unwrap();
    let out = Command::new(DAEMON_EXE).args(["--daemon", "--workspace"]).arg(&s.ws).arg("--home").arg(&s.home).args(["--attempt", &id, "--started-from", "setsid"]).output().unwrap();
    assert_eq!(out.status.code(), Some(4), "the lock loser exits 4: {}", String::from_utf8_lossy(&out.stderr));
    assert!(!handoff::path(&l, &id).exists(), "the loser read (and so deleted) its own handoff file");
    assert_eq!(std::fs::read(&l.presence).unwrap(), presence_before, "the winner's presence file is untouched");
    assert_eq!(std::fs::metadata(&l.sock).unwrap().ino(), sock_before, "the winner's socket is untouched");
    let mut c = Client::connect(&l.sock).unwrap();
    assert_eq!(c.ping().unwrap()["attempt"], json!(first.attempt), "the first daemon still answers");
}

/// specs/137 AC-9: two concurrent starts for one workspace leave one daemon.
#[test]
fn specs_137_ac9_two_concurrent_starts_leave_one_daemon() {
    let s = Scratch::new();
    let l = layout(&s.home, &s.ws).unwrap();
    let launcher = delphi_core::daemon_env::launcher_env();
    let (a, b) = std::thread::scope(|t| {
        let a = t.spawn(|| start(&s.opts(), &launcher, Want::Ready).map_err(|e| e.to_string()));
        let b = t.spawn(|| start(&s.opts(), &launcher, Want::Ready).map_err(|e| e.to_string()));
        (a.join().unwrap(), b.join().unwrap())
    });
    let pids: Vec<u64> = [a, b].into_iter().filter_map(|r| match r.expect("neither start fails") {
        Start::Started(s) => Some(s.pid),
        Start::Running => None,
    }).collect();
    assert_eq!(pids.len(), 1, "exactly one start started a daemon; the other found it running");
    assert_eq!(delphi_core::presence::read(&l.presence).unwrap().pid as u64, pids[0]);
}

/// specs/137 AC-10 and AC-14 (the direct start): readiness is the presence file and the answer carrying the attempt id; the presence
/// file names the attempt and `started_from`. A presence file left by a killed daemon is not taken as ready: a start whose daemon
/// never becomes ready fails, though a stale file is there.
#[test]
fn specs_137_ac10_readiness_is_the_attempt_and_a_stale_presence_file_is_not_ready() {
    let s = Scratch::new();
    let l = layout(&s.home, &s.ws).unwrap();
    let first = started(start(&s.opts(), &delphi_core::daemon_env::launcher_env(), Want::Ready).unwrap());
    let p = delphi_core::presence::read(&l.presence).unwrap();
    assert_eq!((p.attempt.as_deref(), p.started_from.as_deref(), p.pid as u64), (Some(first.attempt.as_str()), Some("setsid"), first.pid));
    assert!(first.console.is_none(), "a start that wants readiness only holds no token");
    unsafe { libc::kill(first.pid as i32, libc::SIGKILL) };
    let until = Instant::now() + Duration::from_secs(5);
    while unsafe { libc::kill(first.pid as i32, 0) } == 0 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(l.presence.exists(), "the killed daemon left its presence file");

    // A stand-in that never becomes ready: the stale file does not make the start succeed.
    let standin = s.home.join("standin");
    std::fs::write(&standin, "#!/bin/sh\nsleep 1\nexit 3\n").unwrap();
    std::fs::set_permissions(&standin, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    let opts = SpawnOptions { daemon_exe: &standin, ..s.opts() };
    let err = match start(&opts, &[], Want::Console) {
        Err(e) => e.to_string(),
        Ok(_) => panic!("a stale presence file was taken as ready"),
    };
    assert!(err.contains("exited before it was ready") && err.contains(&l.log.display().to_string()), "the reason and the log path: {err}");
    let leftovers: Vec<_> = std::fs::read_dir(&l.run_dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().ends_with(".handoff")).collect();
    assert!(leftovers.is_empty(), "the failed attempt removed its own handoff file");
}

/// specs/137 AC-8 (the direct start): with an endpoint naming `env:FOO_TOKEN`, the value reaches the daemon but no argument list, log
/// line or file in the run folder holds it, and the handoff file is gone once the daemon is ready.
#[test]
fn specs_137_ac8_no_argument_log_or_run_file_holds_a_credential_or_the_secret() {
    let s = Scratch::new();
    let config = "[[endpoints]]\nid = \"foo\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:FOO_TOKEN\"\n";
    std::fs::create_dir_all(s.ws.join("local/ratified")).unwrap();
    std::fs::write(s.ws.join("config.toml"), config).unwrap();
    let blocks = delphi_core::lock::access_blocks(config);
    std::fs::write(s.ws.join("local/ratified").join(delphi_core::lock::CONFIG_COPY), &blocks).unwrap();
    let mut lf = delphi_core::lock::LockFile::default();
    lf.files.insert(delphi_core::lock::CONFIG_KEY.into(), delphi_core::lock::hash(blocks.as_bytes()));
    delphi_core::lock::write(&s.ws.join("local/ratified.lock"), &lf).unwrap();
    let l = layout(&s.home, &s.ws).unwrap();
    let synthetic = "synthetic-credential-s137ac8";
    let launcher = vec![("HOME".to_string(), std::env::var("HOME").unwrap_or_default()), ("FOO_TOKEN".to_string(), synthetic.to_string())];
    let st = started(start(&s.opts(), &launcher, Want::Console).unwrap());
    let (mut c, token) = st.console.expect("the secret's hello carries the console token");
    assert_eq!(c.call("session.ping", json!({})).unwrap(), json!("pong"));
    let args = String::from_utf8(Command::new("ps").args(["-ww", "-o", "args=", "-p", &st.pid.to_string()]).output().unwrap().stdout).unwrap();
    assert!(args.contains(&format!("--attempt {}", st.attempt)), "the attempt id is public: {args}");
    for f in std::fs::read_dir(&l.run_dir).unwrap().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        assert!(!name.ends_with(".handoff"), "the handoff file is gone after the read: {name}");
        let text = String::from_utf8_lossy(&std::fs::read(f.path()).unwrap_or_default()).into_owned();
        assert!(!text.contains(synthetic) && !text.contains(&token), "{name} holds a value");
    }
    assert!(!args.contains(synthetic) && !args.contains(&token));
    let elog = std::fs::read_to_string(s.home.join("logs/delphi.log.jsonl")).unwrap_or_default();
    assert!(!elog.contains(synthetic) && !elog.contains(&token));
}

/// An in-process daemon of one attempt, on its own console socket, with a short secret window.
async fn attempt_daemon(window: Duration) -> (tempfile::TempDir, PathBuf, std::sync::Arc<Daemon>) {
    let dir = tempfile::Builder::new().prefix("da").tempdir_in("/tmp").unwrap();
    let sock = dir.path().join("c.sock");
    let listener = tokio::net::UnixListener::bind(&sock).unwrap();
    let mut cfg = DaemonConfig::new(dir.path().to_path_buf(), dir.path().to_path_buf());
    cfg.attempt = Some(("0123456789abcdef".into(), "s".repeat(64)));
    cfg.attempt_window = window;
    cfg.auth_timeout = Duration::from_millis(500);
    let daemon = Daemon::new(cfg).unwrap();
    tokio::spawn(daemon.clone().serve_everything(listener, None, None, None));
    (dir, sock, daemon)
}

/// specs/137 AC-18: the secret is accepted in exactly one `hello`; a wrong secret, the attempt id alone and another attempt's secret
/// get nothing; a scope-less ping says only the attempt id.
#[tokio::test(flavor = "multi_thread")]
async fn specs_137_ac18_the_attempt_secret_is_accepted_once_and_the_id_gets_nothing() {
    let (_d, sock, daemon) = attempt_daemon(Duration::from_secs(30)).await;
    tokio::task::spawn_blocking(move || {
        let mut c = Client::connect(&sock).unwrap();
        let ping = c.ping().unwrap();
        assert_eq!(ping["attempt"], json!("0123456789abcdef"));
        assert!(ping.get("token").is_none());
        assert!(c.call("session.ping", json!({})).is_err(), "a ping authorizes nothing");
        for wrong in ["0123456789abcdef", &"t".repeat(64), ""] {
            let mut c = Client::connect(&sock).unwrap();
            assert!(c.hello_attempt(wrong).is_err(), "{wrong:?} got a token");
        }
        let mut c = Client::connect(&sock).unwrap();
        let hello = c.hello_attempt(&"s".repeat(64)).expect("the right secret, the first time");
        assert_eq!((hello["token"].as_str(), hello["attempt"].as_str(), hello["scope"].as_str()), (Some(daemon.console_token()), Some("0123456789abcdef"), Some("console")));
        assert_eq!(c.call("session.ping", json!({})).unwrap(), json!("pong"));
        let mut again = Client::connect(&sock).unwrap();
        assert!(again.hello_attempt(&"s".repeat(64)).is_err(), "the secret is used up");
    })
    .await
    .unwrap();
}

/// specs/137 AC-18: the secret is good only within the start timeout.
#[tokio::test(flavor = "multi_thread")]
async fn specs_137_ac18_the_attempt_secret_expires() {
    let (_d, sock, _daemon) = attempt_daemon(Duration::from_millis(100)).await;
    tokio::time::sleep(Duration::from_millis(250)).await;
    tokio::task::spawn_blocking(move || {
        let mut c = Client::connect(&sock).unwrap();
        assert!(c.hello_attempt(&"s".repeat(64)).is_err(), "a secret presented after the window gets nothing");
    })
    .await
    .unwrap();
}
