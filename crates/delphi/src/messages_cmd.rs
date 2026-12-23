//! `delphi messages [--project <path> | --all] [--json]`, `delphi messages --provenance <record>` and
//! `delphi messages tombstone --taint <session> | --mismatch <envelope> [--project <path>]` (`specs/001` §6H.6 item 5, §6H.7; slice
//! H2): the operator's view of the message store, the provenance line of a record, and the one way a `taint` or `mismatch` row is
//! removed.
//!
//! **Operator-only, a speed bump and not a boundary** (§6H.6 item 5): every form refuses unless stdin and stdout are a terminal, and
//! when a seat marker is set: Delphi's own (`DELPHI_SEAT`, the bridge variables) or a host's agent-seat variable (Claude Code
//! `CLAUDECODE` and `CLAUDE_CODE_ENTRYPOINT`, Copilot `COPILOT_CLI`, `COPILOT_HOOK_DIR` and `COPILOT_AGENT_SESSION_ID`, agy
//! `ANTIGRAVITY_CONVERSATION_ID`; H0.5 11.7 and the agy report). A process running as the operator can unset them and write the
//! store itself (§6H.9 item 5). Nothing here is a tool or a daemon method, and nothing here sends.
//!
//! **What a message looks like here** (§6H.7 item 2, §6H.6 item 7): the relay line of §6E.4, then the subject and the body inside
//! the same nonce fence `inbox` uses, as agent text. A message whose stored text no longer matches its hash shows the fixed refusal
//! line in place of its text, in the plain view and in `--json` alike. Read, unread, expired and refused messages are all listed.

use delphi_engine::session_messages::provenance::{self, Writer};
use delphi_engine::session_messages::store::{Access, Body, Row, Store, Target};
use delphi_engine::session_messages::{tools, Messaging, ProjectKey, Roots};
use serde_json::{json, Value};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::time::Duration;

const USAGE: &str = "usage: delphi messages [--project <path> | --all] [--json]\n       delphi messages --provenance <record file>\n       delphi messages tombstone --taint <session> | --mismatch <envelope> [--project <path>]\n       (each takes [--workspace <name>] [--home <dir>])";

/// The agent-seat variables of the three hosts (H0.5) that refuse the command, beside Delphi's own seat markers.
pub const HOST_SEAT_VARS: [&str; 6] = ["CLAUDECODE", "CLAUDE_CODE_ENTRYPOINT", "COPILOT_CLI", "COPILOT_HOOK_DIR", "COPILOT_AGENT_SESSION_ID", "ANTIGRAVITY_CONVERSATION_ID"];

/// Whether a seat marker is set: Delphi's own, or a host's agent-seat variable.
pub fn seat_marked(has: impl Fn(&str) -> bool) -> bool {
    crate::xenia_terminal::seat_env(&has) || HOST_SEAT_VARS.iter().any(|v| has(v))
}

/// Where the command runs: a terminal or not, and an agent seat or not. A struct so tests need no real terminal.
#[derive(Debug, Clone, Copy)]
pub struct Ctx {
    pub terminal: bool,
    pub seat: bool,
    pub now_ms: u64,
}

