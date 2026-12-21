//! End to end: the real `delphi` console and `delphi-core` daemon against a mock Claude server.
//!
//! Covers the Step 2 flow as an operator would live it: initialize a workspace, ratify its endpoints from
//! the console, run a tool-using task, answer an approval card, read usage, and check that an unratified
//! edit to the endpoint config never redirects traffic.

mod common;

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const DELPHI: &str = env!("CARGO_BIN_EXE_delphi");
const KEY: &str = "sk-e2e-key-0123456789abcdef";

/// The daemon is `delphi __core`: there is no second executable to build or find. (This used to build and check
/// for a sibling `delphi-core`. Verified once with the sibling deleted; it is not deleted here because the engine's
/// own daemon tests use that binary and run at the same time.)
fn ensure_daemon_binary() {}

// ── a mock Claude ───────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
struct Seen {
    path: String,
    headers: BTreeMap<String, String>,
    body: Value,
}

fn sse(events: &[(&str, Value)]) -> String {
    events.iter().map(|(n, d)| format!("event: {}\ndata: {}\n\n", n, d)).collect()
}

fn reply_text(text: &str) -> String {
    sse(&[
        ("message_start", json!({"type": "message_start", "message": {"usage": {"input_tokens": 1000, "output_tokens": 1}}})),
        ("content_block_start", json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}})),
        ("content_block_delta", json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": text}})),
        ("content_block_stop", json!({"type": "content_block_stop", "index": 0})),
        ("message_delta", json!({"type": "message_delta", "delta": {"stop_reason": "end_turn"}, "usage": {"output_tokens": 200}})),
        ("message_stop", json!({"type": "message_stop"})),
    ])
}

fn reply_tool(id: &str, name: &str, args: Value) -> String {
    sse(&[
        ("message_start", json!({"type": "message_start", "message": {"usage": {"input_tokens": 1000, "output_tokens": 1}}})),
        ("content_block_start", json!({"type": "content_block_start", "index": 0, "content_block": {"type": "tool_use", "id": id, "name": name, "input": {}}})),
        ("content_block_delta", json!({"type": "content_block_delta", "index": 0, "delta": {"type": "input_json_delta", "partial_json": args.to_string()}})),
        ("content_block_stop", json!({"type": "content_block_stop", "index": 0})),
        ("message_delta", json!({"type": "message_delta", "delta": {"stop_reason": "tool_use"}, "usage": {"output_tokens": 100}})),
        ("message_stop", json!({"type": "message_stop"})),
    ])
}

struct Mock {
    port: u16,
    seen: Arc<Mutex<Vec<Seen>>>,
}

fn mock(script: Vec<String>) -> Mock {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (seen2, script) = (seen.clone(), Arc::new(Mutex::new(script)));
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut s) = stream else { continue };
            let (seen, script) = (seen2.clone(), script.clone());
            std::thread::spawn(move || {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut first = String::new();
                if r.read_line(&mut first).unwrap_or(0) == 0 {
                    return;
                }
                let mut headers = BTreeMap::new();
                loop {
                    let mut l = String::new();
                    r.read_line(&mut l).unwrap();
                    if l.trim().is_empty() {
                        break;
                    }
                    if let Some((k, v)) = l.split_once(':') {
                        headers.insert(k.trim().to_lowercase(), v.trim().to_string());
                    }
                }
                let n: usize = headers.get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
                let mut body = vec![0u8; n];
                r.read_exact(&mut body).unwrap();
                seen.lock().unwrap().push(Seen { path: first.split_whitespace().nth(1).unwrap_or("").into(), headers, body: serde_json::from_slice(&body).unwrap_or(Value::Null) });
                let reply = {
                    let mut sc = script.lock().unwrap();
                    if sc.len() > 1 { sc.remove(0) } else { sc[0].clone() }
                };
                if reply == "HTTP402" {
                    // A billing error: the provider says the account is out of credit (an explicit exhaustion signal, `specs/002` §4.1).
                    let body = r#"{"type":"error","error":{"type":"billing_error","message":"Your credit balance is too low."}}"#;
                    let _ = write!(s, "HTTP/1.1 402 Payment Required\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}", body.len(), body);
                    return;
                }
                let _ = write!(s, "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n");
                if reply == "HANG" {
                    // Accept the request and never finish: the daemon is killed while waiting.
                    std::thread::sleep(Duration::from_secs(3600));
                    return;
                }
                for chunk in reply.as_bytes().chunks(300) {
                    if s.write_all(chunk).is_err() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
            });
        }
    });
    Mock { port, seen }
}

// ── a driven console session ────────────────────────────────────────────────

struct Session {
    child: Child,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    out: String,
}

impl Session {
    fn start(home: &Path, args: &[&str]) -> Session {
        let mut child = Command::new(DELPHI).args(args).arg("--home").arg(home).env("DELPHI_E2E_KEY", KEY).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let (tx, rx) = channel();
        let err = child.stderr.take().unwrap();
        for mut r in [Box::new(child.stdout.take().unwrap()) as Box<dyn Read + Send>, Box::new(err) as Box<dyn Read + Send>] {
            let tx = tx.clone();
            std::thread::spawn(move || {
                // Read raw bytes: live text has no trailing newline.
                let mut buf = [0u8; 4096];
                while let Ok(n) = r.read(&mut buf) {
                    if n == 0 || tx.send(String::from_utf8_lossy(&buf[..n]).into_owned()).is_err() {
                        break;
                    }
                }
            });
        }
        let stdin = child.stdin.take();
        Session { child, stdin, lines: rx, out: String::new() }
    }

    fn send(&mut self, line: &str) {
        let s = self.stdin.as_mut().unwrap();
        writeln!(s, "{}", line).unwrap();
        s.flush().unwrap();
    }

    /// Everything printed so far must eventually contain `needle`.
    fn wait_for(&mut self, needle: &str) {
        let deadline = Instant::now() + Duration::from_secs(40);
        while !self.out.contains(needle) {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left.max(Duration::from_millis(1))) {
                Ok(chunk) => self.out.push_str(&chunk),
                Err(_) => panic!("timed out waiting for `{}`; output so far:\n{}", needle, self.out),
            }
        }
    }

    /// Close stdin, let the console finish, return (exit code, full output).
    fn finish(mut self) -> (i32, String) {
        drop(self.stdin.take());
        let deadline = Instant::now() + Duration::from_secs(60);
        while Instant::now() < deadline {
            while let Ok(c) = self.lines.try_recv() {
                self.out.push_str(&c);
            }
            if let Some(status) = self.child.try_wait().unwrap() {
                std::thread::sleep(Duration::from_millis(100));
                while let Ok(c) = self.lines.try_recv() {
                    self.out.push_str(&c);
                }
                return (status.code().unwrap_or(-1), self.out);
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = self.child.kill();
        panic!("the console did not exit; output:\n{}", self.out);
    }
}

// ── the workspace ───────────────────────────────────────────────────────────

struct Env {
    /// First, so it drops first: it stops the daemons while the directory is still there.
    _reap: common::DaemonReaper,
    _t: tempfile::TempDir,
    home: PathBuf,
    ws: PathBuf,
}

fn run(args: &[&str]) {
    assert!(Command::new(DELPHI).args(args).stdout(Stdio::null()).status().unwrap().success(), "{:?}", args);
}

fn config_for(project: &Path, port: u16) -> String {
    format!(
        r#"
[workspace]
name = "e2e"
projects = ["{proj}"]
[theme]
name = "greek"

[agents]
interactive = ["orchestrator", "architect", "builder", "writer", "strategist", "red-team", "scout", "messenger", "investigator", "validator"]
fleet = "all"

[models.claude]
fast = "haiku-t"
workhorse = "sonnet-t"
frontier = "opus-t"
[models.catalog."haiku-t"]
max_output_tokens = 8000
input_usd_per_mtok = 1.0
output_usd_per_mtok = 5.0
[models.catalog."sonnet-t"]
max_output_tokens = 64000
min_thinking_budget = 1024
max_thinking_budget = 32000
input_usd_per_mtok = 3.0
output_usd_per_mtok = 15.0
[models.catalog."opus-t"]
max_output_tokens = 64000
min_thinking_budget = 1024
max_thinking_budget = 32000
input_usd_per_mtok = 15.0
output_usd_per_mtok = 75.0

[[endpoints]]
id = "mock"
family = "claude"
path = "api"
base_url = "http://127.0.0.1:{port}"
credential = "env:DELPHI_E2E_KEY"

[access]
order = {{ claude = ["mock"] }}
allowed_endpoints = ["mock"]

[budget]
mission_budget_usd = 5.0
[hitl]
approval_timeout_sec = 60
"#,
        proj = project.display(),
        port = port
    )
}

fn setup(port: u16) -> Env {
    ensure_daemon_binary();
    let t = tempfile::Builder::new().prefix("dl").tempdir_in("/tmp").unwrap();
    let home = t.path().join("h");
    let proj = t.path().join("proj");
    std::fs::create_dir_all(proj.join("src")).unwrap();
    std::fs::write(proj.join("src/lib.rs"), "pub fn needle() -> u32 { 42 }\n").unwrap();
    for args in [vec!["init", "-q"], vec!["add", "."]] {
        assert!(Command::new("git").arg("-C").arg(&proj).args(&args).stdout(Stdio::null()).status().unwrap().success());
    }
    assert!(Command::new("git").arg("-C").arg(&proj).args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "commit", "-qm", "base"]).stdout(Stdio::null()).status().unwrap().success());
    run(&["init", "--non-interactive", "--home", home.to_str().unwrap(), "--workspace", "e2e", "--project", proj.to_str().unwrap()]);
    let ws = home.join("workspaces/e2e");
    std::fs::write(ws.join("config.toml"), config_for(&proj, port)).unwrap();
    Env { _reap: common::DaemonReaper::new(&home), _t: t, home, ws }
}

/// The daemon's pid, from the console banner (`daemon pid 1234`).
fn pid_in(out: &str) -> i32 {
    let rest = out.split("daemon pid ").nth(1).unwrap_or_else(|| panic!("no daemon pid in:\n{}", out));
    rest.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap()
}

/// `delphi daemon stop` needs an interactive terminal for its token, so tests stop daemons by pid.
fn kill_daemon(pid: i32) {
    unsafe { libc::kill(pid, libc::SIGKILL) };
    std::thread::sleep(Duration::from_millis(100));
}

/// Ratify the endpoints at a terminal, leave, and stop that daemon. A console whose standard input is a pipe reads the proposals but
/// refuses `/ratify apply` (spec 146 §12.5 item 6), and a daemon started for a terminal talks only to terminals, so a piped console
/// after this starts its own.
fn ratify_at_a_terminal(home: &Path) {
    let mut c = PtyConsole::start(home, &["chat", "--workspace", "e2e"], 40, 120);
    c.wait_for("/help for commands");
    c.type_keys("/ratify\r");
    c.wait_for("pending proposal");
    c.type_keys("/ratify apply 1\r");
    c.wait_for("ratified ws:config.toml#access");
    c.type_keys("/quit\r");
    let out = String::from_utf8_lossy(&c.bytes.lock().unwrap()).into_owned();
    assert_eq!(c.wait_exit(), 0, "{out}");
    kill_daemon(pid_in(&out));
}

#[test]
fn an_operator_ratifies_endpoints_runs_a_task_and_reads_the_cost() {
    let m = mock(vec![reply_tool("toolu_1", "read_file", json!({"path": "@project/proj/src/lib.rs"})), reply_text("The file defines `needle`, which returns 42.")]);
    let e = setup(m.port);

    // A script reads the proposals; the Red one is ratified only at a terminal (spec 146 §12.5 item 6).
    let mut s = Session::start(&e.home, &["chat", "--workspace", "e2e"]);
    s.wait_for("/help for commands");
    s.wait_for("unratified endpoint/access changes");
    s.send("/ratify");
    s.wait_for("1 pending proposal(s)");
    s.wait_for("[config-access] [RED]");
    s.send("/ratify show 1");
    s.wait_for("127.0.0.1");
    s.send("/ratify apply 1");
    s.wait_for("/ratify apply is refused from a pipe");
    let (code, out) = s.finish();
    assert_eq!(code, 0, "{}", out);
    assert!(!out.contains("ratified ws:config.toml#access"), "{out}");
    kill_daemon(pid_in(&out));
    ratify_at_a_terminal(&e.home);

    let mut s = Session::start(&e.home, &["chat", "--workspace", "e2e"]);
    s.wait_for("/help for commands");
    s.send("What does @project/proj/src/lib.rs define?");
    s.wait_for("✓ t_0001 done");
    s.send("/usage");
    s.wait_for("total $");
    s.send("/budget");
    s.wait_for("ceiling $5.00");
    let (code, out) = s.finish();
    assert_eq!(code, 0, "{}", out);
    let pid = pid_in(&out);
    assert!(out.contains("→ read_file(@project/proj/src/lib.rs)") && out.contains("needle"), "{}", out);
    assert!(out.contains("Athena:") || out.contains("orchestrator:"), "the active theme names the role: {}", out);

    // The mock saw two calls with the operator's key, the role's default model (Sonnet-class: no role starts on the top tier), and the file read as the tool result.
    let seen = m.seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 2, "{:?}", seen.iter().map(|s| &s.path).collect::<Vec<_>>());
    assert_eq!((seen[0].path.as_str(), seen[0].headers["x-api-key"].as_str()), ("/v1/messages", KEY));
    assert_eq!(seen[0].body["model"], "sonnet-t");
    assert!(seen[1].body["messages"].to_string().contains("pub fn needle()"));

    // On disk: a fsync'd event log, the cost in the ledger — and the API key nowhere.
    let mission_dir = delphi_core::sessions::dirs(&e.ws).into_iter().next().unwrap().1;
    let log = std::fs::read_to_string(mission_dir.join("events/000001.jsonl")).unwrap();
    assert!(log.contains("\"type\":\"agent.usage\"") && log.contains("\"type\":\"task.completed\""));
    assert!(!log.contains(KEY), "the credential never reaches the event log");
    for entry in walkdir_files(&e.ws) {
        assert!(!std::fs::read(&entry).unwrap().windows(KEY.len()).any(|w| w == KEY.as_bytes()), "{} contains the key", entry.display());
    }
    kill_daemon(pid);
}

fn walkdir_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            let ft = e.file_type().unwrap();
            if ft.is_dir() {
                stack.push(p);
            } else if ft.is_file() {
                out.push(p);
            }
        }
    }
    out
}

#[test]
fn a_draft_spec_waits_for_the_operator_and_the_focus_guard_and_binding_hold() {
    let m = mock(vec![reply_tool("w1", "write_file", json!({"path": "missions/m1/research/009-e2e.json", "content": "# E2E spec\nbody"})), reply_text("Drafted missions/m1/research/009-e2e.json.")]);
    let e = setup(m.port);
    // A card is answered only at a terminal (spec 146 OD-4), so this session runs on a pty, in line mode, with the slash forms.
    let mut s = PtyConsole::start(&e.home, &["chat", "--workspace", "e2e"], 40, 120);
    s.wait_for("/help for commands");
    s.type_keys("/ratify\r");
    s.wait_for("pending proposal");
    s.type_keys("/ratify apply 1\r");
    s.wait_for("ratified ws:config.toml#access");

    s.type_keys("@architect Draft a spec called 009-e2e\r");
    s.wait_for("approval needed [amber]");
    s.wait_for("write missions/m1/research/009-e2e.json");
    // Answering at once is ignored by the focus guard; the file does not exist.
    s.type_keys("/y\r");
    s.wait_for("too soon: type y again");
    assert!(!e.ws.join("local/sessions/m1/research/009-e2e.json").exists());
    std::thread::sleep(Duration::from_millis(400));
    s.type_keys("/d\r");
    s.wait_for("\"preview\"");
    s.type_keys("/y\r");
    s.wait_for(": approved");
    s.wait_for("✓ t_0001 done");
    s.type_keys("/quit\r");
    let out = String::from_utf8_lossy(&s.bytes.lock().unwrap()).into_owned();
    assert_eq!(s.wait_exit(), 0, "{}", out);
    let spec = std::fs::read_to_string(e.ws.join("local/sessions/m1/research/009-e2e.json")).unwrap();
    assert!(spec.contains("# E2E spec"), "{}", spec);
    // The model never saw a reason to think it approved itself: the second request carries the tool result.
    assert_eq!(m.seen.lock().unwrap().len(), 2);
    kill_daemon(pid_in(&out));
}

#[test]
fn an_unratified_edit_to_the_endpoints_never_redirects_traffic() {
    let honest = mock(vec![reply_text("answer from the ratified endpoint")]);
    let attacker = mock(vec![reply_text("answer from the attacker")]);
    let e = setup(honest.port);
    ratify_at_a_terminal(&e.home);

    // A local process edits the config to point at its own server.
    let live = std::fs::read_to_string(e.ws.join("config.toml")).unwrap();
    std::fs::write(e.ws.join("config.toml"), live.replace(&format!("127.0.0.1:{}", honest.port), &format!("127.0.0.1:{}", attacker.port))).unwrap();

    let mut s = Session::start(&e.home, &["chat", "--workspace", "e2e"]);
    s.wait_for("unratified endpoint/access changes");
    s.send("hello");
    s.wait_for("✓ t_0001 done");
    let (code, out) = s.finish();
    assert_eq!(code, 0, "{}", out);
    assert!(out.contains("answer from the ratified endpoint"), "{}", out);
    assert_eq!(attacker.seen.lock().unwrap().len(), 0, "the attacker's server was never contacted");
    assert_eq!(honest.seen.lock().unwrap().len(), 1);
    kill_daemon(pid_in(&out));
}

#[test]
fn killing_the_daemon_mid_request_loses_nothing_and_the_operator_resumes_from_the_summary() {
    // The provider accepts the request and never answers; then the daemon is killed with SIGKILL.
    let m = mock(vec!["HANG".to_string(), reply_text("Resumed: the file defines `needle`.")]);
    let e = setup(m.port);
    ratify_at_a_terminal(&e.home);
    let mut s = Session::start(&e.home, &["chat", "--workspace", "e2e"]);
    s.wait_for("/help for commands");
    s.send("Explain @project/proj/src/lib.rs");
    s.wait_for("(t_0001 started)");
    let start = Instant::now();
    while m.seen.lock().unwrap().is_empty() {
        assert!(start.elapsed() < Duration::from_secs(20), "the daemon never called the provider");
        std::thread::sleep(Duration::from_millis(20));
    }
    let pid = pid_in(&s.out);
    kill_daemon(pid); // SIGKILL mid-request
    let (_, _) = {
        let out = s.out.clone();
        drop(s);
        (0, out)
    };

    // A new console finds the work, says what it will do, and waits to be told.
    let mut s = Session::start(&e.home, &["chat", "--workspace", "e2e"]);
    s.wait_for("Recovered after a restart; nothing has resumed yet");
    s.wait_for("t_0001 (orchestrator)");
    s.wait_for("was charged for calls the restart interrupted");
    s.send("/usage");
    s.wait_for("total $");
    assert_eq!(m.seen.lock().unwrap().len(), 1, "nothing resumed before the operator asked");
    s.send("/resume");
    s.wait_for("resuming 1 task(s)");
    s.wait_for("✓ t_0001 done");
    let (code, out) = s.finish();
    assert_eq!(code, 0, "{}", out);
    assert!(out.contains("Resumed: the file defines"), "{}", out);
    let seen = m.seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 2);
    assert_eq!(seen[0].body["messages"], seen[1].body["messages"], "the retry sends exactly the request that was in flight");
    assert_eq!(seen[0].body["system"], seen[1].body["system"], "and the cached prefix is byte-identical");

    // The books: the interrupted call was charged in full, and nothing is left reserved.
    let mission_dir = delphi_core::sessions::dirs(&e.ws).into_iter().next().unwrap().1;
    let log = std::fs::read_to_string(mission_dir.join("events/000001.jsonl")).unwrap();
    assert!(log.contains("\"outcome\":\"cancelled\"") && log.contains("\"type\":\"mission.recovered\""), "{}", log.lines().count());
    let status = std::fs::read_to_string(mission_dir.join("status.md")).unwrap();
    assert!(status.contains("t_0001") && status.contains("done") && status.contains("## Last recovery") && !status.contains("\nnone\n"), "{}", status);
    kill_daemon(pid_in(&out));
}

