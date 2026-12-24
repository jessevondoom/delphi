//! `specs/001` §6H.5 item 3 and AC-H20 (slice H3): the p95 wall time of `delphi mcp --hook messages`, process start included, with
//! an empty store and with a 200-row store. The number gates the mid-turn hook entries (OD-8: at most 50 ms).
//!
//! The measuring test is ignored by default (it times a real process, so it belongs in a quiet run, not the gate):
//!
//! ```sh
//! cargo test --release -p delphi --test hook_messages_p95 -- --ignored --nocapture
//! ```
//!
//! It prints one line per case, with the run count, and the report (`dev/host-probe/001-h0.5/README.md`) carries the numbers. The
//! small test beside it runs in the gate and checks only that the harness is right: the pointer prints once, then nothing.

use delphi_engine::session_messages::{
    self,
    binding::HostProc,
    presence::{Source, Start},
    store::{Access, Body, Store},
    Messaging, ProjectKey, Roots,
};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const HOST: &str = "claude-code";
const ME: &str = "s-receiver";
const PEER: &str = "s-sender";

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64
}

/// Two days ago: messages are sent from here on, 4 minutes apart (under the hourly caps), and stay deliverable (7 days).
fn base_ms() -> u64 {
    now_ms() - 2 * 24 * 3600 * 1000
}

/// Send the `i`th message of the fixture, at its own time.
fn send(store: &Store, base: u64, i: usize) {
    let t = base + (i as u64) * 4 * 60 * 1000;
    store
        .transact(Access::Write, Duration::from_secs(2), t, |tx| {
            let from = tx.presence().find(HOST, PEER).cloned().unwrap();
            let to = tx.presence().find(HOST, ME).cloned().unwrap();
            tx.send(&from, &[&to], "status", "main is red, I am on it", None).map(|_| ())
        })
        .unwrap();
}

/// A Delphi home with a workspace `w`, a git project, and this test process as the host process of the session `ME` (the hook this
/// test starts has it as its nearest non-shell ancestor, as a host's hook has the host).
struct Fixture {
    _home: tempfile::TempDir,
    _project: tempfile::TempDir,
    home: PathBuf,
    cwd: PathBuf,
    store: Store,
    base: u64,
}

fn fixture(messages: usize) -> Fixture {
    let home_dir = tempfile::tempdir().unwrap();
    let home = home_dir.path().canonicalize().unwrap();
    let ws = delphi_engine::workspace::make_test_workspace(&home);
    // A workspace a hook serves has a `config.toml`; empty is the default (hooks and messaging on).
    if !ws.dir.join("config.toml").exists() {
        std::fs::write(ws.dir.join("config.toml"), "").unwrap();
    }
    let project = tempfile::tempdir().unwrap();
    let cwd = project.path().canonicalize().unwrap();
    std::fs::create_dir_all(cwd.join(".git")).unwrap();
    let on = Messaging::from_config("").unwrap();
    let key = ProjectKey::of(&cwd, &home, &Roots::from_env()).unwrap();
    let store = Store::open(&on, &home, &key, true).unwrap();
    let pid = std::process::id() as i32;
    let me = HostProc { pid, started: delphi_core::peer::start_time(pid).expect("this process's start time") };
    let peer = HostProc { pid, started: me.started };
    let running = |p: i32, s: u64| delphi_engine::session_messages::binding::process_running(p, s);
    let base = base_ms();
    store
        .transact(Access::Write, Duration::from_secs(2), base, |tx| {
            for (session, proc) in [(ME, me), (PEER, peer)] {
                let s = Start { host: HOST, session, proc, workspace: "ws_0123456789abcdef", source: Source::Startup, subagent: false, now_ms: base };
                tx.presence_mut()?.register(&s, &running);
            }
            Ok(())
        })
        .unwrap();
    // Sends spread over the hours before now, one transaction each, so no hourly cap is reached.
    for i in 0..messages {
        send(&store, base, i);
    }
    Fixture { _home: home_dir, _project: project, home, cwd, store, base }
}

