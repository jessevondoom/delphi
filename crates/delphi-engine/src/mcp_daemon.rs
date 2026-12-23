//! The one thing `delphi mcp` does beyond reading: ask the running daemon to stage a proposal or keep a handoff (`specs/062` §8).
//!
//! * The socket is the daemon's host socket (`<hash>.host.sock`), owned by the same user; its UID check is the authentication.
//! * Nothing here starts a daemon (`specs/154` OD-2). No daemon means `daemon_not_running`; the answer names the command for the
//!   operator and says whether the request may have been sent (`specs/154` §3).
//! * The process, never the model, supplies `session`, `tool` and `cwd`. The daemon decides scope, tier and role rules.

use delphi_core::client::{Client, ClientError};
use delphi_core::proto::Scope;
use serde_json::{json, Value};
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct HostLink {
    sock: PathBuf,
    session: String,
    /// Set from `initialize` while other requests may be in flight (`specs/104` §4), so it sits behind a lock.
    tool: std::sync::Mutex<String>,
    cwd: PathBuf,
    /// The workspace this link was built for, named in `daemon_not_running` so a host that resolved the wrong one can tell
    /// (`specs/006` §3.1, erratum E1). Empty when built from a bare socket.
    workspace: String,
}

impl Clone for HostLink {
    fn clone(&self) -> HostLink {
        HostLink { sock: self.sock.clone(), session: self.session.clone(), tool: std::sync::Mutex::new(self.tool.lock().map(|t| t.clone()).unwrap_or_default()), cwd: self.cwd.clone(), workspace: self.workspace.clone() }
    }
}

/// 16 lowercase hex characters, unpredictable per process (`RandomState` is seeded by the OS).
fn new_session() -> String {
    let mut h = RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    h.write_u32(std::process::id());
    format!("{:016x}", h.finish())
}

impl HostLink {
    /// `ws` is the workspace directory (`<home>/workspaces/<name>`).
    pub fn for_workspace(ws: &Path, cwd: &Path) -> Option<HostLink> {
        let home = ws.parent()?.parent()?;
        let l = delphi_core::spawn::layout(home, ws).ok()?;
        let mut link = HostLink::at(l.host_sock, cwd);
        link.workspace = ws.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        Some(link)
    }

    pub fn at(sock: PathBuf, cwd: &Path) -> HostLink {
        HostLink { sock, session: new_session(), tool: std::sync::Mutex::new("unknown".into()), cwd: cwd.to_path_buf(), workspace: String::new() }
    }

    /// A copy of this link (the same socket, session, tool and folder) to hand to a thread of its own (`specs/109` §13.1 item 3).
    pub fn detached(&self) -> HostLink {
        HostLink { sock: self.sock.clone(), session: self.session.clone(), tool: std::sync::Mutex::new(self.tool.lock().unwrap().clone()), cwd: self.cwd.clone(), workspace: self.workspace.clone() }
    }

    pub fn session(&self) -> &str {
        &self.session
    }