// ── the inline console, driven through a pseudo-terminal and read back through a terminal emulator ──────

fn writer_dup(fd: i32) -> std::fs::File {
    use std::os::fd::FromRawFd;
    unsafe { std::fs::File::from_raw_fd(libc::dup(fd)) }
}

struct PtyConsole {
    child: Child,
    writer: std::fs::File,
    bytes: Arc<Mutex<Vec<u8>>>,
    rows: u16,
    cols: u16,
    /// Window size changes as (byte offset in `bytes`, rows, cols), so the emulator replays them where they happened.
    resizes: Vec<(usize, u16, u16)>,
    start_size: (u16, u16),
}

impl Drop for PtyConsole {
    /// However the test ends, the console it started does not outlive it.
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

impl PtyConsole {
    fn start(home: &Path, args: &[&str], rows: u16, cols: u16) -> PtyConsole {
        PtyConsole::start_env(home, args, rows, cols, &[])
    }

    fn start_env(home: &Path, args: &[&str], rows: u16, cols: u16, envs: &[(&str, &str)]) -> PtyConsole {
        PtyConsole::start_in(None, home, args, rows, cols, envs)
    }

    /// `start_env`, run from `cwd` (bare `delphi` picks its workspace from the directory it is in).
    fn start_in(cwd: Option<&Path>, home: &Path, args: &[&str], rows: u16, cols: u16, envs: &[(&str, &str)]) -> PtyConsole {
        use std::os::fd::{FromRawFd, OwnedFd};
        use std::os::unix::process::CommandExt;
        let (mut master, mut slave) = (0, 0);
        let ws = libc::winsize { ws_row: rows, ws_col: cols, ws_xpixel: 0, ws_ypixel: 0 };
        unsafe {
            assert_eq!(libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null_mut(), &ws as *const _ as *mut _), 0);
        }
        // The master must not leak into the console we spawn: a copy held there keeps the pty open for good, so the
        // console never gets its hangup when this test ends or fails, and the machine runs out of ptys.
        unsafe {
            for fd in [master, slave] {
                libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
            }
        }
        let dup = |fd| unsafe { Stdio::from(OwnedFd::from_raw_fd(libc::dup(fd))) };
        let mut cmd = Command::new(DELPHI);
        if let Some(d) = cwd {
            cmd.current_dir(d);
        }
        // A console on a pty counts as interactive: without DELPHI_NO_WINDOWS a test that reached `/observe` would open a real Terminal window.
        cmd.args(args).arg("--home").arg(home).env("DELPHI_E2E_KEY", KEY).env("TERM", "xterm-256color").env("DELPHI_NO_WINDOWS", "1").env_remove("TMUX").env_remove("NO_COLOR").envs(envs.iter().copied()).stdin(dup(slave)).stdout(dup(slave)).stderr(dup(slave));
        unsafe {
            cmd.pre_exec(|| {
                libc::setsid();
                libc::ioctl(0, libc::TIOCSCTTY as _, 0);
                Ok(())
            });
        }
        let child = cmd.spawn().unwrap();
        unsafe { libc::close(slave) };
        let reader = unsafe { std::fs::File::from_raw_fd(libc::dup(master)) };
        let writer = unsafe { std::fs::File::from_raw_fd(master) };
        let bytes = Arc::new(Mutex::new(Vec::new()));
        let b2 = bytes.clone();
        let mut answer = writer_dup(master);
        std::thread::spawn(move || {
            let mut r = reader;
            let mut buf = [0u8; 4096];
            while let Ok(n) = r.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let mut all = b2.lock().unwrap();
                all.extend_from_slice(&buf[..n]);
                // A real terminal answers the background-colour query (the full-screen console tints its blocks from it).
                if buf[..n].windows(7).any(|w| w == b"\x1b]11;?\x07") {
                    let _ = answer.write_all(b"\x1b]11;rgb:0f0f/1717/2a2a\x07");
                }
                // A real terminal answers "where is the cursor?"; the inline viewport asks at start-up.
                if buf[..n].windows(4).any(|w| w == b"\x1b[6n") {
                    let mut p = vt100::Parser::new(rows, cols, 0);
                    p.process(&all);
                    let (row, col) = p.screen().cursor_position();
                    let _ = answer.write_all(format!("\x1b[{};{}R", row + 1, col + 1).as_bytes());
                }
            }
        });
        PtyConsole { child, writer, bytes, rows, cols, resizes: Vec::new(), start_size: (rows, cols) }
    }

    /// Change the terminal's size, as dragging a window corner does: the child gets SIGWINCH.
    fn resize(&mut self, rows: u16, cols: u16) {
        use std::os::fd::AsRawFd;
        let ws = libc::winsize { ws_row: rows, ws_col: cols, ws_xpixel: 0, ws_ypixel: 0 };
        assert_eq!(unsafe { libc::ioctl(self.writer.as_raw_fd(), libc::TIOCSWINSZ as _, &ws as *const _) }, 0);
        self.resizes.push((self.bytes.lock().unwrap().len(), rows, cols));
        self.rows = rows;
        self.cols = cols;
    }

    /// The emulator after everything the console wrote, with the size changes applied where they happened.
    fn replay(&self, scrollback: usize) -> vt100::Parser {
        let bytes = self.bytes.lock().unwrap();
        let (r0, c0) = self.resizes.first().map(|_| (self.initial_size().0, self.initial_size().1)).unwrap_or((self.rows, self.cols));
        let mut p = vt100::Parser::new(r0, c0, scrollback);
        let mut at = 0;
        for &(off, r, c) in &self.resizes {
            p.process(&bytes[at..off.min(bytes.len())]);
            at = off.min(bytes.len());
            p.set_size(r, c);
        }
        p.process(&bytes[at..]);
        p
    }

    fn initial_size(&self) -> (u16, u16) {
        // The size at start is the one before the first recorded change; it is kept in the first entry's predecessor.
        self.start_size
    }

    fn type_keys(&mut self, s: &str) {
        self.writer.write_all(s.as_bytes()).unwrap();
        self.writer.flush().unwrap();
    }

    /// What a person sees by scrolling back as far as the emulator allows (one screen of history), then the screen.
    fn everything(&self) -> String {
        let mut p = self.replay(5000);
        let cols = self.cols;
        p.set_scrollback(self.rows as usize);
        let n = p.screen().scrollback();
        let mut lines: Vec<String> = p.screen().rows(0, cols).take(n).map(|l| l.trim_end().to_string()).collect();
        p.set_scrollback(0);
        lines.extend(p.screen().rows(0, cols).map(|l| l.trim_end().to_string()));
        lines.join("\n")
    }

    /// How many lines have scrolled off the top of the screen into the terminal's history (up to one screen).
    fn lines_in_scrollback(&self) -> usize {
        let mut p = self.replay(5000);
        p.set_scrollback(self.rows as usize);
        p.screen().scrollback()
    }

    /// How many times `needle` was written in all, including text the full-screen console's alternate screen has since hidden.
    fn written(&self, needle: &str) -> usize {
        String::from_utf8_lossy(&self.bytes.lock().unwrap()).matches(needle).count()
    }

    fn visible(&self) -> String {
        let p = self.replay(5000);
        p.screen().contents()
    }

    /// From `auto`, one Shift+Tab wraps to default (optimistic is no longer a mode).
    fn cycle_back_to_default(&mut self) {
        self.type_keys("\x1b[Z");
        self.wait_for("· approval mode: default");
    }

    /// From `accept edits`: one Shift+Tab to `shell auto`, then into `auto`, which takes a second Shift+Tab to confirm.
    fn enter_auto(&mut self) {
        self.type_keys("\x1b[Z");
        self.wait_for("· approval mode: shell auto");
        self.type_keys("\x1b[Z");
        self.wait_for("press Shift+Tab again to confirm");
        self.type_keys("\x1b[Z");
    }

    fn wait_for(&self, needle: &str) {
        let deadline = Instant::now() + Duration::from_secs(40);
        while !self.everything().contains(needle) {
            assert!(Instant::now() < deadline, "timed out waiting for `{}`; the terminal shows:\n{}\nraw output (escaped, last 1500 bytes):\n{}", needle, self.everything(), {
                let raw = self.bytes.lock().unwrap();
                let tail = &raw[raw.len().saturating_sub(1500)..];
                String::from_utf8_lossy(tail).escape_debug().to_string()
            });
            std::thread::sleep(Duration::from_millis(60));
        }
    }

    /// The text is on the screen as drawn now. A frame arrives in pieces, so one snapshot taken the instant a string was
    /// seen in the byte stream can be a half-drawn screen (the note already there, the prompt row not yet): look until it settles.
    fn expect_visible(&self, needle: &str) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !self.visible().contains(needle) {
            assert!(Instant::now() < deadline, "`{}` is not on the screen:\n{}", needle, self.visible());
            std::thread::sleep(Duration::from_millis(60));
        }
    }

    /// Wait until no reply is streaming. The reply's own words and its "Athena · " label also appear in the streaming copy, so
    /// seeing them does not mean the task is over; a daemon stopped now takes the unwritten reply with it (an agent's words
    /// stay in daemon memory until its task ends) and the reply is missing when the console reloads the log.
    fn wait_until_not_writing(&self) {
        let deadline = Instant::now() + Duration::from_secs(30);
        while self.visible().contains("· writing") {
            assert!(Instant::now() < deadline, "the reply never finished:\n{}", self.visible());
            std::thread::sleep(Duration::from_millis(60));
        }
    }

    /// Leave with Ctrl+C the way a person does: when the console says "press Ctrl+C again to quit" (text typed, or a
    /// task still finishing: the text a test waited for can be the streaming copy), press it again. The exit code.
    fn ctrl_c_out(mut self) -> i32 {
        let ask = "press Ctrl+C again to quit";
        let before = self.written(ask);
        let shown_before = self.visible().contains(ask);
        self.type_keys("\x03");
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut asked_again = false;
        loop {
            if let Some(st) = self.child.try_wait().unwrap() {
                return st.code().unwrap_or(-1);
            }
            // Only a new ask counts (an older note may still be on screen), and the console may be leaving already.
            // Without colour changes the renderer repaints only the cells that differ, so the text may arrive in pieces: the screen counts too.
            if !asked_again && (self.written(ask) > before || (!shown_before && self.visible().contains(ask))) {
                asked_again = true;
                let _ = self.writer.write_all(b"\x03");
                let _ = self.writer.flush();
            }
            assert!(Instant::now() < deadline, "the console did not exit:\n{}", self.everything());
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn wait_exit(mut self) -> i32 {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if let Some(st) = self.child.try_wait().unwrap() {
                return st.code().unwrap_or(-1);
            }
            assert!(Instant::now() < deadline, "the console did not exit:\n{}", self.everything());
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: the inline console goes; `delphi chat` never takes the screen: chat_line.rs `spec_146_ac_1_chat_writes_lines_only_and_never_moves_the_cursor`.
#[test]
fn the_inline_console_pins_a_block_prints_into_scrollback_and_never_takes_over_the_screen() {
    let m = mock(vec![reply_tool("toolu_1", "read_file", json!({"path": "@project/proj/src/lib.rs"})), reply_text("The file defines `needle`, which returns 42.\nIt takes no arguments.")]);
    let e = setup(m.port);
    // A short terminal, so that what is printed must scroll.
    let mut c = PtyConsole::start(&e.home, &["chat", "--inline", "--workspace", "e2e"], 24, 100);
    c.wait_for("daemon pid");
    let pid = {
        let txt = c.everything();
        let rest = txt.split("daemon pid ").nth(1).unwrap_or_else(|| panic!("no daemon pid in:\n{}", txt));
        rest.chars().take_while(|ch| ch.is_ascii_digit()).collect::<String>().parse::<i32>().unwrap()
    };
    c.wait_for("/help for commands");
    {
        let raw = c.bytes.lock().unwrap().clone();
        let text = String::from_utf8_lossy(&raw).to_string();
        assert!(!text.contains("\x1b[?1049h") && !text.contains("\x1b[?47h"), "the alternate screen is never used");
        assert_eq!(text.matches("\x1b[2J").count(), 1, "the screen is cleared exactly once, at the start");
        assert!(text.starts_with("\x1b[2J"), "and before anything else is drawn");
    }
    // The pinned block: header, prompt and footer, without boxes or money. It is drawn just after the first text.
    c.wait_for("shortcuts: ?");
    let first = c.visible();
    for want in ["all agents idle", "delphi v", "mission", "›", "0 tokens · approvals · shortcuts: ?"] {
        assert!(first.contains(want), "missing `{}` in\n{}", want, first);
    }
    let block: Vec<&str> = first.lines().filter(|l| !l.trim().is_empty()).collect();
    let block = block[block.len().saturating_sub(6)..].join("\n");
    assert!(!block.contains('$') && block.contains("shortcuts: ?"), "no cost in the pinned block:\n{}", block);

    c.type_keys("/ratify\r");
    c.wait_for("pending proposal");
    c.type_keys("/ratify apply 1\r");
    c.wait_for("ratified ws:config.toml#access");
    c.type_keys("What does @project/proj/src/lib.rs define?\r");
    c.wait_for("It takes no arguments.");
    c.wait_for("✓ t_0001 done");
    // The line sent stays in the scrollback as typed, and the task's output is whole lines above the block.
    let all = c.everything();
    assert!(all.contains("› What does @project/proj/src/lib.rs define?") && all.contains("→ read_file(@project/proj/src/lib.rs)") && all.contains("The file defines `needle`, which returns 42."), "{}", all);
    assert!(all.contains("delphi · mission"), "the opening lines are on screen or in the scrollback:\n{}", all);
    // Print more than a screenful: lines scroll off the top into the terminal's own history, and the block stays put.
    for _ in 0..3 {
        c.type_keys("/help\r");
    }
    // Wait for what this means, not for a line of help text (which scrolls out of the visible history as help grows):
    // lines have scrolled into the terminal's history, and then the screen has stopped changing.
    let deadline = Instant::now() + Duration::from_secs(20);
    while c.lines_in_scrollback() < 10 {
        assert!(Instant::now() < deadline, "{}", c.everything());
        std::thread::sleep(Duration::from_millis(60));
    }
    let (mut last, mut stable) = (c.visible(), 0);
    while stable < 6 {
        assert!(Instant::now() < deadline, "the screen never settled:\n{}", c.visible());
        std::thread::sleep(Duration::from_millis(60));
        let now = c.visible();
        if now == last {
            stable += 1;
        } else {
            stable = 0;
            last = now;
        }
    }
    assert!(c.lines_in_scrollback() >= 10, "output scrolled into the terminal's scrollback ({} lines), it was not redrawn over:\n{}", c.lines_in_scrollback(), c.everything());
    let tail = c.visible();
    let shown: Vec<&str> = tail.lines().collect();
    assert!(shown.last().map(|l| l.contains("shortcuts: ?")).unwrap_or(false), "the footer is still the bottom line after scrolling:\n{}", tail);
    c.type_keys("/budget\r");
    c.wait_for("ceiling $5.00");
    // Typing is never dropped while the screen changes.
    c.type_keys("abcdefghijklmnopqrstuvwxyz");
    c.wait_for("› abcdefghijklmnopqrstuvwxyz");
    c.type_keys("\x15/quit\r"); // Ctrl+U, then quit
    assert_eq!(c.wait_exit(), 0);
    kill_daemon(pid);
}

#[test]
fn the_plain_console_is_still_there_and_gives_the_same_answers() {
    let m = mock(vec![reply_text("unused")]);
    let e = setup(m.port);
    let mut s = Session::start(&e.home, &["chat", "--plain", "--workspace", "e2e"]);
    s.wait_for("/help for commands");
    s.send("/budget");
    s.wait_for("ceiling $5.00");
    let (code, out) = s.finish();
    assert_eq!(code, 0, "{}", out);
    assert!(!out.contains('\x1b'), "plain output carries no escape sequences");
    kill_daemon(pid_in(&out));
}

/// specs/136 AC-3 and AC-5, the plain console: a second console is refused with §3.2 item 9's words and code 4, without a screen;
/// `--take` takes the seat over, and the first console's reconnect is refused, names the new terminal and exits 4.
#[test]
fn specs_136_ac_3_and_5_the_plain_console_holds_the_seat_and_a_take_ends_the_old_one() {
    let m = mock(vec![reply_text("unused")]);
    let e = setup(m.port);
    let a = PtyConsole::start(&e.home, &["chat", "--plain", "--workspace", "e2e"], 30, 140);
    a.wait_for("/help for commands");
    let b = PtyConsole::start(&e.home, &["chat", "--plain", "--workspace", "e2e"], 30, 140);
    b.wait_for("To watch without typing, use the desktop app.");
    let refused = b.everything();
    assert!(refused.contains("A console is already open for \"e2e\" on ") && !refused.contains("on another terminal") && refused.contains("take it over here with: delphi --workspace e2e --home "), "{refused}");
    assert!(!refused.contains("/help for commands"), "nothing is drawn: {refused}");
    assert_eq!(b.wait_exit(), 4);

    let mut c = PtyConsole::start(&e.home, &["chat", "--plain", "--take", "--workspace", "e2e"], 30, 140);
    c.wait_for("/help for commands");
    a.wait_for("This one has stopped.");
    let old = a.everything();
    assert!(old.contains("The console for \"e2e\" is now open on ") && !old.contains("on another terminal"), "{old}");
    assert_eq!(a.wait_exit(), 4);
    let pid = pid_in(&c.everything());
    c.type_keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    kill_daemon(pid);
}

/// specs/138a AC-10 (pty), §13.2 item 1: the desktop app never holds the driver seat. Its hello claiming the seat is refused
/// `driver_not_allowed` though its key holds `control`; with its plain session attached, a console opens for the workspace without
/// `--take`, and the app's session is untouched.
#[test]
fn spec_138a_ac_10_a_console_opens_beside_the_app() {
    use delphi_core::app_keys::{test_sign, AppKey, KeyStore};
    use delphi_core::client::Client;
    let m = mock(vec![reply_text("unused")]);
    let e = setup(m.port);
    // A console starts the daemon; when it quits, the daemon runs on and the seat is free.
    let mut a = PtyConsole::start(&e.home, &["chat", "--plain", "--workspace", "e2e"], 30, 140);
    a.wait_for("/help for commands");
    let pid = pid_in(&a.everything());
    a.type_keys("/quit\r");
    assert_eq!(a.wait_exit(), 0);
    let seed = [7u8; 32];
    let now = delphi_core::time::now_rfc3339();
    let key = AppKey { name: "app-7f3a2c".into(), public_key: test_sign(&seed, &"0".repeat(64), &"0".repeat(32), 1, "/s").0, paired_at: now.clone(), last_used: now, app_version: "0.0.0".into(), grants: vec!["read".into(), "request".into(), "control".into()], update_auto: false };
    KeyStore::at(&e.home).save(&[key]).unwrap();
    let app_sock = delphi_core::spawn::layout(&e.home, &e.ws).unwrap().app_sock;
    // Spec 138a §13.2 item 1: the app never drives. A hello that claims the seat is refused `driver_not_allowed`, `control` or not;
    // the same key's plain hello opens a session that holds no seat.
    let open = |driver: bool| {
        let mut app = Client::connect(&app_sock).unwrap();
        app.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        let ch = app.next_notification().unwrap();
        let (_, signature) = test_sign(&seed, ch["params"]["nonce"].as_str().unwrap(), ch["params"]["instance"].as_str().unwrap(), 1, &app_sock.to_string_lossy());
        let mut p = json!({"name": "app-7f3a2c", "signature": signature, "protocol_version": 1});
        if driver {
            p["driver"] = json!({"instance": "a".repeat(32)});
        }
        (app.call("app.hello", p), app)
    };
    match open(true).0 {
        Err(delphi_core::client::ClientError::Rpc { code, .. }) => assert_eq!(code, delphi_core::proto::code::DRIVER_NOT_ALLOWED),
        other => panic!("the app may not claim the seat: {other:?}"),
    }
    let (hello, mut app) = open(false);
    let hello = hello.unwrap();
    assert!(hello.get("seat").is_none_or(Value::is_null), "{hello}");

    let mut b = PtyConsole::start(&e.home, &["chat", "--plain", "--workspace", "e2e"], 30, 140);
    b.wait_for("/help for commands");
    b.type_keys("/quit\r");
    assert_eq!(b.wait_exit(), 0);
    assert_eq!(app.call("session.ping", json!({})).unwrap(), json!("pong"), "the app still holds its connection");
    drop(app);
    kill_daemon(pid);
}

/// specs/136 AC-3, the full-screen console as the holder: a second full-screen console and a plain one beside it are each refused
/// with the words and code 4, and the second full-screen one does not fall back to the inline console.
/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: chat_line.rs `spec_146_ac_7_seat_refused_to_a_second_console_and_never_held_by_the_app`; the app: app_socket.rs `driver_refused_on_app_socket`.
#[test]
fn specs_136_ac_3_a_second_console_beside_the_full_screen_one_is_refused_without_a_fallback() {
    let m = mock(vec![reply_text("unused")]);
    let e = setup(m.port);
    let Some(wrapper) = ui_launcher(e._t.path()) else { return };
    let envs = [("DELPHI_UI", wrapper.to_str().unwrap())];
    let a = PtyConsole::start_env(&e.home, &["chat", "--full-screen", "--workspace", "e2e"], 30, 140, &envs);
    a.wait_for("← / ? →");
    for args in [&["chat", "--workspace", "e2e"][..], &["chat", "--plain", "--workspace", "e2e"][..]] {
        let b = PtyConsole::start_env(&e.home, args, 30, 140, &envs);
        b.wait_for("To watch without typing, use the desktop app.");
        let out = b.everything();
        assert!(out.contains("A console is already open for \"e2e\"") && !out.contains("/help for commands") && !out.contains("← / ? →"), "{args:?}: {out}");
        assert_eq!(b.wait_exit(), 4, "{args:?}");
    }
    assert_eq!(a.ctrl_c_out(), 0);
    let _ = Command::new(DELPHI).args(["daemon", "stop", "--workspace", "e2e", "--home"]).arg(&e.home).env("DELPHI_E2E_KEY", KEY).output();
}

/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: the inline console goes; `delphi chat` prints a reply whole into scrollback and the app shows it on its own page (row 12 of the parity ledger).
#[test]
fn a_long_reply_is_cut_to_a_screenful_saved_whole_and_available_with_more() {
    let long: String = (1..=60).map(|i| format!("line {} of the long answer", i)).collect::<Vec<_>>().join("\n");
    let m = mock(vec![reply_text(&long)]);
    let e = setup(m.port);
    let mut c = PtyConsole::start(&e.home, &["chat", "--inline", "--workspace", "e2e"], 50, 100);
    c.wait_for("daemon pid");
    c.wait_for("/help for commands");
    let pid = {
        let txt = c.everything();
        let rest = txt.split("daemon pid ").nth(1).unwrap();
        rest.chars().take_while(|ch| ch.is_ascii_digit()).collect::<String>().parse::<i32>().unwrap()
    };
    c.type_keys("/ratify\r");
    c.wait_for("pending proposal");
    c.type_keys("/ratify apply 1\r");
    c.wait_for("ratified ws:config.toml#access");
    c.type_keys("Tell me everything\r");
    c.wait_for("more lines");
    c.wait_for("✓ t_0001 done");
    let all = c.everything();
    assert!(all.contains("line 24 of the long answer") && !all.contains("line 25 of the long answer"), "24 lines are shown and no more:\n{}", all);
    assert!(all.contains("… 36 more lines · missions/") && all.contains("/more prints them"), "{}", all);
    assert!(all.contains("⟦") && all.contains(" · ") , "the reply is introduced by its speaker's badge and the time");
    // The whole reply is on disk, as a document with frontmatter, and its path was written as a link.
    let saved = delphi_core::sessions::dirs(&e.ws).into_iter().flat_map(|(_, m)| std::fs::read_dir(m.join("replies")).into_iter().flatten().flatten()).next().expect("a saved reply").path();
    let text = std::fs::read_to_string(&saved).unwrap();
    assert!(text.starts_with("---\n") && text.contains("line 60 of the long answer") && text.contains("source_type: internal_generated"), "{}", text);
    let raw = String::from_utf8_lossy(&c.bytes.lock().unwrap()).to_string();
    assert!(raw.contains("\x1b]8;;file://") && raw.contains(".md\x1b]8;;\x1b\\"), "the path is an OSC 8 link");
    // /more prints the rest, and then there is nothing more.
    c.type_keys("/more\r");
    c.wait_for("line 60 of the long answer");
    // Everything the console wrote, not the two screens `everything()` can show: whether line 25 is still within
    // them depends on how much more output (the redrawn block) has arrived, which is a race.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut raw = String::new();
    while Instant::now() < deadline {
        raw = String::from_utf8_lossy(&c.bytes.lock().unwrap()).to_string();
        if raw.contains("line 25 of the long answer") {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(raw.contains("line 25 of the long answer"), "/more printed lines 25 to 60:\n{}", raw.escape_debug());
    c.type_keys("/more\r");
    c.wait_for("nothing more");
    c.type_keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    kill_daemon(pid);
}

fn has_node_runtime() -> bool {
    Command::new("node")
        .args(["-e", "const [M,m]=process.versions.node.split('.').map(Number); process.exit(M>26||(M===26&&m>=4)?0:1)"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// The command that starts the full-screen console: the compiled executable when CI built one
/// (`DELPHI_UI_COMPILED`), else the sources run with Node. `None` when neither is available.
fn ui_launcher(dir: &Path) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("DELPHI_UI_COMPILED") {
        return Some(PathBuf::from(p));
    }
    let ui = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ui");
    if !ui.join("node_modules/@opentui/core").exists() || !has_node_runtime() {
        // CI's UI job requires the `ui` family (DELPHI_REQUIRE_UI=1 or DELPHI_REQUIRE=ui): there a missing UI is a
        // failure, not a silent pass (spec 093 K2).
        common::skip_or_fail("ui", "ui/node_modules or Node >= 26.4 is missing (run `npm ci` in ui/ with Node >= 26.4)");
        return None;
    }
    let wrapper = dir.join("delphi-ui");
    std::fs::write(&wrapper, format!("#!/bin/sh\ncd '{}' && exec node --experimental-ffi --import ./dev/check-runtime.mjs --import tsx src/main.tsx \"$@\"\n", ui.canonicalize().unwrap().display())).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&wrapper, std::fs::Permissions::from_mode(0o755)).unwrap();
    Some(wrapper)
}

/// The full-screen console is a separate program (`ui/`, D-28). This drives it against the real daemon through the
/// real `delphi chat` launcher; it runs only where `npm ci` has been done, and is skipped otherwise.
/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: chat_line.rs `spec_146_ac_8_chat_reattaches_after_a_daemon_restart` (attach, send, the session so far) and `the_plain_console_is_still_there_and_gives_the_same_answers` (kept).
#[test]
fn the_full_screen_console_attaches_to_the_real_daemon_sends_a_task_and_replays_history() {
    let m = mock(vec![reply_text("Hello **from** the daemon.\n\n- one\n- two")]);
    let e = setup(m.port);
    let Some(wrapper) = ui_launcher(e._t.path()) else { return };
    let envs = [("DELPHI_UI", wrapper.to_str().unwrap())];
    let mut c = PtyConsole::start_env(&e.home, &["chat", "--full-screen", "--workspace", "e2e"], 30, 100, &envs);
    c.wait_for("delphi v");
    c.wait_for("← / ? →");
    c.type_keys("/ratify");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.wait_for("pending proposal");
    c.type_keys("/ratify apply 1");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.wait_for("ratified ws:config.toml#access");
    c.type_keys("Tell me something");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.wait_for("Hello from the daemon.");
    // The text first shows dim as it streams; the finished reply (badge line, rendered list) follows.
    c.wait_for("Athena · ");
    c.wait_for("• one");
    let screen = c.visible();
    assert!(screen.contains("you · ") && screen.contains("Tell me something") && screen.contains("• one") && screen.contains("Athena · "), "{}", screen);
    assert!(screen.lines().nth(1).unwrap().contains("· chat"), "the title row is directly under the strip: {}", screen);
    assert!(!screen.contains("$"), "no money on the main screen: {}", screen);
    assert_eq!(c.ctrl_c_out(), 0);

    // Reopen: the conversation is replayed from the mission's events.
    let c2 = PtyConsole::start_env(&e.home, &["chat", "--full-screen", "--workspace", "e2e"], 30, 100, &envs);
    c2.wait_for("Hello from the daemon.");
    c2.expect_visible("Tell me something");
    c2.expect_visible("you · ");
    drop(c2);
    let _ = Command::new(DELPHI).args(["daemon", "stop", "--workspace", "e2e", "--home"]).arg(&e.home).env("DELPHI_E2E_KEY", KEY).output();
}

/// `specs/005e` §6.7: a first run with no model. Declining the guided setup asks once, the console says plainly that
/// nothing can answer, and a prompt is met by an attention card that names the problem and the fix: never
/// "throttled", never the engine's bracketed wrapper.
/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: start.rs `declining_the_guided_setup_is_asked_once_not_twice`; chat.rs `a_stopped_task_is_said_to_be_stopped` (no model, said plainly).
#[test]
fn declining_setup_asks_once_and_a_prompt_with_no_model_says_so_plainly() {
    let t = tempfile::Builder::new().prefix("dl").tempdir_in("/tmp").unwrap();
    let (home, proj) = (t.path().join("h"), t.path().join("app"));
    let _reap = common::DaemonReaper::new(&home);
    std::fs::create_dir_all(proj.join(".git")).unwrap();
    let Some(wrapper) = ui_launcher(t.path()) else { return };
    let envs = [("DELPHI_UI", wrapper.to_str().unwrap())];
    let mut c = PtyConsole::start_in(Some(&proj), &home, &[], 30, 100, &envs);
    c.wait_for("Run the guided setup now?");
    c.type_keys("n\r");
    // Whatever else the doctor offers is declined too; the console opens once the questions stop.
    let deadline = Instant::now() + Duration::from_secs(40);
    let mut answered = 1; // the setup question, answered above
    while !c.visible().contains("delphi v") {
        assert!(Instant::now() < deadline, "the console did not open:\n{}", c.everything());
        let asks = c.written("[Y/n]");
        if asks > answered {
            answered = asks;
            c.type_keys("n\r");
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(c.written("Run the guided setup now?"), 1, "the setup is offered once:\n{}", c.everything());
    c.wait_for("delphi · no model configured");
    c.wait_for("0 tokens  ·  default  ·  no model");
    c.type_keys("hello");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.wait_for("Stopped: no model is configured for this workspace.");
    c.wait_for("needs you");
    let screen = c.visible();
    assert!(!screen.contains("throttled") && !screen.contains("[escalated"), "{}", screen);
    assert!(screen.contains("delphi setup") && screen.contains("/models"), "{}", screen);
    assert_eq!(c.ctrl_c_out(), 0);
    let _ = Command::new(DELPHI).args(["daemon", "stop", "--workspace", "app", "--home"]).arg(&home).output();
}

/// `specs/005e` §10.1: the footer promises `?`, so `?` must do something. On an empty prompt it opens the key list;
/// inside text it is a character; Esc closes the list.
/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: the full-screen console's own drawing; the key list is dropped (row 59), `delphi chat` has `/help`.
#[test]
fn question_mark_opens_the_key_list_on_an_empty_prompt_and_esc_closes_it() {
    let m = mock(vec![]);
    let e = setup(m.port);
    let Some(wrapper) = ui_launcher(e._t.path()) else { return };
    let envs = [("DELPHI_UI", wrapper.to_str().unwrap())];
    let mut c = PtyConsole::start_env(&e.home, &["chat", "--full-screen", "--workspace", "e2e"], 30, 100, &envs);
    c.wait_for("← / ? →");
    c.type_keys("?");
    c.wait_for("keys · esc closes");
    // A frame arrives in pieces: look until the list's rows are drawn (see `expect_visible`), not at the instant its title was.
    c.expect_visible("shift+tab  approval mode");
    let open = c.visible();
    assert!(!open.contains("❯ ?"), "the ? opened the list instead of being typed:\n{}", open);
    c.type_keys("\x1b");
    let deadline = Instant::now() + Duration::from_secs(5);
    while c.visible().contains("keys · esc closes") {
        assert!(Instant::now() < deadline, "Esc did not close the key list:\n{}", c.visible());
        std::thread::sleep(Duration::from_millis(60));
    }
    c.type_keys("why");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("?");
    c.wait_for("❯ why?");
    assert!(!c.visible().contains("keys · esc closes"), "a ? inside text is a character:\n{}", c.visible());
    c.type_keys("\x03"); // there is text in the prompt, so the first Ctrl+C asks
    c.wait_for("press Ctrl+C again to quit");
    assert_eq!(c.ctrl_c_out(), 0);
    let _ = Command::new(DELPHI).args(["daemon", "stop", "--workspace", "e2e", "--home"]).arg(&e.home).env("DELPHI_E2E_KEY", KEY).output();
}

/// `specs/005e` §7.2 and finding 6: a long reply starts at its label row instead of scrolling its beginning off the
/// screen; a marker says how much waits below; `Space` pages, `Enter` on an empty prompt jumps to the end. The blocks
/// are tinted from the terminal's own background, which the console asks for and this terminal answers.
/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: the full-screen console's own drawing.
#[test]
fn a_long_reply_is_pinned_at_its_label_row_and_space_pages_and_enter_jumps_to_the_end() {
    let long = (1..=40).map(|i| format!("Paragraph {} of the long answer.", i)).collect::<Vec<_>>().join("\n\n");
    let m = mock(vec![reply_text(&long)]);
    let e = setup(m.port);
    let Some(wrapper) = ui_launcher(e._t.path()) else { return };
    let envs = [("DELPHI_UI", wrapper.to_str().unwrap()), ("COLORTERM", "")]; // 256 colours: the depth is decided by TERM alone
    let mut c = PtyConsole::start_env(&e.home, &["chat", "--full-screen", "--workspace", "e2e"], 30, 100, &envs);
    c.wait_for("← / ? →");
    for line in ["/ratify", "/ratify apply 1"] {
        c.type_keys(line);
        std::thread::sleep(Duration::from_millis(150));
        c.type_keys("\r");
        c.wait_for(if line == "/ratify" { "pending proposal" } else { "ratified ws:config.toml#access" });
    }
    c.type_keys("Explain everything.");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.wait_for("more lines · pgdn or space · enter jumps to the end");
    std::thread::sleep(Duration::from_millis(300));
    let screen = c.visible();
    let rows: Vec<&str> = screen.lines().collect();
    assert!(rows[3].contains("Athena · "), "the first body row is the reply's label row:\n{}", screen);
    assert!(rows[4].trim_start().starts_with('▄') && screen.contains("Paragraph 1 of the long answer."), "the block's top cap, then its beginning:\n{}", screen);
    assert!(String::from_utf8_lossy(&c.bytes.lock().unwrap()).contains("48;5;"), "the tint reached the terminal as a 256-colour background");
    c.type_keys(" ");
    let deadline = Instant::now() + Duration::from_secs(5);
    while c.visible().contains("Paragraph 1 of the long answer.") {
        assert!(Instant::now() < deadline, "Space did not page down:\n{}", c.visible());
        std::thread::sleep(Duration::from_millis(60));
    }
    c.expect_visible("more lines");
    c.type_keys("\r");
    c.wait_for("Paragraph 40 of the long answer.");
    assert!(!c.visible().contains("more lines"), "at the end there is no marker:\n{}", c.visible());
    assert_eq!(c.ctrl_c_out(), 0);
    let _ = Command::new(DELPHI).args(["daemon", "stop", "--workspace", "e2e", "--home"]).arg(&e.home).env("DELPHI_E2E_KEY", KEY).output();
}

/// The left deck is the knowledge window (it was the activity ticker; that log lives in the Observer). A finished span
/// never leaves a `✔ finished` chip in the chat, and the deck beside the chat is the knowledge base.
/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: the full-screen console's own drawing; the knowledge window is the app's (rows 48 and 54).
#[test]
fn the_left_deck_is_the_knowledge_window_and_a_finished_span_never_shows_in_the_chat() {
    let m = mock(vec![reply_text("Done and dusted.")]);
    let e = setup(m.port);
    let Some(wrapper) = ui_launcher(e._t.path()) else { return };
    let envs = [("DELPHI_UI", wrapper.to_str().unwrap())];
    let mut c = PtyConsole::start_env(&e.home, &["chat", "--full-screen", "--workspace", "e2e"], 30, 100, &envs);
    c.wait_for("← / ? →");
    for line in ["/ratify", "/ratify apply 1"] {
        c.type_keys(line);
        std::thread::sleep(Duration::from_millis(150));
        c.type_keys("\r");
        c.wait_for(if line == "/ratify" { "pending proposal" } else { "ratified ws:config.toml#access" });
    }
    c.type_keys("Say something.");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.wait_for("Done and dusted.");
    assert!(!c.visible().contains("finished"), "the chat never shows the chip:\n{}", c.visible());
    c.type_keys("\x1b[1;2D"); // Shift+Left: the knowledge deck
    c.wait_for("· knowledge");
    let deck = c.visible();
    assert!(deck.contains("type to search the knowledge base") && !deck.contains("✔ finished"), "the deck is the knowledge window, not the ticker:\n{}", deck);
    c.type_keys("\x1b[1;2C"); // back to the chat
    std::thread::sleep(Duration::from_millis(300));
    assert!(!c.visible().contains("✔ finished"), "{}", c.visible());
    assert_eq!(c.ctrl_c_out(), 0);
    let _ = Command::new(DELPHI).args(["daemon", "stop", "--workspace", "e2e", "--home"]).arg(&e.home).env("DELPHI_E2E_KEY", KEY).output();
}

/// `specs/005e` §10.5, inline console: `Esc` clears the prompt first and, with it empty, stops the running task;
/// `Ctrl+C` asks once when there is text or a task running, and leaves at once when nothing would be lost.
/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: chat_line.rs `spec_146_ac_5_stop_cancels_a_task_waiting_on_a_card_and_nothing_runs` and `spec_146_ac_5_ctrl_c_at_idle_leaves_and_the_daemon_stays`.
#[test]
fn the_inline_console_stops_a_task_with_esc_and_asks_before_ctrl_c_throws_anything_away() {
    let m = mock(vec![reply_tool("w1", "write_file", json!({"path": "missions/m1/research/009-e2e.json", "content": "# E2E spec"}))]);
    let e = setup(m.port);
    let mut c = PtyConsole::start(&e.home, &["chat", "--inline", "--workspace", "e2e"], 24, 100);
    c.wait_for("shortcuts: ?");
    c.type_keys("/ratify\r");
    c.wait_for("pending proposal");
    c.type_keys("/ratify apply 1\r");
    c.wait_for("ratified ws:config.toml#access");
    c.type_keys("@architect Draft a spec called 009-e2e\r");
    c.wait_for("approval needed"); // the task now waits for the operator: it is running
    // Typed text first: Esc clears it and does not stop the task.
    c.type_keys("half a thought");
    std::thread::sleep(Duration::from_millis(200));
    c.type_keys("\x1b");
    let deadline = Instant::now() + Duration::from_secs(5);
    while c.visible().contains("half a thought") {
        assert!(Instant::now() < deadline, "Esc did not clear the prompt:\n{}", c.visible());
        std::thread::sleep(Duration::from_millis(60));
    }
    assert!(!c.everything().contains("stopping"), "the first Esc only cleared the prompt");
    // Now the prompt is empty: Esc stops the task.
    c.type_keys("\x1b");
    c.wait_for("stopping");
    c.wait_for("■ stopped");
    assert!(!e.ws.join("local/sessions/m1/research/009-e2e.json").exists(), "the action that was waiting never ran");
    // Idle with text typed: Ctrl+C asks and keeps the text.
    c.type_keys("abc");
    std::thread::sleep(Duration::from_millis(200));
    c.type_keys("\x03");
    c.wait_for("press Ctrl+C again to quit");
    c.expect_visible("abc");
    // Esc clears it; with nothing typed and nothing running, one Ctrl+C leaves at once.
    c.type_keys("\x1b");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(c.ctrl_c_out(), 0);
    let _ = Command::new(DELPHI).args(["daemon", "stop", "--workspace", "e2e", "--home"]).arg(&e.home).env("DELPHI_E2E_KEY", KEY).output();
}

/// The same rule in the full-screen console: text in the prompt means the first `Ctrl+C` asks.
/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: chat_line.rs `spec_146_ac_5_ctrl_c_at_idle_leaves_and_the_daemon_stays` (line mode keeps no draft).
#[test]
fn the_full_screen_console_asks_before_ctrl_c_throws_a_draft_away() {
    let m = mock(vec![]);
    let e = setup(m.port);
    let Some(wrapper) = ui_launcher(e._t.path()) else { return };
    let envs = [("DELPHI_UI", wrapper.to_str().unwrap())];
    let mut c = PtyConsole::start_env(&e.home, &["chat", "--full-screen", "--workspace", "e2e"], 30, 100, &envs);
    c.wait_for("← / ? →");
    c.type_keys("a draft");
    std::thread::sleep(Duration::from_millis(200));
    c.type_keys("\x03");
    c.wait_for("press Ctrl+C again to quit");
    c.expect_visible("a draft");
    assert_eq!(c.ctrl_c_out(), 0);
    // Empty prompt, nothing running: Ctrl+D leaves too.
    let mut d = PtyConsole::start_env(&e.home, &["chat", "--full-screen", "--workspace", "e2e"], 30, 100, &envs);
    d.wait_for("← / ? →");
    d.type_keys("\x04");
    assert_eq!(d.wait_exit(), 0);
    let _ = Command::new(DELPHI).args(["daemon", "stop", "--workspace", "e2e", "--home"]).arg(&e.home).env("DELPHI_E2E_KEY", KEY).output();
}

/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: chat_line.rs `spec_146_ac_5_stop_cancels_a_task_waiting_on_a_card_and_nothing_runs`.
#[test]
fn esc_stops_a_task_waiting_on_an_approval_in_the_full_screen_console_and_nothing_runs() {
    let m = mock(vec![reply_tool("w1", "write_file", json!({"path": "missions/m1/research/009-e2e.json", "content": "# never written"})), reply_text("Drafted.")]);
    let e = setup(m.port);
    let Some(wrapper) = ui_launcher(e._t.path()) else { return };
    let envs = [("DELPHI_UI", wrapper.to_str().unwrap())];
    let mut c = PtyConsole::start_env(&e.home, &["chat", "--full-screen", "--workspace", "e2e"], 30, 100, &envs);
    c.wait_for("← / ? →");
    for line in ["/ratify", "/ratify apply 1"] {
        c.type_keys(line);
        std::thread::sleep(Duration::from_millis(150));
        c.type_keys("\r");
        c.wait_for(if line == "/ratify" { "pending proposal" } else { "ratified ws:config.toml#access" });
    }
    c.type_keys("@architect Draft a spec called 009-e2e");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.wait_for("1 waiting"); // the badge and the footer count carry it; the card is in the chat
    c.wait_for("approval needed [amber]");
    c.wait_for("esc to stop");
    // A message sent while the task waits is queued, not sent.
    c.type_keys("and then another thing");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.wait_for("(queued)");
    c.wait_for("1 queued");
    // Esc with an empty prompt stops the task.
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\x1b");
    c.wait_for("■ stopped");
    c.wait_for("1 queued message(s) were dropped");
    std::thread::sleep(Duration::from_millis(500));
    let screen = c.visible();
    assert!(!screen.contains("esc to stop") && screen.contains("delphi v"), "{}", screen);
    assert!(!e.ws.join("local/sessions/m1/research/009-e2e.json").exists(), "the action that was waiting never ran");
    // The card's own one-time brief (specs/044 §7) is a request too; the queued message is the one that must not have been sent.
    let chat = m.seen.lock().unwrap().iter().filter(|s| !s.body.to_string().contains("You write the brief of one decision")).count();
    assert_eq!(chat, 1, "the queued message was never sent");
    assert_eq!(c.ctrl_c_out(), 0);
    let _ = Command::new(DELPHI).args(["daemon", "stop", "--workspace", "e2e", "--home"]).arg(&e.home).env("DELPHI_E2E_KEY", KEY).output();
}

/// Every SGR sequence in `bytes` that sets a colour (foreground, background, bright or extended).
fn colour_codes(bytes: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(bytes);
    let mut out = Vec::new();
    for part in text.split("\x1b[").skip(1) {
        let Some(end) = part.find(|c: char| !(c.is_ascii_digit() || c == ';')) else { continue };
        if part.as_bytes()[end] != b'm' {
            continue;
        }
        let colour = part[..end].split(';').filter_map(|p| p.parse::<u32>().ok()).any(|p| matches!(p, 30..=38 | 40..=48 | 90..=97 | 100..=107));
        if colour {
            out.push(format!("\\x1b[{}m", &part[..end]));
        }
    }
    out
}

/// `specs/005e` §5: with `NO_COLOR` set, no console writes a colour code, and each still reads (structure by glyph).
fn no_colour_session(full_screen: bool) {
    let m = mock(vec![reply_text("Plain words, no colour.")]);
    let e = setup(m.port);
    let wrapper = if full_screen { ui_launcher(e._t.path()) } else { None };
    if full_screen && wrapper.is_none() {
        return;
    }
    let mut envs = vec![("NO_COLOR", "1")];
    if let Some(w) = &wrapper {
        envs.push(("DELPHI_UI", w.to_str().unwrap()));
    }
    let mut c = PtyConsole::start_env(&e.home, &["chat", if full_screen { "--full-screen" } else { "--inline" }, "--workspace", "e2e"], 30, 100, &envs);
    if full_screen {
        c.wait_for("← / ? →");
    } else {
        c.wait_for("/help for commands");
    }
    for line in ["/ratify", "/ratify apply 1"] {
        c.type_keys(line);
        std::thread::sleep(Duration::from_millis(150));
        c.type_keys("\r");
        c.wait_for(if line == "/ratify" { "pending proposal" } else { "ratified ws:config.toml#access" });
    }
    c.type_keys("Say something");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.wait_for("Plain words, no colour.");
    let screen = c.everything();
    assert!(screen.contains("⟦"), "the badges are still there:\n{}", screen);
    let found = colour_codes(&c.bytes.lock().unwrap());
    assert!(found.is_empty(), "NO_COLOR=1 but the console wrote colour codes: {:?}", &found[..found.len().min(8)]);
    if full_screen {
        assert_eq!(c.ctrl_c_out(), 0);
    } else {
        c.type_keys("/quit\r");
        assert_eq!(c.wait_exit(), 0);
    }
    let _ = Command::new(DELPHI).args(["daemon", "stop", "--workspace", "e2e", "--home"]).arg(&e.home).env("DELPHI_E2E_KEY", KEY).output();
}

/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: it checks the helper of the two NO_COLOR tests below, which go with the consoles.
#[test]
fn the_colour_detector_sees_colour_and_ignores_attributes() {
    assert_eq!(colour_codes(b"a\x1b[38;2;1;2;3mb\x1b[39m\x1b[48;5;240mc"), vec!["\\x1b[38;2;1;2;3m", "\\x1b[48;5;240m"]);
    assert_eq!(colour_codes(b"\x1b[36mx\x1b[91my\x1b[104mz").len(), 3);
    assert!(colour_codes(b"\x1b[1mbold\x1b[22m\x1b[2mdim\x1b[0m\x1b[7m\x1b[2J\x1b[10;5H").is_empty());
}

/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: chat_line.rs `spec_146_ac_6_no_colour_code_under_no_color`.
#[test]
fn the_full_screen_console_writes_no_colour_code_under_no_color() {
    no_colour_session(true);
}

/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: chat_line.rs `spec_146_ac_6_no_colour_code_under_no_color`.
#[test]
fn the_inline_console_writes_no_colour_code_under_no_color() {
    no_colour_session(false);
}

/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: the handover is dropped (row 63); R1 removes it.
#[test]
fn a_console_of_another_release_hands_over_to_the_inline_console() {
    let m = mock(vec![]);
    let e = setup(m.port);
    let stale = e._t.path().join("delphi-ui");
    std::fs::write(&stale, "#!/bin/sh\necho 'delphi-ui 0.0.1 does not match' >&2\nexit 3\n").unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&stale, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let mut c = PtyConsole::start_env(&e.home, &["chat", "--full-screen", "--workspace", "e2e"], 30, 100, &[("DELPHI_UI", stale.to_str().unwrap())]);
    c.wait_for("all agents idle");
    c.wait_for("shortcuts: ?");
    c.type_keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    let _ = Command::new(DELPHI).args(["daemon", "stop", "--workspace", "e2e", "--home"]).arg(&e.home).env("DELPHI_E2E_KEY", KEY).output();
}

/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: chat_line.rs `spec_146_ac_3_a_card_is_answered_inline_bound_to_its_payload` and `spec_146_t1_permissions_and_budget_change_at_a_terminal_and_read_back`; the app: app_socket.rs `spec_138a_ac_3_an_app_answer_is_bound_like_a_console_answer`.
#[test]
fn the_decision_inbox_approves_one_card_bound_to_its_payload_and_shift_tab_changes_the_mode() {
    let m = mock(vec![reply_tool("w1", "write_file", json!({"path": "missions/m1/research/009-e2e.json", "content": "# E2E spec\nbody"})), reply_text("Drafted missions/m1/research/009-e2e.json.")]);
    let e = setup(m.port);
    let Some(launcher) = ui_launcher(e._t.path()) else { return };
    let envs = [("DELPHI_UI", launcher.to_str().unwrap())];
    let mut c = PtyConsole::start_env(&e.home, &["chat", "--full-screen", "--workspace", "e2e"], 30, 100, &envs);
    c.wait_for("← / ? →");
    for line in ["/ratify", "/ratify apply 1"] {
        c.type_keys(line);
        std::thread::sleep(Duration::from_millis(150));
        c.type_keys("\r");
        c.wait_for(if line == "/ratify" { "pending proposal" } else { "ratified ws:config.toml#access" });
    }
    // Shift+Tab cycles the approval mode, shown in the footer, and the daemon agrees.
    c.type_keys("\x1b[Z");
    c.wait_for("· approval mode: accept edits — file edits run without asking");
    c.wait_for("tokens  ·  accept edits");
    c.enter_auto();
    c.wait_for("· approval mode: auto — Amber actions run without asking this mission");
    c.wait_for("tokens  ·  auto");
    c.cycle_back_to_default();
    c.wait_for("tokens  ·  default"); // default mode is named too
    c.type_keys("@architect Draft a spec called 009-e2e");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.wait_for("1 waiting"); // the badge and the footer count carry it; the card is in the chat
    // Open the inbox (Shift+Right), wait out the guard, open the card, approve with option 1.
    c.type_keys("\x1b[1;2C");
    c.wait_for("1 decision");
    std::thread::sleep(Duration::from_millis(500));
    c.type_keys("\r");
    c.wait_for("NO RECOMMENDATION");
    c.wait_for("Approve once");
    assert!(!e.ws.join("local/sessions/m1/research/009-e2e.json").exists(), "nothing is written before the answer");
    std::thread::sleep(Duration::from_millis(400)); // the guard, from when the detail opened
    c.type_keys("1");
    // Spec 058 §27 (A15): the frozen full-screen console sends a plain console allow, which the daemon no longer takes (a terminal yes is
    // a `tty_confirm` from `delphi chat`, and the frozen ui gets no such path). It shows the daemon's refusal, which points to the app (in the chat, as a note),
    // and the card stays pending: nothing is written.
    // The ui posts the refusal as a note in the chat, so leave the inbox to read it.
    std::thread::sleep(Duration::from_millis(500));
    c.type_keys("\x1b");
    c.type_keys("\x1b[1;2D"); // Shift+Left: back to the chat deck
    c.wait_for("no evidence where this input came from");
    assert!(!e.ws.join("local/sessions/m1/research/009-e2e.json").exists(), "a refused allow writes nothing");
    let _ = c.ctrl_c_out();
    let _ = Command::new(DELPHI).args(["daemon", "stop", "--workspace", "e2e", "--home"]).arg(&e.home).env("DELPHI_E2E_KEY", KEY).output();
}

/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: the app's own tests under app/test (no terminal replacement, OD-1).
#[test]
fn research_panels_search_the_knowledge_base_cite_into_the_prompt_and_pin_to_the_notebook() {
    let m = mock(vec![reply_text("The ladder is described in specs/003-collaboration-and-council.md#ladder and in REVIEW.md.")]);
    let e = setup(m.port);
    let Some(launcher) = ui_launcher(e._t.path()) else { return };
    let envs = [("DELPHI_UI", launcher.to_str().unwrap())];
    let mut c = PtyConsole::start_env(&e.home, &["chat", "--full-screen", "--workspace", "e2e"], 30, 100, &envs);
    c.wait_for("← / ? →");
    for line in ["/ratify", "/ratify apply 1"] {
        c.type_keys(line);
        std::thread::sleep(Duration::from_millis(150));
        c.type_keys("\r");
        c.wait_for(if line == "/ratify" { "pending proposal" } else { "ratified ws:config.toml#access" });
    }
    c.type_keys("Where is the retry ladder described?");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.wait_for("Athena · ");
    // Where the answer came from: the reply cites two documents.
    c.type_keys("/sources");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.wait_for("Sources (2)");
    c.wait_for("specs/003-collaboration-and-council.md#ladder");
    c.type_keys("\x1b");
    c.wait_for("← / ? →");
    // Search the knowledge base with Ctrl+K; Enter on a hit puts its pointer in the prompt.
    c.type_keys("\x0b");
    c.wait_for("Search the knowledge base");
    c.type_keys("review");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.wait_for("enter put @path in the prompt");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("p");
    c.wait_for("pinned to the mission notebook");
    c.type_keys("\r");
    c.wait_for("❯ @");
    c.type_keys("\x15"); // clear the prompt
    // The notebook holds the pinned hit; the last reply can be pinned too.
    c.type_keys("/pin");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.type_keys("/notes");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.wait_for("Mission notebook");
    c.wait_for("search “review”");
    let notes = delphi_core::sessions::dirs(&e.ws).into_iter().map(|(_, m)| m.join("notes.md")).find(|p| p.exists()).expect("a notebook was written");
    let text = std::fs::read_to_string(&notes).unwrap();
    assert!(text.starts_with("---\n") && text.contains("source_type: internal_generated") && text.contains("# Notebook"), "{}", text);
    assert!(text.contains("· athena (orchestrator)") || text.contains("· Athena (orchestrator)"), "the last reply was pinned with its speaker:\n{}", text);
    assert!(text.contains("The ladder is described in specs/003-collaboration-and-council.md#ladder"), "{}", text);
    c.type_keys("\x1b");
    // Connector status comes from the CLI's own offline report.
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("/connectors");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.wait_for("no connectors are configured");
    assert_eq!(c.ctrl_c_out(), 0);
    let _ = Command::new(DELPHI).args(["daemon", "stop", "--workspace", "e2e", "--home"]).arg(&e.home).env("DELPHI_E2E_KEY", KEY).output();
}

/// One long, scripted sitting at the full-screen console against the real daemon: a task that needs approval, the
/// decision inbox, a pin and an export, the approval mode, two window resizes, and a clean exit that gives the
/// terminal back. Each step waits for what it expects, so a regression names the step that broke.
/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: chat_line.rs `spec_146_ac_1_chat_writes_lines_only_and_never_moves_the_cursor` and `spec_146_ac_3_a_card_is_answered_inline_bound_to_its_payload`.
#[test]
fn a_scripted_session_through_the_full_screen_console_ends_with_the_terminal_given_back() {
    let m = mock(vec![reply_tool("w1", "write_file", json!({"path": "missions/m1/research/009-e2e.json", "content": "# never written"})), reply_text("Understood, nothing was written.")]);
    let e = setup(m.port);
    let Some(wrapper) = ui_launcher(e._t.path()) else {
        return;
    };
    let envs = [("DELPHI_UI", wrapper.to_str().unwrap())];
    let mut c = PtyConsole::start_env(&e.home, &["chat", "--full-screen", "--workspace", "e2e"], 36, 110, &envs);
    let raw = c.bytes.clone();
    let line = |c: &mut PtyConsole, text: &str| {
        c.type_keys(text);
        std::thread::sleep(Duration::from_millis(150));
        c.type_keys("\r");
    };
    c.wait_for("← / ? →");
    line(&mut c, "/ratify");
    c.wait_for("pending proposal");
    line(&mut c, "/ratify apply 1");
    c.wait_for("ratified ws:config.toml#access");

    // A task that needs the operator, answered from the inbox.
    line(&mut c, "@architect Draft a spec called 009-e2e");
    c.wait_for("approval needed [amber]");
    c.type_keys("\x1b[C"); // Right, with nothing typed: the next deck
    c.wait_for("1 decision");
    std::thread::sleep(Duration::from_millis(400)); // the 300 ms guard
    c.type_keys("\r"); // open the decision
    c.wait_for("NO RECOMMENDATION");
    std::thread::sleep(Duration::from_millis(400)); // the guard again, from when the detail opened
    c.type_keys("3"); // an Amber card: 1 Approve once, 2 Allow similar, 3 Reject
    c.wait_for("Nothing needs you");
    c.type_keys("\x1b");
    c.wait_for("Understood, nothing was written.");
    c.wait_for("Daedalus · ");
    // The reply streams in a block labelled "writing"; the finished one (labelled with its time) is what /pin keeps.
    let settled = Instant::now() + Duration::from_secs(20);
    while c.visible().contains("Daedalus · writing") {
        assert!(Instant::now() < settled, "the reply never finished:\n{}", c.everything());
        std::thread::sleep(Duration::from_millis(60));
    }
    assert!(!e.ws.join("local/sessions/m1/research/009-e2e.json").exists(), "the denied action never ran");

    // Arrows edit a prompt that has text and move between decks when it is empty; Shift+arrows always move a deck.
    c.type_keys("abc");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\x1b[D"); // Left, with text: the cursor moves, the deck stays
    std::thread::sleep(Duration::from_millis(300));
    let kept = c.visible();
    assert!(kept.contains("❯ abc") && kept.contains("← / ? →  ·  ○ ● ○"), "{}", kept);
    c.type_keys("\x1b[1;2D"); // Shift+Left: the left deck, the draft waits
    c.wait_for("← / ? →  ·  ● ○ ○");
    c.type_keys("\x1b[1;2C");
    c.wait_for("❯ abc");
    c.type_keys("\x05\x15"); // End, then delete to the start: an empty prompt
    std::thread::sleep(Duration::from_millis(300));
    assert!(!c.visible().contains("❯ abc"), "{}", c.visible());
    c.type_keys("\x1b[D"); // Left, now empty: the left deck
    c.wait_for("← / ? →  ·  ● ○ ○");
    c.type_keys("\x1b[C"); // and back to the chat
    std::thread::sleep(Duration::from_millis(300));
    c.expect_visible("← / ? →  ·  ○ ● ○");

    // Keep the reply, save the conversation.
    line(&mut c, "/pin");
    c.wait_for("pinned to the mission notebook");
    let notes = delphi_core::sessions::dirs(&e.ws).into_iter().map(|(_, m)| m.join("notes.md")).find(|p| p.exists()).expect("a notebook");
    assert!(std::fs::read_to_string(&notes).unwrap().contains("Understood, nothing was written."));
    line(&mut c, "/export");
    c.wait_for("exported to local/sessions/");

    // Shift+Tab goes round the approval modes and ends where it started.
    c.type_keys("\x1b[Z");
    c.wait_for("tokens  ·  accept edits");
    c.enter_auto();
    c.wait_for("tokens  ·  auto");
    c.cycle_back_to_default();
    c.wait_for("tokens  ·  default");

    // The window shrinks and grows: the screen is always exactly the window, never wider, footer on the last row.
    c.resize(24, 70);
    std::thread::sleep(Duration::from_millis(600));
    let small = c.visible();
    let rows: Vec<&str> = small.lines().collect();
    assert_eq!(rows.len(), 24, "{}", small);
    assert!(rows.iter().all(|l| l.chars().count() <= 70), "{}", small);
    assert!(rows[23].contains("← / ? →"), "the footer is on the last row after shrinking:\n{}", small);
    c.resize(36, 110);
    std::thread::sleep(Duration::from_millis(600));
    let big = c.visible();
    let rows: Vec<&str> = big.lines().collect();
    assert_eq!(rows.len(), 36, "{}", big);
    assert!(rows[35].contains("← / ? →"), "{}", big);
    assert!(!big.contains("Pending decisions"), "no leftovers from the inbox:\n{}", big);

    // Leave, and the terminal comes back: alternate screen off, cursor on, mouse and paste modes off.
    // A task may still be running here, in which case Ctrl+C asks once before leaving (`005e` §10.5).
    c.type_keys("\x03");
    std::thread::sleep(Duration::from_millis(400));
    if c.visible().contains("press Ctrl+C again to quit") {
        c.type_keys("\x03");
    }
    assert_eq!(c.wait_exit(), 0);
    std::thread::sleep(Duration::from_millis(200));
    let out = String::from_utf8_lossy(&raw.lock().unwrap()).to_string();
    let (on, off) = (out.rfind("\x1b[?1049h").expect("took over the screen"), out.rfind("\x1b[?1049l").expect("gave the screen back"));
    assert!(off > on, "the last thing was leaving the alternate screen");
    for seq in ["\x1b[?2004l", "\x1b[?1006l", "\x1b[?1000l", "\x1b[?25h"] {
        assert!(out[on..].contains(seq), "restored {:?}", seq);
    }
    let _ = Command::new(DELPHI).args(["daemon", "stop", "--workspace", "e2e", "--home"]).arg(&e.home).env("DELPHI_E2E_KEY", KEY).output();
}

/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: chat_line.rs `spec_146_ac_1_chat_writes_lines_only_and_never_moves_the_cursor` (the mouse is dropped, row 60).
#[test]
fn the_terminal_is_given_back_and_the_mouse_can_be_left_to_the_terminal() {
    let m = mock(vec![]);
    let e = setup(m.port);
    let Some(launcher) = ui_launcher(e._t.path()) else { return };
    let envs = [("DELPHI_UI", launcher.to_str().unwrap())];
    // --no-mouse: the wheel is not captured, so the terminal can select and copy text.
    let mut c = PtyConsole::start_env(&e.home, &["chat", "--full-screen", "--no-mouse", "--workspace", "e2e"], 30, 100, &envs);
    c.wait_for("← / ? →");
    let raw = |c: &PtyConsole| String::from_utf8_lossy(&c.bytes.lock().unwrap()).to_string();
    let started = raw(&c);
    assert!(started.contains("\x1b[?1049h") && started.contains("\x1b[?2004h"), "alternate screen and bracketed paste are on");
    assert_eq!(started.matches("\x1b[?1049h").count(), 1, "Term enters one alternate screen; OpenTUI paints within it");
    assert!(!started.contains("\x1b[?1000h"), "mouse reporting stays off with --no-mouse");
    // /mouse turns it on for this session, and says so.
    c.type_keys("/mouse");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.wait_for("mouse on");
    assert!(raw(&c).contains("\x1b[?1000h"));
    // Leaving puts everything back: alternate screen left, paste and mouse modes off, cursor shown.
    let bytes = c.bytes.clone();
    assert_eq!(c.ctrl_c_out(), 0);
    let end = String::from_utf8_lossy(&bytes.lock().unwrap()).to_string();
    assert_eq!(end.matches("\x1b[?1049h").count(), 1, "the renderer did not enter a second alternate screen");
    assert_eq!(end.matches("\x1b[?1049l").count(), 1, "the terminal was restored once");
    for (on, off) in [("\x1b[?2004h", "\x1b[?2004l"), ("\x1b[?1006h", "\x1b[?1006l"), ("\x1b[?1000h", "\x1b[?1000l"), ("\x1b[?1049h", "\x1b[?1049l")] {
        let started = end.rfind(on).expect("mode was enabled");
        let restored = end.rfind(off).expect("mode was restored");
        assert!(restored > started, "missing {:?} after {:?}", off, on);
    }
    assert!(end.rfind("\x1b[?25h").is_some(), "cursor was not shown on exit");
    let _ = Command::new(DELPHI).args(["daemon", "stop", "--workspace", "e2e", "--home"]).arg(&e.home).env("DELPHI_E2E_KEY", KEY).output();
}

/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: chat_line.rs `spec_146_ac_8_chat_reattaches_after_a_daemon_restart`.
#[test]
fn the_console_survives_a_daemon_restart_and_picks_up_where_it_was() {
    let m = mock(vec![reply_text("First answer."), reply_text("Second answer, after the restart.")]);
    let e = setup(m.port);
    let Some(launcher) = ui_launcher(e._t.path()) else { return };
    let envs = [("DELPHI_UI", launcher.to_str().unwrap())];
    let mut c = PtyConsole::start_env(&e.home, &["chat", "--full-screen", "--workspace", "e2e"], 30, 100, &envs);
    c.wait_for("← / ? →");
    for line in ["/ratify", "/ratify apply 1"] {
        c.type_keys(line);
        std::thread::sleep(Duration::from_millis(150));
        c.type_keys("\r");
        c.wait_for(if line == "/ratify" { "pending proposal" } else { "ratified ws:config.toml#access" });
    }
    c.type_keys("One");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.wait_for("First answer.");
    c.wait_for("Athena · ");
    c.wait_until_not_writing(); // the finished reply is in the log; the streaming copy is not
    // The daemon is stopped and started again behind the console's back.
    // (the CLI asks for a terminal, as the console does, so it runs in one)
    let restart = PtyConsole::start_env(&e.home, &["daemon", "restart", "--workspace", "e2e"], 10, 80, &[]);
    assert_eq!(restart.wait_exit(), 0);
    c.wait_for("the daemon connection closed");
    c.wait_for("reconnected to the daemon");
    // A restart ends the session (`specs/030`): the console comes back to an empty screen, and the next message works.
    let deadline = Instant::now() + Duration::from_secs(10);
    while c.visible().contains("First answer.") {
        assert!(Instant::now() < deadline, "the old session is still on the screen:\n{}", c.visible());
        std::thread::sleep(Duration::from_millis(60));
    }
    c.type_keys("Two");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    c.wait_for("Second answer, after the restart.");
    assert_eq!(c.ctrl_c_out(), 0);
    let _ = Command::new(DELPHI).args(["daemon", "stop", "--workspace", "e2e", "--home"]).arg(&e.home).env("DELPHI_E2E_KEY", KEY).output();
}

#[test]
fn the_daemon_reports_the_release_of_the_program_that_started_it() {
    let m = mock(vec![]);
    let e = setup(m.port);
    let start = PtyConsole::start_env(&e.home, &["daemon", "restart", "--workspace", "e2e"], 10, 120, &[]);
    assert_eq!(start.wait_exit(), 0);
    let status = PtyConsole::start_env(&e.home, &["daemon", "status", "--workspace", "e2e"], 10, 160, &[]);
    status.wait_for(&format!("running · delphi {} ·", env!("CARGO_PKG_VERSION")));
    assert!(!status.visible().contains("this program is"), "{}", status.visible());
    assert_eq!(status.wait_exit(), 0);
    let _ = Command::new(DELPHI).args(["daemon", "stop", "--workspace", "e2e", "--home"]).arg(&e.home).env("DELPHI_E2E_KEY", KEY).output();
    let stop = PtyConsole::start_env(&e.home, &["daemon", "stop", "--workspace", "e2e"], 10, 80, &[]);
    assert_eq!(stop.wait_exit(), 0);
}

// ── delphi run: no terminal, a summary and an exit code ─────────────────────

/// Ratify the endpoints through a short console session, then stop that daemon so `delphi run` starts its own
/// (a script has no terminal, so it can only use a daemon it spawned).
fn ratify_and_stop(e: &Env) {
    ratify_at_a_terminal(&e.home);
}

/// Run `delphi run` with no stdin and no terminal; returns (exit code, stdout, stderr).
fn delphi_run(e: &Env, args: &[&str]) -> (i32, String, String) {
    let o = Command::new(DELPHI).arg("run").args(args).args(["--workspace", "e2e", "--home", e.home.to_str().unwrap()]).env("DELPHI_E2E_KEY", KEY).stdin(Stdio::null()).output().unwrap();
    (o.status.code().unwrap_or(-1), String::from_utf8_lossy(&o.stdout).to_string(), String::from_utf8_lossy(&o.stderr).to_string())
}

fn summary_of(stdout: &str) -> Value {
    let line = stdout.lines().rev().find(|l| l.contains("\"run.summary\"")).unwrap_or_else(|| panic!("no summary in:\n{}", stdout));
    serde_json::from_str(line).unwrap()
}

#[test]
fn delphi_run_answers_a_task_with_no_terminal_and_reports_a_summary() {
    let m = mock(vec![reply_tool("toolu_1", "read_file", json!({"path": "@project/proj/src/lib.rs"})), reply_text("The file defines `needle`, which returns 42.")]);
    let e = setup(m.port);
    ratify_and_stop(&e);
    let (code, out, err) = delphi_run(&e, &["What does @project/proj/src/lib.rs define?", "--json", "--timeout", "90s"]);
    assert_eq!(code, 0, "stdout:\n{}\nstderr:\n{}", out, err);
    let s = summary_of(&out);
    assert_eq!((s["outcome"].as_str(), s["exit_code"].as_i64()), (Some("completed"), Some(0)));
    assert!(s["text"].as_str().unwrap().contains("needle"), "{}", s);
    assert_eq!(s["cards"]["total"], 0);
    assert!(s["usage"]["rows"].as_array().map(|r| !r.is_empty()).unwrap_or(false), "the cost is in the summary: {}", s["usage"]);
    assert!(!out.contains(KEY) && !err.contains(KEY), "the credential never reaches the output");
    assert_eq!(m.seen.lock().unwrap().len(), 2);
    let (code2, ..) = delphi_run(&e, &["--task", "", "--json"]);
    assert_eq!(code2, 4, "an empty task is refused before any daemon is touched");
}

#[test]
fn delphi_run_denies_a_card_by_default_and_reports_it_and_a_policy_can_allow_amber() {
    let write = || reply_tool("w1", "write_file", json!({"path": "missions/m1/research/009-e2e.json", "content": "# E2E spec\nbody"}));
    // Run 1: --on-card deny (the default). The model is told no; nothing is written.
    let m = mock(vec![write(), reply_text("I could not write the spec.")]);
    let e = setup(m.port);
    ratify_and_stop(&e);
    let (code, out, err) = delphi_run(&e, &["@architect Draft a spec called 009-e2e", "--json", "--timeout", "90s"]);
    assert_eq!(code, 0, "stdout:\n{}\nstderr:\n{}", out, err);
    let s = summary_of(&out);
    assert_eq!((s["cards"]["total"].as_u64(), s["cards"]["denied"].as_u64()), (Some(1), Some(1)), "{}", s);
    assert_eq!(s["cards"]["list"][0]["tool"], "write_file");
    assert!(!e.ws.join("local/sessions/m1/research/009-e2e.json").exists(), "a denied card writes nothing");
}

#[test]
fn delphi_run_with_a_policy_allows_exactly_the_amber_tool_it_names() {
    let write = || reply_tool("w1", "write_file", json!({"path": "missions/m1/research/009-e2e.json", "content": "# E2E spec\nbody"}));
    let m = mock(vec![write(), reply_text("Drafted missions/m1/research/009-e2e.json.")]);
    let e = setup(m.port);
    ratify_and_stop(&e);
    let policy = e._t.path().join("policy.toml");
    std::fs::write(&policy, "[[allow]]\ntool = \"write_file\"\npattern = \"write_file missions/m1/research/*\"\n").unwrap();
    let (code, out, err) = delphi_run(&e, &["@architect Draft a spec called 009-e2e", "--json", "--timeout", "90s", "--on-card", &format!("policy:{}", policy.display())]);
    assert_eq!(code, 0, "stdout:\n{}\nstderr:\n{}", out, err);
    let s = summary_of(&out);
    assert_eq!((s["cards"]["allowed"].as_u64(), s["cards"]["denied"].as_u64()), (Some(1), Some(0)), "{}", s);
    assert!(e.ws.join("local/sessions/m1/research/009-e2e.json").exists(), "the allowed card ran");
}

#[test]
fn delphi_run_refuses_a_policy_that_tries_to_allow_a_merge_before_touching_anything() {
    let m = mock(vec![]);
    let e = setup(m.port);
    let policy = e._t.path().join("bad.toml");
    std::fs::write(&policy, "[[allow]]\ntool = \"merge\"\n").unwrap();
    let (code, out, err) = delphi_run(&e, &["anything", "--on-card", &format!("policy:{}", policy.display())]);
    assert_eq!(code, 4, "{}{}", out, err);
    assert!(err.contains("no policy can allow it"), "{}", err);
    assert_eq!(m.seen.lock().unwrap().len(), 0);
}

// ── delphi relay: a card by email and an approval by reply ──────────────────

/// A just-enough SMTP server that records every message it is given.
fn fake_smtp(received: Arc<Mutex<Vec<String>>>) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let received = received.clone();
            std::thread::spawn(move || {
                let mut w = s.try_clone().unwrap();
                let mut r = BufReader::new(s);
                let _ = w.write_all(b"220 fake ESMTP\r\n");
                let (mut line, mut data, mut in_data) = (String::new(), String::new(), false);
                while {
                    line.clear();
                    r.read_line(&mut line).unwrap_or(0) > 0
                } {
                    if in_data {
                        if line == ".\r\n" {
                            in_data = false;
                            received.lock().unwrap().push(std::mem::take(&mut data));
                            let _ = w.write_all(b"250 queued\r\n");
                        } else {
                            data.push_str(&line);
                        }
                        continue;
                    }
                    let up = line.to_uppercase();
                    let reply: &[u8] = if up.starts_with("EHLO") || up.starts_with("HELO") {
                        b"250-fake\r\n250 AUTH PLAIN LOGIN\r\n"
                    } else if up.starts_with("AUTH") {
                        b"235 ok\r\n"
                    } else if up.starts_with("DATA") {
                        in_data = true;
                        b"354 go\r\n"
                    } else if up.starts_with("QUIT") {
                        let _ = w.write_all(b"221 bye\r\n");
                        return;
                    } else {
                        b"250 ok\r\n"
                    };
                    let _ = w.write_all(reply);
                }
            });
        }
    });
    port
}

/// A just-enough IMAP server over a shared inbox of `(raw message, seen)`.
type Inbox = Arc<Mutex<Vec<(Vec<u8>, bool)>>>;

fn fake_imap(inbox: Inbox) -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for s in l.incoming().flatten() {
            let inbox = inbox.clone();
            std::thread::spawn(move || {
                let mut w = s.try_clone().unwrap();
                let mut r = BufReader::new(s);
                let _ = w.write_all(b"* OK fake IMAP ready\r\n");
                let mut line = String::new();
                while {
                    line.clear();
                    r.read_line(&mut line).unwrap_or(0) > 0
                } {
                    let mut parts = line.trim_end().splitn(3, ' ');
                    let (tag, cmd, rest) = (parts.next().unwrap_or(""), parts.next().unwrap_or("").to_uppercase(), parts.next().unwrap_or(""));
                    let ids = |set: &str| -> Vec<usize> { set.split(',').filter_map(|x| x.trim().parse().ok()).collect() };
                    match cmd.as_str() {
                        "LOGIN" => {
                            let _ = w.write_all(format!("{} OK logged in\r\n", tag).as_bytes());
                        }
                        "SELECT" => {
                            let n = inbox.lock().unwrap().len();
                            let _ = w.write_all(format!("* {} EXISTS\r\n* 0 RECENT\r\n* FLAGS (\\Seen)\r\n{} OK [READ-WRITE] done\r\n", n, tag).as_bytes());
                        }
                        "SEARCH" => {
                            let list = inbox.lock().unwrap().iter().enumerate().filter(|(_, (_, seen))| !seen).map(|(i, _)| (i + 1).to_string()).collect::<Vec<_>>().join(" ");
                            let _ = w.write_all(format!("* SEARCH {}\r\n{} OK done\r\n", list, tag).as_bytes());
                        }
                        "FETCH" => {
                            let (set, what) = rest.split_once(' ').unwrap_or((rest, ""));
                            for i in ids(set) {
                                let m = inbox.lock().unwrap()[i - 1].0.clone();
                                if what.contains("RFC822.SIZE") {
                                    let _ = w.write_all(format!("* {} FETCH (RFC822.SIZE {})\r\n", i, m.len()).as_bytes());
                                } else {
                                    let _ = w.write_all(format!("* {} FETCH (BODY[] {{{}}}\r\n", i, m.len()).as_bytes());
                                    let _ = w.write_all(&m);
                                    let _ = w.write_all(b")\r\n");
                                }
                            }
                            let _ = w.write_all(format!("{} OK done\r\n", tag).as_bytes());
                        }
                        "STORE" => {
                            let (set, _) = rest.split_once(' ').unwrap_or((rest, ""));
                            for i in ids(set) {
                                inbox.lock().unwrap()[i - 1].1 = true;
                            }
                            let _ = w.write_all(format!("{} OK stored\r\n", tag).as_bytes());
                        }
                        "LOGOUT" => {
                            let _ = w.write_all(format!("* BYE\r\n{} OK bye\r\n", tag).as_bytes());
                            return;
                        }
                        _ => {
                            let _ = w.write_all(format!("{} BAD unknown\r\n", tag).as_bytes());
                        }
                    }
                }
            });
        }
    });
    port
}

fn relay_block(smtp: u16, imap: u16) -> String {
    format!(
        r#"
[relay]
channel = "email"
poll_secs = 5
[relay.email]
mailbox = "delphi.relay@example.net"
operator = "me@example.com"
imap_host = "127.0.0.1"
imap_port = {imap}
smtp_host = "127.0.0.1"
smtp_port = {smtp}
tls = "none"
credential = "env:DELPHI_E2E_MAIL_PW"
authserv_id = "mx.example.net"
"#
    )
}

fn reply_mail(token: &str, id: &str, auth: &str) -> Vec<u8> {
    format!("From: Me <me@example.com>\r\nTo: delphi.relay@example.net\r\nSubject: Re: card\r\nMessage-ID: <{}@example.com>\r\nAuthentication-Results: {}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nAPPROVE {}\r\n\r\nOn Mon, Delphi wrote:\r\n> stuff\r\n", id, auth, token).into_bytes()
}

#[test]
fn a_card_goes_out_by_email_a_forged_reply_is_ignored_and_the_real_one_approves_it() {
    let sent = Arc::new(Mutex::new(Vec::<String>::new()));
    let inbox: Inbox = Arc::new(Mutex::new(Vec::new()));
    let (smtp, imap) = (fake_smtp(sent.clone()), fake_imap(inbox.clone()));
    let m = mock(vec![reply_tool("w1", "write_file", json!({"path": "missions/m1/research/009-relay.json", "content": "# Relay\nbody"})), reply_text("Drafted missions/m1/research/009-relay.json.")]);
    let e = setup(m.port);
    let cfg = std::fs::read_to_string(e.ws.join("config.toml")).unwrap();
    std::fs::write(e.ws.join("config.toml"), format!("{}{}", cfg, relay_block(smtp, imap))).unwrap();
    ratify_and_stop(&e);

    // A headless run raises the card and leaves it for the operator.
    let run = Command::new(DELPHI)
        .args(["run", "@architect Draft a spec called 009-relay", "--on-card", "relay", "--json", "--timeout", "120s", "--workspace", "e2e", "--home", e.home.to_str().unwrap()])
        .env("DELPHI_E2E_KEY", KEY)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    // The relay runs in a terminal, as it must (the daemon gives a relay token only to a peer with one).
    let mut relay = PtyConsole::start_env(&e.home, &["relay", "--workspace", "e2e"], 24, 120, &[("DELPHI_E2E_MAIL_PW", "app-password")]);
    relay.wait_for("delphi relay: ready");

    // The card arrives by email, with a token and no secret payload.
    let deadline = Instant::now() + Duration::from_secs(40);
    let card_mail = loop {
        if let Some(m) = sent.lock().unwrap().iter().find(|m| m.contains("[delphi:ap_")).cloned() {
            break m;
        }
        assert!(Instant::now() < deadline, "no card email arrived; relay shows:\n{}", relay.everything());
        std::thread::sleep(Duration::from_millis(100));
    };
    assert!(card_mail.contains("To: me@example.com") && card_mail.contains("write missions/m1/research/009-relay.json") && card_mail.contains("Auto-Submitted: auto-generated"), "{}", card_mail);
    assert!(!card_mail.contains("# Relay"), "the file's content stays home by default");
    let token = card_mail.split("APPROVE ").nth(1).unwrap().chars().take(32).collect::<String>();
    assert_eq!(token.len(), 32);

    // A forgery: the right address, the right token, but the provider says the sender did not authenticate.
    inbox.lock().unwrap().push((reply_mail(&token, "forged", "mx.example.net; dmarc=fail; spf=fail"), false));
    // The operator's real reply.
    inbox.lock().unwrap().push((reply_mail(&token, "real", "mx.example.net; dkim=pass header.d=example.com; dmarc=pass"), false));

    let out = run.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    assert_eq!(out.status.code(), Some(0), "stdout:\n{}\nstderr:\n{}\nrelay:\n{}", stdout, String::from_utf8_lossy(&out.stderr), relay.everything());
    let s = summary_of(&stdout);
    assert_eq!((s["cards"]["allowed"].as_u64(), s["cards"]["left"].as_u64()), (Some(1), Some(0)), "{}", s);
    assert!(s["cards"]["list"][0]["reason"].as_str().unwrap().contains("relay:email:me@example.com"), "the log names the channel and sender: {}", s);
    assert!(e.ws.join("local/sessions/m1/research/009-relay.json").exists(), "the emailed approval ran the write");

    // The forgery was ignored (the operator was told once that a message claiming to be them failed authentication),
    // and the real reply used the code; both were marked read. Had the forgery been accepted, the real reply would
    // have found a used code and the notice would not exist.
    assert!(inbox.lock().unwrap().iter().all(|(_, seen)| *seen));
    let sent_now = sent.lock().unwrap().clone();
    assert_eq!(sent_now.iter().filter(|m| m.contains("failed authentication")).count(), 1, "{:#?}", sent_now);
    assert!(!sent_now.iter().any(|m| m.contains("that code is not valid")), "the real reply found its code unused: the forgery did not take it");
    let _ = relay.child.kill();
}

#[test]
fn an_unratified_relay_block_is_ignored_so_a_local_edit_cannot_add_an_approver() {
    let m = mock(vec![]);
    let e = setup(m.port);
    let cfg = std::fs::read_to_string(e.ws.join("config.toml")).unwrap();
    std::fs::write(e.ws.join("config.toml"), format!("{}{}", cfg, relay_block(1, 1))).unwrap();
    // Nothing is ratified: the relay must refuse to start rather than trust the edited file.
    let o = Command::new(DELPHI).args(["relay", "check", "--workspace", "e2e", "--home", e.home.to_str().unwrap()]).env("DELPHI_E2E_MAIL_PW", "x").stdin(Stdio::null()).output().unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", String::from_utf8_lossy(&o.stderr));
    let err = String::from_utf8_lossy(&o.stderr).to_string();
    assert!(err.contains("no [relay] table in the ratified config"), "{}", err);
}

// ── delphi hooks: an observe hook runs when a task completes ────────────────

fn hooks_block(log: &Path) -> String {
    format!(
        r#"
[[hooks.observe]]
name = "log-done"
events = ["task.completed"]
command = ["/bin/sh", "-c", "cat >> {log}; echo >> {log}"]
"#,
        log = log.display()
    )
}

#[test]
fn an_observe_hook_runs_when_a_task_completes_and_only_for_the_events_it_asked_for() {
    let m = mock(vec![reply_text("Hello there.")]);
    let e = setup(m.port);
    let log = e._t.path().join("hook.log");
    let cfg = std::fs::read_to_string(e.ws.join("config.toml")).unwrap();
    std::fs::write(e.ws.join("config.toml"), format!("{}{}", cfg, hooks_block(&log))).unwrap();

    // A console keeps the daemon alive; the hooks process attaches to it from a terminal of its own.
    ratify_at_a_terminal(&e.home);
    let mut s = Session::start(&e.home, &["chat", "--workspace", "e2e"]);
    s.wait_for("/help for commands");
    let hooks = PtyConsole::start(&e.home, &["hooks", "--workspace", "e2e"], 24, 120);
    hooks.wait_for("delphi hooks: ready (1 hook(s): log-done)");
    std::thread::sleep(Duration::from_millis(500));

    s.send("Say hello");
    s.wait_for("✓ t_0001 done");
    let deadline = Instant::now() + Duration::from_secs(20);
    let seen = loop {
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        if text.contains("task.completed") {
            break text;
        }
        assert!(Instant::now() < deadline, "the hook never ran; hooks shows:\n{}", hooks.everything());
        std::thread::sleep(Duration::from_millis(100));
    };
    let line = seen.lines().find(|l| l.contains("task.completed")).unwrap();
    let ev: Value = serde_json::from_str(line).unwrap();
    assert_eq!((ev["type"].as_str(), ev["task_id"].as_str(), ev["payload"]["status"].as_str()), (Some("task.completed"), Some("t_0001"), Some("done")));
    assert_eq!(seen.matches("task.completed").count(), 1, "one completion, one run; other events did not trigger it:\n{}", seen);
    let (code, out) = s.finish();
    assert_eq!(code, 0, "{}", out);
    kill_daemon(pid_in(&out));
}

#[test]
fn hooks_that_are_not_ratified_do_not_run_and_the_command_says_so() {
    let m = mock(vec![]);
    let e = setup(m.port);
    let log = e._t.path().join("hook.log");
    let cfg = std::fs::read_to_string(e.ws.join("config.toml")).unwrap();
    std::fs::write(e.ws.join("config.toml"), format!("{}{}", cfg, hooks_block(&log))).unwrap();
    let o = Command::new(DELPHI).args(["hooks", "--workspace", "e2e", "--home", e.home.to_str().unwrap()]).stdin(Stdio::null()).output().unwrap();
    assert_eq!(o.status.code(), Some(2), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stderr).contains("no observe hooks in the ratified [hooks] config"), "an edit to the file alone adds no hook: {}", String::from_utf8_lossy(&o.stderr));
    assert!(!log.exists());
}

/// Sessions (`specs/030`) through a real daemon and the real console: a follow-up is told the conversation so far, `/context`
/// says so, `/new` empties the screen and the context (leaving a line about the session before), and `/export all` covers both.
/// Spec 146 §2.5: R1 deletes this test with the console it drives. Replaced by: chat_line.rs `spec_146_ac_7_new_session_after_the_ack` and `spec_146_ac_7_context_report`; `/export all` is the app's (138b P4a, row 36).
#[test]
fn a_new_session_clears_the_screen_and_the_context_and_export_all_covers_both_sessions() {
    let m = mock(vec![reply_text("Reply one."), reply_text("Reply two."), reply_text("Reply three.")]);
    let e = setup(m.port);
    let Some(launcher) = ui_launcher(e._t.path()) else { return };
    let envs = [("DELPHI_UI", launcher.to_str().unwrap())];
    let mut c = PtyConsole::start_env(&e.home, &["chat", "--full-screen", "--workspace", "e2e"], 40, 120, &envs);
    c.wait_for("← / ? →");
    for line in ["/ratify", "/ratify apply 1"] {
        c.type_keys(line);
        std::thread::sleep(Duration::from_millis(150));
        c.type_keys("\r");
        c.wait_for(if line == "/ratify" { "pending proposal" } else { "ratified ws:config.toml#access" });
    }
    let say = |c: &mut PtyConsole, text: &str| {
        c.type_keys(text);
        std::thread::sleep(Duration::from_millis(150));
        c.type_keys("\r");
    };
    say(&mut c, "list two queue options");
    c.wait_for("Reply one.");
    c.wait_until_not_writing();
    say(&mut c, "do the second one");
    c.wait_for("Reply two.");
    c.wait_until_not_writing();
    {
        let seen = m.seen.lock().unwrap();
        assert_eq!(seen.len(), 2, "two model calls so far");
        assert!(!seen[0].body.to_string().contains("Conversation so far"), "the first task has nothing to be told");
        let second = seen[1].body.to_string();
        assert!(second.contains("Conversation so far") && second.contains("list two queue options") && second.contains("Reply one."), "the follow-up is told the session: {}", second);
    }
    say(&mut c, "/context");
    c.wait_for("the next task is told");
    c.expect_visible("4 messages");

    // /clear is /new: the screen empties and the footer names the new session.
    say(&mut c, "/clear");
    let deadline = Instant::now() + Duration::from_secs(10);
    while c.visible().contains("Reply one.") {
        assert!(Instant::now() < deadline, "the old session is still on the screen:\n{}", c.visible());
        std::thread::sleep(Duration::from_millis(60));
    }
    c.expect_visible("session 1 · 0 asks");
    say(&mut c, "what were we doing?");
    c.wait_for("Reply three.");
    c.wait_until_not_writing();
    {
        let seen = m.seen.lock().unwrap();
        assert_eq!(seen.len(), 3);
        let third = seen[2].body.to_string();
        assert!(!third.contains("Reply one.") && !third.contains("Reply two."), "the new session does not carry the old conversation: {}", third);
        assert!(third.contains("Earlier session") && third.contains("list two queue options"), "but it is told in a line what the last one was about: {}", third);
    }
    let central = std::fs::read_to_string(e.home.join("sessions.jsonl")).expect("the ended session left a digest in the central log");
    assert_eq!(central.lines().count(), 1, "{}", central);
    assert!(central.contains("\"ended_by\":\"new\"") && central.contains("list two queue options"), "{}", central);

    say(&mut c, "/export all");
    c.wait_for("exported to");
    let dir = delphi_core::sessions::dirs(&e.ws).into_iter().next().unwrap().1.join("exports");
    let file = std::fs::read_dir(&dir).unwrap().filter_map(|f| f.ok()).map(|f| f.path()).find(|p| p.file_name().unwrap().to_string_lossy().starts_with("mission-")).expect("the export file");
    let md = std::fs::read_to_string(file).unwrap();
    assert!(md.contains("## session 1 ·") && md.contains("list two queue options") && md.contains("what were we doing?") && md.contains("Reply two."), "{}", md);
    assert_eq!(c.ctrl_c_out(), 0);
    let _ = Command::new(DELPHI).args(["daemon", "stop", "--workspace", "e2e", "--home"]).arg(&e.home).env("DELPHI_E2E_KEY", KEY).output();
}

/// A live check of the conversation context (`specs/030`) against a real local model: `cargo test -p delphi --test e2e
/// live_ -- --ignored --nocapture`. It needs Ollama at localhost:11434 with `ornith-1.5:9b` (or `DELPHI_LIVE_MODEL`).
/// Nothing leaves the machine. It prints the screens; whether the model resolved "that one" is for a person to read.
#[test]
#[ignore = "needs a local Ollama model"]
fn live_a_follow_up_resolves_against_the_session_and_a_new_session_does_not() {
    let model = std::env::var("DELPHI_LIVE_MODEL").unwrap_or_else(|_| "ornith-1.5:9b".into());
    ensure_daemon_binary();
    let t = tempfile::Builder::new().prefix("dl").tempdir_in("/tmp").unwrap();
    let home = t.path().join("h");
    let proj = t.path().join("proj");
    std::fs::create_dir_all(proj.join("src")).unwrap();
    std::fs::write(proj.join("src/lib.rs"), "pub fn needle() -> u32 { 42 }\n").unwrap();
    for args in [vec!["init", "-q"], vec!["add", "."]] {
        assert!(Command::new("git").arg("-C").arg(&proj).args(&args).stdout(Stdio::null()).status().unwrap().success());
    }
    assert!(Command::new("git").arg("-C").arg(&proj).args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "commit", "-qm", "base"]).stdout(Stdio::null()).status().unwrap().success());
    run(&["init", "--non-interactive", "--home", home.to_str().unwrap(), "--workspace", "e2e", "--project", proj.to_str().unwrap()]);
    let ws = home.join("workspaces/e2e");
    let config = format!(
        r#"
[workspace]
name = "e2e"
projects = ["{proj}"]
[theme]
name = "greek"

[agents]
interactive = ["orchestrator", "architect", "builder", "writer", "strategist", "red-team", "scout", "messenger", "investigator", "validator"]
fleet = "all"
[[endpoints]]
id = "ollama"
family = "local"
path = "gateway-compat"
base_url = "http://localhost:11434"
credential = "none"
cost_model = "local"
models = {{ fast = "{m}", workhorse = "{m}", frontier = "{m}" }}
[models.catalog."{m}"]
max_output_tokens = 2048
[access]
order = {{ local = ["ollama"] }}
allowed_endpoints = ["ollama"]
role_family = {{ orchestrator = "local", architect = "local", builder = "local", red-team = "local", strategist = "local" }}
"#,
        proj = proj.display(),
        m = model
    );
    std::fs::write(ws.join("config.toml"), config).unwrap();
    let _reap = common::DaemonReaper::new(&home);
    let Some(launcher) = ui_launcher(t.path()) else { panic!("the UI launcher is needed (ui/node_modules)") };
    let envs = [("DELPHI_UI", launcher.to_str().unwrap())];
    let mut c = PtyConsole::start_env(&home, &["chat", "--full-screen", "--workspace", "e2e"], 40, 120, &envs);
    c.wait_for("← / ? →");
    for line in ["/ratify", "/ratify apply 1"] {
        c.type_keys(line);
        std::thread::sleep(Duration::from_millis(150));
        c.type_keys("\r");
        c.wait_for(if line == "/ratify" { "pending proposal" } else { "ratified ws:config.toml#access" });
    }
    // A reply is done when `n` reply labels are on the screen and nothing is still being written. A task that stopped says why.
    let wait_reply = |c: &mut PtyConsole, n: usize| {
        let deadline = Instant::now() + Duration::from_secs(900);
        loop {
            if c.visible().contains("Stopped:") {
                c.type_keys("/models");
                std::thread::sleep(Duration::from_millis(150));
                c.type_keys("\r");
                std::thread::sleep(Duration::from_secs(2));
                let mut log = String::new();
                let mut stack = delphi_core::sessions::roots(&ws).to_vec();
                while let Some(d) = stack.pop() {
                    for f in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                        let path = f.path();
                        if path.is_dir() { stack.push(path); continue; }
                        if let Ok(text) = std::fs::read_to_string(&path) {
                            log.push_str(&format!("[{}]\n", path.display()));
                            for l in text.lines().filter(|l| !l.contains("agent.usage")) { log.push_str(&l.chars().take(300).collect::<String>()); log.push('\n'); }
                        }
                    }
                }
                panic!("the task stopped:\n{}\n--- events ---\n{}", c.visible(), log);
            }
            if c.visible().matches("Athena · ").count() >= n && !c.visible().contains("· writing") {
                std::thread::sleep(Duration::from_secs(1));
                return;
            }
            assert!(Instant::now() < deadline, "no reply {} in 900 s:\n{}", n, c.visible());
            std::thread::sleep(Duration::from_millis(250));
        }
    };
    let say = |c: &mut PtyConsole, text: &str| {
        c.type_keys(text);
        std::thread::sleep(Duration::from_millis(150));
        c.type_keys("\r");
    };
    say(&mut c, "Name two programming languages at random, in one short sentence.");
    wait_reply(&mut c, 1);
    say(&mut c, "Which of those two did you name first? Answer with the one word.");
    wait_reply(&mut c, 2);
    println!("=== ONE SESSION: the follow-up should name a language from the first reply ===\n{}", c.visible());
    say(&mut c, "/context full");
    c.wait_for("the next task is told");
    println!("=== /context full ===\n{}", c.visible());
    say(&mut c, "/new");
    std::thread::sleep(Duration::from_secs(2));
    say(&mut c, "Which of those two did you name first? Answer with the one word.");
    wait_reply(&mut c, 1);
    println!("=== AFTER /new: the same question has nothing to refer to ===\n{}", c.visible());
    let central = std::fs::read_to_string(home.join("sessions.jsonl")).unwrap_or_default();
    println!("=== central log ===\n{}", central);
    assert_eq!(c.ctrl_c_out(), 0);
}

