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
    let args = json!({"path": "missions/m1/research/009-line.json", "content": "# Line spec\nbody"});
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
        let mut all: Vec<&str> = args.to_vec();
        all.extend(["--home", home.to_str().unwrap()]);
        Pty::launch(&all, envs)
    }

    /// `delphi <args>` with no `--home` added (bare `delphi` treats a `--home` as a scratch run, `specs/146` OD-3).
    fn launch(args: &[&str], envs: &[(&str, &str)]) -> Pty {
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
        for k in ["SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY", "TMUX", "STY", "ZELLIJ", "DELPHI_SEAT", "DELPHI_BRIDGE_SOCKET", "DELPHI_BRIDGE_TOKEN", "DELPHI_APP", "CLAUDECODE"] {
            cmd.env_remove(k);
        }
        cmd.args(args).env("DELPHI_E2E_KEY", KEY).env("TERM", "xterm-256color").env("DELPHI_NO_WINDOWS", "1").env_remove("NO_COLOR").env_remove("DELPHI_REDUCE_MOTION").env_remove("DELPHI_UI");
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

/// The prompt line under a card (spec 146 §19.1 item 2).
const AMBER_PROMPT: &str = "allow? y = allow";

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
    assert!(!e.ws.join("local/sessions/m1/research/009-line.json").exists());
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
    let e = setup(vec![draft_spec(), reply_text("Drafted missions/m1/research/009-line.json.")], 60);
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
    assert!(!e.ws.join("local/sessions/m1/research/009-line.json").exists());
    // `y` allows once, as `tty_confirm` (spec 146 §19.1 item 3, 058 §27).
    c.keys("y\r");
    c.wait_for(": approved");
    c.wait_for("Drafted missions/m1/research/009-line.json.");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    assert!(e.ws.join("local/sessions/m1/research/009-line.json").exists(), "an allowed card writes the spec");
    let out = c.out();
    let after = out.rsplit(": approved").next().unwrap_or("");
    assert!(!after.contains(AMBER_PROMPT), "no prompt after the answer:\n{out}");
    assert!(out.contains("allow? y = allow  (a = similar, s = this session, d = details, Enter = deny"), "the prompt:\n{out}");
}

/// One architect card on a pseudo-terminal: `(env, typed after the prompt is up and its guard has passed, whether it was written)`.
fn card_and_type(envs: &[(&str, &str)], typed: &[&str]) -> (Env, String, bool) {
    let e = setup(vec![draft_spec(), reply_text("Drafted specs/009-line.md.")], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], envs);
    c.ratify();
    c.keys("@architect Draft a spec called 009-line\r");
    c.wait_for(AMBER_PROMPT);
    std::thread::sleep(Duration::from_millis(900));
    for t in typed {
        c.keys(t);
        std::thread::sleep(Duration::from_millis(900));
    }
    let written = e.ws.join("local/sessions/m1/research/009-line.json").exists();
    let out = c.out();
    c.keys("/stop\r");
    c.keys("/quit\r");
    let _ = c.wait_exit();
    (e, out, written)
}

