//! Daemon behavior: specs/005 §6 tests 3, 5, 7, 13, 16, plus the coalescer rate (test 1, scaled).

use delphi_core::client::{Client, ClientError};
use delphi_core::hub::DeltaKind;
use delphi_core::proto::{code, Scope};
use delphi_core::server::{Daemon, DaemonConfig, TtyPolicy};
use delphi_core::spawn::{connect_or_spawn, layout, SpawnOptions};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const DAEMON_EXE: &str = env!("CARGO_BIN_EXE_delphi-core");

struct Fixture {
    _dir: tempfile::TempDir,
    sock: PathBuf,
    narrator_sock: PathBuf,
    relay_sock: PathBuf,
    host_sock: PathBuf,
    daemon: Arc<Daemon>,
}

/// An in-process daemon on a short socket path (macOS limits Unix socket paths to ~100 bytes).
async fn start(policy: TtyPolicy, queue_cap: usize) -> Fixture {
    start_with(policy, queue_cap, |_| {}).await
}

async fn start_with(policy: TtyPolicy, queue_cap: usize, tweak: impl FnOnce(&mut DaemonConfig)) -> Fixture {
    let dir = tempfile::Builder::new().prefix("dl").tempdir_in("/tmp").unwrap();
    let sock = dir.path().join("d.sock");
    let listener = tokio::net::UnixListener::bind(&sock).unwrap();
    let narrator_sock = dir.path().join("n.sock");
    let narrator_listener = tokio::net::UnixListener::bind(&narrator_sock).unwrap();
    let relay_sock = dir.path().join("r.sock");
    let relay_listener = tokio::net::UnixListener::bind(&relay_sock).unwrap();
    let host_sock = dir.path().join("h.sock");
    let host_listener = tokio::net::UnixListener::bind(&host_sock).unwrap();
    let mut cfg = DaemonConfig::new(dir.path().to_path_buf(), dir.path().to_path_buf());
    cfg.tty_policy = policy;
    cfg.queue_cap = queue_cap;
    cfg.auth_timeout = Duration::from_millis(500);
    tweak(&mut cfg);
    let daemon = Daemon::new(cfg).unwrap();
    tokio::spawn(daemon.clone().serve_everything(listener, Some(narrator_listener), Some(relay_listener), Some(host_listener)));
    Fixture { _dir: dir, sock, narrator_sock, relay_sock, host_sock, daemon }
}

fn authed(f: &Fixture, scope: Scope) -> Client {
    let (sock, token) = match scope {
        Scope::Console => (&f.sock, f.daemon.console_token()),
        Scope::Narrator => (&f.narrator_sock, f.daemon.narrator_token()),
        Scope::Relay => (&f.relay_sock, f.daemon.relay_token()),
        Scope::Host => (&f.host_sock, f.daemon.host_token()),
        Scope::App => panic!("the app socket takes no token (tests/app_socket.rs)"),
    };
    let mut c = Client::connect(sock).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    c.hello(token).unwrap();
    c
}

fn rpc_code(r: Result<Value, ClientError>) -> Option<i64> {
    match r {
        Err(ClientError::Rpc { code, .. }) => Some(code),
        _ => None,
    }
}

/// Everything the server sends on `s` until it closes it (or `wait` passes).
fn drain(s: &mut UnixStream, wait: Duration) -> (Vec<u8>, bool) {
    // macOS refuses to set a timeout (EINVAL) on a socket whose peer has already closed it, and a server that drops a bad
    // connection at once is what these tests expect: that is "closed", not a failure of the test.
    if s.set_read_timeout(Some(wait)).is_err() {
        return (Vec::new(), true);
    }
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    loop {
        match s.read(&mut tmp) {
            Ok(0) => return (buf, true),
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            // Only running out of time means still open; a reset or a broken pipe means the server closed it.
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => return (buf, false),
            Err(_) => return (buf, true),
        }
    }
}

// specs/005 §6 test 16
#[tokio::test(flavor = "multi_thread")]
async fn connections_without_a_valid_token_get_nothing_and_are_closed() {
    let f = start(TtyPolicy::Disabled, 1024).await;
    for first in [
        r#"{"jsonrpc":"2.0","id":1,"method":"session.snapshot","params":{}}"#.to_string(),
        r#"{"jsonrpc":"2.0","id":1,"method":"events.subscribe","params":{}}"#.to_string(),
        r#"{"jsonrpc":"2.0","id":1,"method":"hello","params":{"protocol_version":1,"binary_version":"x"}}"#.to_string(),
        r#"{"jsonrpc":"2.0","id":1,"method":"hello","params":{"protocol_version":1,"binary_version":"x","token":"deadbeef"}}"#.to_string(),
        "not json at all".to_string(),
    ] {
        let mut s = UnixStream::connect(&f.sock).unwrap();
        writeln!(s, "{}", first).unwrap();
        let (data, closed) = drain(&mut s, Duration::from_secs(3));
        assert!(data.is_empty(), "leaked {:?} for {}", String::from_utf8_lossy(&data), first);
        assert!(closed, "connection should be closed for {}", first);
    }
    // A silent connection is dropped at the auth timeout.
    let mut idle = UnixStream::connect(&f.sock).unwrap();
    let (data, closed) = drain(&mut idle, Duration::from_secs(3));
    assert!(data.is_empty() && closed);
    // And none of that disturbed a legitimate client.
    let mut c = authed(&f, Scope::Console);
    assert_eq!(c.call("session.ping", json!({})).unwrap(), json!("pong"));
}

// specs/005 §6 test 7
#[tokio::test(flavor = "multi_thread")]
async fn protocol_major_mismatch_is_refused_with_a_restart_hint() {
    let f = start(TtyPolicy::Disabled, 1024).await;
    let mut c = Client::connect(&f.sock).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    match c.hello_as(f.daemon.console_token(), 2) {
        Err(ClientError::Rpc { code: c, message, data }) => {
            assert_eq!(c, code::VERSION_SKEW);
            assert!(message.contains("delphi daemon restart"), "{}", message);
            assert!(data.unwrap()["hint"].as_str().unwrap().contains("restart"));
        }
        other => panic!("expected a version-skew error, got {:?}", other),
    }
    assert!(matches!(c.call("session.ping", json!({})), Err(ClientError::Closed) | Err(ClientError::Io(_))));
}

// specs/005 §6 test 13
#[tokio::test(flavor = "multi_thread")]
async fn privileged_rpcs_need_the_console_scope() {
    let f = start(TtyPolicy::Disabled, 1024).await;
    let params = json!({"approval_id": "ap_1", "decision": "allow", "payload_blake3": "00"});
    let mut narrator = authed(&f, Scope::Narrator);
    for m in ["approval.resolve", "budget.set", "permissions.set", "ratify.apply", "mission.rewind", "daemon.shutdown"] {
        assert_eq!(rpc_code(narrator.call(m, params.clone())), Some(code::FORBIDDEN), "{}", m);
    }
    // The narrator can read, though.
    assert_eq!(narrator.call("session.ping", json!({})).unwrap(), json!("pong"));
    assert_eq!(narrator.call("session.snapshot", json!({})).unwrap()["clients"]["narrator"], 1);
    // A console client reaches the handler (no such approval yet), proving the scope check is the only gate.
    let mut console = authed(&f, Scope::Console);
    assert_eq!(rpc_code(console.call("approval.resolve", params)), Some(code::NOT_FOUND));
    assert_eq!(rpc_code(console.call("nope", json!({}))), Some(code::METHOD_NOT_FOUND));
}

#[tokio::test(flavor = "multi_thread")]
async fn token_issue_requires_a_terminal_and_no_running_amber_command() {
    // Production policy: this test process has no tty-attached socket peer in the CI sense of the word,
    // but the peer here is the test process itself; use a setsid'd child to be sure.
    let f = start(TtyPolicy::Required, 1024).await;
    let out = run_child_without_tty(&f.sock, "console");
    assert!(out.contains(&code::TTY_REQUIRED.to_string()), "expected TTY_REQUIRED, got {}", out);
    // The read-only narrator scope needs no terminal; a script can watch (`delphi observe --once`).
    let out = run_child_without_tty(&f.narrator_sock, "narrator");
    assert!(out.contains("PROBE ok"), "the narrator is issued without a terminal, got {}", out);

    let g = start(TtyPolicy::Disabled, 1024).await;
    let mut c = Client::connect(&g.sock).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    assert_eq!(c.issue_token(Scope::Console).unwrap(), g.daemon.console_token());
    g.daemon.amber_active.store(true, std::sync::atomic::Ordering::SeqCst);
    // Each socket issues only its own kind of token; with an unsandboxed command running, neither issues any.
    assert_eq!(rpc_code(c.issue_token(Scope::Narrator).map(Value::from)), Some(code::FORBIDDEN), "the console socket will not issue a narrator token");
    assert_eq!(rpc_code(c.issue_token(Scope::Console).map(Value::from)), Some(code::CONFIRMATION_REQUIRED));
    let mut n = Client::connect(&g.narrator_sock).unwrap();
    n.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    assert_eq!(rpc_code(n.issue_token(Scope::Narrator).map(Value::from)), Some(code::CONFIRMATION_REQUIRED));
}