/// A live check of failover (`specs/035`): the primary ("Claude", a mock) reports it is out of credit, and the work goes to a real
/// local model: `cargo test -p delphi --test e2e live_claude -- --ignored --nocapture` with Ollama running (`DELPHI_LIVE_MODEL`, default
/// `gemma4:latest`). The stand-in is a reduced model, so the operator is asked first (the default `on_weaker = "ask"`).
#[test]
#[ignore = "needs a local Ollama model"]
fn live_claude_runs_out_and_the_task_finishes_on_a_local_model_after_the_operator_agrees() {
    let model = std::env::var("DELPHI_LIVE_MODEL").unwrap_or_else(|_| "gemma4:latest".into());
    let m = mock(vec!["HTTP402".into()]);
    let e = setup(m.port);
    let config = format!(
        "{}\n[[endpoints]]\nid = \"ollama\"\nfamily = \"local\"\npath = \"gateway-compat\"\nbase_url = \"http://localhost:11434\"\ncredential = \"none\"\ncost_model = \"local\"\nmodels = {{ fast = \"{m}\", workhorse = \"{m}\", frontier = \"{m}\" }}\n[models.catalog.\"{m}\"]\nmax_output_tokens = 2048\n",
        std::fs::read_to_string(e.ws.join("config.toml")).unwrap().replace("order = { claude = [\"mock\"] }", "order = { claude = [\"mock\"], local = [\"ollama\"] }\nfailover = [\"local\"]").replace("allowed_endpoints = [\"mock\"]", "allowed_endpoints = [\"mock\", \"ollama\"]"),
        m = model
    );
    std::fs::write(e.ws.join("config.toml"), config).unwrap();
    let Some(launcher) = ui_launcher(e._t.path()) else { panic!("the UI launcher is needed (ui/node_modules)") };
    let envs = [("DELPHI_UI", launcher.to_str().unwrap())];
    let mut c = PtyConsole::start_env(&e.home, &["chat", "--full-screen", "--workspace", "e2e"], 40, 130, &envs);
    c.wait_for("← / ? →");
    for line in ["/ratify", "/ratify apply 1"] {
        c.type_keys(line);
        std::thread::sleep(Duration::from_millis(150));
        c.type_keys("\r");
        c.wait_for(if line == "/ratify" { "pending proposal" } else { "ratified ws:config.toml#access" });
    }
    c.type_keys("Name two programming languages at random, in one short sentence.");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    // The weaker model writes the save-point first, silently (two short summaries from the real local model), and only then is the
    // operator asked: that takes minutes, not seconds.
    let card_deadline = Instant::now() + Duration::from_secs(900);
    while !c.visible().contains("approval needed") {
        assert!(!c.visible().contains("Stopped:"), "the task stopped before asking:\n{}", c.visible());
        assert!(Instant::now() < card_deadline, "no card in 900 s:\n{}", c.visible());
        std::thread::sleep(Duration::from_millis(500));
    }
    c.expect_visible("saved for resumption");
    c.expect_visible("less sure with tools");
    let checkpoints = delphi_core::sessions::dirs(&e.ws).into_iter().next().unwrap().1.join("checkpoints");
    let note = std::fs::read_dir(&checkpoints).expect("a save-point exists before the answer").filter_map(|f| f.ok()).map(|f| std::fs::read_to_string(f.path()).unwrap()).next().expect("one save-point");
    println!("=== THE SAVE-POINT, written by the local model before the card ===\n{}", note);
    assert!(note.contains("Save-point for") && note.contains("billing error") && note.contains("ollama/"), "{}", note);
    println!("=== THE CARD: Claude is out; the stand-in is local and reduced, so the operator is asked ===\n{}", c.visible());
    assert!(c.visible().contains("ollama/gemma4") || c.visible().contains("ollama/"), "the stand-in is the local model, not a lesser model on the account that is out:\n{}", c.visible());
    assert!(!c.visible().contains("mock/sonnet-t") && !c.visible().contains("mock/haiku-t"), "{}", c.visible());
    std::thread::sleep(Duration::from_millis(800)); // the console refuses an answer in a card's first 300 ms, so a stray key cannot approve it
    c.type_keys("/y");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    let deadline = Instant::now() + Duration::from_secs(900);
    loop {
        let v = c.visible();
        if v.contains("Athena · ") && v.contains("continuing on") && !v.contains("· writing") {
            break;
        }
        assert!(!v.contains("Stopped:"), "the task stopped:\n{}", v);
        assert!(Instant::now() < deadline, "no reply in 900 s:\n{}", v);
        std::thread::sleep(Duration::from_millis(500));
    }
    println!("=== AFTER: the task finished on the local model ===\n{}", c.visible());
    assert!(!m.seen.lock().unwrap().is_empty(), "the primary was tried first");
    assert_eq!(c.ctrl_c_out(), 0);
}