    /// The host's own name from `initialize` `clientInfo.name`: lowercase letters, digits, `-`, `_`, `.`, at most 32; else `unknown`.
    pub fn set_tool(&self, name: Option<&str>) {
        *self.tool.lock().unwrap() = match name.map(str::trim) {
            Some(n) if !n.is_empty() && n.len() <= 32 && n.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) => n.to_ascii_lowercase(),
            _ => "unknown".into(),
        };
    }

    /// The workspace this link was built for (empty when built from a bare socket).
    pub fn workspace(&self) -> &str {
        &self.workspace
    }

    pub fn set_cwd(&mut self, cwd: &Path) {
        self.cwd = cwd.to_path_buf();
    }

    /// Call one `host.*` method. `args` is what the model gave; the caller's identity fields are overwritten here.
    pub fn call(&self, method: &str, args: &Value) -> Result<Value, String> {
        self.call_within(method, args, Duration::from_secs(20))
    }

    /// As [`HostLink::call`], for a method that may take a while (a help request is answered by an agent).
    ///
    /// A failure before the daemon answered is told apart by stage (`specs/154` §3): [`Failure::NotRunning`] and
    /// [`Failure::Unreachable`] before the method's request is written (nothing was sent), [`Failure::NoAnswer`] once the write has
    /// begun (it may have been). The host gets [`failure_answer`]; the raw error goes to the error log only. An error the daemon itself
    /// answered with is passed on as its message, as before.
    ///
    /// At most [`ATTEMPTS`] attempts in all, [`RETRY_PAUSES`] apart, and only after [`Failure::Unreachable`], that is before any byte
    /// of the method's request was written (`specs/154` §5.2): those stages start no job. Once the write has begun nothing is retried.
    pub fn call_within(&self, method: &str, args: &Value, wait: Duration) -> Result<Value, String> {
        self.call_with_writer(method, args, wait, None)
    }

    /// [`HostLink::call_within`] carrying the `writer` bound when the tool call arrived (`specs/001` §6H.6 item 1): set by this
    /// process from the message store's binding, beside `session`, `tool` and `cwd`, never from the model's arguments, which lose any
    /// `writer` they hold.
    pub fn call_with_writer(&self, method: &str, args: &Value, wait: Duration, writer: Option<&Value>) -> Result<Value, String> {
        let mut tries = 1;
        let mut result = self.attempt(method, args, wait, writer);
        while matches!(result, Err(CallError::Failed(Failure::Unreachable, ..))) && tries < ATTEMPTS {
            std::thread::sleep(RETRY_PAUSES[tries - 1]);
            tries += 1;
            result = self.attempt(method, args, wait, writer);
        }
        result.map_err(|e| match e {
            CallError::Answered(message) => message,
            CallError::Failed(f, phase, detail) => {
                if f != Failure::NotRunning {
                    delphi_core::elog::error("mcp", "daemon_call_failed", &detail, json!({"method": method, "phase": phase, "reason": f.word()}));
                }
                failure_answer(f, method, &self.workspace, wait)
            }
        })
    }

    /// One connection, one request: connect, `auth.issue`, `hello`, then the method's write and its reply's read.
    fn attempt(&self, method: &str, args: &Value, wait: Duration, writer: Option<&Value>) -> Result<Value, CallError> {
        let mut c = Client::connect(&self.sock).map_err(|e| {
            let f = if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused) { Failure::NotRunning } else { Failure::Unreachable };
            CallError::Failed(f, "connect", e.to_string())
        })?;
        let before = |e: ClientError| CallError::Failed(Failure::Unreachable, "handshake", e.to_string());
        c.set_read_timeout(Some(wait.min(PRE_WRITE_WAIT))).map_err(|e| before(e.into()))?;
        let token = c.issue_token(Scope::Host).map_err(before)?;
        c.hello(&token).map_err(before)?;
        c.set_read_timeout(Some(wait)).map_err(|e| before(e.into()))?;
        let mut p = args.as_object().cloned().unwrap_or_default();
        p.insert("session".into(), json!(self.session));
        p.insert("tool".into(), json!(*self.tool.lock().unwrap()));
        p.insert("cwd".into(), json!(self.cwd.to_string_lossy()));
        // `specs/062` §3.3.2: no call carries a roots binding until the daemon can check one (Rule 2a); the model cannot supply one.
        p.remove("binding");
        // `specs/001` §6H.6 item 1: the `writer` is this process's, from the binding at arrival; the model cannot supply one.
        p.remove("writer");
        if let Some(w) = writer {
            p.insert("writer".into(), w.clone());
        }
        let id = c.send_request(method, Value::Object(p)).map_err(|e| CallError::Failed(Failure::NoAnswer, "write", e.to_string()))?;
        c.read_response(id).map_err(|e| match e {
            ClientError::Rpc { message, .. } => CallError::Answered(message),
            other => CallError::Failed(Failure::NoAnswer, "read", other.to_string()),
        })
    }
}