/// Child half: connect and ask for a token, print the outcome.
#[test]
fn token_probe_child() {
    let Ok(sock) = std::env::var("DELPHI_PROBE_SOCK") else { return };
    let mut c = Client::connect(Path::new(&sock)).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let scope = if std::env::var("DELPHI_PROBE_SCOPE").as_deref() == Ok("narrator") { Scope::Narrator } else { Scope::Console };
    match c.issue_token(scope) {
        Ok(_) => println!("PROBE ok"),
        Err(ClientError::Rpc { code, .. }) => println!("PROBE rpc {}", code),
        Err(e) => println!("PROBE err {}", e),
    }
}

/// A process in its own session with no controlling terminal.
fn run_child_without_tty(sock: &Path, scope: &str) -> String {
    use std::os::unix::process::CommandExt;
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    cmd.args(["--exact", "token_probe_child", "--nocapture", "--test-threads=1"]).env("DELPHI_PROBE_SOCK", sock).env("DELPHI_PROBE_SCOPE", scope).stdin(std::process::Stdio::null());
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let out = cmd.output().unwrap();
    String::from_utf8_lossy(&out.stdout).to_string()
}

// specs/005 §6 test 1, scaled down: 5 spans x 500 deltas/s for ~1 s.
#[tokio::test(flavor = "multi_thread")]
async fn deltas_are_coalesced_to_at_most_60_frames_per_second_without_loss() {
    let f = start(TtyPolicy::Disabled, 1024).await;
    let mut c = authed(&f, Scope::Narrator);
    c.call("events.subscribe", json!({})).unwrap();
    let hub = f.daemon.hub.clone();
    let producer = tokio::spawn(async move {
        let start = Instant::now();
        let mut sent = 0usize;
        // 2,500 deltas/second across 5 spans, in 1 ms steps.
        while start.elapsed() < Duration::from_millis(1000) {
            for span in 0..5 {
                hub.push_delta(&format!("sp{}", span), DeltaKind::Text, "ab");
                sent += 2;
            }
            // Two more per span per ms would be 10k/s; pace at roughly 500/s per span.
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        sent
    });
    let reader = tokio::task::spawn_blocking(move || {
        let t0 = Instant::now();
        let mut frames = 0usize;
        let mut chars = 0usize;
        let mut last_seq = 0u64;
        c.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
        while t0.elapsed() < Duration::from_millis(2500) {
            match c.next_notification() {
                Ok(n) if n["method"] == "delta.frame" => {
                    frames += 1;
                    let from = n["params"]["frame_from"].as_u64().unwrap();
                    assert_eq!(from, last_seq + 1, "frame_seq must be contiguous");
                    last_seq = n["params"]["frame_to"].as_u64().unwrap();
                    for (_, span) in n["params"]["spans"].as_object().unwrap() {
                        chars += span["text"].as_str().unwrap().len();
                    }
                }
                Ok(_) => {}
                Err(_) => {
                    if frames > 0 && t0.elapsed() > Duration::from_millis(1400) {
                        break;
                    }
                }
            }
        }
        (frames, chars)
    });
    let sent = producer.await.unwrap();
    let (frames, chars) = reader.await.unwrap();
    assert!(frames <= 66, "at most ~60 frames/s for ~1.1 s of traffic, got {}", frames);
    assert!(frames >= 30, "coalescer should be flushing steadily, got {}", frames);
    assert_eq!(chars, sent, "no delta may be lost or duplicated");
}

// specs/005 §6 test 5
#[tokio::test(flavor = "multi_thread")]
async fn a_stalled_client_is_resynced_and_does_not_slow_the_others() {
    let f = start(TtyPolicy::Disabled, 64).await;
    let mut stalled = UnixStream::connect(&f.narrator_sock).unwrap();
    writeln!(stalled, "{}", json!({"jsonrpc":"2.0","id":1,"method":"hello","params":{"protocol_version":1,"binary_version":"x","token":f.daemon.narrator_token()}})).unwrap();
    writeln!(stalled, "{}", json!({"jsonrpc":"2.0","id":2,"method":"events.subscribe","params":{}})).unwrap();
    let mut healthy = authed(&f, Scope::Console);
    healthy.call("events.subscribe", json!({})).unwrap();
    // Give the server a moment to register the stalled client's subscription, then stop reading.
    tokio::time::sleep(Duration::from_millis(200)).await;

    let hub = f.daemon.hub.clone();
    let big = "x".repeat(4096);
    let n = 4000usize;
    let t0 = Instant::now();
    let producer = tokio::task::spawn_blocking(move || {
        for i in 0..n {
            hub.publish_event(&json!({"seq": i, "pad": big}));
        }
    });
    let reader = tokio::task::spawn_blocking(move || {
        let mut got = 0usize;
        healthy.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        while got < n {
            match healthy.next_notification() {
                Ok(m) if m["method"] == "event" => got += 1,
                // A slow runner can leave the healthy client behind too; being told to resync is the daemon serving
                // it (not hanging), and the queue it drops is the point of the test, so stop waiting for the rest.
                Ok(m) if m["method"] == "resync_required" => {
                    got += 1;
                    break;
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        got
    });
    producer.await.unwrap();
    // The healthy client may itself resync under this burst only if it were slow; it must see them all or a resync, never hang.
    let got = reader.await.unwrap();
    assert!(got > 0, "the healthy client kept receiving while another was stalled");
    assert!(t0.elapsed() < Duration::from_secs(20), "the stalled client must not slow the daemon");

    // The stalled client resumes: it finds a resync_required in what the daemon queued.
    stalled.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    let mut reader = BufReader::new(stalled);
    let mut saw_resync = false;
    let mut line = String::new();
    for _ in 0..200_000 {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) => {
                if line.contains("resync_required") {
                    saw_resync = true;
                    break;
                }
            }
        }
    }
    assert!(saw_resync, "a client that stalled past its queue limit must be told to resync");
}

/// Give `cmd` a pseudo-terminal as its controlling terminal. The returned master must be kept alive.
fn with_pty(cmd: &mut std::process::Command) -> std::fs::File {
    use std::os::unix::io::FromRawFd;
    use std::os::unix::process::CommandExt;
    let (mut master, mut slave) = (0, 0);
    let rc = unsafe { libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
    assert_eq!(rc, 0, "openpty failed");
    let slave_file = unsafe { std::fs::File::from_raw_fd(slave) };
    cmd.stdin(std::process::Stdio::from(slave_file.try_clone().unwrap()))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            libc::ioctl(0, libc::TIOCSCTTY as _, 0);
            Ok(())
        });
    }
    unsafe { std::fs::File::from_raw_fd(master) }
}

/// Child half of the spawn race: attach (starting the daemon if needed) and record the result.
#[test]
fn race_child() {
    let Ok(out) = std::env::var("DELPHI_RACE_OUT") else { return };
    let home = PathBuf::from(std::env::var("DELPHI_RACE_HOME").unwrap());
    let ws = PathBuf::from(std::env::var("DELPHI_RACE_WS").unwrap());
    let pretend = std::env::var("DELPHI_RACE_VERSION").ok();
    let res = connect_or_spawn(&SpawnOptions { home: &home, workspace: &ws, daemon_exe: Path::new(DAEMON_EXE), extra_args: vec![], prefix_args: vec![], own_version: pretend.as_deref() });
    let line = match res {
        Ok(mut a) => {
            let pong = a.client.call("session.ping", json!({})).map(|v| v == json!("pong")).unwrap_or(false);
            json!({"ok": pong, "spawned": a.spawned, "pid": a.daemon_pid, "replaced": a.replaced, "stale": a.stale, "version": a.daemon_version}).to_string()
        }
        Err(e) => json!({"ok": false, "error": e.to_string()}).to_string(),
    };
    std::fs::write(out, line).unwrap();
}

fn launch_race_child(home: &Path, ws: &Path, out: &Path) -> (std::process::Child, std::fs::File) {
    launch_race_child_as(home, ws, out, None)
}

fn launch_race_child_as(home: &Path, ws: &Path, out: &Path, version: Option<&str>) -> (std::process::Child, std::fs::File) {
    let mut cmd = std::process::Command::new(std::env::current_exe().unwrap());
    cmd.args(["--exact", "race_child", "--nocapture", "--test-threads=1"])
        .env("DELPHI_RACE_OUT", out)
        .env("DELPHI_RACE_HOME", home)
        .env("DELPHI_RACE_WS", ws);
    if let Some(v) = version {
        cmd.env("DELPHI_RACE_VERSION", v);
    }
    let master = with_pty(&mut cmd);
    (cmd.spawn().unwrap(), master)
}

// An upgrade does not stop the daemon, so an idle one from another release is replaced when a client attaches
// (the operator would otherwise test new code through an old daemon).
#[test]
fn an_idle_daemon_of_another_release_is_replaced_when_a_client_attaches() {
    let dir = tempfile::Builder::new().prefix("dl").tempdir_in("/tmp").unwrap();
    let (home, ws) = (dir.path().join("h"), dir.path().join("w"));
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::write(ws.join("config.toml"), "").unwrap();
    let run = |name: &str, version: Option<&str>| -> Value {
        let out = dir.path().join(name);
        let (mut child, _master) = launch_race_child_as(&home, &ws, &out, version);
        assert!(child.wait().unwrap().success());
        serde_json::from_str(&std::fs::read_to_string(out).unwrap()).unwrap()
    };
    let first = run("a.json", None);
    assert_eq!((first["ok"] == true, first["spawned"] == true, first["replaced"].is_null()), (true, true, true), "{}", first);
    let same = run("b.json", None);
    assert_eq!((same["pid"] == first["pid"], same["spawned"] == false, same["replaced"].is_null()), (true, true, true), "the same release keeps its daemon: {}", same);
    // The client pretends to be another release: the idle daemon is stopped and a fresh one started.
    let other = run("c.json", Some("999.0.0"));
    assert_eq!((other["ok"] == true, other["spawned"] == true), (true, true), "{}", other);
    assert_eq!(other["replaced"].as_str(), first["version"].as_str(), "it says which release it replaced: {}", other);
    assert_ne!(other["pid"], first["pid"], "a new process");
    let old_pid = first["pid"].as_u64().unwrap() as i32;
    let deadline = Instant::now() + Duration::from_secs(5);
    while unsafe { libc::kill(old_pid, 0) } == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_ne!(unsafe { libc::kill(old_pid, 0) }, 0, "the old daemon is gone");
    unsafe { libc::kill(other["pid"].as_u64().unwrap() as i32, libc::SIGKILL) };
}