#[test]
fn spec_146_a8_a_card_is_allowed_with_y() {
    for answer in ["y\r", "yes\r", "/y\r", "a\r", "/a\r"] {
        let (_e, out, written) = card_and_type(&[], &[answer]);
        assert!(written && out.contains(": approved"), "`{}` allows:\n{out}", answer.trim());
    }
    // This card (a file write) offers no "this session" scope: the daemon's offer is respected, the card stays and the prompt comes again.
    for answer in ["s\r", "/s\r"] {
        let (_e, out, written) = card_and_type(&[], &[answer]);
        assert!(!written && !out.contains(": approved") && out.contains("does not offer that answer"), "`{}`:\n{out}", answer.trim());
    }
    // `\yes` is chat `yes` and `ok` is chat: neither answers the card, and the prompt comes again under each.
    let e = setup(vec![draft_spec(), reply_text("Drafted specs/009-line.md.")], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.ratify();
    c.keys("@architect Draft a spec called 009-line\r");
    c.wait_for(AMBER_PROMPT);
    std::thread::sleep(Duration::from_millis(900));
    c.keys("\\yes\r");
    c.wait_n(AMBER_PROMPT, 2);
    c.keys("ok\r");
    c.wait_n(AMBER_PROMPT, 3);
    assert!(!e.ws.join("local/sessions/m1/research/009-line.json").exists() && !c.out().contains(": approved"), "{}", c.out());
    c.keys("n\r");
    c.wait_for(": denied");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
}

#[test]
fn spec_146_a8_early_input_is_never_an_answer() {
    // typed before the prompt, and typed inside the guard
    let e = setup(vec![draft_spec(), reply_text("Drafted specs/009-line.md.")], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.ratify();
    c.keys("@architect Draft a spec called 009-line\ry\r");
    c.wait_for(AMBER_PROMPT);
    std::thread::sleep(Duration::from_millis(900));
    assert!(!e.ws.join("local/sessions/m1/research/009-line.json").exists(), "a `y` queued before the prompt answers nothing:\n{}", c.out());
    c.keys("y\r");
    c.wait_for(": approved");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    // inside the guard: too soon, even when it is handed over after the guard ended
    for envs in [&[][..], &[("DELPHI_CHAT_TEST_DELIVER_DELAY_MS", "600")][..]] {
        let e = setup(vec![draft_spec(), reply_text("Drafted specs/009-line.md.")], 60);
        let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], envs);
        c.ratify();
        c.keys("@architect Draft a spec called 009-line\r");
        c.wait_for(AMBER_PROMPT);
        c.keys("y\r");
        c.wait_for("too soon: type y again");
        std::thread::sleep(Duration::from_millis(1200));
        assert!(!e.ws.join("local/sessions/m1/research/009-line.json").exists() && !c.out().contains(": approved"), "{envs:?}:\n{}", c.out());
        c.keys("/stop\r");
        c.keys("/quit\r");
        let _ = c.wait_exit();
    }
    // a partial `y` typed before the prompt and finished after it: the discard took the `y`, so the line is empty (a deny, not an allow)
    let e = setup(vec![draft_spec(), reply_text("Drafted specs/009-line.md.")], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.ratify();
    c.keys("@architect Draft a spec called 009-line\ry");
    c.wait_for(AMBER_PROMPT);
    std::thread::sleep(Duration::from_millis(900));
    c.keys("\r");
    c.wait_for(": denied");
    assert!(!e.ws.join("local/sessions/m1/research/009-line.json").exists() && !c.out().contains(": approved"), "{}", c.out());
    c.keys("/quit\r");
    let _ = c.wait_exit();
    // a failing discard, at either end: no terminal yes
    for fail in ["1", "2"] {
        let (_e, out, written) = card_and_type(&[("DELPHI_CHAT_TEST_TCFLUSH_FAIL", fail)], &["y\r"]);
        assert!(!written && !out.contains(": approved") && out.contains("could not be cleared"), "discard {fail} failing:\n{out}");
    }
}

#[test]
fn spec_146_a8_no_evidence_means_no_terminal_allow() {
    for env in ["TMUX", "STY", "SSH_TTY"] {
        let (_e, out, written) = card_and_type(&[(env, "x")], &["y\r"]);
        assert!(!written && !out.contains(": approved") && out.contains("approve in the Delphi app"), "{env} set:\n{out}");
    }
}

/// `delphi chat` with a pipe as its standard input (not a terminal), its output and error read together.
struct Piped {
    child: Child,
    stdin: Option<std::process::ChildStdin>,
    out: Arc<Mutex<String>>,
}

impl Piped {
    fn start(home: &Path) -> Piped {
        let mut child = Command::new(DELPHI).args(["chat", "--workspace", "line", "--home"]).arg(home).env("DELPHI_E2E_KEY", KEY).env_remove("DELPHI_SEAT").env_remove("DELPHI_BRIDGE_SOCKET").env_remove("DELPHI_BRIDGE_TOKEN").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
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
        let stdin = child.stdin.take();
        Piped { child, stdin, out }
    }

    fn send(&mut self, line: &str) {
        writeln!(self.stdin.as_mut().unwrap(), "{line}").unwrap();
    }

    fn out(&self) -> String {
        self.out.lock().unwrap().clone()
    }

    fn wait_n(&self, needle: &str, n: usize) {
        let deadline = Instant::now() + Duration::from_secs(40);
        while self.out().matches(needle).count() < n {
            assert!(Instant::now() < deadline, "timed out waiting for `{needle}` (x{n}):\n{}", self.out());
            std::thread::sleep(Duration::from_millis(40));
        }
    }

    fn wait_for(&self, needle: &str) {
        self.wait_n(needle, 1);
    }

    /// Close standard input and wait for the console to leave: its exit code and everything it wrote.
    fn finish(mut self) -> (i32, String) {
        drop(self.stdin.take());
        let status = self.child.wait().unwrap();
        std::thread::sleep(Duration::from_millis(100));
        (status.code().unwrap_or(-1), self.out())
    }
}

/// Ratify the mock endpoint at a terminal, then stop that daemon: a piped console refuses `/ratify apply` (spec 146 §12.5 item 6),
/// and a daemon started for a terminal talks only to terminals, so the piped console starts its own.
fn ratified_at_a_terminal(e: &Env) {
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.ratify();
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    let (code, said) = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
    assert_eq!(code, 0, "{said}");
}

#[test]
fn spec_146_ac_4_no_card_is_answered_from_a_pipe() {
    let e = setup(vec![draft_spec(), reply_text("The write was not allowed.")], 3);
    ratified_at_a_terminal(&e);
    let mut p = Piped::start(&e.home);
    p.wait_for("/help for commands");
    p.send("@architect Draft a spec called 009-line");
    p.wait_for("answer it in the app, or run delphi chat at a terminal");
    std::thread::sleep(Duration::from_millis(400));
    for answer in ["y", "/y", "/approve y", "yes"] {
        p.send(answer);
    }
    p.wait_for("no card is answered from a pipe");
    // Nobody else answers it, so it times out and is denied; the file is never written.
    p.wait_for(": timed_out");
    p.wait_for("✓ t_0001 done");
    let (code, all) = p.finish();
    assert_eq!(code, 0, "{all}");
    assert!(!all.contains(": approved") && !all.contains("allow? y = allow"), "{all}");
    // `/approve y` is no answer at all, not even a refused one (the exact matcher is the only way a line answers a card)
    assert_eq!(all.matches("no card is answered from a pipe").count(), 3, "{all}");
    assert_eq!(all.matches("a card is answered by exactly y, a, s, n or d").count(), 1, "{all}");
    assert!(!e.ws.join("local/sessions/m1/research/009-line.json").exists());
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
    assert!(!e.ws.join("local/sessions/m1/research/009-line.json").exists(), "the stopped task's action never ran");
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
    assert!(!e.ws.join("local/sessions/m1/research/009-line.json").exists());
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

// ── Spec 146 C2: sessions, the seat and reattach ─────────────────────────────

/// Run `delphi <args> --home <home>` on a terminal of its own to its end (the daemon CLI asks for a terminal, as the console does).
fn on_a_terminal(home: &Path, args: &[&str]) -> (i32, String) {
    let mut p = Pty::start(home, args, &[]);
    let code = p.wait_exit();
    (code, p.out())
}

#[test]
fn spec_146_ac_7_new_session_after_the_ack() {
    let e = setup(vec![reply_text("Reply one."), reply_text("Reply two.")], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.ratify();
    c.keys("list two queue options\r");
    c.wait_for("Reply one.");
    c.wait_for("✓ t_0001 done");
    c.keys("/context\r");
    c.wait_for("the next task is told 2 messages");
    c.keys("/new\r");
    c.wait_for("session 1 began");
    c.keys("/context\r");
    c.wait_for("session 1 · the next task is told");
    let out = c.out();
    assert!(out.contains("Reply one."), "the screen is not cleared:\n{out}");
    // A daemon that cannot be reached: no new session, and the console says so.
    let (code, _) = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
    assert_eq!(code, 0);
    c.keys("/new\r");
    c.wait_for("no new session: ");
    assert_eq!(c.out().matches(" began").count(), 1, "the session was left as it was:\n{}", c.out());
    assert_lines_only(&c.out());
}

#[test]
fn spec_146_ac_7_context_report() {
    let e = setup(vec![reply_text("Reply one.")], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.ratify();
    c.keys("/context\r");
    c.wait_for("nothing is carried, the next task starts clean");
    c.keys("list two queue options\r");
    c.wait_for("✓ t_0001 done");
    c.keys("/context\r");
    c.wait_for("(/context full shows the text)");
    c.keys("/context full\r");
    c.wait_for("list two queue options\r\n");
    c.keys("/export\r");
    c.wait_for("not in delphi chat: `delphi sessions --full`");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
}

#[test]
fn spec_146_ac_7_seat_refused_to_a_second_console_and_never_held_by_the_app() {
    use delphi_core::app_keys::{test_sign, AppKey, KeyStore};
    use delphi_core::client::Client;
    let e = setup(vec![reply_text("unused")], 60);
    // A second console while one drives: refused with spec 136's words and exit code 4, nothing drawn.
    let mut a = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    a.wait_for("/help for commands");
    let pid = pid_in(&a.out());
    let mut b = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    assert_eq!(b.wait_exit(), 4);
    assert!(b.out().contains("A console is already open for \"line\" on ") && !b.out().contains("/help for commands"), "{}", b.out());
    a.keys("/quit\r");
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
    // With the app attached, `delphi chat` opens with no `--take`: the app holds nothing to take.
    let mut t = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    t.wait_for("/help for commands");
    t.keys("/quit\r");
    assert_eq!(t.wait_exit(), 0);
    assert_eq!(app.call("session.ping", json!({})).unwrap(), json!("pong"), "the app keeps its session");
    drop(app);
    unsafe { libc::kill(pid, libc::SIGKILL) };
}

#[test]
fn spec_146_ac_8_chat_reattaches_after_a_daemon_restart() {
    let e = setup(vec![reply_text("First answer."), reply_text("Second answer, after the restart.")], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.ratify();
    let mission = c.out().split("mission ").nth(1).unwrap().split_whitespace().next().unwrap().to_string();
    c.keys("One\r");
    c.wait_for("First answer.");
    c.wait_for("✓ t_0001 done");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    // Attaching again, to the mission named, prints the session it joins.
    let mut c = Pty::start(&e.home, &["chat", "--mission", &mission, "--workspace", "line"], &[]);
    c.wait_for("── this session so far ──");
    c.wait_for("/help for commands");
    let out = c.out();
    assert!(out.contains(&format!("mission {mission}")) && out.contains("› One") && out.contains("First answer."), "{out}");
    // The daemon is stopped and started again behind the console's back: one line says so, and the next line works.
    let (code, said) = on_a_terminal(&e.home, &["daemon", "restart", "--workspace", "line"]);
    assert_eq!(code, 0, "{said}");
    c.wait_for("(the daemon restarted; reattached to mission ");
    c.keys("Two\r");
    c.wait_for("Second answer, after the restart.");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    assert_eq!(c.out().matches("reattached to mission").count(), 1, "{}", c.out());
    assert_lines_only(&c.out());
    let _ = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
}

/// Spec 146 C2 (the flake in AC-8): a daemon told to stop closes its sockets before its process exits and lets go of the workspace
/// lock. A start in that gap used to launch a daemon that found the lock taken and exited 4. Here the test holds the lock, as the
/// stopping daemon would, with no socket answering: the start waits for it and then starts; a lock that stays held is a clear error.
#[test]
fn spec_146_c2_a_start_waits_for_a_stopping_daemon_to_release_the_workspace_lock() {
    use std::os::unix::io::AsRawFd;
    let e = setup(vec![reply_text("unused")], 60);
    let l = delphi_core::spawn::layout(&e.home, &e.ws).unwrap();
    std::fs::create_dir_all(&l.run_dir).unwrap();
    let hold = || {
        let f = std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(&l.lock).unwrap();
        assert_eq!(unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) }, 0);
        f
    };
    // Released 800 ms after the start begins: the start waits, then starts the new daemon.
    let held = hold();
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(800));
        drop(held);
    });
    let began = Instant::now();
    let (code, said) = on_a_terminal(&e.home, &["daemon", "start", "--workspace", "line"]);
    release.join().unwrap();
    assert_eq!(code, 0, "{said}");
    assert!(said.contains("daemon started") && began.elapsed() >= Duration::from_millis(800), "{said}");
    let (code, said) = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
    assert_eq!(code, 0, "{said}");
    let probe = std::fs::OpenOptions::new().read(true).write(true).open(&l.lock).unwrap();
    assert_eq!(unsafe { libc::flock(probe.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) }, 0, "`daemon stop` returns once the lock is let go: {said}");
    drop(probe);
    // Never released: after the bounded wait the start says why, and nothing was started.
    let _held = hold();
    let (code, said) = on_a_terminal(&e.home, &["daemon", "start", "--workspace", "line"]);
    assert_eq!(code, 1, "{said}");
    assert!(said.contains("still holds this workspace's lock") && said.contains("Nothing was started"), "{said}");
    assert!(delphi_core::client::Client::connect(&l.sock).is_err());
}