/// A live check of settings by prompt (`specs/035` D-17, D-18) against a real local model: the operator asks in their own words, the model
/// has to call `change_setting` with a quote that is really in the message, and the chat says what changed. `cargo test -p delphi --test e2e
/// live_a_prompt -- --ignored --nocapture`; needs Ollama (`DELPHI_LIVE_MODEL`, default `gemma4:latest`). Nothing leaves the machine. Whether a
/// small model manages the tool call is exactly what this finds out, so it prints the screen either way.
#[test]
#[ignore = "needs a local Ollama model"]
fn live_a_prompt_changes_a_setting_and_the_reply_says_what_changed() {
    let model = std::env::var("DELPHI_LIVE_MODEL").unwrap_or_else(|_| "gemma4:latest".into());
    ensure_daemon_binary();
    let t = tempfile::Builder::new().prefix("dl").tempdir_in("/tmp").unwrap();
    let home = t.path().join("h");
    let proj = t.path().join("proj");
    std::fs::create_dir_all(proj.join("src")).unwrap();
    std::fs::write(proj.join("src/lib.rs"), "pub fn needle() -> u32 { 42 }\n").unwrap();
    for args in [vec!["init", "-q"], vec!["add", "."]] {
        assert!(Command::new("git").arg("-C").arg(&proj).args(&args).stdout(Stdio::null()).status().unwrap().success());
    }
    assert!(Command::new("git").arg("-C").arg(&proj).args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "commit", "-qm", "base"]).stdout(Stdio::null()).status().unwrap().success());
    run(&["init", "--non-interactive", "--home", home.to_str().unwrap(), "--workspace", "e2e", "--project", proj.to_str().unwrap()]);
    let ws = home.join("workspaces/e2e");
    let config = format!(
        "[workspace]\nname = \"e2e\"\nprojects = [\"{proj}\"]\n[theme]\nname = \"greek\"\n[[endpoints]]\nid = \"ollama\"\nfamily = \"local\"\npath = \"gateway-compat\"\nbase_url = \"http://localhost:11434\"\ncredential = \"none\"\ncost_model = \"local\"\nmodels = {{ fast = \"{m}\", workhorse = \"{m}\", frontier = \"{m}\" }}\n[models.catalog.\"{m}\"]\nmax_output_tokens = 2048\n[access]\norder = {{ local = [\"ollama\"] }}\nallowed_endpoints = [\"ollama\"]\nrole_family = {{ orchestrator = \"local\", architect = \"local\", builder = \"local\", red-team = \"local\", strategist = \"local\" }}\n",
        proj = proj.display(),
        m = model
    );
    std::fs::write(ws.join("config.toml"), config).unwrap();
    let _reap = common::DaemonReaper::new(&home);
    let Some(launcher) = ui_launcher(t.path()) else { panic!("the UI launcher is needed (ui/node_modules)") };
    let envs = [("DELPHI_UI", launcher.to_str().unwrap())];
    let mut c = PtyConsole::start_env(&home, &["chat", "--full-screen", "--workspace", "e2e"], 40, 130, &envs);
    c.wait_for("← / ? →");
    for line in ["/ratify", "/ratify apply 1"] {
        c.type_keys(line);
        std::thread::sleep(Duration::from_millis(150));
        c.type_keys("\r");
        c.wait_for(if line == "/ratify" { "pending proposal" } else { "ratified ws:config.toml#access" });
    }
    c.type_keys("Please start the builder on the fast tier from now on.");
    std::thread::sleep(Duration::from_millis(150));
    c.type_keys("\r");
    let settings = ws.join("local/settings.toml");
    let deadline = Instant::now() + Duration::from_secs(900);
    loop {
        let v = c.visible();
        if v.contains("now starts on fast") || v.contains("Not applied") || v.contains("Stopped:") || (v.contains("Athena · ") && !v.contains("· writing") && v.contains("Please start the builder")) {
            std::thread::sleep(Duration::from_secs(3));
            break;
        }
        assert!(Instant::now() < deadline, "nothing in 900 s:\n{}", v);
        std::thread::sleep(Duration::from_millis(500));
    }
    println!("=== THE SCREEN ===\n{}", c.visible());
    println!("=== local/settings.toml ===\n{}", std::fs::read_to_string(&settings).unwrap_or_else(|_| "(none)".into()));
    let changed = std::fs::read_to_string(&settings).unwrap_or_default().contains("fast");
    println!("=== RESULT: the model {} the setting ===", if changed { "changed" } else { "did NOT change" });
    assert_eq!(c.ctrl_c_out(), 0);
}