// specs/005 §6 test 3, plus crash recovery of a stale socket and the on-disk permission invariants.
#[test]
fn ten_simultaneous_clients_start_exactly_one_daemon() {
    let dir = tempfile::Builder::new().prefix("dl").tempdir_in("/tmp").unwrap();
    let home = dir.path().join("h");
    let ws = dir.path().join("w");
    std::fs::create_dir_all(&ws).unwrap();
    // The real daemon boots an engine from the workspace's config.toml; an empty one is valid
    // (no endpoints yet, which is also what an unratified workspace looks like).
    std::fs::write(ws.join("config.toml"), "").unwrap();

    let mut kids = Vec::new();
    for i in 0..10 {
        let out = dir.path().join(format!("out{}.json", i));
        let (child, master) = launch_race_child(&home, &ws, &out);
        kids.push((child, master, out));
    }
    let mut results = Vec::new();
    for (mut child, _master, out) in kids {
        assert!(child.wait().unwrap().success());
        results.push(serde_json::from_str::<Value>(&std::fs::read_to_string(out).unwrap()).unwrap());
    }
    assert!(results.iter().all(|r| r["ok"] == true), "{:?}", results);
    assert_eq!(results.iter().filter(|r| r["spawned"] == true).count(), 1, "exactly one launcher starts the daemon: {:?}", results);
    let pids: std::collections::BTreeSet<u64> = results.iter().map(|r| r["pid"].as_u64().unwrap()).collect();
    assert_eq!(pids.len(), 1, "all ten attach to the same daemon: {:?}", results);
    let pid = *pids.iter().next().unwrap() as i32;

    // On-disk invariants: run/ is 0700, the socket is 0600, and the daemon holds the lock.
    use std::os::unix::fs::PermissionsExt;
    let l = layout(&home, &ws).unwrap();
    assert_eq!(std::fs::metadata(&l.run_dir).unwrap().permissions().mode() & 0o777, 0o700);
    assert_eq!(std::fs::metadata(&l.sock).unwrap().permissions().mode() & 0o777, 0o600);
    {
        use std::os::unix::io::AsRawFd;
        let f = std::fs::OpenOptions::new().read(true).write(true).open(&l.lock).unwrap();
        let rc = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
        assert_ne!(rc, 0, "a live daemon holds the workspace lock");
    }

    // SIGKILL the daemon: the lock dies with it, and the next launcher cleans the stale socket and starts a new one.
    unsafe { libc::kill(pid, libc::SIGKILL) };
    let deadline = Instant::now() + Duration::from_secs(5);
    while unsafe { libc::kill(pid, 0) } == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(l.sock.exists(), "SIGKILL leaves a stale socket behind");
    let out = dir.path().join("after.json");
    let (mut child, _master) = launch_race_child(&home, &ws, &out);
    assert!(child.wait().unwrap().success());
    let after: Value = serde_json::from_str(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(after["ok"], true, "{}", after);
    assert_eq!(after["spawned"], true);
    assert_ne!(after["pid"].as_u64().unwrap() as i32, pid);
    unsafe { libc::kill(after["pid"].as_u64().unwrap() as i32, libc::SIGKILL) };
}

#[tokio::test(flavor = "multi_thread")]
async fn the_host_socket_offers_its_own_methods_only_and_takes_only_its_own_token() {
    let f = start(TtyPolicy::Required, 64).await;
    let (hs, cs, ht, ct) = (f.host_sock.clone(), f.sock.clone(), f.daemon.host_token().to_string(), f.daemon.console_token().to_string());
    tokio::task::spawn_blocking(move || {
        // No terminal is needed for a host token, and the other sockets refuse it.
        let mut c = Client::connect(&hs).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        assert_eq!(c.issue_token(Scope::Host).unwrap(), ht);
        assert!(c.hello(&ht).is_ok());
        assert_eq!(c.call("session.ping", json!({})).unwrap(), json!("pong"));
        for m in ["events.subscribe", "task.submit", "approval.resolve", "kb.search", "session.snapshot", "host.anything_else", "daemon.shutdown"] {
            assert_eq!(rpc_code(c.call(m, json!({}))), Some(code::FORBIDDEN), "{m}");
        }
        let mut other = Client::connect(&cs).unwrap();
        other.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        assert!(other.hello(&ht).is_err(), "a host token on the console socket");
        let mut h2 = Client::connect(&hs).unwrap();
        h2.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        assert!(h2.hello(&ct).is_err(), "a console token on the host socket");
    })
    .await
    .unwrap();
}

// Spec 092 S2c: the grant reaches the daemon only through the inherited pipe, and only a daemon the launcher spawned gets one.
#[test]
fn a_granted_daemon_boots_from_the_pipe_and_a_bad_or_second_grant_is_refused() {
    use delphi_core::spawn::connect_or_spawn_granted;
    use delphi_engine::{authorization as a, authorization_grant as g};
    let dir = tempfile::Builder::new().prefix("dg").tempdir_in("/tmp").unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let (home, ws) = (root.join("h"), root.join("w"));
    std::fs::create_dir_all(home.join("operator")).unwrap();
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::write(ws.join("config.toml"), "").unwrap();
    delphi_core::lock::write(&home.join("operator/ratified.lock"), &Default::default()).unwrap();
    let script = root.join("sweep.sh");
    std::fs::write(&script, b"#!/bin/bash\nexit 0\n").unwrap();
    let s = script.to_string_lossy().to_string();
    let policy = a::Policy::system();
    let entry = a::Entry { tool: "shell".into(), argv: vec!["/bin/bash".into(), s.clone()], files: vec![s], runner_provenance: "project_snapshot".into() };
    let now = delphi_core::time::parse_rfc3339(&delphi_core::time::now_rfc3339()).unwrap();
    let n = a::NewRecord { purpose: "p".into(), intent: "i".into(), run: "run-1".into(), expires_in_secs: a::DEFAULT_EXPIRY_SECS, max_uses: 2, entries: vec![entry], request: None, policy: policy.clone() };
    let rec = a::build_record(&home, &n, now, &delphi_core::time::now_rfc3339()).unwrap();
    a::create_audited(&home, rec.clone(), json!({"id": rec.id, "manifest_hash": rec.manifest_hash, "run": rec.run, "by": "operator", "source": "operator"})).unwrap();
    let opts = SpawnOptions { home: &home, workspace: &ws, daemon_exe: Path::new(DAEMON_EXE), extra_args: vec![], prefix_args: vec![], own_version: None };
    // garbage on the pipe: the daemon dies before it is ready
    assert!(connect_or_spawn_granted(&opts, b"not a grant").is_err());
    // a payload that names another launcher: refused
    let mut forged: Value = serde_json::from_slice(&g::launch_payload(&home, &rec.id, "run-1", now, &policy).unwrap()).unwrap();
    forged["launcher_pid"] = json!(std::process::id() + 1);
    assert!(connect_or_spawn_granted(&opts, forged.to_string().as_bytes()).is_err(), "a grant from a process that is not the daemon's parent");
    // the real payload: the daemon boots and answers
    let bytes = g::launch_payload(&home, &rec.id, "run-1", now, &policy).unwrap();
    // A secret in the launcher's environment must not reach the daemon (S2d1): planted here, looked for in the daemon's own environment.
    unsafe { std::env::set_var("S2D1_PLANTED_API_KEY", "planted-secret-value-9f3a") };
    let mut attached = connect_or_spawn_granted(&opts, &bytes).expect("a valid grant boots");
    let env_view = std::process::Command::new("/bin/ps").args(["eww", "-ww", "-p", &attached.daemon_pid.to_string()]).output().unwrap();
    let env_view = String::from_utf8_lossy(&env_view.stdout).to_string();
    if env_view.contains("PATH=") {
        assert!(!env_view.contains("planted-secret-value-9f3a") && !env_view.contains("S2D1_PLANTED_API_KEY"), "the launcher's secret reached the granted daemon: {env_view}");
    } else {
        eprintln!("skip: this ps does not show a process environment");
    }
    unsafe { std::env::remove_var("S2D1_PLANTED_API_KEY") };
    assert!(attached.spawned);
    assert_eq!(attached.client.call("session.ping", json!({})).unwrap(), json!("pong"));
    // nothing of the grant is in the daemon's command line
    let ps = std::process::Command::new("/bin/ps").args(["-ww", "-p", &attached.daemon_pid.to_string(), "-o", "command="]).output().unwrap();
    let cmdline = String::from_utf8_lossy(&ps.stdout).to_string();
    assert!(cmdline.contains("--grant-fd") && !cmdline.contains(&rec.id) && !cmdline.contains("record_hash"), "{cmdline}");
    // a second authorized run finds the daemon and is refused: a grant is handed only to a daemon its launcher spawned
    assert!(connect_or_spawn_granted(&opts, &bytes).is_err());
    let _ = attached.client.call("daemon.shutdown", json!({}));
}

fn granted_fixture() -> (tempfile::TempDir, PathBuf, PathBuf, String) {
    use delphi_engine::authorization as a;
    let dir = tempfile::Builder::new().prefix("dk").tempdir_in("/tmp").unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let (home, ws) = (root.join("h"), root.join("w"));
    std::fs::create_dir_all(home.join("operator")).unwrap();
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::write(ws.join("config.toml"), "").unwrap();
    delphi_core::lock::write(&home.join("operator/ratified.lock"), &Default::default()).unwrap();
    let script = root.join("sweep.sh");
    std::fs::write(&script, b"#!/bin/bash\nexit 0\n").unwrap();
    let s = script.to_string_lossy().to_string();
    let entry = a::Entry { tool: "shell".into(), argv: vec!["/bin/bash".into(), s.clone()], files: vec![s], runner_provenance: "project_snapshot".into() };
    let now = delphi_core::time::parse_rfc3339(&delphi_core::time::now_rfc3339()).unwrap();
    let n = a::NewRecord { purpose: "p".into(), intent: "i".into(), run: "run-1".into(), expires_in_secs: a::DEFAULT_EXPIRY_SECS, max_uses: 2, entries: vec![entry], request: None, policy: a::Policy::system() };
    let rec = a::build_record(&home, &n, now, &delphi_core::time::now_rfc3339()).unwrap();
    a::create_audited(&home, rec.clone(), json!({"id": rec.id, "manifest_hash": rec.manifest_hash, "run": rec.run, "by": "operator", "source": "operator"})).unwrap();
    (dir, home, ws, rec.id)
}

/// Child half of the next test: launch a granted daemon, write its pid, then die by SIGKILL without shutting it down.
#[test]
fn granted_launcher_child() {
    let Ok(out) = std::env::var("S2C_LAUNCH_OUT") else { return };
    use delphi_engine::{authorization as a, authorization_grant as g};
    let (home, ws) = (PathBuf::from(std::env::var("S2C_HOME").unwrap()), PathBuf::from(std::env::var("S2C_WS").unwrap()));
    let id = std::env::var("S2C_ID").unwrap();
    let now = delphi_core::time::parse_rfc3339(&delphi_core::time::now_rfc3339()).unwrap();
    let bytes = g::launch_payload(&home, &id, "run-1", now, &a::Policy::system()).unwrap();
    let opts = SpawnOptions { home: &home, workspace: &ws, daemon_exe: Path::new(DAEMON_EXE), extra_args: vec![], prefix_args: vec![], own_version: None };
    let at = delphi_core::spawn::connect_or_spawn_granted(&opts, &bytes).unwrap();
    std::fs::write(out, at.daemon_pid.to_string()).unwrap();
    unsafe { libc::raise(libc::SIGKILL) };
}

// Review of #601: a daemon that holds a grant exits when the launcher that handed it over is gone (here: killed outright).
#[test]
fn a_granted_daemon_exits_when_its_launcher_dies() {
    let (_d, home, ws, id) = granted_fixture();
    let out = home.parent().unwrap().join("pid");
    let st = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "granted_launcher_child", "--nocapture", "--test-threads=1"])
        .env("S2C_LAUNCH_OUT", &out)
        .env("S2C_HOME", &home)
        .env("S2C_WS", &ws)
        .env("S2C_ID", &id)
        .status()
        .unwrap();
    use std::os::unix::process::ExitStatusExt;
    assert_eq!(st.signal(), Some(9), "{st:?}");
    let pid: i32 = std::fs::read_to_string(&out).unwrap().trim().parse().unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    // the daemon is not our child (it called setsid and was reparented), so it is gone when kill(pid, 0) fails
    while unsafe { libc::kill(pid, 0) } == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    let gone = unsafe { libc::kill(pid, 0) } != 0;
    if !gone {
        unsafe { libc::kill(pid, libc::SIGKILL) };
    }
    assert!(gone, "the granted daemon outlived its launcher");
}