/// One `delphi mcp --hook messages` run, timed from spawn to exit, and what it printed.
fn run_once(f: &Fixture) -> (Duration, String) {
    let input = serde_json::json!({"session_id": ME, "cwd": f.cwd, "hook_event_name": "PreToolUse", "tool_name": "Read"}).to_string();
    let start = Instant::now();
    let mut child = Command::new(env!("CARGO_BIN_EXE_delphi"))
        .args(["mcp", "--hook", "messages", "--host", HOST, "--home"])
        .arg(&f.home)
        .args(["--workspace", "w"])
        .env_remove("COPILOT_CLI")
        .env_remove("COPILOT_HOOK_DIR")
        .env_remove("DELPHI_BRIDGE_SOCKET")
        .env_remove("DELPHI_HARNESS_SEAT")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
    let out = child.wait_with_output().unwrap();
    (start.elapsed(), String::from_utf8_lossy(&out.stdout).into_owned())
}

fn p95(mut v: Vec<Duration>) -> (f64, f64, f64) {
    v.sort();
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    let idx = ((v.len() as f64) * 0.95).ceil() as usize - 1;
    (ms(v[v.len() / 2]), ms(v[idx.min(v.len() - 1)]), ms(*v.last().unwrap()))
}

fn rows_of(store: &Store) -> usize {
    store.transact(Access::Read, Duration::from_secs(2), now_ms(), |tx| Ok(tx.rows().len())).unwrap()
}

/// The harness itself: the first run announces the 3 messages, the second prints nothing, and only one `announced` row was written.
#[test]
fn harness_announces_once_then_prints_nothing() {
    let f = fixture(3);
    let (_, first) = run_once(&f);
    assert!(first.contains("3 new messages for this session"), "{first}");
    let (_, second) = run_once(&f);
    assert!(second.trim().is_empty(), "{second}");
    let announced = f.store.transact(Access::Read, Duration::from_secs(2), now_ms(), |tx| Ok(tx.rows().iter().filter(|r| matches!(r.body, Body::Announced { .. })).count())).unwrap();
    assert_eq!(announced, 1);
    let _ = session_messages::DELIVERABLE_MS;
}

fn measure(name: &str, f: &Fixture, runs: usize) {
    for _ in 0..5 {
        run_once(f);
    }
    let rows = rows_of(&f.store);
    let times: Vec<Duration> = (0..runs).map(|_| run_once(f).0).collect();
    let (median, p, max) = p95(times);
    println!("messages hook, {name}: {rows} rows, {runs} runs: p95 {p:.1} ms (median {median:.1}, max {max:.1})");
}

#[test]
#[ignore = "times a real process; run with --ignored in a quiet moment"]
fn measure_messages_hook_p95() {
    let runs: usize = std::env::var("H3_RUNS").ok().and_then(|v| v.parse().ok()).unwrap_or(100);
    // Empty: the store holds the session's presence and no row (nothing to announce).
    let empty = fixture(0);
    assert_eq!(rows_of(&empty.store), 0);
    measure("empty store", &empty, runs);
    // 200 rows: 199 messages to this session and the `announced` row the warm-up wrote, so each timed run reads 200 rows and
    // finds nothing new (the steady state of a mid-turn hook).
    let full = fixture(199);
    measure("200 rows, nothing new", &full, runs);
    // 200 rows and more, with a new message before each run: the read, then the write of an `announced` row (the run that prints).
    let mut times = Vec::new();
    for j in 0..runs {
        send(&full.store, full.base, 199 + j);
        let (d, out) = run_once(&full);
        assert!(out.contains("1 new message for this session"), "{out}");
        times.push(d);
    }
    let (median, p, max) = p95(times);
    println!("messages hook, 200 rows and up, announcing one new message each run: {runs} runs: p95 {p:.1} ms (median {median:.1}, max {max:.1})");
    // With a concurrent writer (review t_0241): another session writes a message every 5 ms while each timed run reads, and writes
    // its `announced` row when something is new. The read and the write share one wait budget.
    let busy = fixture(199);
    for _ in 0..5 {
        run_once(&busy);
    }
    let stop = std::sync::atomic::AtomicBool::new(false);
    let times: Vec<Duration> = std::thread::scope(|sc| {
        sc.spawn(|| {
            let mut i = 199;
            while !stop.load(std::sync::atomic::Ordering::Relaxed) && i < 199 + 300 {
                send(&busy.store, busy.base, i);
                i += 1;
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        let t = (0..runs).map(|_| run_once(&busy).0).collect();
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        t
    });
    let (median, p, max) = p95(times);
    println!("messages hook, 200 rows and up, a concurrent writer every 5 ms: {runs} runs: p95 {p:.1} ms (median {median:.1}, max {max:.1})");
}