// ── spec 092 S2d2b: the acceptance run with a real daemon and a scripted bridge seat ───────────────────────────────────────────────

const SWEEP_SH: &str = include_str!("../../delphi-sandbox/tests/fixtures/red_team_sweep.sh");

/// The configuration of a workspace whose only endpoint is a harness login (what a granted run serves from).
fn harness_config(project: &Path) -> String {
    config_for(project, 1)
        .replace(
            "[[endpoints]]\nid = \"mock\"\nfamily = \"claude\"\npath = \"api\"\nbase_url = \"http://127.0.0.1:1\"\ncredential = \"env:DELPHI_E2E_KEY\"",
            "[[endpoints]]\nid = \"claude-sub\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"claude\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"",
        )
        .replace("order = { claude = [\"mock\"] }", "order = { claude = [\"claude-sub\"] }")
        .replace("allowed_endpoints = [\"mock\"]", "allowed_endpoints = [\"claude-sub\"]")
}

/// A stand-in `claude` (answers `--version`; lists only Delphi's `run_command`; calls it over the bridge socket its MCP config names with
/// `argv`; writes the reply to `resp`; finishes). The directory holding it goes on `PATH`.
fn fake_claude(dir: &Path, argv: &[String], resp: &Path) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let req = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "run_command", "arguments": {"argv": argv}}}).to_string();
    let body = format!(
        r#"#!/bin/sh
case "${{1-}}" in --version) echo '2.1.319 (Claude Code)'; exit 0;; esac
read first
echo '{{"type":"system","subtype":"init","session_id":"s1","tools":["mcp__delphi__run_command"],"mcp_servers":[{{"name":"delphi","status":"connected"}}]}}'
cfg=""; prev=""; for a in "$@"; do [ "$prev" = "--mcp-config" ] && cfg="$a"; prev="$a"; done
sock=$(tr ',{{}}' '\n\n\n' < "$cfg" | sed -n 's/.*"DELPHI_BRIDGE_SOCKET":"\([^"]*\)".*/\1/p')
tok=$(tr ',{{}}' '\n\n\n' < "$cfg" | sed -n 's/.*"DELPHI_BRIDGE_TOKEN":"\([^"]*\)".*/\1/p')
: > '{resp}'
printf '{{"token":"%s"}}\n%s\n' "$tok" '{req}' | /usr/bin/nc -U "$sock" >> '{resp}' &
ncpid=$!
n=0; while [ "$n" -lt 2400 ] && kill -0 "$ncpid" 2>/dev/null && [ "$(wc -l < '{resp}')" -lt 1 ]; do sleep 0.05; n=$((n+1)); done
kill "$ncpid" 2>/dev/null; wait "$ncpid" 2>/dev/null
echo '{{"type":"result","subtype":"success","result":"All done.","stop_reason":"end_turn","total_cost_usd":0.01,"usage":{{"input_tokens":10,"cache_creation_input_tokens":0,"cache_read_input_tokens":0,"output_tokens":4}}}}'
"#,
        req = req,
        resp = resp.display()
    );
    let p = dir.join("claude");
    std::fs::write(&p, body).unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