/// How many times [`HostLink::call_within`] tries a call whose failure came before the method's request was written (`specs/154` §5.2).
pub const ATTEMPTS: usize = 3;
/// The pauses before the second and the third attempt.
const RETRY_PAUSES: [Duration; 2] = [Duration::from_millis(250), Duration::from_secs(1)];
/// The read timeout of the stages before the write (`auth.issue`, `hello`), so three attempts cannot stack three long waits.
const PRE_WRITE_WAIT: Duration = Duration::from_secs(5);

/// The methods whose first call starts work the host learns the id of only from the answer (`specs/154` §5.2).
const ASK_METHODS: [&str; 2] = ["host.ask_family", "host.review"];

/// Why one call failed: the daemon's own error message, or a [`Failure`] with its stage and the raw error (for the log only).
enum CallError {
    Answered(String),
    Failed(Failure, &'static str, String),
}

/// Why a call through the host socket got no answer from the daemon (`specs/154` §3.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Connecting failed with `NotFound` or `ConnectionRefused`: no daemon is listening.
    NotRunning,
    /// Any other connect error, or a failure in `auth.issue` or `hello`: the method's request was never written.
    Unreachable,
    /// A failure once the method's request write had begun: a failed or partial write, a lost connection, a read timeout.
    NoAnswer,
}

impl Failure {
    pub fn word(self) -> &'static str {
        match self {
            Failure::NotRunning => "daemon_not_running",
            Failure::Unreachable => "daemon_unreachable",
            Failure::NoAnswer => "daemon_no_answer",
        }
    }

    /// Whether the request may have reached the daemon: `no` before its write began, `maybe` from then on.
    pub fn sent(self) -> &'static str {
        match self {
            Failure::NoAnswer => "maybe",
            _ => "no",
        }
    }
}

/// The `host.*` methods that only read, so a second try after `daemon_no_answer` does no harm (`specs/154` §3.2). Built from the
/// daemon's host handlers; a method not listed here, a new one included, is told not to send again.
pub const READ_ONLY_METHODS: &[&str] = &["host.ask_result", "host.help_result", "host.council_status", "host.council_result", "host.council_frame", "host.research_status", "host.research_result", "host.handoff_get"];

/// The stopped case's first line, exactly as hosts have read it (`specs/006` §3.1 erratum E1), kept byte for byte by `specs/154` §3.2.
pub fn not_running_sentence(workspace: &str) -> String {
    let which = if workspace.is_empty() { "this workspace".to_string() } else { format!("workspace `{workspace}`") };
    format!("daemon_not_running: Delphi's daemon is not running for {which}, so nothing was recorded. Start `delphi` in a terminal from the project folder, or keep working in pack mode (roles, specs and memory still read). If this is not the workspace you are working in, start the host session again from the project folder")
}

/// The command that starts this workspace's daemon; without a resolved workspace the flag is left out.
fn start_command(workspace: &str) -> String {
    if workspace.is_empty() {
        "delphi daemon start".to_string()
    } else {
        format!("delphi daemon start --workspace {workspace}")
    }
}