impl Ctx {
    pub fn here() -> Ctx {
        Ctx {
            terminal: std::io::stdin().is_terminal() && std::io::stdout().is_terminal(),
            seat: seat_marked(|k| std::env::var_os(k).is_some()),
            now_ms: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
        }
    }
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

/// Text from the store, made safe for a terminal: control characters other than newline and tab are shown as `?`.
fn tame(s: &str) -> String {
    s.chars().map(|c| if c.is_control() && c != '\n' && c != '\t' { '?' } else { c }).collect()
}

/// Which stores a command reads: parsed before any store is opened. `--project <path>` names one project, `--all` every store of
/// the machine (listing only), neither the project of the folder the command runs in.
enum Selection {
    One(PathBuf),
    All,
}

fn select(args: &[String], cwd: &Path) -> Result<Selection, String> {
    let all = args.iter().any(|a| a == "--all");
    let project = args.iter().position(|a| a == "--project").map(|i| args.get(i + 1).filter(|v| !v.starts_with("--")).cloned());
    match (all, project) {
        (true, Some(_)) => Err("--project and --all name different stores; give one".into()),
        (true, None) => Ok(Selection::All),
        (false, Some(Some(p))) => Ok(Selection::One(if Path::new(&p).is_absolute() { PathBuf::from(p) } else { cwd.join(p) })),
        (false, Some(None)) => Err("--project takes the path of a project folder".into()),
        (false, None) => Ok(Selection::One(cwd.to_path_buf())),
    }
}

/// One message's state, from the rows of its store.
fn state(rows: &[Row], id: &str, sent_ms: u64, now_ms: u64) -> &'static str {
    let has = |f: &dyn Fn(&Body) -> bool| rows.iter().any(|r| f(&r.body));
    if has(&|b| matches!(b, Body::Mismatch { envelope_id, .. } if envelope_id == id)) {
        "refused"
    } else if has(&|b| matches!(b, Body::Read { envelope_id, .. } if envelope_id == id)) {
        "read"
    } else if has(&|b| matches!(b, Body::Expired { envelope_id } if envelope_id == id)) || now_ms.saturating_sub(sent_ms) >= delphi_engine::session_messages::DELIVERABLE_MS {
        "expired"
    } else {
        "unread"
    }
}

/// The operator's view of one `sent` row (§6H.7 item 2): its relay line, its state and, when its text still matches its hash, the
/// fenced text; otherwise the fixed refusal in place of the text.
fn message_view(row: &Row, rows: &[Row], ws_dir: &Path, home: &Path, now_ms: u64) -> Option<Value> {
    let Body::Sent { envelope, from_host, to_host, subject, body, source_type } = &row.body else { return None };
    let mut v = json!({
        "seq": row.seq,
        "id": envelope.envelope_id,
        "from": {"host": from_host, "session": envelope.from.session, "role": envelope.from.role},
        "to": {"host": to_host, "session": envelope.to.session},
        "sent_ms": envelope.sent_ms,
        "state": state(rows, &envelope.envelope_id, row.ts_ms, now_ms),
        "trust": source_type,
        "source_type": source_type,
    });
    delphi_engine::messenger_route::attach_relay_for(&mut v, envelope, ws_dir, home);
    match tools::verified_text(envelope, subject, body) {
        Ok(Ok(text)) => v["text"] = json!(tame(&text)),
        Ok(Err(refusal)) => {
            v["refused"] = json!(refusal);
            v["state"] = json!("refused");
        }
        Err(e) => v["refused"] = json!(e),
    }
    Some(v)
}

/// One line for a row that is not a message: fixed words and validated fields.
fn other_line(b: &Body) -> Option<String> {
    Some(match b {
        Body::Sent { .. } | Body::Read { .. } => return None,
        Body::Mismatch { envelope_id, .. } => format!("mismatch {envelope_id}: its text changed after it was sent"),
        Body::Expired { envelope_id } => format!("expired {envelope_id}"),
        Body::Taint { host, session, senders, .. } => format!("{host}:{session} read {} messages", senders.len()),
        Body::Announced { host, session, last_announced_seq } => format!("announced to {host}:{session} up to row {last_announced_seq}"),
        Body::Subagent { host, .. } => format!("a subagent's inbox call was refused on {host}"),
        Body::Tombstone { target } => match target {
            Target::Taint { host, session } => format!("tombstone: the operator removed the read marks of {host}:{session}"),
            Target::Mismatch { envelope_id } => format!("tombstone: the operator removed the mismatch mark of {envelope_id}"),
        },
    })
}