// ── Spec 146 O1: bare `delphi` opens the app ─────────────────────────────────

/// A stand-in app at `dir/name`, which only its owner can change (as `delphi app` requires of the program it hands a ticket to).
fn stub_app(dir: &Path, name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

/// What the app does with the ticket on its standard input (spec 120 K3): answer the app socket's challenge with `app.pair`.
fn app_pairs(app_sock: &Path, ticket: &str) -> Value {
    use delphi_core::client::Client;
    let mut c = Client::connect(app_sock).unwrap();
    c.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
    let ch = c.next_notification().unwrap();
    let (public_key, _) = delphi_core::app_keys::test_sign(&[9u8; 32], ch["params"]["nonce"].as_str().unwrap(), ch["params"]["instance"].as_str().unwrap(), 1, &app_sock.to_string_lossy());
    c.call("app.pair", json!({"ticket": ticket, "public_key": public_key, "app_version": "0.0.0"})).unwrap()
}

#[test]
fn spec_146_ac_9_delphi_opens_the_app_through_the_app_start_path() {
    let e = setup(vec![reply_text("unused")], 60);
    let dir = std::fs::canonicalize(e._t.path()).unwrap().join("app");
    let ticket = dir.join("ticket");
    // The app writes its ticket down for the test to pair with, and stays up as an app does.
    let app = stub_app(&dir, "delphi-app", &format!("cat > '{t}.part' && mv '{t}.part' '{t}'\nsleep 20", t = ticket.display()));
    let home = e.home.to_str().unwrap();
    // No `--home`: the home is the default one (`DELPHI_HOME`); a display is named for Linux.
    let envs = [("DELPHI_HOME", home), ("DELPHI_APP", app.to_str().unwrap()), ("DISPLAY", ":0")];
    let mut d = Pty::launch(&["--no-onboard", "--workspace", "line"], &envs);
    let deadline = Instant::now() + Duration::from_secs(40);
    let mut answered = 0;
    while !ticket.exists() {
        // The install question of the project history comes first, once (spec 102 §7), answered no; on a proven setup the pairing's
        // `private` offer follows (spec 138b OD-4), answered with Enter, its default.
        let asked = d.out().matches("[Y/n]").count();
        if asked > answered {
            d.keys(if answered == 0 { "n\r" } else { "\r" });
            answered = asked;
        }
        assert!(Instant::now() < deadline, "the app was not started with a ticket:\n{}", d.out());
        std::thread::sleep(Duration::from_millis(40));
    }
    let t = std::fs::read_to_string(&ticket).unwrap();
    let app_sock = delphi_core::spawn::layout(&e.home, &e.ws).unwrap().app_sock;
    let paired = app_pairs(&app_sock, t.trim());
    assert!(paired.to_string().contains("app-"), "{paired}");
    assert_eq!(d.wait_exit(), 0, "{}", d.out());
    let out = d.out();
    assert!(out.contains("opened the Delphi app on workspace \"line\"; delphi chat is the terminal interface"), "{out}");
    assert!(!out.contains("/help for commands"), "no console ran:\n{out}");
    let keys = delphi_core::app_keys::KeyStore::at(&e.home).load().unwrap();
    assert_eq!(keys.len(), 1, "paired as `delphi app` pairs");
    // With `delphi app`'s grants: `read` and `request`, plus `answer` and `control` on a proven setup (spec 138a, #1010).
    assert!(["read", "request"].iter().all(|g| keys[0].grants.iter().any(|k| k == g)), "{:?}", keys[0].grants);
    // `private` exactly when the pairing offered it and Enter took the default (spec 138b OD-4).
    assert_eq!(keys[0].grants.iter().any(|k| k == "private"), out.contains("Give this key `private`? [Y/n]"), "{:?}\n{out}", keys[0].grants);

    // An app that fails at once: one line says why, and `delphi chat` runs.
    let broken = stub_app(&dir, "broken-app", "cat > /dev/null\nexit 3");
    let envs = [("DELPHI_HOME", home), ("DELPHI_APP", broken.to_str().unwrap()), ("DISPLAY", ":0")];
    let mut d = Pty::launch(&["--no-onboard", "--workspace", "line"], &envs);
    // On a proven setup the pairing asks about `private` before it starts the app (spec 138b OD-4): declined here.
    let deadline = Instant::now() + Duration::from_secs(40);
    while !d.out().contains("/help for commands") {
        if d.out().contains("[Y/n]") && !d.out().contains("not given") {
            d.keys("n\r");
            d.wait_for("not given");
        }
        assert!(Instant::now() < deadline, "delphi chat did not start:\n{}", d.out());
        std::thread::sleep(Duration::from_millis(40));
    }
    let out = d.out();
    assert!(out.contains("delphi: the app did not open (") && out.contains("exited at once") && out.contains("so this is delphi chat"), "{out}");
    d.keys("/quit\r");
    assert_eq!(d.wait_exit(), 0);

    // A `--home` other than the default one (a scratch run), or a console flag, stays in the terminal and never starts the app.
    std::fs::remove_file(&ticket).unwrap();
    let elsewhere = dir.join("default-home");
    let cases: [(&[&str], &str); 2] = [(&["--no-onboard", "--workspace", "line", "--home", home], elsewhere.to_str().unwrap()), (&["--no-onboard", "--take", "--workspace", "line"], home)];
    for (args, default_home) in cases {
        let envs = [("DELPHI_HOME", default_home), ("DELPHI_APP", app.to_str().unwrap()), ("DISPLAY", ":0")];
        let mut d = Pty::launch(args, &envs);
        d.wait_for("› ");
        d.keys("/quit\r");
        assert_eq!(d.wait_exit(), 0, "{}", d.out());
        assert!(!ticket.exists() && !d.out().contains("opened the Delphi app"), "{args:?}:\n{}", d.out());
    }
    let _ = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
}

/// `specs/138b` OD-4 (second red-team read of #1049): an agent seat on a terminal (a PTY passes `isatty`) that types Enter for the default
/// yes neither pairs the app with `private` nor grants it: `delphi app`, `delphi app grant <name> private` and `delphi app approve` are
/// refused, no daemon is started, no ticket is made and no key is written.
#[test]
fn spec_138b_an_agent_seat_on_a_terminal_neither_pairs_with_private_nor_grants_it() {
    let t = tempfile::Builder::new().prefix("seat").tempdir_in("/tmp").unwrap();
    let home = t.path().join("h");
    std::fs::create_dir_all(&home).unwrap();
    let app = stub_app(&t.path().join("app"), "delphi-app", &format!("cat > '{}'", t.path().join("ticket").display()));
    for seat in [("DELPHI_BRIDGE_TOKEN", "x"), ("DELPHI_BRIDGE_SOCKET", "/tmp/x.sock")] {
        // `review` (138b P2, red-team read of #1068) is refused the same way.
        for args in [&["app"][..], &["app", "grant", "app-0a1b2c", "private"], &["app", "grant", "app-0a1b2c", "review"], &["app", "approve"]] {
            let mut p = Pty::start(&home, args, &[seat, ("DELPHI_APP", app.to_str().unwrap())]);
            p.keys("\r");
            assert_eq!(p.wait_exit(), 2, "{args:?} {seat:?}:\n{}", p.out());
            let out = p.out();
            assert!(out.contains("agent seat") && !out.contains("[Y/n]"), "{args:?}:\n{out}");
        }
    }
    assert!(!t.path().join("ticket").exists(), "no ticket reached the app");
    assert!(delphi_core::app_keys::KeyStore::at(&home).load().unwrap_or_default().is_empty(), "no key was written");
}

// ── Spec 146-A1 A1-C3: /settings, /pace, /validate and the pipe rule ──────────

/// Each setting with no app path (§12.2, "off-list settings") is changed at a terminal and read back; each change is said once.
#[test]
fn spec_146_ac_14_each_off_list_setting_changed_at_a_terminal_reads_back() {
    let e = setup(vec![reply_text("unused")], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.wait_for("/help for commands");
    // `pace` away from `frugal`.
    c.keys("/pace frugal\r");
    c.wait_for("Frugal: subscription and local providers are used first");
    c.keys("/pace balanced\r");
    c.wait_for("The pace is balanced again");
    c.keys("/pace\r");
    c.wait_for("pace: balanced · /pace sprint");
    // `role_tier.<role>` and `reset <role>`.
    c.keys("/settings set role_tier.architect frontier\r");
    c.wait_for("architect now starts on frontier");
    c.keys("/settings\r");
    c.wait_for("→ frontier  (yours)");
    c.keys("/settings reset architect\r");
    c.wait_for("architect is back to its shipped default");
    // `mission_budget_usd`.
    c.keys("/settings set mission_budget_usd 7\r");
    c.wait_for("budget ceiling is now $7.00");
    c.keys("/settings\r");
    c.wait_for("budget ceiling $7.00 · spent");
    // `solo` off.
    c.keys("/solo on\r");
    c.wait_for("solo mode on");
    c.keys("/solo off\r");
    c.wait_for("solo mode off");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    let out = c.out();
    for said in ["architect now starts on frontier", "budget ceiling is now $7.00", "The pace is balanced again"] {
        assert_eq!(out.matches(said).count(), 1, "said once, from the daemon's event: {said}\n{out}");
    }
    assert_lines_only(&out);
    let _ = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
}

#[test]
fn spec_146_ac_15_a_piped_pace_sprint_is_refused_and_nothing_changes() {
    let e = setup(vec![reply_text("unused")], 60);
    let mut p = Piped::start(&e.home);
    p.wait_for("/help for commands");
    p.send("/pace sprint");
    p.wait_for("/pace sprint is refused from a pipe");
    p.send("/pace");
    p.wait_for("pace: balanced");
    // A move toward frugal narrows, and is sent from a pipe too.
    p.send("/pace frugal");
    p.wait_for("Frugal: subscription and local providers are used first");
    p.send("/pace balanced");
    p.wait_for("/pace balanced is refused from a pipe");
    p.send("/pace");
    p.wait_for("pace: frugal");
    let (code, out) = p.finish();
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("Sprint: work goes") && !out.contains("The pace is balanced again"), "nothing changed: {out}");
}

#[test]
fn spec_146_ac_22_a_piped_permissions_set_is_refused_and_the_mode_is_unchanged() {
    let e = setup(vec![reply_text("unused")], 60);
    let mut p = Piped::start(&e.home);
    p.wait_for("/help for commands");
    p.send("/permissions mission-auto");
    p.wait_for("/permissions <mode> is refused from a pipe (standard input is not a terminal)");
    p.send("/solo");
    p.wait_for("from a pipe, say /solo on");
    p.send("/permissions");
    p.wait_for("mode: default");
    let (code, out) = p.finish();
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("mode is now") && !out.contains("solo mode"), "nothing was sent: {out}");
}