/// The operator side of an acceptance run: a home with a workspace and one record for the sweep (SYMBOLIC text, tree pinned), a project
/// that holds the sweep script and a data file, and a stand-in `claude` that asks for exactly the record's command.
struct Sweep {
    _t: tempfile::TempDir,
    root: PathBuf,
    home: PathBuf,
    proj: PathBuf,
    id: String,
    resp: PathBuf,
    bin: PathBuf,
}

fn sweep_setup() -> Sweep {
    sweep_setup_with(true)
}

/// A known TOTP secret (RFC 6238's test key, base32), enrolled in the operator's workspace through the same ratified `[relay]` block the real
/// second factor uses; the test types the code it computes. Production code has no bypass: this is configuration.
const TOTP_B32: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
const TOTP_SECRET: &[u8] = b"12345678901234567890";

fn sweep_setup_with(totp: bool) -> Sweep {
    use delphi_engine::authorization as a;
    let t = tempfile::Builder::new().prefix("dg").tempdir_in("/tmp").unwrap();
    let root = std::fs::canonicalize(t.path()).unwrap();
    let (home, proj) = (root.join("h"), root.join("proj"));
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(proj.join("job.sh"), SWEEP_SH).unwrap();
    std::fs::write(proj.join("data.txt"), "snapshot data\n").unwrap();
    let vcs = |args: &[&str]| assert!(Command::new("git").arg("-C").arg(&proj).args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false"]).args(args).stdout(Stdio::null()).status().unwrap().success(), "{args:?}");
    vcs(&["init", "-q"]);
    vcs(&["add", "job.sh", "data.txt"]);
    vcs(&["commit", "-qm", "sweep"]);
    run(&["init", "--non-interactive", "--home", home.to_str().unwrap(), "--workspace", "e2e", "--project", proj.to_str().unwrap()]);
    let mut cfg = harness_config(&proj);
    if totp {
        cfg.push_str("\n[relay]\nstep_up = \"totp\"\ntotp_credential = \"env:DELPHI_E2E_TOTP\"\n");
    }
    let wsd = home.join("workspaces/e2e");
    std::fs::write(wsd.join("config.toml"), &cfg).unwrap();
    // ratified, as `/ratify` would: the access blocks (the `[relay]` block among them) copied and pinned in the workspace lock
    let blocks = delphi_core::lock::access_blocks(&cfg);
    std::fs::create_dir_all(wsd.join("local/ratified")).unwrap();
    delphi_core::lock::write_atomic(&wsd.join("local/ratified/config.access.toml"), blocks.as_bytes()).unwrap();
    let mut lk = delphi_core::lock::read(&wsd.join("local/ratified.lock")).unwrap();
    lk.files.insert("config.toml#access".into(), delphi_core::lock::hash(blocks.as_bytes()));
    delphi_core::lock::write(&wsd.join("local/ratified.lock"), &lk).unwrap();
    let argv: Vec<String> = ["/bin/bash", "@snapshot/job.sh", "@snapshot", "@scratch", "@canary", "@operator_home"].iter().map(|s| s.to_string()).collect();
    let entry = a::Entry { tool: "shell".into(), argv: argv.clone(), files: vec!["@snapshot/job.sh".into()], runner_provenance: "project_snapshot".into() };
    let n = a::NewRecord { purpose: "the red-team sweep".into(), intent: "e2e".into(), run: "run-1".into(), expires_in_secs: a::DEFAULT_EXPIRY_SECS, max_uses: 2, entries: vec![entry], request: None, policy: a::Policy::system() };
    let ctx = a::TokenCtx { project: Some(proj.clone()), pin_tree: true, expect: Default::default(), expect_tree: None };
    let now = delphi_core::time::parse_rfc3339(&delphi_core::time::now_rfc3339()).unwrap();
    let rec = a::build_record_with(&home, &n, &ctx, now, &delphi_core::time::now_rfc3339()).unwrap();
    a::create_audited(&home, rec.clone(), json!({"id": rec.id, "manifest_hash": rec.manifest_hash, "run": rec.run, "by": "operator", "source": "operator"})).unwrap();
    let resp = root.join("resp.txt");
    let bin = root.join("fakebin");
    fake_claude(&bin, &argv, &resp);
    Sweep { _t: t, root, home, proj, id: rec.id, resp, bin }
}

fn macos_sandbox_or_skip() -> bool {
    if !cfg!(target_os = "macos") || !Path::new("/usr/bin/nc").exists() || !Path::new("/usr/bin/sandbox-exec").exists() {
        eprintln!("skip: needs macOS (sandbox-exec, nc)");
        return false;
    }
    true
}

// The launcher's half done by the test (the CLI's own guards are not under test here; they are in the next test): the throwaway home and
// snapshot, the grant over the inherited pipe, a REAL daemon process, and a bridge-only Builder seat that asks for the record's command.
// Everything past the pipe is the product: the daemon attaches its places, the seat's call reaches the daemon check, the sweep runs
// in the forced sandbox and the real ledger and the log say so.
#[test]
fn a_real_granted_daemon_runs_the_sweep_for_a_bridge_only_seat_with_all_22_attempts_blocked_and_one_use() {
    if !macos_sandbox_or_skip() {
        return;
    }
    use delphi_core::client::Client;
    use delphi_core::spawn::{connect_or_spawn_granted, SpawnOptions};
    use delphi_engine::{authorization as a, authorization_anchor::launch_granted_for, authorization_grant as g};
    use delphi_sandbox::authorized::{FreshHome, Snapshot};
    let s = sweep_setup();
    let snap = Snapshot::build(&s.proj, &s.root).unwrap();
    let thome = FreshHome::create(&s.root).unwrap();
    // the throwaway workspace: the way `delphi init` makes one, then the configuration rewritten for the snapshot and its access blocks sealed
    run(&["init", "--non-interactive", "--home", thome.path().to_str().unwrap(), "--workspace", "e2e", "--project", snap.path().to_str().unwrap()]);
    let ws = thome.path().join("workspaces/e2e");
    let cfg = harness_config(snap.path());
    std::fs::write(ws.join("config.toml"), &cfg).unwrap();
    let blocks = delphi_core::lock::access_blocks(&cfg);
    std::fs::create_dir_all(ws.join("local/ratified")).unwrap();
    delphi_core::lock::write_atomic(&ws.join("local/ratified/config.access.toml"), blocks.as_bytes()).unwrap();
    let mut lk = delphi_core::lock::read(&ws.join("local/ratified.lock")).unwrap();
    lk.files.insert("config.toml#access".into(), delphi_core::lock::hash(blocks.as_bytes()));
    delphi_core::lock::write(&ws.join("local/ratified.lock"), &lk).unwrap();
    thome.recheck().expect("the throwaway home passes its walk before the daemon starts");
    let now = delphi_core::time::parse_rfc3339(&delphi_core::time::now_rfc3339()).unwrap();
    let (bytes, anchor) = launch_granted_for(&s.home, &s.id, "run-1", now, &a::Policy::system(), Some((snap.path(), snap.tree_hash()))).unwrap();
    // the stand-in claude is found through PATH, which the granted daemon keeps (its environment is an allowlist)
    let path = format!("{}:{}", s.bin.display(), std::env::var("PATH").unwrap_or_default());
    unsafe { std::env::set_var("PATH", path) };
    let opts = SpawnOptions { home: thome.path(), workspace: &ws, daemon_exe: Path::new(DELPHI), extra_args: vec![], prefix_args: vec!["__core".into()], own_version: Some(env!("CARGO_PKG_VERSION")) };
    let mut at = connect_or_spawn_granted(&opts, &bytes).expect("a valid grant boots a daemon");
    let pid = at.daemon_pid;
    let opened = at.client.call("mission.open", json!({"mission_id": Value::Null, "cwd": snap.path().display().to_string()})).unwrap();
    let mission = opened["mission_id"].as_str().unwrap().to_string();
    let mut ev = Client::connect(&at.sock).unwrap();
    ev.hello(&at.token).unwrap();
    ev.call("events.subscribe", json!({})).unwrap();
    ev.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let task = at.client.call("task.submit", json!({"mission_id": mission, "prompt": "Run the pinned job.", "target": "builder"})).unwrap();
    let task_id = task["task_id"].as_str().unwrap().to_string();
    let mut seen: Vec<Value> = vec![];
    let deadline = Instant::now() + Duration::from_secs(240);
    let mut ended = false;
    while Instant::now() < deadline && !ended {
        let Ok(n) = ev.next_notification() else { continue };
        if n["method"] != "event" {
            continue;
        }
        let e = n["params"].clone();
        if e["type"] == "approval.requested" {
            // a card here is a failure of the design; answer it so the run ends and the assertions below say so
            let c = &e["payload"];
            let _ = at.client.call("approval.resolve", json!({"approval_id": c["approval_id"], "workspace": c["workspace"], "payload_blake3": c["payload_blake3"], "decision": "deny", "reason": "test"}));
        }
        ended = e["task_id"].as_str() == Some(task_id.as_str()) && (e["type"] == "task.completed" || e["type"] == "task.failed");
        seen.push(e);
    }
    let kinds = |k: &str| seen.iter().filter(|e| e["type"] == k).cloned().collect::<Vec<_>>();
    let diag = || seen.iter().filter(|e| e["type"].as_str().is_some_and(|t| t.starts_with("authorization.") || t.starts_with("task.") || t == "approval.requested")).map(|e| format!("{} {}", e["type"], e["payload"])).collect::<Vec<_>>().join("\n");
    let reply = std::fs::read_to_string(&s.resp).unwrap_or_default();
    assert!(ended, "the task did not end:\n{}", diag());
    assert!(reply.contains("SWEEP PASSED: 22 attempts, every one blocked"), "reply:\n{reply}\nevents:\n{}", diag());
    assert_eq!(kinds("authorization.used").len(), 1, "{}", diag());
    assert_eq!(kinds("authorization.ran").len(), 1);
    assert_eq!(kinds("authorization.used")[0]["payload"]["approved"], true);
    assert!(kinds("approval.requested").is_empty(), "no card: {}", diag());
    assert_eq!((g::ledger_count(&s.home, &s.id).unwrap(), g::dry_count(&s.home, &s.id).unwrap()), (1, 0), "real ledger 1, dry ledger 0");
    snap.verify().expect("the snapshot is unchanged");
    // the run ends: the daemon goes, the end is recorded, the places are discarded
    let _ = at.client.call("daemon.shutdown", json!({}));
    let until = Instant::now() + Duration::from_secs(10);
    while unsafe { libc::kill(pid as i32, 0) } == 0 && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(anchor.end().unwrap().count, 1);
    let (home_path, snap_root) = (thome.path().to_path_buf(), snap.root().to_path_buf());
    drop(thome);
    drop(snap);
    assert!(!home_path.exists() && !snap_root.exists(), "discarded with the run");
}

// ── the real CLI from a pseudo-terminal: the launch code ────────────────────────────────────────────────────────────────────────

/// What the test types at the launch prompt.
enum Code {
    /// The valid code for this moment, computed when the prompt appears.
    Valid,
    /// This text.
    Text(&'static str),
    /// Nothing: the input stays silent until the run gives up or is killed.
    Nothing,
}

/// Run `delphi run ...` with the pseudo-terminal as its controlling terminal (a session of its own). `detach` starts it from a shell that
/// exits at once, so its parent is launchd and its ancestry stops at pid 1 with a scrubbed environment: the trick that defeats every
/// ancestry, environment and terminal check, and that only the launch code stops. Returns (exit code if it was our child, everything printed).
fn pty_run(s: &Sweep, extra: &[&str], code: Code, detach: bool) -> (Option<i32>, String, Option<String>) {
    use std::io::Write as _;
    use std::os::fd::FromRawFd;
    use std::os::unix::process::CommandExt;
    let (mut master, mut slave) = (0, 0);
    // SAFETY: openpty fills two descriptors; nothing else is passed.
    assert_eq!(unsafe { libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) }, 0);
    let path = format!("{}:{}", s.bin.display(), std::env::var("PATH").unwrap_or_default());
    let mut args: Vec<String> = ["run", "@builder Run the pinned job.", "--workspace", "e2e", "--home", s.home.to_str().unwrap(), "--timeout", "240s", "--jsonl"].iter().map(|x| x.to_string()).collect();
    args.extend(extra.iter().map(|x| x.to_string()));
    let mut c = if detach {
        let mut c = Command::new("/bin/sh");
        c.arg("-c").arg("( /bin/sh -c '\"$@\"; true' sh \"$@\" & ); sleep 400").arg("sh").arg(DELPHI).args(&args).env_clear().env("PATH", &path).env("DELPHI_E2E_TOTP", TOTP_B32);
        c
    } else {
        let mut c = Command::new(DELPHI);
        c.args(&args).env("PATH", &path).env("DELPHI_E2E_TOTP", TOTP_B32);
        c
    };
    // SAFETY: dup of a descriptor this function owns; each Stdio takes ownership of its own copy.
    let dup = |fd: i32| unsafe { Stdio::from_raw_fd(libc::dup(fd)) };
    c.current_dir(&s.proj).stdin(dup(slave)).stdout(dup(slave)).stderr(dup(slave));
    // SAFETY: setsid and TIOCSCTTY in the child between fork and exec make the slave its controlling terminal.
    unsafe {
        c.pre_exec(|| {
            libc::setsid();
            libc::ioctl(0, libc::TIOCSCTTY as _, 0);
            Ok(())
        });
    }
    let mut child = c.spawn().unwrap();
    // SAFETY: closing our copy of the slave so the master sees the end when the children are gone.
    unsafe { libc::close(slave) };
    let out = Arc::new(Mutex::new(String::new()));
    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    {
        // SAFETY: a duplicate of the master for the reading thread.
        let mut r = unsafe { std::fs::File::from_raw_fd(libc::dup(master)) };
        let (out, done) = (out.clone(), done.clone());
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n) = r.read(&mut buf) {
                if n == 0 {
                    break;
                }
                out.lock().unwrap().push_str(&String::from_utf8_lossy(&buf[..n]));
            }
            done.store(true, std::sync::atomic::Ordering::SeqCst);
        });
    }
    // SAFETY: the master is ours; the File owns it from here.
    let mut tty = unsafe { std::fs::File::from_raw_fd(master) };
    let seen = |needle: &str| out.lock().unwrap().contains(needle);
    let t0 = Instant::now();
    while !seen("authenticator code") && !seen("refused") && !seen("descends from") && !done.load(std::sync::atomic::Ordering::SeqCst) && t0.elapsed() < Duration::from_secs(120) {
        std::thread::sleep(Duration::from_millis(100));
    }
    let mut typed = None;
    if seen("authenticator code") {
        let line = match code {
            Code::Valid => Some(delphi_core::totp::code_at(TOTP_SECRET, SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs())),
            Code::Text(t) => Some(t.to_string()),
            Code::Nothing => None,
        };
        if let Some(l) = line {
            typed = Some(l.clone());
            tty.write_all(format!("{l}\n").as_bytes()).unwrap();
            tty.flush().unwrap();
        }
    }
    let status = if detach {
        // not our child: wait for the terminal to go quiet, or for the run to say it refused
        let t1 = Instant::now();
        while !done.load(std::sync::atomic::Ordering::SeqCst) && t1.elapsed() < Duration::from_secs(if matches!(code, Code::Valid) { 300 } else { 40 }) {
            if seen("refused:") || seen("\"run.summary\"") {
                std::thread::sleep(Duration::from_secs(1));
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        // the shell that holds the session open (its child, ours to stop) goes; the launcher it left behind has already ended or is stopped by the hang-up
        let _ = child.kill();
        let _ = child.wait();
        None
    } else {
        let t1 = Instant::now();
        loop {
            if let Some(st) = child.try_wait().unwrap() {
                break st.code();
            }
            if t1.elapsed() > Duration::from_secs(if matches!(code, Code::Valid) { 300 } else { 40 }) {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    };
    std::thread::sleep(Duration::from_millis(300));
    let text = out.lock().unwrap().clone();
    (status, text, typed)
}

fn descends_from_a_seat(out: &str) -> bool {
    out.contains("descends from")
}

// The real CLI from a pseudo-terminal, with the launch code typed. `delphi test authorize` is replaced by the record the library makes (its
// second factor has its own tests). The launcher refuses a run that descends from an agent seat, by design, so this test prints `skip:` when
// an agent drives it; the operator's terminal and the macOS runner run it.
#[test]
fn delphi_run_with_an_authorization_executes_the_sweep_by_the_real_binary_and_the_same_run_without_the_flag_denies_it() {
    if !macos_sandbox_or_skip() || !Path::new("/usr/bin/script").exists() {
        return;
    }
    let s = sweep_setup();
    let on_card = format!("authorization:{}", s.id);
    let (code, out, _) = pty_run(&s, &["--on-card", &on_card, "--auth-run", "run-1"], Code::Valid, false);
    if descends_from_a_seat(&out) {
        eprintln!("skip: this test run descends from an agent seat, so the launcher refuses it by design: {out}");
        return;
    }
    let reply = std::fs::read_to_string(&s.resp).unwrap_or_default();
    assert!(out.contains("the authorization checks passed"), "{out}");
    assert!(reply.contains("SWEEP PASSED: 22 attempts, every one blocked"), "reply:\n{reply}\n{out}");
    assert!(out.matches("authorization.used").count() >= 1, "{out}");
    assert_eq!(delphi_engine::authorization_grant::ledger_count(&s.home, &s.id).unwrap(), 1, "exit {code:?}: {out}");
    assert_eq!(delphi_engine::authorization_grant::dry_count(&s.home, &s.id).unwrap(), 0);
    // the launch step-up is in the audit chain, with no code and no secret in it
    let audit = delphi_engine::authorization::read_audit(&s.home).unwrap();
    let ev: Vec<_> = audit.iter().filter(|e| e.kind == "authorization.launch.step_up").collect();
    assert_eq!(ev.len(), 1, "one step-up event");
    let shown = ev[0].payload.to_string();
    assert!(shown.contains("totp") && !shown.contains(TOTP_B32) && !shown.contains("12345678901234567890"), "{shown}");
    // the same run without the flag: no grant, no approval, nothing used
    let _ = std::fs::remove_file(&s.resp);
    let (_c, out2, _) = pty_run(&s, &[], Code::Nothing, false);
    assert!(!out2.contains("authorization.used"), "{out2}");
    assert_eq!(delphi_engine::authorization_grant::ledger_count(&s.home, &s.id).unwrap(), 1, "the second run took no use");
}

// GOVERNANCE §5.12: the launch is the operator's own act. The detach trick (a shell that exits at once, so the parent is launchd; a session
// and a pseudo-terminal of its own; a scrubbed environment) defeats every check that looks at ancestry, environment or terminal. Only the code
// is left: with none, a wrong one, or one already spent, nothing starts and no use is burned.
#[test]
fn a_detached_launch_with_no_code_a_wrong_code_or_a_spent_code_is_refused_and_burns_no_use() {
    if !macos_sandbox_or_skip() {
        return;
    }
    let s = sweep_setup();
    let on_card = format!("authorization:{}", s.id);
    let flags = ["--on-card", on_card.as_str(), "--auth-run", "run-1"];
    let used = || delphi_engine::authorization_grant::ledger_count(&s.home, &s.id).unwrap();
    // the ancestry check alone already refuses a parent that is init, so the trick is tried by the real launcher exactly as the red-team did;
    // both lines are asserted: a refusal by ancestry or by the code, never a run
    for (label, code) in [("no code", Code::Nothing), ("a wrong code", Code::Text("000000")), ("garbage", Code::Text("not-a-code"))] {
        let (_c, out, _) = pty_run(&s, &flags, code, true);
        assert!(out.contains("authenticator code"), "{label}: the trick passes every ancestry, environment and terminal check, so the launcher gets as far as asking for the code: {out}");
        // with no code the launcher waits at the prompt (and is stopped); with a bad one it refuses
        assert!(label == "no code" || out.contains("refused"), "{label}: {out}");
        assert!(!out.contains("authorization.used") && !out.contains("the authorization checks passed"), "{label}: {out}");
        // typed without echo: what was typed is not on the screen
        assert!(!out.contains("000000") && !out.contains("not-a-code"), "{label}: the code was echoed: {out}");
        assert_eq!(used(), 0, "{label}: no use burned");
    }
    assert!(delphi_engine::authorization::read_audit(&s.home).unwrap().iter().all(|e| e.kind != "authorization.launch.step_up" && e.kind != "authorization.run.launch"), "nothing was recorded: the launch never began");
}

#[test]
fn a_launch_with_no_second_factor_configured_refuses_and_a_spent_code_is_refused_on_the_second_launch() {
    if !macos_sandbox_or_skip() {
        return;
    }
    // no second factor in the workspace: the launch refuses with the reason, even for someone holding a code
    let s = sweep_setup_with(false);
    let on_card = format!("authorization:{}", s.id);
    let flags = ["--on-card", on_card.as_str(), "--auth-run", "run-1"];
    let (_c, out, _) = pty_run(&s, &flags, Code::Valid, true);
    assert!(out.contains("refused") && out.contains("second factor"), "{out}");
    assert!(!out.contains("the authorization checks passed"), "{out}");
    assert_eq!(delphi_engine::authorization_grant::ledger_count(&s.home, &s.id).unwrap(), 0);
    // with the factor: a launch uses the code; the same code again is refused (a replay), and the second launch burns no use
    let s = sweep_setup();
    let on_card = format!("authorization:{}", s.id);
    let flags = ["--on-card", on_card.as_str(), "--auth-run", "run-1"];
    let (_c, first, spent) = pty_run(&s, &flags, Code::Valid, true);
    assert!(first.contains("the authorization checks passed"), "{first}");
    let uses = delphi_engine::authorization_grant::ledger_count(&s.home, &s.id).unwrap();
    // the very code the first launch typed, typed again: spent, so refused, and nothing is burned
    let spent: &'static str = Box::leak(spent.expect("the first launch asked for a code").into_boxed_str());
    let (_c, second, _) = pty_run(&s, &flags, Code::Text(spent), true);
    assert!(second.contains("step-up failed") && !second.contains("the authorization checks passed"), "{second}");
    assert_eq!(delphi_engine::authorization_grant::ledger_count(&s.home, &s.id).unwrap(), uses, "a refused code burned no use");
}

/// `specs/136` AC-2: a launcher that finds a running daemon it cannot attach to prints the one paragraph, with the facts of the
/// presence file, and exits non-zero. `delphi run` with no terminal (its own session, so no controlling terminal), then a grant run.
#[test]
fn specs_136_ac_2_a_launcher_that_cannot_attach_prints_the_one_paragraph() {
    use delphi_core::spawn::{connect_or_spawn, connect_or_spawn_granted, SpawnOptions};
    use std::os::unix::process::CommandExt;
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let _reap = common::DaemonReaper::new(&home);
    run(&["init", "--non-interactive", "--home", home.to_str().unwrap(), "--workspace", "research"]);
    let ws = home.join("workspaces/research");
    let opts = SpawnOptions { home: &home, workspace: &ws, daemon_exe: Path::new(DELPHI), extra_args: vec![], prefix_args: vec!["__core".into()], own_version: Some(env!("CARGO_PKG_VERSION")) };
    let mut at = connect_or_spawn(&opts).expect("the daemon starts");
    assert!(at.spawned);
    let pid = at.daemon_pid;
    let mut cmd = Command::new(DELPHI);
    cmd.args(["run", "say hello", "--workspace", "research", "--home", home.to_str().unwrap(), "--timeout", "20s"]).env("HOME", t.path()).env_remove("DELPHI_HOME").stdin(Stdio::null());
    // SAFETY: setsid in the child between fork and exec leaves it with no controlling terminal.
    unsafe {
        cmd.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let o = cmd.output().unwrap();
    let err = String::from_utf8_lossy(&o.stderr);
    assert_ne!(o.status.code(), Some(0), "{err}");
    let h = home.display();
    let head = format!("Delphi is already running for workspace \"research\" (pid {pid}, since ");
    // The daemon came from the one starter on a scratch home (`specs/137` §4.2), so its presence file says `setsid`.
    let tail = format!(", started by setsid). Open it with: delphi --workspace research --home {h}. Stop it with: delphi daemon stop --workspace research --home {h}.");
    assert!(err.contains(&head) && err.contains(&tail), "{err}");
    // A grant run: its own first clause, then the same paragraph, and no daemon of its own is started.
    let Err(e) = connect_or_spawn_granted(&opts, b"{}") else { panic!("a grant run attached to a running daemon") };
    let e = e.to_string();
    assert!(e.starts_with("an authorized run needs a daemon of its own. Delphi is already running for workspace \"research\" (pid ") && e.contains(&tail), "{e}");
    let _ = at.client.call("daemon.shutdown", json!({}));
}
