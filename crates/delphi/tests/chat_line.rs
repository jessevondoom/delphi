//! Spec 146 C1: `delphi chat` in line mode, driven on a pseudo-terminal (and once through a pipe) against the real daemon and a mock
//! Claude. Line mode writes plain lines, so the bytes are read as they are, with no terminal emulator.

mod common;

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const DELPHI: &str = env!("CARGO_BIN_EXE_delphi");
const KEY: &str = "sk-chat-line-0123456789abcdef";

fn sse(events: &[(&str, Value)]) -> String {
    events.iter().map(|(n, d)| format!("event: {}\ndata: {}\n\n", n, d)).collect()
}

fn reply(block: Value, delta: Value, stop: &str) -> String {
    sse(&[
        ("message_start", json!({"type": "message_start", "message": {"usage": {"input_tokens": 1000, "output_tokens": 1}}})),
        ("content_block_start", json!({"type": "content_block_start", "index": 0, "content_block": block})),
        ("content_block_delta", json!({"type": "content_block_delta", "index": 0, "delta": delta})),
        ("content_block_stop", json!({"type": "content_block_stop", "index": 0})),
        ("message_delta", json!({"type": "message_delta", "delta": {"stop_reason": stop}, "usage": {"output_tokens": 100}})),
        ("message_stop", json!({"type": "message_stop"})),
    ])
}

fn reply_text(text: &str) -> String {
    reply(json!({"type": "text", "text": ""}), json!({"type": "text_delta", "text": text}), "end_turn")
}

/// The architect drafts a spec: an Amber card (`write specs/…`).
fn draft_spec() -> String {
    let args = json!({"path": "specs/009-line.md", "content": "# Line spec\nbody"});
    reply(json!({"type": "tool_use", "id": "w1", "name": "write_file", "input": {}}), json!({"type": "input_json_delta", "partial_json": args.to_string()}), "tool_use")
}

/// A mock Claude that answers each request with the next script entry (the last one repeats).
fn mock(script: Vec<String>) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let script = Arc::new(Mutex::new(script));
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut s) = stream else { continue };
            let script = script.clone();
            std::thread::spawn(move || {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut n = 0usize;
                loop {
                    let mut l = String::new();
                    if r.read_line(&mut l).unwrap_or(0) == 0 {
                        return;
                    }
                    if l.trim().is_empty() {
                        break;
                    }
                    if let Some(v) = l.to_ascii_lowercase().strip_prefix("content-length:") {
                        n = v.trim().parse().unwrap_or(0);
                    }
                }
                let mut body = vec![0u8; n];
                let _ = r.read_exact(&mut body);
                let answer = {
                    let mut sc = script.lock().unwrap();
                    if sc.len() > 1 { sc.remove(0) } else { sc[0].clone() }
                };
                let _ = write!(s, "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n{answer}");
            });
        }
    });
    port
}

struct Env {
    _reap: common::DaemonReaper,
    _t: tempfile::TempDir,
    home: PathBuf,
    ws: PathBuf,
}