#[test]
fn spec_146_ac_17_a_held_entry_is_ratified_by_its_number_and_is_noted_not_validated() {
    let e = setup(vec![reply_text("unused")], 60);
    let held = e.ws.join("local/pending/web/example.org/held-page.md");
    std::fs::create_dir_all(held.parent().unwrap()).unwrap();
    std::fs::write(&held, "---\ntitle: \"A held page\"\nsource_url: \"https://example.org/held\"\nsource_class: \"blog\"\nretrieved: \"2026-12-01\"\n---\nThe held page's body.\n").unwrap();
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.wait_for("/help for commands");
    c.keys("/validate ratify 1\r");
    c.wait_for("run /validate first to list held research");
    c.keys("/validate\r");
    c.wait_for("1 held entry. None is in the knowledge base until you ratify it.");
    c.wait_for("  1. [blog] A held page · https://example.org/held");
    c.keys("/validate ratify 2\r");
    c.wait_for("no held entry #2");
    c.keys("/validate ratify 1\r");
    c.wait_for("ratified (now searchable, noted, not validated) example.org/held-page.md");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    assert!(!held.exists(), "the held page left the pending folder");
    let kept = std::fs::read_to_string(e.ws.join("local/knowledge/web/example.org/held-page.md")).unwrap();
    assert!(kept.contains("The held page's body."), "{kept}");
    let _ = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
}