/// `text` and `next` of a failure's answer (`specs/154` §3.2). Every `next` names a command for the operator, never an act for the host.
pub fn failure_text(f: Failure, method: &str, workspace: &str, wait: Duration) -> (String, String) {
    match f {
        Failure::NotRunning => (
            "Delphi is not running for this workspace, so this tool could not run. Roles, skills, specs and memory still work without it.".to_string(),
            format!("Ask the operator to run `{}` in a terminal, then try again.", start_command(workspace)),
        ),
        Failure::Unreachable => (
            "Delphi seems to be running, but it did not accept the connection. Nothing was sent.".to_string(),
            format!("Ask the operator to run `delphi daemon status` in a terminal; if it says stopped, `{}`.", start_command(workspace)),
        ),
        Failure::NoAnswer if ASK_METHODS.contains(&method) => (
            format!("Delphi did not answer within {} seconds. It may still be preparing this question and may start it and spend tokens on it; nothing here can stop it without its id.", wait.as_secs()),
            "Do not ask again yet: a second ask may start a second set of jobs. Tell the operator; they can run `delphi status` in a terminal to see what is running.".to_string(),
        ),
        Failure::NoAnswer => {
            let text = format!("Delphi did not answer within {} seconds. It may have received this request.", wait.as_secs());
            let next = if READ_ONLY_METHODS.contains(&method) {
                "Try once more; if it keeps happening, ask the operator to run `delphi status`."
            } else {
                "Do not send this again: Delphi may already be acting on it. Tell the operator; they can run `delphi status` in a terminal to see what is running."
            };
            (text, next.to_string())
        }
    }
}

/// What the host is told when a call got no answer (`specs/154` §3.2): line 1 is `<word>: <text>` (for the stopped case, today's
/// sentence), line 2 one JSON object with `error`, `sent`, `text`, `next`, `run_by: operator` and `starts_daemon: false`.
pub fn failure_answer(f: Failure, method: &str, workspace: &str, wait: Duration) -> String {
    let (text, next) = failure_text(f, method, workspace, wait);
    let line1 = if f == Failure::NotRunning { not_running_sentence(workspace) } else { format!("{}: {text}", f.word()) };
    let body = json!({"error": f.word(), "sent": f.sent(), "text": text, "next": next, "run_by": "operator", "starts_daemon": false});
    format!("{line1}\n{body}")
}