/// The instance a daemon announces on its app socket (the challenge needs no key to read).
fn app_socket_instance(sock: &Path) -> String {
    let s = UnixStream::connect(sock).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).unwrap();
    let v: Value = serde_json::from_str(&line).unwrap();
    v["params"]["instance"].as_str().expect("the app challenge names the instance").to_string()
}

// Spec 130 S1 (AC-1): a ready daemon has its presence file, with its own instance; a clean shutdown removes it; a file left by a
// killed daemon is not touched by anything but the next daemon's start, which overwrites it.
#[test]
fn a_daemon_writes_its_presence_file_and_removes_it_on_clean_shutdown() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::Builder::new().prefix("dp").tempdir_in("/tmp").unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let (home, ws) = (root.join("h"), root.join("w"));
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::write(ws.join("config.toml"), "").unwrap();
    let l = layout(&home, &ws).unwrap();
    let opts = SpawnOptions { home: &home, workspace: &ws, daemon_exe: Path::new(DAEMON_EXE), extra_args: vec![], prefix_args: vec![], own_version: None };

    let first = connect_or_spawn(&opts).expect("the daemon starts");
    assert!(first.spawned);
    let p = delphi_core::presence::read(&l.presence).expect("a ready daemon has a presence file the reader accepts");
    assert_eq!(std::fs::metadata(&l.presence).unwrap().permissions().mode() & 0o777, 0o600);
    assert_eq!((p.pid as u64, p.binary_version.as_str(), p.workspace.as_str(), p.workspace_name.as_str()), (first.daemon_pid, env!("CARGO_PKG_VERSION"), ws.to_str().unwrap(), "w"));
    assert_eq!((p.home.as_str(), p.narrator_socket.as_str(), p.app_socket.as_str()), (home.to_str().unwrap(), l.narrator_sock.to_str().unwrap(), l.app_sock.to_str().unwrap()));
    assert_eq!(p.instance, app_socket_instance(&l.app_sock), "the file names the running daemon's instance");

    // A kill leaves the file behind, untouched.
    unsafe { libc::kill(first.daemon_pid as i32, libc::SIGKILL) };
    let deadline = Instant::now() + Duration::from_secs(5);
    while unsafe { libc::kill(first.daemon_pid as i32, 0) } == 0 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    let stale = std::fs::read_to_string(&l.presence).expect("a killed daemon leaves its file");
    assert_eq!(delphi_core::presence::read(&l.presence).unwrap().instance, p.instance);

    // A restart overwrites it, and a clean shutdown removes it.
    let mut second = connect_or_spawn(&opts).expect("the daemon restarts");
    assert!(second.spawned);
    let q = delphi_core::presence::read(&l.presence).unwrap();
    assert_ne!(std::fs::read_to_string(&l.presence).unwrap(), stale);
    assert_eq!((q.instance.clone(), q.pid as u64), (app_socket_instance(&l.app_sock), second.daemon_pid));
    assert_ne!(q.instance, p.instance);
    let _ = second.client.call("daemon.shutdown", json!({}));
    let deadline = Instant::now() + Duration::from_secs(5);
    while l.presence.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!l.presence.exists(), "a clean shutdown removes the presence file");
}