/// Spec 146-A2, row 7 of §5.1 (kept at a terminal): `/build` starts a build through `build.start` and says that the operator is
/// asked before anything is merged; `/build --optimistic` says the merge waits for the review of each recorded decision.
#[test]
fn spec_146_a2_chat_build_starts_a_build_and_optimistic_says_the_merge_waits_for_review() {
    let e = setup(vec![reply_text("Nothing to change.")], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.ratify();
    c.keys("/build\r");
    c.wait_for("/build needs a request");
    c.keys("/build add a comment to src/lib.rs\r");
    c.wait_for(" build started; you will be asked before anything is merged)");
    c.keys("/build --optimistic add a second comment to src/lib.rs\r");
    c.wait_for(" build started; it decides its worktree edits itself and records each; the merge waits for your review of every one (/decisions))");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    assert_lines_only(&c.out());
    let _ = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
}

/// Spec 146-A2, row 11 of §5.1 (kept at a terminal): `/quarantine <role>` stops the daemon dispatching to that role (a prompt to
/// it and a build, when the builder is the role, are refused with the daemon's words) until `/unquarantine <role>`.
#[test]
fn spec_146_a2_chat_quarantine_refuses_the_role_until_unquarantine() {
    let e = setup(vec![reply_text("Scout here.")], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.ratify();
    c.keys("/quarantine scout\r");
    c.wait_for("Agent 'scout' quarantined.");
    c.keys("@scout say hello\r");
    c.wait_for("Agent 'scout' is quarantined.");
    c.keys("/quarantine builder\r");
    c.wait_for("Agent 'builder' quarantined.");
    c.keys("/build add a comment to src/lib.rs\r");
    c.wait_for("Agent 'builder' is quarantined.");
    assert!(!c.out().contains("build started"), "a quarantined builder starts no build:\n{}", c.out());
    c.keys("/unquarantine scout\r");
    c.wait_for("Agent 'scout' unquarantined.");
    c.keys("@scout say hello\r");
    c.wait_for("Scout here.");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    assert_lines_only(&c.out());
    let _ = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
}

/// Spec 146 T1, rows 20 and 24 of §5.1 (kept at a terminal): at a terminal, `/permissions <mode>` changes the approval mode and
/// `/budget <usd>` the mission's ceiling, and each reads back.
#[test]
fn spec_146_t1_permissions_and_budget_change_at_a_terminal_and_read_back() {
    let e = setup(vec![reply_text("unused")], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.wait_for("/help for commands");
    c.keys("/permissions\r");
    c.wait_for("mode: default · ");
    c.keys("/permissions accept-edits\r");
    c.wait_for("mode is now accept-edits");
    c.keys("/permissions\r");
    c.wait_for("mode: accept-edits · ");
    c.keys("/permissions default\r");
    c.wait_for("mode is now default");
    c.keys("/budget 9\r");
    c.wait_for("ceiling is now $9.00");
    c.keys("/budget\r");
    c.wait_for("ceiling $9.00 · spent");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    assert_lines_only(&c.out());
    let _ = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
}

// ── Spec 146-A3 and 146-A4: the rows kept at a terminal, each act shown succeeding ──

/// The one mission of the workspace (a chat opens it) and its directory.
fn the_mission(ws: &Path) -> (String, PathBuf) {
    let all = delphi_core::sessions::dirs(ws);
    assert_eq!(all.len(), 1, "one mission: {all:?}");
    all.into_iter().next().unwrap()
}

/// A line of `out` that ends with `tail`, its first word: the id a command printed before it.
fn id_before(out: &str, tail: &str) -> String {
    let line = out.lines().find(|l| l.contains(tail)).unwrap_or_else(|| panic!("no `{tail}` in:\n{out}"));
    line[..line.find(tail).unwrap()].split_whitespace().last().unwrap().to_string()
}

/// Spec 146-A4 §15.2, row 9 (timers kept at a terminal): a timer set with chat `/timer`, listed, and cancelled, with
/// `delphi timers list` agreeing at each step.
#[test]
fn spec_146_a4_chat_timer_sets_lists_and_cancels_and_delphi_timers_agrees() {
    let e = setup(vec![reply_text("unused")], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.wait_for("/help for commands");
    c.keys("/timer 20m check the release notes\r");
    c.wait_for(" set: wakes orchestrator at ");
    let id = id_before(&c.out(), " set: wakes orchestrator at ");
    c.keys("/timer list\r");
    c.wait_for("1 pending timer(s)");
    c.wait_for("check the release notes");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    let (code, listed) = on_a_terminal(&e.home, &["timers", "list", "--workspace", "line"]);
    assert_eq!(code, 0, "{listed}");
    assert!(listed.contains("1 pending timer(s)") && listed.contains(&id) && listed.contains("orchestrator") && listed.contains("check the release notes"), "delphi timers agrees:\n{listed}");
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.wait_for("/help for commands");
    c.keys(&format!("/timer cancel {id}\r"));
    c.wait_for(&format!("{id}: cancelled"));
    c.keys("/timer list\r");
    c.wait_for("0 pending timer(s)");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    assert_lines_only(&c.out());
    let (code, listed) = on_a_terminal(&e.home, &["timers", "list", "--workspace", "line"]);
    assert_eq!(code, 0, "{listed}");
    assert!(listed.contains("0 pending timer(s)") && listed.contains(&id) && listed.contains("cancelled by"), "delphi timers agrees:\n{listed}");
    let _ = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
}

/// Spec 146-A3 §14.3, row 43: chat `/pace` moves to `sprint` and to `frugal`, each read back from `settings.get` (`/pace` and
/// `/settings`).
#[test]
fn spec_146_a3_chat_pace_moves_to_sprint_and_to_frugal_and_reads_back() {
    let e = setup(vec![reply_text("unused")], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.wait_for("/help for commands");
    c.keys("/pace\r");
    c.wait_for("pace: balanced");
    c.keys("/pace sprint\r");
    c.wait_for("Sprint: work goes to the providers that are running freely");
    c.keys("/pace\r");
    c.wait_for("pace: sprint");
    c.keys("/settings\r");
    c.wait_for("pace sprint  (/pace)");
    c.keys("/pace frugal\r");
    c.wait_for("Frugal: subscription and local providers are used first");
    c.keys("/pace\r");
    c.wait_for("pace: frugal");
    c.keys("/settings\r");
    c.wait_for("pace frugal  (/pace)");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    assert_lines_only(&c.out());
    let _ = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
}

/// The orchestrator proposes a setting without quoting the operator: `change_setting` records it as a suggestion, not a change.
fn suggest(key: &str, value: &str, reason: &str) -> String {
    let args = json!({"key": key, "value": value, "reason": reason});
    reply(json!({"type": "tool_use", "id": format!("s_{key}"), "name": "change_setting", "input": {}}), json!({"type": "input_json_delta", "partial_json": args.to_string()}), "tool_use")
}

/// Spec 146-A3 §14.3, row 41: chat `/settings set` and `reset` on a role tier, each read back; and two real proposals (made by
/// the orchestrator's `change_setting`), one accepted (the change applied and read back) and one dismissed (the setting unchanged).
#[test]
fn spec_146_a3_chat_settings_set_reset_and_a_real_proposal_accepted_and_one_dismissed() {
    let e = setup(vec![suggest("role_tier.architect", "frontier", "the drafts need more depth"), reply_text("Suggested."), suggest("role_tier.builder", "frontier", "the edits are hard"), reply_text("Suggested again.")], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.ratify();
    // The role's line of the last `/settings` printed, once the n-th has been.
    let role_line = |c: &Pty, n: usize, role: &str| -> String {
        c.wait_n("what each role starts on", n);
        c.wait_n("change one: /settings set", n);
        let last = c.out().rsplit("what each role starts on").next().unwrap().to_string();
        last.lines().find(|l| l.trim_start().starts_with(&format!("{role} "))).unwrap_or_else(|| panic!("no {role} line:\n{last}")).to_string()
    };
    c.keys("/settings set role_tier.strategist frontier\r");
    c.wait_for("strategist now starts on frontier");
    c.keys("/settings\r");
    assert!(role_line(&c, 1, "strategist").ends_with("→ frontier  (yours)"), "set reads back");
    c.keys("/settings reset strategist\r");
    c.wait_for("strategist is back to its shipped default");
    c.keys("/settings\r");
    let line = role_line(&c, 2, "strategist");
    assert!(!line.contains('→') && !line.contains("(yours)"), "reset reads back as the shipped tier: {line}");
    // Two proposals, made by the model and waiting for the operator.
    c.keys("Should the architect start higher?\r");
    c.wait_for("✓ t_0001 done");
    c.keys("And the builder?\r");
    c.wait_for("✓ t_0002 done");
    c.keys("/settings\r");
    c.wait_for("waiting for your yes:");
    c.wait_for("role_tier.builder → frontier");
    let out = c.out();
    let (arch, build) = (id_before(&out, "role_tier.architect → frontier"), id_before(&out, "role_tier.builder → frontier"));
    c.keys(&format!("/settings accept {arch}\r"));
    c.wait_for("architect now starts on frontier");
    c.keys(&format!("/settings dismiss {build}\r"));
    c.wait_for(&format!("dismissed sg_{build}"));
    c.keys("/settings\r");
    assert!(role_line(&c, 4, "architect").ends_with("→ frontier  (yours)"), "the accepted proposal applied");
    let line = role_line(&c, 4, "builder");
    assert!(!line.contains('→'), "the dismissed one changed nothing: {line}");
    let last = c.out().rsplit("what each role starts on").next().unwrap().to_string();
    assert!(!last.contains("waiting for your yes"), "neither waits any more:\n{last}");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    assert_lines_only(&c.out());
    let _ = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
}

/// Spec 146-A3 §14.3, row 28: chat `/validate` lists held entries, `pass` promotes the one whose source the list trusts, `discard`
/// deletes one by its number, and a number from another project's list is refused (`ratify` by number is
/// `spec_146_ac_17_a_held_entry_is_ratified_by_its_number_and_is_noted_not_validated`).
#[test]
fn spec_146_a3_chat_validate_passes_and_discards_held_entries_and_refuses_another_projects_number() {
    let e = setup(vec![reply_text("unused")], 60);
    let pending = e.ws.join("local/pending/web");
    let held = |host: &str, file: &str, title: &str, url: &str, class: &str| {
        let p = pending.join(host).join(file);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, format!("---\ntitle: \"{title}\"\nsource_url: \"{url}\"\nsource_class: \"{class}\"\nretrieved: \"2026-12-01\"\n---\n{title}'s body.\n")).unwrap();
        p
    };
    // Five weak pages: as many as make the weekly research nudge due (`research_digest::THRESHOLD`), so opening the mission writes
    // its record, `local/digest.json`, in the same step and right after the automatic pass (`research_nudge`).
    let weak: Vec<_> = (1..=5).map(|n| held("example.org", &format!("weak-{n}.md"), &format!("Weak page {n}"), &format!("https://example.org/weak-{n}"), "blog")).collect();
    let digest = e.ws.join("local/digest.json");
    assert!(!digest.exists());
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.wait_for("/help for commands");
    // The page from a trusted source is written only once that pass is over (its record is on disk), so it is still held when
    // /validate lists it: the automatic pass would otherwise promote it first. A definite event, not a timer.
    let deadline = Instant::now() + Duration::from_secs(30);
    while !digest.exists() {
        assert!(Instant::now() < deadline, "opening the mission did not finish the automatic pass:\n{}", c.out());
        std::thread::sleep(Duration::from_millis(20));
    }
    let trusted = held("www.britannica.com", "topic-x.md", "A trusted page", "https://www.britannica.com/topic/x", "reputable");
    c.keys("/validate\r");
    c.wait_for("6 held entries. None is in the knowledge base until you ratify it.");
    c.wait_for("  1. [blog] Weak page 1 · https://example.org/weak-1");
    c.wait_for("  6. [reputable] A trusted page · https://www.britannica.com/topic/x");
    // A number from the workspace's list does not name an entry of another project's.
    c.keys("/validate project=proj discard 1\r");
    c.wait_for("run /validate project=proj first to list held research (asked for #1)");
    assert!(weak.iter().all(|w| w.exists()), "nothing was discarded");
    c.keys("/validate pass\r");
    c.wait_for("the validator pass promoted 1 page whose source the list now trusts");
    assert!(!trusted.exists() && weak.iter().all(|w| w.exists()), "only the page from a trusted source left the pending folder");
    let kept = std::fs::read_to_string(e.ws.join("local/knowledge/web/www.britannica.com/topic-x.md")).unwrap();
    assert!(kept.contains("A trusted page's body."), "{kept}");
    c.keys("/validate discard 1\r");
    c.wait_for("run /validate first to list held research (asked for #1)");
    c.keys("/validate\r");
    c.wait_for("5 held entries. None is in the knowledge base until you ratify it.");
    c.keys("/validate discard 1\r");
    c.wait_for("discarded example.org/weak-1.md");
    c.keys("/validate\r");
    c.wait_for("4 held entries. None is in the knowledge base until you ratify it.");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    assert!(!weak[0].exists() && !e.ws.join("local/knowledge/web/example.org/weak-1.md").exists(), "discarded, and not kept");
    assert!(weak[1..].iter().all(|w| w.exists()), "only the one named was discarded");
    assert_lines_only(&c.out());
    let _ = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
}

/// Answer a `[type yes]` question on a terminal: run `delphi <args> --home <home>`, type `answer` when asked, and return the exit
/// code and everything printed.
fn answered(home: &Path, args: &[&str], answer: &str) -> (i32, String) {
    let mut p = Pty::start(home, args, &[]);
    p.wait_for("[type yes]");
    p.keys(&format!("{answer}\r"));
    let code = p.wait_exit();
    (code, p.out())
}

/// Spec 146-A3 §14.3, row 29: `delphi retro accept` is refused while the daemon has the mission open, and nothing is applied; after a
/// clean stop it is accepted with a typed yes, and the rule is still there after the daemon starts again. `reject` applies nothing.
#[test]
fn spec_146_a3_delphi_retro_accept_waits_for_a_stopped_daemon_and_a_typed_yes_and_reject_applies_nothing() {
    let e = setup(vec![reply_text("unused")], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.wait_for("/help for commands");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    let _ = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
    // Two proposals in the mission, as the orchestrator's retro records them.
    let (mid, dir) = the_mission(&e.ws);
    {
        let mut log = delphi_core::log::EventLog::open(&dir, delphi_core::log::LogOptions::default()).unwrap();
        for text in ["Run the formatter before every commit.", "Never mind this one."] {
            let mut ev = delphi_core::event::EventEnvelope::new(&mid, "learn.proposed", json!({"op": "add", "scope": "workspace", "text": text, "rationale": "two style failures", "target": "", "tier": "L3"}));
            ev.agent = Some("orchestrator".into());
            log.append(ev).unwrap();
        }
    }
    let rules = e.ws.join("local/ratified/heuristics.md");
    let has_rule = || std::fs::read_to_string(&rules).unwrap_or_default().contains("Run the formatter before every commit");
    // The daemon holds the mission: the accept is refused after the yes, and nothing is written.
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line", "--mission", &mid], &[]);
    c.wait_for("/help for commands");
    let (code, out) = answered(&e.home, &["retro", "accept", &format!("{mid}/p1"), "--workspace", "line"], "yes");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("the daemon has mission") && out.contains("delphi daemon stop"), "{out}");
    assert!(!has_rule(), "nothing was applied while the daemon ran");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    let _ = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
    // Anything but a typed yes changes nothing.
    let (code, out) = answered(&e.home, &["retro", "accept", &format!("{mid}/p1"), "--workspace", "line"], "y");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("not confirmed; nothing was changed") && !has_rule(), "{out}");
    // After a clean stop, with a typed yes.
    let (code, out) = answered(&e.home, &["retro", "accept", &format!("{mid}/p1"), "--workspace", "line"], "yes");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(&format!("ratified {mid}/p1 into the workspace rules")), "{out}");
    assert!(has_rule(), "the rule is written");
    // Reject applies nothing.
    let before = std::fs::read(&rules).unwrap();
    let (code, out) = answered(&e.home, &["retro", "reject", &format!("{mid}/p2"), "--workspace", "line"], "yes");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(&format!("rejected {mid}/p2; nothing was changed")), "{out}");
    assert_eq!(std::fs::read(&rules).unwrap(), before, "a rejection writes no rule");
    // The daemon starts again on the mission; the rule is still there and neither proposal waits.
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line", "--mission", &mid], &[]);
    c.wait_for("/help for commands");
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    let _ = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
    assert!(has_rule(), "the rule survives a restart");
    let (code, listed) = on_a_terminal(&e.home, &["retro", "list", "--workspace", "line"]);
    assert_eq!(code, 0, "{listed}");
    assert!(!listed.contains(&format!("{mid}/p1")) && !listed.contains(&format!("{mid}/p2")), "both are resolved:\n{listed}");
    let log = delphi_core::log::replay(&dir).unwrap();
    let resolved: Vec<(String, String)> = log.iter().filter(|e| e.kind == "learn.proposal_resolved").map(|e| (e.payload["id"].as_str().unwrap_or("").to_string(), e.payload["resolution"].as_str().unwrap_or("").to_string())).collect();
    assert_eq!(resolved, vec![("p1".to_string(), "accepted".to_string()), ("p2".to_string(), "rejected".to_string())]);
}

/// Spec 146-A3 §14.3, row 30: the shipped `delphi teach` at a terminal, with its typed yes, writes the lesson with its provenance
/// (typed by the operator at a terminal), and it persists; without the yes nothing is written.
#[test]
fn spec_146_a3_delphi_teach_at_a_terminal_with_a_typed_yes_keeps_the_lesson_with_its_provenance() {
    let e = setup(vec![reply_text("unused")], 60);
    let lessons = e.ws.join("local/memory/agents/builder/lessons.md");
    let before = std::fs::read_to_string(&lessons).unwrap_or_default();
    let lesson = "T: before a release D: regenerate the reference docs";
    let (code, out) = answered(&e.home, &["teach", "builder", lesson, "--goal", "the docs test fails otherwise", "--workspace", "line"], "no");
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("not confirmed; nothing was written"), "{out}");
    assert_eq!(std::fs::read_to_string(&lessons).unwrap_or_default(), before, "nothing was written without the yes");
    let (code, out) = answered(&e.home, &["teach", "builder", lesson, "--goal", "the docs test fails otherwise", "--workspace", "line"], "yes");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("origin:   operator-terminal (typed by you)") && out.contains("taught builder ") && out.contains("as user_ratified (you typed yes)"), "{out}");
    let kept = std::fs::read_to_string(&lessons).unwrap();
    assert!(kept.contains("regenerate the reference docs") && kept.contains("the docs test fails otherwise") && kept.contains("operator-terminal"), "the lesson is kept with its goal and origin:\n{kept}");
    // It persists: a later read of the role's lessons lists it.
    let o = Command::new(DELPHI).args(["learn", "lessons", "builder", "--workspace", "line", "--home"]).arg(&e.home).stdin(Stdio::null()).output().unwrap();
    assert!(o.status.success() && String::from_utf8_lossy(&o.stdout).contains("regenerate the reference docs"), "{}", String::from_utf8_lossy(&o.stdout));
}