fn setup(script: Vec<String>, approval_timeout_sec: u32) -> Env {
    let port = mock(script);
    let t = tempfile::Builder::new().prefix("dl").tempdir_in("/tmp").unwrap();
    let home = t.path().join("h");
    let proj = t.path().join("proj");
    std::fs::create_dir_all(proj.join("src")).unwrap();
    std::fs::write(proj.join("src/lib.rs"), "pub fn needle() -> u32 { 42 }\n").unwrap();
    for args in [&["init", "-q"][..], &["add", "."], &["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "commit", "-qm", "base"]] {
        assert!(Command::new("git").arg("-C").arg(&proj).args(args).stdout(Stdio::null()).status().unwrap().success());
    }
    let init = Command::new(DELPHI).args(["init", "--non-interactive", "--home"]).arg(&home).args(["--workspace", "line", "--project"]).arg(&proj).stdout(Stdio::null()).status().unwrap();
    assert!(init.success());
    let ws = home.join("workspaces/line");
    let config = format!(
        r#"
[workspace]
name = "line"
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
approval_timeout_sec = {approval_timeout_sec}
"#,
        proj = proj.display()
    );
    std::fs::write(ws.join("config.toml"), config).unwrap();
    Env { _reap: common::DaemonReaper::new(&home), _t: t, home, ws }
}

/// `delphi chat` with a pseudo-terminal as its standard input, output and error.
struct Pty {
    child: Child,
    writer: std::fs::File,
    bytes: Arc<Mutex<Vec<u8>>>,
}

impl Drop for Pty {
    fn drop(&mut self) {
        if matches!(self.child.try_wait(), Ok(None)) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}

impl Pty {
    fn start(home: &Path, args: &[&str], envs: &[(&str, &str)]) -> Pty {
        use std::os::fd::{FromRawFd, OwnedFd};
        use std::os::unix::process::CommandExt;
        let (mut master, mut slave) = (0, 0);
        let size = libc::winsize { ws_row: 40, ws_col: 120, ws_xpixel: 0, ws_ypixel: 0 };
        unsafe {
            assert_eq!(libc::openpty(&mut master, &mut slave, std::ptr::null_mut(), std::ptr::null_mut(), &size as *const _ as *mut _), 0);
            for fd in [master, slave] {
                libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
            }
        }
        let dup = |fd| unsafe { Stdio::from(OwnedFd::from_raw_fd(libc::dup(fd))) };
        let mut cmd = Command::new(DELPHI);
        cmd.args(args).arg("--home").arg(home).env("DELPHI_E2E_KEY", KEY).env("TERM", "xterm-256color").env("DELPHI_NO_WINDOWS", "1").env_remove("NO_COLOR").env_remove("DELPHI_REDUCE_MOTION").env_remove("DELPHI_UI");
        cmd.envs(envs.iter().copied()).stdin(dup(slave)).stdout(dup(slave)).stderr(dup(slave));
        unsafe {
            cmd.pre_exec(|| {
                libc::setsid();
                libc::ioctl(0, libc::TIOCSCTTY as _, 0);
                Ok(())
            });
        }
        let child = cmd.spawn().unwrap();
        unsafe { libc::close(slave) };
        let mut reader = unsafe { std::fs::File::from_raw_fd(libc::dup(master)) };
        let writer = unsafe { std::fs::File::from_raw_fd(master) };
        let bytes = Arc::new(Mutex::new(Vec::new()));
        let b2 = bytes.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                b2.lock().unwrap().extend_from_slice(&buf[..n]);
            }
        });
        Pty { child, writer, bytes }
    }

    fn out(&self) -> String {
        String::from_utf8_lossy(&self.bytes.lock().unwrap()).into_owned()
    }

    fn keys(&mut self, s: &str) {
        self.writer.write_all(s.as_bytes()).unwrap();
        self.writer.flush().unwrap();
    }

    /// Wait until `needle` has been written `n` times in all.
    fn wait_n(&self, needle: &str, n: usize) {
        let deadline = Instant::now() + Duration::from_secs(40);
        while self.out().matches(needle).count() < n {
            assert!(Instant::now() < deadline, "timed out waiting for `{needle}` (x{n}); output:\n{}", self.out());
            std::thread::sleep(Duration::from_millis(40));
        }
    }

    fn wait_for(&self, needle: &str) {
        self.wait_n(needle, 1);
    }

    fn wait_exit(&mut self) -> i32 {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if let Some(st) = self.child.try_wait().unwrap() {
                std::thread::sleep(Duration::from_millis(100));
                return st.code().unwrap_or(-1);
            }
            assert!(Instant::now() < deadline, "the console did not exit:\n{}", self.out());
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Ratify the mock endpoint, as the operator does once per workspace.
    fn ratify(&mut self) {
        self.wait_for("/help for commands");
        self.keys("/ratify\r");
        self.wait_for("pending proposal");
        self.keys("/ratify apply 1\r");
        self.wait_for("ratified ws:config.toml#access");
    }
}

fn pid_in(out: &str) -> i32 {
    let rest = out.split("daemon pid ").nth(1).unwrap_or_else(|| panic!("no daemon pid in:\n{out}"));
    rest.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().unwrap()
}

/// Every control sequence a screen-drawing console writes starts with ESC; a carriage return not followed by a line feed rewrites
/// a line. Line mode writes neither (the terminal's own echo of Enter is `\r\n`).
fn assert_lines_only(raw: &str) {
    assert!(!raw.contains('\x1b'), "an escape sequence was written:\n{}", raw.escape_debug());
    assert!(!raw.replace("\r\n", "\n").contains('\r'), "a bare carriage return was written:\n{}", raw.escape_debug());
}

/// The prompt under the architect's card: it names the tool and the card (`allow write_file (ap_…)? [y/N] …`).
const AMBER_PROMPT: &str = "allow write_file (";