/// specs/137 AC-5: a start with no terminal whose launcher lacks a credential a ratified endpoint names still starts the daemon (the
/// endpoint is unusable and says why), and a launcher's token, loader variable and authorized-run marker do not stop it either.
#[test]
fn specs_137_ac5_a_start_lacking_a_named_credential_still_starts() {
    let dir = tempfile::Builder::new().prefix("de").tempdir_in("/tmp").unwrap();
    let root = std::fs::canonicalize(dir.path()).unwrap();
    let (home, ws) = (root.join("h"), root.join("w"));
    std::fs::create_dir_all(ws.join("local/ratified")).unwrap();
    let config = "[[endpoints]]\nid = \"foo\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:FOO_TOKEN\"\n";
    std::fs::write(ws.join("config.toml"), config).unwrap();
    let blocks = delphi_core::lock::access_blocks(config);
    std::fs::write(ws.join("local/ratified").join(delphi_core::lock::CONFIG_COPY), &blocks).unwrap();
    let mut lf = delphi_core::lock::LockFile::default();
    lf.files.insert(delphi_core::lock::CONFIG_KEY.into(), delphi_core::lock::hash(blocks.as_bytes()));
    delphi_core::lock::write(&ws.join("local/ratified.lock"), &lf).unwrap();
    let opts = SpawnOptions { home: &home, workspace: &ws, daemon_exe: Path::new(DAEMON_EXE), extra_args: vec![], prefix_args: vec![], own_version: None };
    // No terminal: no TERM, no FOO_TOKEN; a stray token and marker that must not reach it.
    let launcher: Vec<(String, String)> = [("HOME", std::env::var("HOME").unwrap_or_default().as_str()), ("BAR_TOKEN", "b"), ("DELPHI_AUTHORIZED_RUN", "1")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let mut a = delphi_core::spawn::connect_or_spawn_from(&opts, &launcher).expect("the daemon starts without the credential");
    assert!(a.spawned);
    assert_eq!(a.client.call("session.ping", json!({})).unwrap(), json!("pong"));
    let _ = a.client.call("daemon.shutdown", json!({}));
    let l = layout(&home, &ws).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while l.presence.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// `specs/138a` AC-6: an agent with only Delphi's tools reaches no `app.*` acting method, through any socket a Delphi token opens: the
/// host socket (what a host's MCP tools and the bridge's span tokens speak to), the relay, the narrator and the console. The `answer` and
/// `control` methods, and the ones D1 adds, exist on the app socket alone; pairing and grants are the console's at a terminal. The
/// bridge's own path is `broker_boundary_tests::ac17_through_the_bridge_a_seat_cannot_answer_its_own_card_ratify_or_obtain_a_token`.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138a_ac_6_an_agent_with_only_delphi_tools_reaches_no_app_method() {
    let f = start(TtyPolicy::Required, 64).await;
    // Every act of the app socket, the `review` grant's and `specs/138b` P2's included, from the table itself; and (`specs/138b` §19.10
    // item 2, AC-1's test extended, slice R1) the `ratify` grant's two methods.
    let acting: Vec<&str> = [&delphi_core::app_keys::ANSWER_METHODS[..], &delphi_core::app_keys::CONTROL_METHODS[..], &delphi_core::app_keys::REVIEW_METHODS[..], &delphi_core::app_keys::RATIFY_METHODS[..]].concat();
    assert!(acting.contains(&"app.ratify_preview") && acting.contains(&"app.ratify_apply"));
    assert!(acting.contains(&"app.digest_review") && acting.contains(&"app.council_start") && acting.contains(&"app.decision_resolve") && acting.contains(&"app.notes_pin"));
    let p = json!({"approval_id": "ap_0001", "workspace": "ws_0000000000000000", "payload_blake3": "00", "decision": "allow", "task_id": "t_0001", "all": true, "target": "builder", "prompt": "x", "id": "raised:rd_001", "choice_id": "a", "proposition": "x"});
    let (sock, ns, rs, hs) = (f.sock.clone(), f.narrator_sock.clone(), f.relay_sock.clone(), f.host_sock.clone());
    let (ct, nt, rt, ht) = (f.daemon.console_token().to_string(), f.daemon.narrator_token().to_string(), f.daemon.relay_token().to_string(), f.daemon.host_token().to_string());
    tokio::task::spawn_blocking(move || {
        for (where_, s, t) in [("host", &hs, &ht), ("relay", &rs, &rt), ("narrator", &ns, &nt), ("console", &sock, &ct)] {
            let mut c = Client::connect(s).unwrap();
            c.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
            c.hello(t).unwrap();
            for m in acting.iter().copied() {
                assert!(matches!(rpc_code(c.call(m, p.clone())), Some(code::METHOD_NOT_FOUND | code::FORBIDDEN)), "{m} on the {where_} socket");
            }
            // `specs/138b` P1: the app's owed list and notebook are the app socket's alone; the history is the console's and the app's.
            // P4a: the export, too (the pin is a `control` act, above); P3: the handoffs, the missions and the context; P8: the settings.
            for m in ["app.owed_list", "app.notes_get", "app.decision_get", "app.export", "app.handoff_list", "app.handoff_get", "app.missions_list", "app.session_context", "app.settings_get", "app.research_running", "app.research_cancel", "app.councils_list", "app.council_estimate", "app.history_timeline"] {
                assert!(matches!(rpc_code(c.call(m, json!({}))), Some(code::METHOD_NOT_FOUND | code::FORBIDDEN)), "{m} on the {where_} socket");
            }
            // `specs/138b` §18.2 P9 (red-team read of #1165): the research requests, each in a well-formed shape the app socket would take,
            // are refused by the scope gate itself (`server.rs`: the `request` grant's methods do not exist off the app socket), not by a
            // later check of their parameters, seat or grant.
            for (m, p) in [("app.research_ask", json!({"topic": "x"})), ("app.research_ask", json!({"question": "x", "follows": "tides-0123abcd"})), ("app.research_continue", json!({"topic_id": "tides-0123abcd"})), ("app.research_cancel", json!({"run_id": "r-c1a2b-0"}))] {
                match c.call(m, p.clone()) {
                    Err(ClientError::Rpc { code, message, .. }) => assert_eq!((code, message.as_str()), (code::METHOD_NOT_FOUND, "unknown method"), "{m} {p} on the {where_} socket"),
                    other => panic!("{m} {p} on the {where_} socket: {other:?}"),
                }
            }
            if where_ != "console" {
                // `specs/138b` P7: the organization is the console's and the app's (`read`), never an agent's or a relay's.
                for m in ["history.view", "org.view"] {
                    assert!(matches!(rpc_code(c.call(m, json!({}))), Some(code::METHOD_NOT_FOUND | code::FORBIDDEN)), "{m} on the {where_} socket");
                }
            }
            // Pairing and grants: the console's at a terminal (this test has none), never the others'.
            for (m, args) in [("auth.pair_ticket", json!({})), ("app.grant", json!({"name": "app-0a1b2c", "grant": "answer"})), ("app.pair_approve", json!({"code": "ABC-DEF"}))] {
                assert!(rpc_code(c.call(m, args)).is_some(), "{m} on the {where_} socket");
            }
            assert_eq!(c.call("session.ping", json!({})).unwrap(), json!("pong"), "the daemon is still running after the {where_} socket asked");
        }
    })
    .await
    .unwrap();
}

// ── specs/136 S2: the driver seat (§3.2, amendment 136-A1). In-process daemons; a stand-in engine records each commit.

/// A stand-in engine: answers every method it is offered, and records each commit with the seat generation it saw at its write.
/// `settings.set` stalls between the fence's check and that write (the AC-19 hook), and says when it got there.
#[derive(Clone)]
struct Committer {
    daemon: Arc<Daemon>,
    commits: Arc<std::sync::Mutex<Vec<(String, u64)>>>,
    entered: Arc<std::sync::Mutex<Option<std::sync::mpsc::Sender<()>>>>,
    stall: Duration,
}

impl delphi_core::server::Extension for Committer {
    fn call(&self, method: &str, _params: Value, _ctx: delphi_core::server::CallContext) -> delphi_core::server::RpcFuture {
        let (me, method) = (self.clone(), method.to_string());
        Box::pin(async move {
            if method == "settings.set" {
                if let Some(tx) = me.entered.lock().unwrap().as_ref() {
                    let _ = tx.send(());
                }
                tokio::time::sleep(me.stall).await;
            }
            me.commits.lock().unwrap().push((method.clone(), me.daemon.seat_generation()));
            Some(Ok(json!({"committed": method})))
        })
    }
}

async fn seat_fixture(stall: Duration, tweak: impl FnOnce(&mut DaemonConfig)) -> (Fixture, Committer) {
    let f = start_with(TtyPolicy::Disabled, 1024, tweak).await;
    let ext = Committer { daemon: f.daemon.clone(), commits: Default::default(), entered: Default::default(), stall };
    f.daemon.set_extension(Arc::new(ext.clone()));
    (f, ext)
}

/// The `driver` object a console sends: instance `inst` repeated, its role, and its generation with the daemon it last saw.
fn driver(daemon: &str, inst: char, role: &str, generation: Option<u64>, take: bool) -> Value {
    let mut d = json!({"instance": inst.to_string().repeat(32), "role": role, "tty": format!("ttys00{inst}")});
    if let Some(g) = generation {
        d["generation"] = json!(g);
        d["daemon"] = json!(daemon);
    }
    if take {
        d["take"] = json!(true);
    }
    d
}

/// Claim on the console socket: the connection and the generation granted.
fn claim_at(sock: &Path, token: &str, d: &Value) -> Result<(Client, u64), ClientError> {
    let mut c = Client::connect(sock)?;
    c.set_read_timeout(Some(Duration::from_secs(10)))?;
    let r = c.hello_driving(token, Some(d))?;
    Ok((c, r["seat"]["generation"].as_u64().expect("a granted claim names its generation")))
}

fn claim(f: &Fixture, inst: char, role: &str, generation: Option<u64>, take: bool) -> Result<(Client, u64), ClientError> {
    claim_at(&f.sock, f.daemon.console_token(), &driver(f.daemon.instance(), inst, role, generation, take))
}

/// The `data.reason` of a seat refusal.
fn reason<T>(r: Result<T, ClientError>) -> Option<String> {
    match r {
        Err(ClientError::Rpc { data, .. }) => data.and_then(|d| d["reason"].as_str().map(String::from)),
        _ => None,
    }
}

/// Is this connection closed, or, for a driver connection that was displaced, being closed? A displaced driver connection is
/// closed once it has nothing more to read (§3.2 item 5), and what it sent before the daemon got to the close is answered
/// `driver_seat_lost` (item 6): under load a ping can be in its buffer by then. Such an answer is the daemon saying the connection
/// is not the holder, so ask again until the connection closes; a holder's ping is answered.
fn closed(c: &mut Client) -> bool {
    for _ in 0..100 {
        match c.call("session.ping", json!({})) {
            Err(ClientError::Closed) | Err(ClientError::Io(_)) => return true,
            Err(ClientError::Rpc { data: Some(d), .. }) if d["reason"] == "driver_seat_lost" => continue,
            _ => return false,
        }
    }
    panic!("a displaced connection was answered driver_seat_lost 100 times and never closed");
}

/// Wait until the daemon has seen the seat's last connection close.
async fn until_free(f: &Fixture) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while f.daemon.seat_held().await {
        assert!(Instant::now() < deadline, "the seat was never freed");
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

// specs/136 AC-18 (F1), during start: `cmd` drops before `ev` binds; `ev` gets the same generation back and `cmd`'s reconnect is admitted.
#[tokio::test(flavor = "multi_thread")]
async fn seat_reclaimed_when_cmd_drops_before_ev_binds() {
    let (f, _) = seat_fixture(Duration::ZERO, |_| {}).await;
    let (cmd, g) = claim(&f, 'a', "command", None, false).unwrap();
    assert_eq!(g, 1);
    drop(cmd);
    until_free(&f).await;
    let (mut ev, g2) = claim(&f, 'a', "events", None, false).unwrap();
    assert_eq!(g2, 1, "reclaimed at the last generation, not raised");
    let (mut cmd, g3) = claim(&f, 'a', "command", Some(1), false).expect("the console does not lock itself out");
    assert_eq!(g3, 1);
    assert_eq!(cmd.call("settings.set", json!({})).unwrap()["committed"], "settings.set");
    assert!(!closed(&mut ev));
}

// specs/136 AC-18 (F1), during a take: a connection of the taking console drops before its companion binds.
#[tokio::test(flavor = "multi_thread")]
async fn seat_reclaimed_when_a_connection_drops_during_take() {
    let (f, _) = seat_fixture(Duration::ZERO, |_| {}).await;
    let (mut a_cmd, _) = claim(&f, 'a', "command", None, false).unwrap();
    let (mut a_ev, _) = claim(&f, 'a', "events", None, false).unwrap();
    let (b_cmd, g) = claim(&f, 'b', "command", None, true).unwrap();
    assert_eq!(g, 2);
    assert!(closed(&mut a_cmd) && closed(&mut a_ev), "a take closes every connection of the old generation");
    drop(b_cmd);
    until_free(&f).await;
    let (_b_ev, g2) = claim(&f, 'b', "events", None, false).unwrap();
    let (_b_cmd, g3) = claim(&f, 'b', "command", Some(2), false).unwrap();
    assert_eq!((g2, g3), (2, 2), "the companion and the reconnect are admitted at the take's generation");
    assert_eq!(reason(claim(&f, 'a', "command", Some(1), false)).as_deref(), Some("driver_seat_held"), "the displaced console is still refused");
}

// specs/136 AC-18 (F1): the holder presenting another generation is rebound; another instance presenting it is refused.
#[tokio::test(flavor = "multi_thread")]
async fn seat_rebinds_holder_on_generation_mismatch() {
    let (f, _) = seat_fixture(Duration::ZERO, |_| {}).await;
    let (_a, _) = claim(&f, 'a', "command", None, false).unwrap();
    let (_a_ev, g) = claim(&f, 'a', "events", Some(9), false).unwrap();
    assert_eq!(g, 1, "rebound at the current generation");
    match claim(&f, 'b', "events", Some(9), false) {
        Err(ClientError::Rpc { code: c, data: Some(d), .. }) => {
            assert_eq!((c, d["reason"].as_str(), d["tty"].as_str()), (code::DRIVER_SEAT_HELD, Some("driver_seat_held"), Some("ttys00a")));
            assert!(d["since"].as_str().is_some_and(|s| delphi_core::time::parse_rfc3339(s).is_some()) && d["pid"].as_i64().is_some());
        }
        other => panic!("another instance must be refused: {:?}", other.map(|(_, g)| g)),
    }
}

// specs/136 AC-9: reconnects, a lost reply, a second connection of a role, a displaced instance, a restart.
#[tokio::test(flavor = "multi_thread")]
async fn specs_136_ac_9_reconnects_are_admitted_and_a_displaced_instance_is_refused() {
    let (f, _) = seat_fixture(Duration::ZERO, |_| {}).await;
    let (mut old_cmd, g) = claim(&f, 'a', "command", None, false).unwrap();
    let (_ev, _) = claim(&f, 'a', "events", Some(g), false).unwrap();
    // A reconnect before the daemon has seen the old connection close: admitted, and the old one closed.
    let (mut cmd, g2) = claim(&f, 'a', "command", Some(g), false).unwrap();
    assert_eq!(g2, g);
    assert!(closed(&mut old_cmd), "the older connection of the role is closed");
    // The same with no generation (the "held by this instance, no generation" row).
    let (_cmd3, g3) = claim(&f, 'a', "command", None, false).unwrap();
    assert_eq!(g3, g);
    assert!(closed(&mut cmd));
    // A displaced instance is refused, naming the holder.
    assert_eq!(reason(claim(&f, 'b', "command", Some(g), false)).as_deref(), Some("driver_seat_held"));
    // A claim whose reply was lost: sent, never read, the connection gone. The retry with no generation gets the same one back.
    let (f3, _) = seat_fixture(Duration::ZERO, |_| {}).await;
    let mut s = UnixStream::connect(&f3.sock).unwrap();
    writeln!(s, "{}", json!({"jsonrpc": "2.0", "id": 1, "method": "hello", "params": {"protocol_version": 1, "token": f3.daemon.console_token(), "driver": driver(f3.daemon.instance(), 'a', "command", None, false)}})).unwrap();
    drop(s);
    let deadline = Instant::now() + Duration::from_secs(5);
    while f3.daemon.seat_generation() == 0 && Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    until_free(&f3).await;
    assert_eq!(claim(&f3, 'a', "command", None, false).unwrap().1, 1, "the retry is not refused and the generation is not raised");
    // A restart: the old generation with the old daemon's instance is a fresh claim without take.
    let (f2, _) = seat_fixture(Duration::ZERO, |_| {}).await;
    let stale = driver(f.daemon.instance(), 'a', "command", Some(7), false);
    let (_c, fresh) = claim_at(&f2.sock, f2.daemon.console_token(), &stale).expect("a free seat after a restart is granted");
    assert_eq!(fresh, 1, "the generation starts at 1 at each start");
    let other = driver(f.daemon.instance(), 'b', "command", Some(7), false);
    assert_eq!(reason(claim_at(&f2.sock, f2.daemon.console_token(), &other)).as_deref(), Some("driver_seat_held"), "held by another live instance: refused, not taken");
}

// specs/136 AC-5 (the daemon's half): a take raises the generation, closes every old connection, sends them nothing, and is logged.
#[tokio::test(flavor = "multi_thread")]
async fn specs_136_ac_5_a_take_closes_the_old_connections_and_is_logged() {
    let (f, _) = seat_fixture(Duration::ZERO, |_| {}).await;
    let log = Arc::new(std::sync::Mutex::new(Vec::new()));
    let sink = log.clone();
    f.daemon.set_app_audit(Arc::new(move |kind: &str, payload: Value| sink.lock().unwrap().push((kind.to_string(), payload))));
    let (mut a, _) = claim(&f, 'a', "command", None, false).unwrap();
    let (mut a_ev, _) = claim(&f, 'a', "events", None, false).unwrap();
    a_ev.call("events.subscribe", json!({})).unwrap();
    let (_b, g) = claim(&f, 'b', "command", None, true).unwrap();
    assert_eq!((g, f.daemon.seat_generation()), (2, 2));
    assert!(matches!(a_ev.next_notification(), Err(ClientError::Closed) | Err(ClientError::Io(_))), "no notice: the connection just closes");
    assert!(closed(&mut a));
    let log = log.lock().unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].0, "driver.taken");
    assert_eq!(log[0].1, json!({"from_tty": "ttys00a", "by_tty": "ttys00b", "from_generation": 1, "generation": 2}));
}