/// Spec 146 §2.2 item 4 (T1's finding): line mode cuts a reply longer than a screenful, saves it whole with the mission, and `/more`
/// prints the rest.
#[test]
fn spec_146_t1_fix_a_long_reply_is_cut_saved_whole_and_more_prints_the_rest() {
    let long: String = (1..=30).map(|i| format!("reply line {i:02}\n")).collect();
    let e = setup(vec![reply_text(&long)], 60);
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.ratify();
    c.keys("/more\r");
    c.wait_for("nothing more: the last reply was shown whole");
    c.keys("@scout list thirty lines\r");
    c.wait_for("✓ t_0001 done");
    let out = c.out();
    assert!(out.contains("reply line 24") && !out.contains("reply line 25"), "cut after a screenful:\n{out}");
    assert!(out.contains("… 6 more lines · missions/") && out.contains("/replies/t_0001.md   /more prints them"), "{out}");
    c.keys("/more\r");
    c.wait_for("reply line 30");
    let after = c.out().rsplit("/more").next().unwrap().to_string();
    assert!((25..=30).all(|i| after.contains(&format!("reply line {i:02}"))), "/more prints the rest:\n{after}");
    c.keys("/more\r");
    c.wait_n("nothing more: the last reply was shown whole", 2);
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    assert_lines_only(&c.out());
    let (_, dir) = the_mission(&e.ws);
    let saved = std::fs::read_to_string(dir.join("replies/t_0001.md")).unwrap();
    assert!(saved.contains("reply line 01") && saved.contains("reply line 30"), "saved whole:\n{saved}");
    let _ = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
}