/// Run the command on the Delphi `home`, for the workspace `ws_dir` (its `config.toml` and theme), from `cwd`. Returns the exit code
/// and what it printed.
pub fn run(args: &[String], home: &Path, ws_dir: &Path, cwd: &Path, ctx: Ctx) -> (i32, String) {
    if ctx.seat {
        return (2, "delphi messages: refused; this is the operator's and this process was started by an agent seat\n".into());
    }
    if !ctx.terminal {
        return (2, "delphi messages: refused; it needs a terminal (stdin and stdout) and shows an operator what agents said\n".into());
    }
    // A config that exists and cannot be read is not taken as the defaults (red-team read of #1409, round 1).
    let config = match std::fs::read_to_string(ws_dir.join("config.toml")) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(_) => return (2, "delphi messages: the workspace's config.toml cannot be read, so whether messaging is on is not known\n".into()),
    };
    let Ok(on) = Messaging::from_config(&config) else {
        return (2, "delphi messages: messages between sessions are off ([mcp] session_messages = false)\n".into());
    };
    if let Some(file) = flag(args, "--provenance") {
        return provenance_of(&on, home, Path::new(&file), ctx);
    }
    let selection = match select(args, cwd) {
        Ok(s) => s,
        Err(e) => return (2, format!("delphi messages: {e}\n{USAGE}\n")),
    };
    let key_of = |p: &Path| ProjectKey::of(p, home, &Roots::from_env());
    if args.first().map(String::as_str) == Some("tombstone") {
        // A tombstone names exactly one project, chosen before any store is opened.
        let Selection::One(p) = selection else { return (2, "delphi messages: a tombstone names one project (--project <path>), never --all\n".into()) };
        return match key_of(&p) {
            Ok(k) => tombstone(args, &on, home, &k, ctx),
            Err(e) => (2, format!("delphi messages: {e}\n")),
        };
    }
    let keys: Vec<ProjectKey> = match selection {
        Selection::All => tools::keys_in(home),
        Selection::One(p) => match key_of(&p) {
            Ok(k) => vec![k],
            Err(e) => return (2, format!("delphi messages: {e}\n")),
        },
    };
    let json = args.iter().any(|a| a == "--json");
    let mut out = String::new();
    for k in &keys {
        let Ok(store) = Store::open(&on, home, k, false) else { continue };
        let Ok((rows, sessions)) = store.transact(Access::Read, Duration::from_secs(2), ctx.now_ms, |tx| Ok((tx.rows().to_vec(), tx.presence().rows.clone()))) else {
            out.push_str(&format!("project {}: busy or unreadable\n", k.as_str()));
            continue;
        };
        let messages: Vec<Value> = rows.iter().filter_map(|r| message_view(r, &rows, ws_dir, home, ctx.now_ms)).collect();
        let marks: Vec<Value> = rows.iter().filter_map(|r| other_line(&r.body).map(|l| json!({"seq": r.seq, "ts_ms": r.ts_ms, "line": l}))).collect();
        if json {
            let sessions: Vec<Value> = sessions.iter().filter(|r| r.valid()).map(|r| json!({"host": r.host, "session": r.session, "role": r.role, "workspace": r.workspace, "ended_ms": r.ended_ms, "superseded_by": r.superseded_by, "last_active_ms": r.last_active_ms})).collect();
            out.push_str(&json!({"project": k.as_str(), "messages": messages, "marks": marks, "sessions": sessions}).to_string());
            out.push('\n');
            continue;
        }
        out.push_str(&format!("project {} ({} messages, {} sessions)\n", k.as_str(), messages.len(), sessions.len()));
        for m in &messages {
            out.push('\n');
            if let Some(r) = m["relay"].as_str() {
                out.push_str(r);
                out.push('\n');
            }
            out.push_str(&format!("row {} · {} · {}:{} -> {}:{}\n", m["seq"], m["state"].as_str().unwrap_or(""), m["from"]["host"].as_str().unwrap_or(""), m["from"]["session"].as_str().unwrap_or(""), m["to"]["host"].as_str().unwrap_or(""), m["to"]["session"].as_str().unwrap_or("")));
            match (m["text"].as_str(), m["refused"].as_str()) {
                (Some(t), _) => out.push_str(t),
                (_, Some(r)) => out.push_str(r),
                _ => {}
            }
            out.push('\n');
        }
        if !marks.is_empty() {
            out.push('\n');
            for m in &marks {
                out.push_str(&format!("row {} · {}\n", m["seq"], m["line"].as_str().unwrap_or("")));
            }
        }
    }
    if out.is_empty() {
        out.push_str("no message store\n");
    }
    (0, out)
}