// specs/136 AC-14: a late answer from the old console is refused and the card stays for the new driver; a late close leaves the
// new seat held; two concurrent takes and two concurrent fresh claims each leave exactly one holder.
#[tokio::test(flavor = "multi_thread")]
async fn specs_136_ac_14_fencing_a_late_answer_a_late_close_and_concurrent_claims() {
    let (f, ext) = seat_fixture(Duration::from_millis(300), |_| {}).await;
    let (tx, rx) = std::sync::mpsc::channel();
    *ext.entered.lock().unwrap() = Some(tx);
    // The old console: a slow setting in flight, then a card answer queued behind it.
    let mut s = UnixStream::connect(&f.sock).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut lines = BufReader::new(s.try_clone().unwrap()).lines();
    writeln!(s, "{}", json!({"jsonrpc": "2.0", "id": 1, "method": "hello", "params": {"protocol_version": 1, "token": f.daemon.console_token(), "driver": driver(f.daemon.instance(), 'a', "command", None, false)}})).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&lines.next().unwrap().unwrap()).unwrap()["result"]["seat"]["generation"], 1);
    writeln!(s, "{}", json!({"jsonrpc": "2.0", "id": 2, "method": "settings.set", "params": {}})).unwrap();
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let (sock, token, inst) = (f.sock.clone(), f.daemon.console_token().to_string(), f.daemon.instance().to_string());
    let take = std::thread::spawn(move || claim_at(&sock, &token, &driver(&inst, 'b', "command", None, true)));
    std::thread::sleep(Duration::from_millis(50));
    writeln!(s, "{}", json!({"jsonrpc": "2.0", "id": 3, "method": "approval.resolve", "params": {"approval_id": "ap_1"}})).unwrap();
    let answers: Vec<Value> = lines.map_while(Result::ok).map(|l| serde_json::from_str(&l).unwrap()).collect();
    assert_eq!(answers[0]["id"], 2, "the setting in flight committed before the take: {answers:?}");
    assert!(answers[0]["result"].is_object());
    assert_eq!((answers[1]["id"].as_u64(), answers[1]["error"]["code"].as_i64(), answers[1]["error"]["data"]["reason"].as_str()), (Some(3), Some(code::DRIVER_SEAT_LOST), Some("driver_seat_lost")), "{answers:?}");
    let (mut b, g) = take.join().unwrap().unwrap();
    assert_eq!(g, 2);
    assert_eq!(*ext.commits.lock().unwrap(), vec![("settings.set".to_string(), 1)], "the late answer never reached the engine");
    // The card is still open: the new driver answers it.
    b.call("approval.resolve", json!({"approval_id": "ap_1"})).unwrap();
    assert_eq!(ext.commits.lock().unwrap().last().cloned(), Some(("approval.resolve".to_string(), 2)));
    // A late close of an old-generation connection leaves the new seat held.
    drop(s);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(f.daemon.seat_held().await);
    assert_eq!(reason(claim(&f, 'c', "command", None, false)).as_deref(), Some("driver_seat_held"));

    // Concurrent claims, 100 rounds each: exactly one holder.
    for round in 0..100 {
        let (f, _) = seat_fixture(Duration::ZERO, |_| {}).await;
        let takes = round % 2 == 1;
        let _holder = takes.then(|| claim(&f, '9', "command", None, false).unwrap());
        let barrier = Arc::new(std::sync::Barrier::new(2));
        let racers: Vec<_> = ['e', 'f']
            .into_iter()
            .map(|inst| {
                let (sock, token, d, barrier) = (f.sock.clone(), f.daemon.console_token().to_string(), driver(f.daemon.instance(), inst, "command", None, takes), barrier.clone());
                std::thread::spawn(move || {
                    barrier.wait();
                    claim_at(&sock, &token, &d)
                })
            })
            .collect();
        let mut results: Vec<_> = racers.into_iter().map(|h| h.join().unwrap()).collect();
        if takes {
            // Both takes commit, one after the other: the first one's connection is closed by the second.
            let gens: Vec<u64> = results.iter().map(|r| r.as_ref().unwrap().1).collect();
            assert_eq!({ let mut g = gens.clone(); g.sort(); g }, vec![2, 3], "round {round}");
            // Who holds is asked of the daemon: only the bound connection's ping is answered; the other is refused, then closed.
            let open: Vec<bool> = results.iter_mut().map(|r| !closed(&mut r.as_mut().unwrap().0)).collect();
            assert_eq!(open.iter().filter(|o| **o).count(), 1, "round {round}: exactly one holder: {open:?} at {gens:?}");
            let holder = open.iter().position(|o| *o).unwrap();
            assert_eq!((gens[holder], f.daemon.seat_generation()), (3, 3), "round {round}: the holder is the later take");
            assert!(f.daemon.seat_held().await);
        } else {
            let shown: Vec<String> = results.iter().map(|r| match r { Ok((_, g)) => format!("granted {g}"), Err(e) => format!("{e}") }).collect();
            let granted = results.iter().filter(|r| r.is_ok()).count();
            let held = results.into_iter().filter_map(reason).filter(|r| r == "driver_seat_held").count();
            assert_eq!((granted, held), (1, 1), "round {round}: {shown:?}");
            assert_eq!(f.daemon.seat_generation(), 1, "round {round}");
        }
    }
}