// ── Spec 146 §17 (146-A6) ────────────────────────────────────────────────────

/// `[mcp] enabled` as `config.toml` says it now.
fn mcp_enabled(ws: &Path) -> Option<bool> {
    let text = std::fs::read_to_string(ws.join("config.toml")).unwrap();
    toml::from_str::<toml::Table>(&text).unwrap().get("mcp").and_then(|m| m.get("enabled")).and_then(|v| v.as_bool())
}

/// AC-A6-1 (G1, row 67): `delphi mcp --enable off` then `on`, with a daemon, sets `[mcp] enabled` through `mcp.set` and prints the state
/// the daemon reports; with the daemon stopped, `config.toml` is byte for byte unchanged and the message names the cures.
#[test]
fn spec_146_ac_a6_1_mcp_enable_sets_the_switch_through_the_daemon_and_fails_closed_without_one() {
    let e = setup(vec![reply_text("unused")], 60);
    let (code, out) = on_a_terminal(&e.home, &["daemon", "start", "--workspace", "line"]);
    assert_eq!(code, 0, "{out}");
    let (code, out) = on_a_terminal(&e.home, &["mcp", "--enable", "off", "--workspace", "line"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("host tools are off ([mcp] enabled = false"), "{out}");
    assert_eq!(mcp_enabled(&e.ws), Some(false));
    let (code, out) = on_a_terminal(&e.home, &["mcp", "--enable", "on", "--workspace", "line"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("host tools are on ([mcp] enabled = true"), "{out}");
    assert_eq!(mcp_enabled(&e.ws), Some(true));
    let (code, out) = on_a_terminal(&e.home, &["mcp", "--enable", "maybe", "--workspace", "line"]);
    assert_eq!(code, 2, "{out}");
    let (code, _) = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
    assert_eq!(code, 0);
    let before = std::fs::read(e.ws.join("config.toml")).unwrap();
    let (code, out) = on_a_terminal(&e.home, &["mcp", "--enable", "off", "--workspace", "line"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("Nothing was changed") && out.contains("delphi daemon start") && out.contains("[mcp] enabled"), "{out}");
    assert_eq!(std::fs::read(e.ws.join("config.toml")).unwrap(), before, "config.toml is byte for byte unchanged");
    let (code, out) = on_a_terminal(&e.home, &["daemon", "status", "--workspace", "line"]);
    assert!(code == 0 && out.contains("not running"), "no daemon was started:\n{out}");
}

/// AC-A6-4 (G4, row 71): spec 102's first-run history notice. An attach through a pipe fails the gate: nothing is printed or marked.
/// The first attach on a terminal prints it and marks it; the second prints nothing.
#[test]
fn spec_146_ac_a6_4_chat_shows_the_history_notice_once_on_a_gated_attach() {
    const NOTICE: &str = "Delphi is keeping a history of your prompts";
    let e = setup(vec![reply_text("unused")], 60);
    std::fs::create_dir_all(e.ws.join("local")).unwrap();
    std::fs::write(e.ws.join("local/history.consent"), "yes\n").unwrap();
    let p = Piped::start(&e.home);
    p.wait_for("/help for commands");
    let (_, all) = p.finish();
    assert!(!all.contains(NOTICE), "a pipe fails the gate:\n{all}");
    assert!(!e.ws.join("local/history.noticed").exists(), "and marks nothing");
    let mut c = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    c.wait_for(NOTICE);
    c.keys("/quit\r");
    assert_eq!(c.wait_exit(), 0);
    assert!(e.ws.join("local/history.noticed").exists(), "marked once written");
    let mut again = Pty::start(&e.home, &["chat", "--workspace", "line"], &[]);
    again.wait_for("/help for commands");
    std::thread::sleep(Duration::from_millis(400));
    again.keys("/quit\r");
    assert_eq!(again.wait_exit(), 0);
    assert!(!again.out().contains(NOTICE), "the second attach prints nothing:\n{}", again.out());
    let _ = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
}

/// Review t_0009 P1 item 3: a real `delphi mcp --enable` run with an agent-seat or host-agent marker set is refused before it opens
/// the daemon's socket, so no console token is ever asked for. A listener stands in at the socket's path and records every
/// connection; the same run without a marker does connect, which shows the probe sees one.
#[test]
fn spec_146_ac_a6_1_a_seat_marker_refuses_mcp_enable_before_any_connection() {
    use std::os::unix::net::UnixListener;
    let e = setup(vec![reply_text("unused")], 60);
    let l = delphi_core::spawn::layout(&e.home, &e.ws).unwrap();
    std::fs::create_dir_all(&l.run_dir).unwrap();
    let _ = std::fs::remove_file(&l.sock);
    let listener = UnixListener::bind(&l.sock).unwrap();
    listener.set_nonblocking(true).unwrap();
    let run = |marker: Option<(&str, &str)>| {
        let mut cmd = Command::new(DELPHI);
        cmd.args(["mcp", "--enable", "off", "--workspace", "line", "--home"]).arg(&e.home);
        for k in delphi_core::registry_lock::HOST_AGENT_MARKERS {
            cmd.env_remove(k);
        }
        if let Some((k, v)) = marker {
            cmd.env(k, v);
        }
        cmd.stdin(Stdio::null()).output().unwrap()
    };
    let before = std::fs::read(e.ws.join("config.toml")).unwrap();
    // Every marker of the shared list, each its own case (review t_0010 P1 item 3).
    for marker in delphi_core::registry_lock::HOST_AGENT_MARKERS.map(|k| (k, "1")) {
        let out = run(Some(marker));
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(2), "{marker:?}: {err}");
        assert!(err.contains("refused") && err.contains("agent seat"), "{marker:?}: {err}");
        assert!(matches!(listener.accept(), Err(ref x) if x.kind() == std::io::ErrorKind::WouldBlock), "{marker:?}: the socket was opened");
    }
    assert_eq!(std::fs::read(e.ws.join("config.toml")).unwrap(), before);
    // Without a marker the run connects (and, answered nothing, changes nothing).
    let home = e.home.clone();
    let child = std::thread::spawn(move || run_unmarked(&home));
    let deadline = Instant::now() + Duration::from_secs(20);
    let conn = loop {
        match listener.accept() {
            Ok((c, _)) => break c,
            Err(_) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            Err(x) => panic!("the unmarked run never connected: {x}"),
        }
    };
    drop(conn);
    let code = child.join().unwrap();
    assert_eq!(code, Some(1), "no answer: not set");
}

fn run_unmarked(home: &Path) -> Option<i32> {
    let mut cmd = Command::new(DELPHI);
    cmd.args(["mcp", "--enable", "off", "--workspace", "line", "--home"]).arg(home);
    for k in delphi_core::registry_lock::HOST_AGENT_MARKERS {
        cmd.env_remove(k);
    }
    cmd.stdin(Stdio::null()).output().unwrap().status.code()
}

/// Every entry under `dir` (folders too), with a file's bytes, sorted by path. Any error reading the tree fails the test, so a part of
/// it that could not be read is never compared as empty.
fn files_under(dir: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap_or_else(|x| panic!("{}: {x}", d.display())) {
            let e = e.unwrap();
            let p = e.path();
            if e.file_type().unwrap().is_dir() {
                stack.push(p.clone());
                out.push((p, None));
            } else {
                out.push((p.clone(), Some(std::fs::read(&p).unwrap())));
            }
        }
    }
    out.sort();
    out
}

/// A page writer that writes nothing: the seeded library is empty, so the page is the claims-only page and no model is asked.
struct NoWriter;

impl delphi_engine::library::page_validate::PageWriter for NoWriter {
    fn rewrite<'a>(&'a self, _: &'a str, _: &'a [String]) -> delphi_engine::library::page_validate::WriterFuture<'a> {
        Box::pin(async { Err("not used".to_string()) })
    }
}