/// The `writer` a record carries: a JSON record (an event or a stored file) with `writer` at its top or in its `payload`, or a
/// Markdown file whose front matter has a `writer:` line of JSON (the agenda file the MCP process writes).
pub fn writer_in(text: &str) -> Option<Writer> {
    if let Ok(v) = serde_json::from_str::<Value>(text) {
        let w = v.get("writer").or_else(|| v.get("payload").and_then(|p| p.get("writer")))?;
        return serde_json::from_value(w.clone()).ok();
    }
    let front = text.strip_prefix("---\n")?.split("\n---\n").next()?;
    let line = front.lines().find_map(|l| l.strip_prefix("writer: "))?;
    serde_json::from_str(line).ok()
}

fn provenance_of(on: &Messaging, home: &Path, file: &Path, ctx: Ctx) -> (i32, String) {
    let Ok(text) = std::fs::read_to_string(file) else { return (2, "delphi messages: the record cannot be read\n".into()) };
    let w = writer_in(&text);
    let line = provenance::provenance(on, home, w.as_ref(), Duration::from_secs(2), ctx.now_ms);
    (0, format!("{line}\n"))
}

fn tombstone(args: &[String], on: &Messaging, home: &Path, k: &ProjectKey, ctx: Ctx) -> (i32, String) {
    let taint = flag(args, "--taint");
    let mismatch = flag(args, "--mismatch");
    if taint.is_some() == mismatch.is_some() {
        return (2, format!("{USAGE}\n"));
    }
    let Ok(store) = Store::open(on, home, k, false) else { return (2, "delphi messages: this project has no message store\n".into()) };
    let done = store.transact(Access::Write, Duration::from_secs(2), ctx.now_ms, |tx| {
        let target = if let Some(session) = &taint {
            let hosts: std::collections::BTreeSet<String> = tx
                .rows()
                .iter()
                .filter_map(|r| match &r.body {
                    Body::Taint { host, session: s, .. } if s == session => Some(host.clone()),
                    _ => None,
                })
                .collect();
            let mut it = hosts.into_iter();
            match (it.next(), it.next()) {
                (Some(host), None) => Target::Taint { host, session: session.clone() },
                _ => return Err(delphi_engine::session_messages::Error::Invalid("no single taint row names that session".into())),
            }
        } else {
            let id = mismatch.clone().unwrap_or_default();
            if !tx.rows().iter().any(|r| matches!(&r.body, Body::Mismatch { envelope_id, .. } if *envelope_id == id)) {
                return Err(delphi_engine::session_messages::Error::Invalid("no mismatch row names that envelope".into()));
            }
            Target::Mismatch { envelope_id: id }
        };
        tx.tombstone(target)
    });
    match done {
        // A running daemon logs the row as `messenger.tombstone` from the store (its mirror); without one it is logged at its next
        // start.
        Ok(seq) => (0, format!("tombstone written at row {seq} of project {}; nothing was deleted\n", k.as_str())),
        Err(e) => (2, format!("delphi messages: {e}\n")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use delphi_engine::session_messages::binding::HostProc;
    use delphi_engine::session_messages::presence::{Source, Start};

    const T0: u64 = 1_800_000_000_000;

    fn ctx() -> Ctx {
        Ctx { terminal: true, seat: false, now_ms: T0 }
    }

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    struct Fx {
        home: tempfile::TempDir,
        _project: tempfile::TempDir,
        cwd: PathBuf,
        ws: PathBuf,
        on: Messaging,
    }

    /// A project folder with a store holding two sessions, two messages and one read.
    fn fixture() -> Fx {
        let home = tempfile::tempdir().unwrap();
        let ws = home.path().join("workspaces/w1");
        std::fs::create_dir_all(&ws).unwrap();
        let project = tempfile::tempdir().unwrap();
        let cwd = project.path().canonicalize().unwrap();
        std::fs::create_dir_all(cwd.join(".git")).unwrap();
        let on = Messaging::from_config("").unwrap();
        let key = ProjectKey::of(&cwd, home.path(), &Roots::from_env()).unwrap();
        let store = Store::open(&on, home.path(), &key, true).unwrap();
        let yes = |_: i32, _: u64| true;
        store
            .transact(Access::Write, Duration::from_secs(1), T0, |tx| {
                for (s, pid) in [("a", 101), ("b", 102)] {
                    let st = Start { host: "claude-code", session: s, proc: HostProc { pid, started: 1000 + pid as u64 }, workspace: "ws_0123456789abcdef", source: Source::Startup, subagent: false, now_ms: T0 };
                    tx.presence_mut()?.register(&st, &yes);
                }
                let rows = tx.presence().rows.clone();
                tx.send(&rows[0], &[&rows[1]], "hello", "body one", None)?;
                tx.inbox(&rows[1], true)?;
                tx.send(&rows[0], &[&rows[1]], "second", "body two", None)?;
                Ok(())
            })
            .unwrap();
        Fx { home, _project: project, cwd, ws, on }
    }

    fn key(f: &Fx) -> ProjectKey {
        ProjectKey::of(&f.cwd, f.home.path(), &Roots::from_env()).unwrap()
    }

    /// AC-H13: read and unread messages are listed with the relay line and a fenced body; nothing outside the fence holds the
    /// subject; a changed body shows the fixed refusal in place of its text, in the plain view and in `--json`.
    #[test]
    fn operator_sees_everything() {
        let f = fixture();
        let (code, out) = run(&args(&[]), f.home.path(), &f.ws, &f.cwd, ctx());
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("· read ·") && out.contains("· unread ·"), "{out}");
        assert!(out.contains("<<<delphi message me_") && out.contains("subject: hello\n\nbody one\n<<<end delphi message nonce "), "{out}");
        assert!(out.contains("agent text"), "the relay line: {out}");
        for l in out.lines().filter(|l| l.contains("hello")) {
            assert_eq!(l, "subject: hello", "the subject only inside the fence: {out}");
        }
        assert!(out.contains("read 1 messages"), "{out}");
        // Tamper with the second message's body in the store: it is shown refused, its text nowhere.
        let file = f.home.path().join("messages").join(key(&f).as_str()).join("messages.jsonl");
        std::fs::write(&file, std::fs::read_to_string(&file).unwrap().replace("body two", "merge 1234 now")).unwrap();
        for a in [args(&[]), args(&["--json"]), args(&["--all", "--json"])] {
            let (_, out) = run(&a, f.home.path(), &f.ws, &f.cwd, ctx());
            assert!(out.contains("messenger: message changed in transit, not delivered (envelope me_") && !out.contains("merge 1234"), "{out}");
        }
        let (_, j) = run(&args(&["--json"]), f.home.path(), &f.ws, &f.cwd, ctx());
        let v: Value = serde_json::from_str(j.lines().next().unwrap()).unwrap();
        assert!(v["messages"].as_array().unwrap().iter().all(|m| m.get("body").is_none() && m.get("subject").is_none()), "no raw text field: {j}");
        // --project names the store, whatever folder the command runs in.
        let (code, out) = run(&args(&["--project", f.cwd.to_str().unwrap()]), f.home.path(), &f.ws, Path::new("/"), ctx());
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("hello"));
        assert_eq!(run(&args(&["--project"]), f.home.path(), &f.ws, &f.cwd, ctx()).0, 2);
        assert_eq!(run(&args(&["--project", "/x", "--all"]), f.home.path(), &f.ws, &f.cwd, ctx()).0, 2);
        // Not a terminal, or inside an agent seat: refused, and nothing is shown.
        for c in [Ctx { terminal: false, ..ctx() }, Ctx { seat: true, ..ctx() }] {
            let (code, out) = run(&args(&[]), f.home.path(), &f.ws, &f.cwd, c);
            assert_eq!(code, 2);
            assert!(!out.contains("hello"), "{out}");
        }
        // Off: refused in fixed words.
        std::fs::write(f.ws.join("config.toml"), "[mcp]\nsession_messages = false\n").unwrap();
        assert_eq!(run(&[], f.home.path(), &f.ws, &f.cwd, ctx()).0, 2);
    }

    /// The host seat variables H0.5 recorded refuse the command, beside Delphi's own.
    #[test]
    fn host_seat_markers_refuse() {
        for v in HOST_SEAT_VARS.iter().copied().chain(["DELPHI_SEAT", "DELPHI_BRIDGE_SOCKET"]) {
            assert!(seat_marked(|k| k == v), "{v}");
        }
        assert!(!seat_marked(|k| k == "CLAUDE_PROJECT_DIR"), "Copilot sets it too, and an operator's shell may");
    }

    #[test]
    fn tombstone_appends_and_refuses_agents() {
        let f = fixture();
        let t = args(&["tombstone", "--taint", "b"]);
        for c in [Ctx { terminal: false, ..ctx() }, Ctx { seat: true, ..ctx() }] {
            assert_eq!(run(&t, f.home.path(), &f.ws, &f.cwd, c).0, 2);
        }
        let k = key(&f);
        let count = || Store::open(&f.on, f.home.path(), &k, false).unwrap().transact(Access::Read, Duration::ZERO, T0, |tx| Ok(tx.rows().len())).unwrap();
        let before = count();
        let (code, out) = run(&t, f.home.path(), &f.ws, &f.cwd, ctx());
        assert_eq!(code, 0, "{out}");
        assert_eq!(count(), before + 1, "a row is appended and none is deleted");
        let (_, shown) = run(&args(&[]), f.home.path(), &f.ws, &f.cwd, ctx());
        assert!(shown.contains("tombstone: the operator removed the read marks of claude-code:b") && shown.contains("claude-code:b read 1 messages"), "the taint row is still shown: {shown}");
        // Both flags, or neither, or a name that matches nothing, or --all: refused.
        assert_eq!(run(&args(&["tombstone", "--taint", "b", "--mismatch", "x"]), f.home.path(), &f.ws, &f.cwd, ctx()).0, 2);
        assert_eq!(run(&args(&["tombstone"]), f.home.path(), &f.ws, &f.cwd, ctx()).0, 2);
        assert_eq!(run(&args(&["tombstone", "--mismatch", "me_nothing"]), f.home.path(), &f.ws, &f.cwd, ctx()).0, 2);
        assert_eq!(run(&args(&["tombstone", "--taint", "b", "--all"]), f.home.path(), &f.ws, &f.cwd, ctx()).0, 2);
        // --project chooses the store, not the folder the command runs in.
        let elsewhere = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(elsewhere.path().join(".git")).unwrap();
        let (code, out) = run(&args(&["tombstone", "--taint", "b", "--project", f.cwd.to_str().unwrap()]), f.home.path(), &f.ws, elsewhere.path(), ctx());
        assert_eq!(code, 0, "{out}");
        assert_eq!(count(), before + 2);
    }

    /// `--provenance` reads a record's `writer` (JSON or front matter) and derives its line; no writer is `unknown`.
    #[test]
    fn provenance_of_a_record() {
        let f = fixture();
        let k = key(&f);
        let store_id = Store::open(&f.on, f.home.path(), &k, false).unwrap().transact(Access::Read, Duration::ZERO, T0, |tx| Ok(tx.store_id().unwrap().to_string())).unwrap();
        let w = |session: &str, seen: u64| json!({"project_key": k.as_str(), "store_id": store_id, "host": "claude-code", "session": session, "seen_taint_seq": seen, "arrived_ms": T0});
        let dir = tempfile::tempdir().unwrap();
        let rec = |name: &str, text: String| {
            let p = dir.path().join(name);
            std::fs::write(&p, text).unwrap();
            p.to_string_lossy().to_string()
        };
        let after = rec("a.json", json!({"kind": "finding.recorded", "payload": {"writer": w("b", 1)}}).to_string());
        let before = rec("b.json", json!({"writer": w("b", 0)}).to_string());
        let agenda = rec("c.md", format!("---\nid: x\ntier: L0\nwriter: {}\n---\n\n# t\n", w("a", 1)));
        let none = rec("d.json", json!({"payload": {}}).to_string());
        let line = |p: &str| run(&args(&["--provenance", p]), f.home.path(), &f.ws, &f.cwd, ctx()).1;
        assert!(line(&after).starts_with("after 1 messages; from "), "{}", line(&after));
        assert_eq!(line(&before), "no messages read\n");
        assert_eq!(line(&agenda), "no messages read\n");
        assert_eq!(line(&none), "unknown\n");
    }
}