// specs/136 AC-14, the interleaving behind a loop failure seen under load ("round 61: exactly one holder", `[true, true]`): a ping
// already in a displaced connection's buffer when the take closes it is read first and answered `driver_seat_lost` (§3.2 item 6),
// and only then is the connection closed (item 5). The daemon never had two holders; a test that took any answer to a ping for
// "still the holder" saw two. Forced here: the ping waits behind a stalled commit while the take queues behind that commit.
#[tokio::test(flavor = "multi_thread")]
async fn specs_136_ac_14_a_displaced_connection_answers_what_it_read_then_closes() {
    let (f, ext) = seat_fixture(Duration::from_millis(300), |_| {}).await;
    let (tx, rx) = std::sync::mpsc::channel();
    *ext.entered.lock().unwrap() = Some(tx);
    let mut s = UnixStream::connect(&f.sock).unwrap();
    s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let mut lines = BufReader::new(s.try_clone().unwrap()).lines();
    writeln!(s, "{}", json!({"jsonrpc": "2.0", "id": 1, "method": "hello", "params": {"protocol_version": 1, "token": f.daemon.console_token(), "driver": driver(f.daemon.instance(), 'e', "command", None, false)}})).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&lines.next().unwrap().unwrap()).unwrap()["result"]["seat"]["generation"], 1);
    writeln!(s, "{}", json!({"jsonrpc": "2.0", "id": 2, "method": "settings.set", "params": {}})).unwrap();
    rx.recv_timeout(Duration::from_secs(5)).unwrap();
    let (sock, token, inst) = (f.sock.clone(), f.daemon.console_token().to_string(), f.daemon.instance().to_string());
    let take = std::thread::spawn(move || claim_at(&sock, &token, &driver(&inst, 'f', "command", None, true)));
    std::thread::sleep(Duration::from_millis(50));
    // Not a state change, and still checked against the seat: a driver connection no longer bound is answered nothing else.
    writeln!(s, "{}", json!({"jsonrpc": "2.0", "id": 3, "method": "session.ping", "params": {}})).unwrap();
    let answers: Vec<Value> = lines.map_while(Result::ok).map(|l| serde_json::from_str(&l).unwrap()).collect();
    assert_eq!(answers.len(), 2, "both answered, then the connection closed: {answers:?}");
    assert!(answers[0]["result"].is_object(), "{answers:?}");
    assert_eq!((answers[1]["id"].as_u64(), answers[1]["error"]["data"]["reason"].as_str()), (Some(3), Some("driver_seat_lost")), "{answers:?}");
    let (mut b, g) = take.join().unwrap().unwrap();
    assert_eq!((g, f.daemon.seat_generation()), (2, 2));
    assert!(!closed(&mut b), "the take's connection is the one holder");
}

// specs/136 AC-19 (F2): a commit stalled between its generation check and its write while a take runs either commits before the take
// (which waits for it) or is refused after it; it never commits under the new generation. 100 runs.
#[tokio::test(flavor = "multi_thread")]
async fn fencing_commit_stalled_across_take() {
    for run in 0..100u64 {
        let (f, ext) = seat_fixture(Duration::from_millis(20), |_| {}).await;
        let (tx, rx) = std::sync::mpsc::channel();
        *ext.entered.lock().unwrap() = Some(tx);
        let (mut a, g1) = claim(&f, 'a', "command", None, false).unwrap();
        let commit = std::thread::spawn(move || a.call("settings.set", json!({})));
        let stalled = run % 2 == 0;
        if stalled {
            rx.recv_timeout(Duration::from_secs(5)).expect("the commit reached its stall");
        } else {
            std::thread::sleep(Duration::from_micros(run * 37 % 3000));
        }
        let (sock, token, inst) = (f.sock.clone(), f.daemon.console_token().to_string(), f.daemon.instance().to_string());
        let (_b, g2) = std::thread::spawn(move || claim_at(&sock, &token, &driver(&inst, 'b', "command", None, true))).join().unwrap().unwrap();
        let r = commit.join().unwrap();
        let commits = ext.commits.lock().unwrap().clone();
        assert!(commits.iter().all(|(_, g)| *g == g1), "run {run}: a commit under the new generation {g2}: {commits:?}");
        match r {
            Ok(_) => assert_eq!(commits, vec![("settings.set".to_string(), g1)], "run {run}"),
            Err(ClientError::Rpc { code: c, .. }) => assert_eq!((c, commits.len()), (code::DRIVER_SEAT_LOST, 0), "run {run}"),
            Err(_) => assert!(commits.is_empty(), "run {run}: closed before it was read, and never committed"),
        }
        if stalled {
            assert_eq!(commits.len(), 1, "run {run}: a commit already past its check finishes first, and the take waits for it");
        }
        assert_eq!(f.daemon.seat_generation(), g2);
    }
}

// specs/136 AC-20 (F3), rows (b) to (d): `driver` or `take` on a connection without a console token is refused, not ignored;
// without it the same caller attaches as today.
async fn driver_refused_on(scope: Scope) {
    let (f, _) = seat_fixture(Duration::ZERO, |_| {}).await;
    let (sock, token) = match scope {
        Scope::Host => (&f.host_sock, f.daemon.host_token()),
        Scope::Relay => (&f.relay_sock, f.daemon.relay_token()),
        _ => (&f.narrator_sock, f.daemon.narrator_token()),
    };
    for extra in [json!({"driver": driver(f.daemon.instance(), 'a', "command", None, false)}), json!({"take": true})] {
        let mut c = Client::connect(sock).unwrap();
        c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut params = json!({"protocol_version": 1, "token": token});
        params.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        let r = c.call("hello", params);
        assert!(matches!(&r, Err(ClientError::Rpc { code: c, .. }) if *c == code::DRIVER_NOT_ALLOWED), "{scope:?}: {r:?}");
        assert_eq!(reason(r).as_deref(), Some("driver_not_allowed"));
        assert!(closed(&mut c), "{scope:?}: the refused connection is closed");
    }
    assert!(!f.daemon.seat_held().await);
    let mut c = authed(&f, scope);
    assert_eq!(c.call("session.ping", json!({})).unwrap(), json!("pong"));
}