struct NoValidator;

impl delphi_engine::library::page_validate::PageValidator for NoValidator {
    fn validate<'a>(&'a self, _: &'a delphi_engine::library::page_validate::PageQuery) -> delphi_engine::library::page_validate::ValidatorFuture<'a> {
        Box::pin(async { Err("not used".to_string()) })
    }
}

/// Cache a page for `query` in the home's library, as the engine's page search stores one.
fn seed_page(home: &Path, query: &str) -> String {
    let lib = delphi_engine::library::Library::in_home(home);
    let settings = delphi_adapter::config::PagesConfig::default();
    let req = delphi_engine::library::page_search::PageRequest { query, external: false, extra_sources: &[], style: delphi_engine::library::bib::Format::Plain, now: 1_000, settings: &settings, refresh: false, depth: Default::default() };
    let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
    let page = rt.block_on(lib.search_page(&req, &NoWriter, &NoValidator, &delphi_engine::fact_judge::TokenLedger::new(1_000), &|| Ok(()))).unwrap();
    assert!(!page.cached && page.path.exists());
    page.markdown
}

/// Review t_0009 P1 item 4: `delphi pages search --refresh` against the real daemon. A page is cached in the library (by the
/// engine's own page search, with no model: the library is empty); a refresh the daemon refuses (this fixture routes no model to the
/// writer role, so the daemon answers "no model is available for the writer") says "not refreshed", prints no page, and leaves every
/// file of the library byte for byte as it was.
#[test]
fn spec_146_ac_a6_2_a_refused_refresh_on_the_real_daemon_leaves_the_cached_page_as_it_was() {
    let e = setup(vec![reply_text("unused")], 60);
    let (code, out) = on_a_terminal(&e.home, &["daemon", "start", "--workspace", "line"]);
    assert_eq!(code, 0, "{out}");
    let page = seed_page(&e.home, "tides");
    // The whole library tree, not only its pages (review t_0010 P1 item 4).
    let library = e.home.join("library");
    let before = files_under(&library);
    assert!(before.iter().any(|(p, _)| p.extension().is_some_and(|x| x == "md")), "a page was cached: {before:?}");
    let body = page.lines().find(|l| l.trim().len() > 20).expect("the page has a line of text").trim().to_string();
    let (code, out) = on_a_terminal(&e.home, &["pages", "search", "tides", "--refresh", "--workspace", "line"]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("not refreshed") && out.contains("no model is available for the writer"), "{out}");
    assert!(!out.contains("· refreshed"), "{out}");
    assert!(!out.contains(&body), "the refused refresh prints no page: {out}");
    assert_eq!(files_under(&library), before, "the library is unchanged");
    let (code, out) = on_a_terminal(&e.home, &["daemon", "stop", "--workspace", "line"]);
    assert_eq!(code, 0, "{out}");
}