/// `answer` (a [`failure_answer`]) with its JSON line's `next` replaced; anything else is returned unchanged.
pub fn with_next(answer: &str, next: &str) -> String {
    let Some((line1, rest)) = answer.split_once('\n') else { return answer.to_string() };
    match serde_json::from_str::<Value>(rest) {
        Ok(mut v) if v.is_object() => {
            v["next"] = json!(next);
            format!("{line1}\n{v}")
        }
        _ => answer.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_session_is_sixteen_hex_and_differs_per_link_and_the_tool_name_is_sanitized() {
        let a = HostLink::at(PathBuf::from("/nonexistent"), Path::new("/x"));
        let b = HostLink::at(PathBuf::from("/nonexistent"), Path::new("/x"));
        assert!(a.session().len() == 16 && a.session().chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a.session(), b.session());
        a.set_tool(Some("Claude-Code"));
        assert_eq!(*a.tool.lock().unwrap(), "claude-code");
        a.set_tool(Some("bad name; rm"));
        assert_eq!(*a.tool.lock().unwrap(), "unknown");
    }

    #[test]
    fn no_daemon_is_an_error_that_says_so_and_nothing_is_started() {
        let a = HostLink::at(PathBuf::from("/nonexistent/h.sock"), Path::new("/x"));
        let e = a.call("host.handoff_get", &json!({})).unwrap_err();
        assert!(e.starts_with("daemon_not_running"), "{e}");
    }

    // specs/006 §3.1, erratum E1: the message names the workspace whose daemon was looked for, and keeps its slug first.
    #[test]
    fn no_daemon_names_the_workspace_it_looked_for() {
        let t = tempfile::tempdir().unwrap();
        let ws = t.path().join("workspaces").join("acme");
        std::fs::create_dir_all(&ws).unwrap();
        let link = HostLink::for_workspace(&ws, Path::new("/x")).unwrap();
        assert_eq!(link.workspace(), "acme");
        assert_eq!(link.detached().workspace(), "acme");
        let e = link.call("host.handoff_get", &json!({})).unwrap_err();
        assert!(e.starts_with("daemon_not_running: ") && e.contains("workspace `acme`"), "{e}");
    }

    // ---- specs/154 D1: answers that say what to do when the daemon cannot be reached ----

    use crate::mcp_test_peer::{answer, fake_peer, handshake, json_line};
    use std::io::{BufRead, Read};
    use std::os::unix::net::UnixListener;

    /// AC-D1a: the stopped case keeps today's first line byte for byte, then one JSON line whose `next` names
    /// `delphi daemon start --workspace <name>` for the resolved workspace, and leaves the flag out when none is resolved.
    #[test]
    fn ac_d1a_the_stopped_case_keeps_line_one_and_adds_the_json_line() {
        let t = tempfile::tempdir().unwrap();
        let ws = t.path().join("workspaces").join("acme");
        std::fs::create_dir_all(&ws).unwrap();
        let e = HostLink::for_workspace(&ws, Path::new("/x")).unwrap().call("host.handoff_get", &json!({})).unwrap_err();
        assert_eq!(e.lines().next().unwrap(), not_running_sentence("acme"));
        assert!(not_running_sentence("acme").starts_with("daemon_not_running: Delphi's daemon is not running for workspace `acme`, so nothing was recorded."));
        let v = json_line(&e, "daemon_not_running", "no");
        assert_eq!(v["next"], "Ask the operator to run `delphi daemon start --workspace acme` in a terminal, then try again.");
        assert_eq!(v["text"], "Delphi is not running for this workspace, so this tool could not run. Roles, skills, specs and memory still work without it.");
        let bare = HostLink::at(PathBuf::from("/nonexistent/h.sock"), Path::new("/x")).call("host.handoff_get", &json!({})).unwrap_err();
        assert_eq!(bare.lines().next().unwrap(), not_running_sentence(""));
        assert_eq!(json_line(&bare, "daemon_not_running", "no")["next"], "Ask the operator to run `delphi daemon start` in a terminal, then try again.");
    }

    /// AC-D1b and AC-D1d: each stage against a fake peer, and no case starts anything (the launch seam counts zero).
    #[test]
    fn ac_d1b_and_ac_d1d_each_stage_has_its_word_and_nothing_is_started() {
        let launches = delphi_core::spawn::launches_on_this_thread();
        let short = Duration::from_secs(1);
        let call = |sock: &Path| HostLink::at(sock.to_path_buf(), Path::new("/x")).call_within("host.propose_note", &json!({"text": "x"}), short).unwrap_err();

        // A socket file with nobody listening.
        let dir = tempfile::tempdir().unwrap();
        let stale = dir.path().join("h.sock");
        drop(UnixListener::bind(&stale).unwrap());
        assert!(stale.exists());
        json_line(&call(&stale), "daemon_not_running", "no");

        // A connect error of another kind: a path too long for a socket address.
        let long = dir.path().join("x".repeat(200));
        let v = json_line(&call(&long), "daemon_unreachable", "no");
        assert_eq!(v["text"], "Delphi seems to be running, but it did not accept the connection. Nothing was sent.");
        assert_eq!(v["next"], "Ask the operator to run `delphi daemon status` in a terminal; if it says stopped, `delphi daemon start`.");

        // A peer that drops during `hello`.
        let (_d, sock, seen) = fake_peer(|_, mut r, mut w, _| {
            answer(&mut r, &mut w, json!({"token": "t"}));
            let mut l = String::new();
            let _ = r.read_line(&mut l);
        });
        json_line(&call(&sock), "daemon_unreachable", "no");
        assert_eq!(seen.requests(), 0, "no method request arrived");

        // Closes after reading part of the method request; after reading all of it; reads all of it and never replies.
        let part = fake_peer(|_, mut r, mut w, got| {
            handshake(&mut r, &mut w);
            let mut b = [0u8; 10];
            if r.read_exact(&mut b).is_ok() {
                got.extend_from_slice(&b);
            }
        });
        let all = fake_peer(|_, mut r, mut w, got| {
            handshake(&mut r, &mut w);
            let _ = r.read_until(b'\n', got);
        });
        let silent = fake_peer(|_, mut r, mut w, got| {
            handshake(&mut r, &mut w);
            let _ = r.read_until(b'\n', got);
            let mut rest = Vec::new();
            let _ = r.read_to_end(&mut rest);
        });
        for (name, (_d, sock, seen)) in [("part", part), ("all", all), ("silent", silent)] {
            let e = call(&sock);
            let v = json_line(&e, "daemon_no_answer", "maybe");
            assert_eq!(v["text"], "Delphi did not answer within 1 seconds. It may have received this request.", "{name}");
            std::thread::sleep(Duration::from_millis(50));
            assert_eq!((seen.connections(), seen.requests()), (1, 1), "{name}");
        }
        assert_eq!(delphi_core::spawn::launches_on_this_thread(), launches, "no failure path starts a daemon");
    }

    /// AC-D1f: a read-only method on the list may try once more after `daemon_no_answer`; every other method, and a method name not
    /// on the list, is told not to send again.
    #[test]
    fn ac_d1f_only_a_listed_read_may_try_once_more() {
        let w = Duration::from_secs(20);
        for m in ["host.ask_result", "host.help_result", "host.council_status", "host.council_result", "host.research_result", "host.handoff_get"] {
            assert!(READ_ONLY_METHODS.contains(&m), "{m}");
        }
        for m in READ_ONLY_METHODS {
            assert_eq!(failure_text(Failure::NoAnswer, m, "w", w).1, "Try once more; if it keeps happening, ask the operator to run `delphi status`.", "{m}");
        }
        for m in ["host.propose_note", "host.request_council", "host.cancel_job", "host.handoff_put", "host.something_new"] {
            assert!(failure_text(Failure::NoAnswer, m, "w", w).1.starts_with("Do not send this again: Delphi may already be acting on it."), "{m}");
        }
        // The ask's own, stricter `next` (`specs/154` §5.2, A1).
        for m in ["host.ask_family", "host.review"] {
            assert!(failure_text(Failure::NoAnswer, m, "w", w).1.starts_with("Do not ask again yet: a second ask may start a second set of jobs."), "{m}");
        }
    }

    /// AC-D1d (no start): every process-start call in the three MCP files is on a named allowlist, with its reason.
    #[test]
    fn ac_d1d_the_mcp_files_hold_no_process_start_call_outside_the_allowlist() {
        const ALLOW: &[(&str, &str, &str)] = &[("mcp_daemon.rs", "delphi_core::spawn::layout(", "computes the host socket's path from the workspace; starts nothing")];
        const START: [&str; 7] = ["process::Command", "Command::new(", "spawn::", "starter::", "connect_or_spawn", "launch_", "posix_spawn"];
        for (file, src) in [("mcp_host.rs", include_str!("mcp_host.rs")), ("mcp_daemon.rs", include_str!("mcp_daemon.rs")), ("mcp_serve.rs", include_str!("mcp_serve.rs"))] {
            let code = src.split("\n#[cfg(test)]\nmod ").next().unwrap();
            for (n, line) in code.lines().enumerate() {
                for pat in START {
                    if line.contains(pat) {
                        assert!(ALLOW.iter().any(|(f, call, reason)| *f == file && line.contains(call) && !reason.is_empty()), "{file}:{}: a process-start call outside the allowlist: {line}", n + 1);
                    }
                }
            }
        }
    }

    // ---- specs/154 A1: a retry only before the request is written ----

    use std::io::{BufReader, Write};
    use std::os::unix::net::UnixStream;

    /// AC-A1b: a call is retried only before the method's write, at most three attempts in all; a failure once the write began is
    /// never retried, and the ask's own `no_answer` text reaches the host with no `os error`.
    #[test]
    fn ac_a1b_only_a_failure_before_the_write_is_retried_and_at_most_three_times() {
        let ask = |sock: &Path, wait: Duration| HostLink::at(sock.to_path_buf(), Path::new("/x")).call_within("host.ask_family", &json!({"question": "q"}), wait);
        let drop_in_hello = |r: &mut BufReader<UnixStream>, w: &mut UnixStream| {
            answer(r, w, json!({"token": "t"}));
            let mut l = String::new();
            let _ = r.read_line(&mut l);
        };

        let (_d, sock, seen) = fake_peer(move |i, mut r, mut w, got| {
            if i < 2 {
                return drop_in_hello(&mut r, &mut w);
            }
            handshake(&mut r, &mut w);
            let mut line = String::new();
            let _ = r.read_line(&mut line);
            got.extend_from_slice(line.as_bytes());
            let id = serde_json::from_str::<Value>(&line).unwrap()["id"].clone();
            let _ = writeln!(w, "{}", json!({"jsonrpc": "2.0", "id": id, "result": {"ask_id": "t_0001", "status": "working"}}));
        });
        assert_eq!(ask(&sock, Duration::from_secs(5)).unwrap()["ask_id"], "t_0001", "the third attempt succeeds");
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!((seen.connections(), seen.requests()), (3, 1));

        let (_d, sock, seen) = fake_peer(move |_, mut r, mut w, _| drop_in_hello(&mut r, &mut w));
        json_line(&ask(&sock, Duration::from_secs(5)).unwrap_err(), "daemon_unreachable", "no");
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!((seen.connections(), seen.requests()), (ATTEMPTS, 0), "exactly three attempts, and no method request arrived");

        let (_d, sock, seen) = fake_peer(|_, mut r, mut w, got| {
            handshake(&mut r, &mut w);
            let mut b = [0u8; 10];
            if r.read_exact(&mut b).is_ok() {
                got.extend_from_slice(&b);
            }
        });
        let e = ask(&sock, Duration::from_secs(5)).unwrap_err();
        let v = json_line(&e, "daemon_no_answer", "maybe");
        assert_eq!(v["text"], "Delphi did not answer within 5 seconds. It may still be preparing this question and may start it and spend tokens on it; nothing here can stop it without its id.");
        assert_eq!(v["next"], "Do not ask again yet: a second ask may start a second set of jobs. Tell the operator; they can run `delphi status` in a terminal to see what is running.");
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!((seen.connections(), seen.requests()), (1, 1), "one partial request, no second connection");

        let (_d, sock, seen) = fake_peer(|_, mut r, mut w, got| {
            handshake(&mut r, &mut w);
            let _ = r.read_until(b'\n', got);
            let mut rest = Vec::new();
            let _ = r.read_to_end(&mut rest);
        });
        json_line(&ask(&sock, Duration::from_secs(1)).unwrap_err(), "daemon_no_answer", "maybe");
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!((seen.connections(), seen.requests()), (1, 1), "exactly one request, counted at the peer");
        assert!(String::from_utf8_lossy(&seen.0.lock().unwrap()[0]).contains("\"host.ask_family\""));
    }

    /// AC-A1b (pre-write wait): a peer that never answers `hello` costs at most the short pre-write wait per attempt, not the call's
    /// own long wait, and the review's first call gets the ask's text too.
    #[test]
    fn ac_a1b_the_stages_before_the_write_use_the_short_wait() {
        let (_d, sock, seen) = fake_peer(|_, mut r, mut w, _| {
            answer(&mut r, &mut w, json!({"token": "t"}));
            let mut rest = Vec::new();
            let _ = r.read_to_end(&mut rest);
        });
        let t0 = std::time::Instant::now();
        let link = HostLink::at(sock, Path::new("/x"));
        json_line(&link.call_within("host.review", &json!({}), Duration::from_secs(80)).unwrap_err(), "daemon_unreachable", "no");
        let took = t0.elapsed();
        assert!(took < Duration::from_secs(25), "three short waits and two pauses, not three 80 s waits: {took:?}");
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!((seen.connections(), seen.requests()), (ATTEMPTS, 0));
        assert!(failure_text(Failure::NoAnswer, "host.review", "", Duration::from_secs(80)).0.contains("may still be preparing this question"));
    }
}