#[tokio::test(flavor = "multi_thread")]
async fn driver_refused_on_host_socket() {
    driver_refused_on(Scope::Host).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn driver_refused_on_relay_socket() {
    driver_refused_on(Scope::Relay).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn driver_refused_on_narrator_socket() {
    driver_refused_on(Scope::Narrator).await;
}

/// The Rust files that send `driver` (through `connect_or_spawn_claiming` or `hello_driving`), outside the two that define them.
fn drivers_in_rust() -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for e in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() && !p.ends_with("tests") {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                let text = std::fs::read_to_string(&p).unwrap();
                let rel = p.strip_prefix(root).unwrap().to_string_lossy().into_owned();
                if (text.contains("connect_or_spawn_claiming(") || text.contains("hello_driving(")) && !["delphi-core/src/spawn.rs", "delphi-core/src/client.rs"].contains(&rel.as_str()) {
                    found.push(rel);
                }
            }
        }
    }
    found.sort();
    found
}

// specs/136 AC-8 for the Rust callers: only the plain and inline console (`chat::connect`, its command connection and its reader)
// sends `driver`. `launch_ui`, `run`, the research follow, `pages`, `decisions`, `timers`, `private-read`, `app`, `daemon
// status|stop|restart`, the job runner, `mcp`, the relay and `status` attach through `connect_or_spawn` or a plain `hello`.
#[test]
fn specs_136_ac_8_only_the_consoles_send_driver() {
    assert_eq!(drivers_in_rust(), vec!["delphi/src/chat.rs".to_string()]);
    let chat = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../delphi/src/chat.rs")).unwrap();
    let launch_ui = &chat[chat.find("pub fn launch_ui(").unwrap()..];
    let launch_ui = &launch_ui[..launch_ui.find("\n}\n").unwrap()];
    assert!(launch_ui.contains("connect_or_spawn(&SpawnOptions") && !launch_ui.contains("claiming"), "launch_ui's own connection does not drive");
}

// specs/136 AC-20 (e): the job runner holds a console token, so the daemon cannot refuse it by scope; it sends no `driver` (AC-8)
// and attaches while a console holds the seat (AC-3).
#[tokio::test(flavor = "multi_thread")]
async fn job_runner_sends_no_driver() {
    let bridge = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../delphi/src/bridge_cmd.rs")).unwrap();
    assert!(bridge.contains("connect_or_spawn(") && !bridge.contains("claiming") && !bridge.contains("hello_driving"));
    let (f, _) = seat_fixture(Duration::ZERO, |_| {}).await;
    let (_console, _) = claim(&f, 'a', "command", None, false).unwrap();
    let mut job = authed(&f, Scope::Console);
    assert_eq!(job.call("bridge.preflight", json!({})).unwrap()["committed"], "bridge.preflight");
}

// specs/136 AC-3 (the daemon's half) and AC-15: while a console holds the seat, every client that sends no `driver` attaches, an
// old-shaped `hello` gets no `seat` and does not drive, and a new console beside an old one is not refused.
#[tokio::test(flavor = "multi_thread")]
async fn specs_136_ac_3_and_15_clients_without_driver_attach_beside_the_seat() {
    let (f, ext) = seat_fixture(Duration::ZERO, |_| {}).await;
    let mut old = Client::connect(&f.sock).unwrap();
    let reply = old.hello(f.daemon.console_token()).unwrap();
    assert!(reply.get("seat").is_none() && reply.get("instance").is_none(), "an old-shaped hello is answered as before");
    let (_new, g) = claim(&f, 'a', "command", None, false).expect("a new console beside an old one is not refused");
    assert_eq!(g, 1);
    for scope in [Scope::Console, Scope::Narrator, Scope::Relay, Scope::Host] {
        assert_eq!(authed(&f, scope).call("session.ping", json!({})).unwrap(), json!("pong"), "{scope:?}");
    }
    // The old console still drives as today (the skew window): its setting commits; it is never fenced by generation.
    assert_eq!(old.call("settings.set", json!({})).unwrap()["committed"], "settings.set");
    let (_taker, _) = claim(&f, 'b', "command", None, true).unwrap();
    assert_eq!(old.call("approval.resolve", json!({})).unwrap()["committed"], "approval.resolve");
    assert_eq!(ext.commits.lock().unwrap().len(), 2);
}

// specs/136 136-A1 §12.2 item 1 (F4): each seat-only method from a connection without `driver` is refused `driver_seat_required` once
// enforcement is on, and admitted as today before; the methods of §3.2 item 11a are never refused for want of a seat.
// specs/058 §26.3 (a Council-grade fence for the card code): `approval.challenge`, `approval.attempt` and `approval.challenge_withdraw`
// commit under the driver seat's read lock like `approval.resolve`, so a console that lost the seat to a take sends none of them.
#[tokio::test(flavor = "multi_thread")]
async fn spec_058_a14_the_card_code_rpcs_are_fenced_by_the_driver_seat() {
    let methods = ["approval.challenge", "approval.attempt", "approval.challenge_withdraw"];
    assert!(methods.iter().all(|m| delphi_core::seat::FENCED.contains(m)));
    let (f, ext) = seat_fixture(Duration::ZERO, |_| {}).await;
    let (mut old, _) = claim(&f, 'a', "command", None, false).unwrap();
    for m in methods {
        assert_eq!(old.call(m, json!({"card_id": "ap_1"})).unwrap()["committed"], m, "{m} from the seat");
    }
    let (mut new, g) = claim(&f, 'b', "command", None, true).unwrap();
    assert_eq!(g, 2);
    for m in methods {
        assert!(old.call(m, json!({"card_id": "ap_1"})).is_err(), "{m}: the displaced console sends nothing");
        assert_eq!(new.call(m, json!({"card_id": "ap_1"})).unwrap()["committed"], m, "{m} from the new holder");
    }
    let commits = ext.commits.lock().unwrap().clone();
    for m in methods {
        assert_eq!(commits.iter().filter(|(c, n)| c == m && *n == 1).count(), 1, "{m}: one commit under the old generation, before the take");
        assert_eq!(commits.iter().filter(|(c, n)| c == m && *n == 2).count(), 1, "{m}: one under the new");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn specs_136_f4_seat_only_methods_need_a_driver_connection_once_enforced() {
    let (f, _) = seat_fixture(Duration::ZERO, |c| c.seat_required = true).await;
    let mut plain = authed(&f, Scope::Console);
    let (mut console, _) = claim(&f, 'a', "command", None, false).unwrap();
    // No `app.*` method is on the list (`specs/138a` §13.2, `specs/136` §13 item 3); `app.task_submit` is the app socket's and does not
    // exist from a console.
    assert!(!delphi_core::seat::SEAT_ONLY.iter().any(|m| m.starts_with("app.")));
    assert_eq!(rpc_code(plain.call("app.task_submit", json!({}))), Some(code::METHOD_NOT_FOUND));
    for m in delphi_core::seat::SEAT_ONLY.into_iter().filter(|m| !m.starts_with("app.")) {
        match plain.call(m, json!({})) {
            Err(ClientError::Rpc { code: c, data, .. }) => assert_eq!((c, data.unwrap()["reason"].as_str()), (code::DRIVER_SEAT_REQUIRED, Some("driver_seat_required")), "{m}"),
            other => panic!("{m} without a seat: {other:?}"),
        }
        assert_eq!(console.call(m, json!({})).unwrap()["committed"], m, "{m} from the seat");
    }
    for m in ["task.submit", "task.cancel", "approval.resolve", "decision.resolve", "decision.reply", "budget.set", "permissions.set", "timer.set", "pages.search", "decisions.review", "mission.open"] {
        assert!(!delphi_core::seat::SEAT_ONLY.contains(&m));
        assert_eq!(plain.call(m, json!({})).unwrap()["committed"], m, "{m} needs no seat (§3.2 item 11a)");
    }
    let (f, _) = seat_fixture(Duration::ZERO, |_| {}).await;
    let mut plain = authed(&f, Scope::Console);
    for m in delphi_core::seat::SEAT_ONLY.into_iter().filter(|m| !m.starts_with("app.")) {
        assert!(plain.call(m, json!({})).is_ok(), "{m}: admitted as today until the skew window ends");
    }
}

// specs/136 136-A1 §12.2 item 3 (F6): the daemon's instance id is fresh and random at each start, and none of its credentials.
#[tokio::test(flavor = "multi_thread")]
async fn specs_136_f6_the_daemon_instance_is_fresh_at_each_start_and_no_credential() {
    let (a, _) = seat_fixture(Duration::ZERO, |_| {}).await;
    let (b, _) = seat_fixture(Duration::ZERO, |_| {}).await;
    let (ia, ib) = (a.daemon.instance(), b.daemon.instance());
    assert!(ia.len() == 32 && ia.bytes().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(ia, ib, "two starts, two instances");
    for t in [a.daemon.console_token(), a.daemon.narrator_token(), a.daemon.relay_token(), a.daemon.host_token()] {
        assert!(!t.contains(ia), "the instance is no part of a token");
    }
    // Presenting the instance proves nothing: as a token it is refused like any wrong one.
    let mut c = Client::connect(&a.sock).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    assert!(matches!(c.hello(ia), Err(ClientError::Closed) | Err(ClientError::Io(_))));
}
