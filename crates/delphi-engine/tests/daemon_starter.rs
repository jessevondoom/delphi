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

/// Ratify an endpoint whose credential is `env:FOO_TOKEN`.
fn ratify_foo_endpoint(ws: &Path) {
    let config = "[[endpoints]]\nid = \"foo\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:FOO_TOKEN\"\n";
    std::fs::create_dir_all(ws.join("local/ratified")).unwrap();
    std::fs::write(ws.join("config.toml"), config).unwrap();
    let blocks = delphi_core::lock::access_blocks(config);
    std::fs::write(ws.join("local/ratified").join(delphi_core::lock::CONFIG_COPY), &blocks).unwrap();
    let mut lf = delphi_core::lock::LockFile::default();
    lf.files.insert(delphi_core::lock::CONFIG_KEY.into(), delphi_core::lock::hash(blocks.as_bytes()));
    delphi_core::lock::write(&ws.join("local/ratified.lock"), &lf).unwrap();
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
    ratify_foo_endpoint(&s.ws);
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

/// specs/137 §4.2 with specs/136 §3.2 item 1: a console that starts the daemon claims the driver seat in the starter's own `hello`
/// (the one that presents the attempt secret), so the claim works through the starter as it does on attach.
#[test]
fn specs_137_the_consoles_seat_claim_rides_on_the_starters_hello() {
    let s = Scratch::new();
    let driver = json!({"instance": "0123456789abcdef0123456789abcdef", "role": "command"});
    let a = delphi_core::spawn::connect_or_spawn_claiming(&s.opts(), Some(&driver)).expect("the console starts the daemon");
    assert!(a.spawned, "this call started the daemon");
    assert!(a.hello["seat"]["generation"].as_u64().is_some(), "the seat was granted on the start: {}", a.hello);
    assert_eq!(a.hello["seat"]["instance"], json!("0123456789abcdef0123456789abcdef"));
    assert!(a.hello["attempt"].as_str().is_some_and(handoff::valid_attempt));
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

// ── Slice S2b: the service-manager backends, each with stand-in `launchctl`, `systemd-run` and `systemctl` programs in the scratch
// home. No test here reaches the real launchd or systemd: a real bootstrap is a check for the operator, by hand.

const FAKE_LAUNCHCTL: &str = r#"#!/bin/sh
d=$(dirname "$0")
echo "launchctl $*" >> "$d/calls.log"
case "$1" in
  bootstrap)
    [ -f "$d/refuse" ] && { echo "Bootstrap failed: 125: Domain does not support specified action" >&2; exit 125; }
    [ -f "$d/inert" ] && exit 0
    cp "$3" "$d/seen.plist"
    cp "$(dirname "$3")"/*.handoff "$d/seen.handoff"
    args=$(sed -n '/<key>ProgramArguments<\/key>/,/<\/array>/s/.*<string>\(.*\)<\/string>.*/\1/p' "$3" | tr '\n' ' ')
    nohup $args >/dev/null 2>&1 </dev/null &
    exit 0 ;;
esac
exit 0
"#;

const FAKE_SYSTEMD_RUN: &str = r#"#!/bin/sh
d=$(dirname "$0")
echo "systemd-run $*" >> "$d/calls.log"
[ -f "$d/inert" ] && exit 0
while [ "$1" != "--" ]; do shift; done
shift
nohup "$@" >/dev/null 2>&1 </dev/null &
exit 0
"#;

const FAKE_SYSTEMCTL: &str = "#!/bin/sh\necho \"systemctl $*\" >> \"$(dirname \"$0\")/calls.log\"\nexit 0\n";

/// Stand-in service-manager programs in `<home>/fake-bin`; `flags` are the files that change their behaviour (`inert`, `refuse`).
fn fake_tools(s: &Scratch, flags: &[&str]) -> (delphi_core::starter::Tools, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let dir = s.home.join("fake-bin");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, text) in [("launchctl", FAKE_LAUNCHCTL), ("systemd-run", FAKE_SYSTEMD_RUN), ("systemctl", FAKE_SYSTEMCTL)] {
        std::fs::write(dir.join(name), text).unwrap();
        std::fs::set_permissions(dir.join(name), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    for f in flags {
        std::fs::write(dir.join(f), "").unwrap();
    }
    (delphi_core::starter::Tools { launchctl: dir.join("launchctl"), systemd_run: dir.join("systemd-run"), systemctl: dir.join("systemctl") }, dir)
}

/// The daemon's own environment, where this platform shows it to its user: `/proc` on Linux, `ps -E` on macOS.
fn environment_of(pid: u64) -> Option<String> {
    if let Ok(b) = std::fs::read(format!("/proc/{pid}/environ")) {
        return Some(String::from_utf8_lossy(&b).replace('\0', "\n"));
    }
    let out = Command::new("ps").args(["-wwE", "-o", "command=", "-p", &pid.to_string()]).output().ok()?;
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    text.contains(" PATH=").then(|| text.split(' ').collect::<Vec<_>>().join("\n"))
}

/// A launcher with a synthetic credential, a stray token and a loader variable.
fn launcher_with_credential() -> Vec<(String, String)> {
    [("HOME", std::env::var("HOME").unwrap_or_default().as_str()), ("PATH", "/usr/bin:/bin"), ("FOO_TOKEN", "synthetic-credential-s137ac11"), ("BAR_TOKEN", "stray-s137"), ("DYLD_INSERT_LIBRARIES", "/x.dylib")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// Every file in the run folder and the stand-ins' call log, as text.
fn run_texts(l: &delphi_core::spawn::Layout, fake: &Path) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = std::fs::read_dir(&l.run_dir).unwrap().flatten().map(|e| (e.file_name().to_string_lossy().into_owned(), String::from_utf8_lossy(&std::fs::read(e.path()).unwrap_or_default()).into_owned())).collect();
    out.push(("calls.log".into(), std::fs::read_to_string(fake.join("calls.log")).unwrap_or_default()));
    out
}

/// specs/137 AC-11, AC-5 and AC-8 on launchd (stand-in `launchctl`): the job is booted into `gui/<uid>` from `<home>/run/<h>.plist`
/// (0600, `RunAtLoad`, no `KeepAlive`, no environment), the daemon's environment arrives through the handoff file (the credential,
/// no stray token, no loader variable), and no job file, argument or call holds a value.
#[test]
fn specs_137_ac11_launchd_backend_with_a_stand_in_launchctl() {
    use std::os::unix::fs::PermissionsExt;
    let s = Scratch::new();
    ratify_foo_endpoint(&s.ws);
    let l = layout(&s.home, &s.ws).unwrap();
    let (tools, fake) = fake_tools(&s, &[]);
    let st = started(delphi_core::spawn::start_with(&s.opts(), &launcher_with_credential(), Want::Console, delphi_core::starter::Backend::Launchd, &tools).expect("the stand-in launchd starts the daemon"));
    assert_eq!((st.started_from, st.fallback.as_deref()), ("launchd", None));
    let p = delphi_core::presence::read(&l.presence).unwrap();
    assert_eq!((p.started_from.as_deref(), p.attempt.as_deref()), (Some("launchd"), Some(st.attempt.as_str())));
    let plist = delphi_core::starter::plist_path(&l);
    assert_eq!(plist.parent(), Some(l.run_dir.as_path()));
    assert_eq!(std::fs::metadata(&plist).unwrap().permissions().mode() & 0o777, 0o600);
    let uid = unsafe { libc::getuid() };
    let label = delphi_core::starter::label(&l);
    let calls = std::fs::read_to_string(fake.join("calls.log")).unwrap();
    assert_eq!(calls, format!("launchctl bootout gui/{uid}/{label}\nlaunchctl bootstrap gui/{uid} {}\n", plist.display()));
    // The handoff file as the job found it (the stand-in copied it before the daemon read it): the environment travels there.
    let h: Handoff = serde_json::from_slice(&std::fs::read(fake.join("seen.handoff")).unwrap()).unwrap();
    let env = h.env.expect("a service-started daemon's environment is in the handoff file");
    assert!(env.iter().any(|(k, v)| k == "FOO_TOKEN" && v == "synthetic-credential-s137ac11"));
    assert!(!env.iter().any(|(k, _)| k == "BAR_TOKEN" || k.starts_with("DYLD_")), "{env:?}");
    let seen = std::fs::read_to_string(fake.join("seen.plist")).unwrap();
    assert!(seen.contains("<key>RunAtLoad</key>") && seen.contains(&format!("<string>{}</string>", st.attempt)) && !seen.contains("EnvironmentVariables"));
    let (_c, token) = st.console.expect("the console token by the secret");
    for (name, text) in run_texts(&l, &fake) {
        assert!(!name.ends_with(".handoff"), "the handoff file is gone");
        assert!(!text.contains("synthetic-credential-s137ac11") && !text.contains(&token), "{name} holds a value");
    }
    // The environment the job was started with (what the OS shows is the one at exec, before the handoff file is applied): the
    // service manager was given no value.
    if let Some(env) = environment_of(st.pid) {
        assert!(!env.contains("synthetic-credential-s137ac11") && !env.contains("BAR_TOKEN") && !env.contains("DYLD_INSERT_LIBRARIES"), "{env}");
    }
}

/// specs/137 AC-11, AC-5 and AC-8 on systemd (stand-in `systemd-run`): one transient unit per attempt, collected, its standard
/// error to the log, no value in its arguments; the environment through the handoff file.
#[test]
fn specs_137_ac11_systemd_backend_with_a_stand_in_systemd_run() {
    let s = Scratch::new();
    ratify_foo_endpoint(&s.ws);
    let l = layout(&s.home, &s.ws).unwrap();
    let (tools, fake) = fake_tools(&s, &[]);
    let st = started(delphi_core::spawn::start_with(&s.opts(), &launcher_with_credential(), Want::Ready, delphi_core::starter::Backend::Systemd, &tools).expect("the stand-in systemd starts the daemon"));
    assert_eq!(st.started_from, "systemd");
    assert_eq!(delphi_core::presence::read(&l.presence).unwrap().started_from.as_deref(), Some("systemd"));
    let calls = std::fs::read_to_string(fake.join("calls.log")).unwrap();
    let unit = delphi_core::starter::unit(&l, &st.attempt);
    assert!(calls.starts_with(&format!("systemd-run --user --collect --quiet --unit={unit} --property=StandardOutput=null --property=StandardError=append:{} -- {DAEMON_EXE} --daemon", l.log.display())), "{calls}");
    for (name, text) in run_texts(&l, &fake) {
        assert!(!name.ends_with(".handoff") && !text.contains("synthetic-credential-s137ac11"), "{name} holds a value");
    }
    if let Some(env) = environment_of(st.pid) {
        assert!(!env.contains("synthetic-credential-s137ac11") && !env.contains("BAR_TOKEN"), "the unit was given no value: {env}");
    }
}

/// specs/137 AC-13: an attempt whose job never becomes ready removes only its own job (the workspace's label on launchd, its own
/// unit on systemd), its job file and its handoff file, and fails naming the reason and the log.
#[test]
fn specs_137_ac13_a_never_ready_attempt_removes_only_its_own_job() {
    use delphi_core::starter::Backend;
    std::thread::scope(|t| {
        for backend in [Backend::Launchd, Backend::Systemd] {
            t.spawn(move || {
                let s = Scratch::new();
                let l = layout(&s.home, &s.ws).unwrap();
                let (tools, fake) = fake_tools(&s, &["inert"]);
                let err = match delphi_core::spawn::start_with(&s.opts(), &[], Want::Ready, backend, &tools) {
                    Err(e) => e.to_string(),
                    Ok(_) => panic!("{backend:?}: an inert job was taken as ready"),
                };
                assert!(err.contains("did not become ready") && err.contains(&l.log.display().to_string()), "{err}");
                let calls = std::fs::read_to_string(fake.join("calls.log")).unwrap();
                let last = calls.lines().last().unwrap().to_string();
                let attempt = calls.split("--attempt ").nth(1).map(|r| r[..16].to_string());
                let uid = unsafe { libc::getuid() };
                match backend {
                    Backend::Launchd => assert_eq!(last, format!("launchctl bootout gui/{uid}/{}", delphi_core::starter::label(&l))),
                    _ => assert_eq!(last, format!("systemctl --user stop {}", delphi_core::starter::unit(&l, &attempt.expect("the unit's arguments name the attempt")))),
                }
                assert!(!delphi_core::starter::plist_path(&l).exists(), "the job file is removed");
                assert!(std::fs::read_dir(&l.run_dir).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().ends_with(".handoff")));
            });
        }
    });
}

/// specs/137 §4.2 item 9 (P16, the case that can be defined without a Mac session): launchd refuses the bootstrap (no `gui/<uid>`
/// domain, as over SSH); the start falls back to `setsid` and says why.
#[test]
fn specs_137_p16_no_gui_domain_falls_back_to_setsid() {
    let s = Scratch::new();
    let l = layout(&s.home, &s.ws).unwrap();
    let (tools, _fake) = fake_tools(&s, &["refuse"]);
    let st = started(delphi_core::spawn::start_with(&s.opts(), &delphi_core::daemon_env::launcher_env(), Want::Ready, delphi_core::starter::Backend::Launchd, &tools).expect("the fallback starts it"));
    assert_eq!(st.started_from, "setsid");
    assert!(st.fallback.as_deref().is_some_and(|w| w.contains("launchd") && w.contains("125")), "{:?}", st.fallback);
    assert_eq!(delphi_core::presence::read(&l.presence).unwrap().started_from.as_deref(), Some("setsid"));
    assert!(!delphi_core::starter::plist_path(&l).exists(), "a refused job file is removed");
}

/// specs/137 §4.1 item 1 (`DELPHI_RELEASE_VERSION` on every start path): a daemon whose environment arrives in the handoff file, as a
/// service-started one's does, still reports the release `delphi __core` set in its own process, not the library crate's version, and
/// not a value the handoff carries. Before the fix, applying the handoff's environment cleared it and `delphi daemon status` called
/// every service-started daemon stale.
#[test]
fn specs_137_a_handoff_environment_keeps_the_programs_release_version() {
    let s = Scratch::new();
    let l = layout(&s.home, &s.ws).unwrap();
    delphi_core::spawn::ensure_run_dir(&l.run_dir).unwrap();
    let (id, secret) = handoff::new_attempt().unwrap();
    let carried = vec![("HOME".to_string(), std::env::var("HOME").unwrap_or_default()), ("DELPHI_RELEASE_VERSION".to_string(), "0.0.1-stale".to_string())];
    handoff::write(&handoff::path(&l, &id), &Handoff { attempt: id.clone(), secret: secret.clone(), env: Some(carried) }).unwrap();
    let mut child = Command::new(DAEMON_EXE)
        .args(["--daemon", "--workspace"])
        .arg(&s.ws)
        .arg("--home")
        .arg(&s.home)
        .args(["--attempt", &id, "--started-from", "launchd"])
        .env("DELPHI_RELEASE_VERSION", "9.8.7-release")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let until = Instant::now() + Duration::from_secs(30);
    let mut c = loop {
        if let Ok(c) = Client::connect(&l.sock) {
            break c;
        }
        assert!(child.try_wait().unwrap().is_none(), "the daemon exited before it was ready");
        assert!(Instant::now() < until, "the daemon never answered");
        std::thread::sleep(Duration::from_millis(20));
    };
    let hello = c.hello_attempt(&secret).expect("the attempt secret's hello");
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(hello["binary_version"], json!("9.8.7-release"), "{hello}");
}