#[test]
fn spec_146_ac_1_chat_writes_lines_only_and_never_moves_the_cursor() {
    let e = setup(vec![draft_spec(), reply_text("Understood: nothing was written.")], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.ratify();
    c.keys("@architect Draft a spec called 009-line\r");
    c.wait_for(AMBER_PROMPT);
    std::thread::sleep(Duration::from_millis(400));
    c.keys("n\r");
    c.wait_for(": denied");
    c.wait_for("Understood: nothing was written.");
    c.wait_for("✓ t_0001 done");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    let raw = c.out();
    assert_lines_only(&raw);
    assert!(!e.ws.join("team/specs/009-line.md").exists());
}

#[test]
fn spec_146_ac_2_chat_runs_line_mode_whatever_ui_is_installed() {
    let e = setup(vec![reply_text("unused")], 60);
    let ui = e._t.path().join("delphi-ui");
    std::fs::write(&ui, "#!/bin/sh\necho FULL-SCREEN-UI-STARTED\nexit 0\n").unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&ui, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let envs = [("DELPHI_UI", ui.to_str().unwrap())];
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &envs);
    c.wait_for("/help for commands");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    assert!(!c.out().contains("FULL-SCREEN-UI-STARTED"), "line mode started the full-screen console:\n{}", c.out());
    // Until R1, `--full-screen` still opens it.
    let mut f = Pty::start(&e.home, &["chat", "--full-screen", "--workspace", "line"], &envs);
    f.wait_for("FULL-SCREEN-UI-STARTED");
    assert_eq!(f.wait_exit(), 0);
}

#[test]
fn spec_146_ac_3_a_card_is_answered_inline_bound_to_its_payload() {
    let e = setup(vec![draft_spec(), reply_text("Drafted specs/009-line.md.")], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.ratify();
    c.keys("@architect Draft a spec called 009-line\r");
    c.wait_for("approval needed [amber]");
    c.wait_for(AMBER_PROMPT);
    std::thread::sleep(Duration::from_millis(400));
    // Any other line is a line, and the prompt comes again under it.
    c.keys("/usage\r");
    c.wait_for("total $");
    c.wait_n(AMBER_PROMPT, 2);
    // `d` shows the payload and answers nothing.
    c.keys("d\r");
    c.wait_for("\"preview\"");
    c.wait_n(AMBER_PROMPT, 3);
    assert!(!e.ws.join("team/specs/009-line.md").exists());
    c.keys("y\r");
    c.wait_for(": approved");
    c.wait_for("✓ t_0001 done");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    let spec = std::fs::read_to_string(e.ws.join("team/specs/009-line.md")).unwrap();
    assert!(spec.contains("# Line spec"), "the action allowed is the one the card showed: {spec}");
    let out = c.out();
    let after = out.rsplit(": approved").next().unwrap_or("");
    assert!(!after.contains(AMBER_PROMPT), "no prompt after the answer:\n{out}");
    assert!(out.contains("? [y/N]  a = all \""), "the prompt shows the pattern `a` would allow:\n{out}");
}

#[test]
fn spec_146_ac_4_no_card_is_answered_from_a_pipe() {
    let e = setup(vec![draft_spec(), reply_text("The write was not allowed.")], 3);
    let mut child = Command::new(DELPHI).args(["chat", "--workspace", "line", "--home"]).arg(&e.home).env("DELPHI_E2E_KEY", KEY).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let out = Arc::new(Mutex::new(String::new()));
    for mut r in [Box::new(child.stdout.take().unwrap()) as Box<dyn Read + Send>, Box::new(child.stderr.take().unwrap())] {
        let out = out.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 4096];
            while let Ok(n) = r.read(&mut buf) {
                if n == 0 {
                    break;
                }
                out.lock().unwrap().push_str(&String::from_utf8_lossy(&buf[..n]));
            }
        });
    }
    let wait_for = |needle: &str| {
        let deadline = Instant::now() + Duration::from_secs(40);
        while !out.lock().unwrap().contains(needle) {
            assert!(Instant::now() < deadline, "timed out waiting for `{needle}`:\n{}", out.lock().unwrap());
            std::thread::sleep(Duration::from_millis(40));
        }
    };
    let mut stdin = child.stdin.take().unwrap();
    wait_for("/help for commands");
    writeln!(stdin, "/ratify").unwrap();
    wait_for("pending proposal");
    writeln!(stdin, "/ratify apply 1").unwrap();
    wait_for("ratified ws:config.toml#access");
    writeln!(stdin, "@architect Draft a spec called 009-line").unwrap();
    wait_for("answer it in the app, or run delphi chat at a terminal");
    std::thread::sleep(Duration::from_millis(400));
    for answer in ["y", "/y", "/approve y", "yes"] {
        writeln!(stdin, "{answer}").unwrap();
    }
    wait_for("no card is answered from a pipe");
    // Nobody else answers it, so it times out and is denied; the file is never written.
    wait_for(": timed_out");
    wait_for("✓ t_0001 done");
    drop(stdin);
    let status = child.wait().unwrap();
    let all = out.lock().unwrap().clone();
    assert!(status.success(), "{all}");
    assert!(!all.contains(": approved") && !all.contains("? [y/N]"), "{all}");
    assert_eq!(all.matches("no card is answered from a pipe").count(), 4, "{all}");
    assert!(!e.ws.join("team/specs/009-line.md").exists());
}

#[test]
fn spec_146_ac_5_stop_cancels_a_task_waiting_on_a_card_and_nothing_runs() {
    let e = setup(vec![draft_spec()], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.ratify();
    c.keys("@architect Draft a spec called 009-line\r");
    c.wait_for(AMBER_PROMPT);
    c.keys("/stop\r");
    c.wait_for("■ stopped");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    assert!(!c.out().contains(": approved"));
    assert!(!e.ws.join("team/specs/009-line.md").exists(), "the stopped task's action never ran");
}

#[test]
fn spec_146_ac_5_ctrl_c_at_idle_leaves_and_the_daemon_stays() {
    let e = setup(vec![draft_spec()], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.ratify();
    // While a task waits on a card, Ctrl+C stops it, as /stop does.
    c.keys("@architect Draft a spec called 009-line\r");
    c.wait_for(AMBER_PROMPT);
    c.keys("\x03");
    c.wait_for("■ stopped");
    assert!(!e.ws.join("team/specs/009-line.md").exists());
    // At idle, the first press says how to leave and the second leaves.
    c.keys("\x03");
    c.wait_for("press Ctrl+C again within 2 seconds to leave");
    c.keys("\x03");
    assert_eq!(c.wait_exit(), 0);
    let pid = pid_in(&c.out());
    assert_eq!(unsafe { libc::kill(pid, 0) }, 0, "the daemon keeps running after the console leaves");
    assert_lines_only(&c.out().replace("^C", ""));
}

/// What a session prints with every token that holds a digit (pids, ids, timeouts) made the same.
fn normalised(raw: &str) -> String {
    let mut out = String::new();
    let mut word = String::new();
    let put = |w: &mut String, out: &mut String| {
        out.push_str(if w.chars().any(|c| c.is_ascii_digit()) { "#" } else { w });
        w.clear();
    };
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            word.push(ch);
        } else {
            put(&mut word, &mut out);
            out.push(ch);
        }
    }
    put(&mut word, &mut out);
    out
}

fn reduce_motion_session(envs: &[(&str, &str)]) -> String {
    let e = setup(vec![reply_text("unused")], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], envs);
    c.wait_for("/help for commands");
    c.wait_for("› ");
    std::thread::sleep(Duration::from_millis(300));
    c.keys("/reduce-motion\r");
    c.wait_for("nothing to reduce");
    c.wait_n("› ", 2);
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    c.out()
}

#[test]
fn spec_146_ac_6_reduce_motion_changes_no_byte() {
    let plain = reduce_motion_session(&[]);
    let reduced = reduce_motion_session(&[("DELPHI_REDUCE_MOTION", "1")]);
    assert_eq!(normalised(&plain), normalised(&reduced), "the same session, with and without reduce motion");
    assert_eq!(plain.lines().filter(|l| l.contains("nothing to reduce")).count(), 1, "one line:\n{plain}");
    assert_lines_only(&plain);
}

#[test]
fn spec_146_ac_6_no_colour_code_under_no_color() {
    for env in [("NO_COLOR", "1"), ("TERM", "dumb")] {
        let e = setup(vec![reply_text("Plain words, no colour.")], 60);
        let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[env]);
        c.ratify();
        c.keys("Say something\r");
        c.wait_for("Plain words, no colour.");
        c.wait_for("✓ t_0001 done");
        c.keys("/quit\r");
        assert_eq!(c.wait_exit(), 0);
        assert!(!c.out().contains('\x1b'), "{env:?}: a colour or control code was written:\n{}", c.out().escape_debug());
    }
}
