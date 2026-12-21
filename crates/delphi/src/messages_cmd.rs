//! `delphi messages [--project | --all] [--json]` and `delphi messages tombstone --taint <session> | --mismatch <envelope>`
//! (`specs/001` §6H.7, slice H2): the operator's view of the message store, and the one way a `taint` or `mismatch` row is removed.
//!
//! Operator-only: both refuse unless stdin and stdout are a terminal, and inside an agent seat (`inside_an_agent_seat`). Nothing
//! here is a tool or a daemon method, so no host has anything to call. Reading shows every row, including the text of a message,
//! because the operator may read what the agents said; a tombstone appends a row and deletes nothing.

use delphi_engine::session_messages::store::{Access, Body, Store, Target};
use delphi_engine::session_messages::{tools::keys_in, Messaging, ProjectKey, Roots};
use std::io::IsTerminal;
use std::path::Path;
use std::time::Duration;

const USAGE: &str = "usage: delphi messages [--project | --all] [--json]\n       delphi messages tombstone --taint <session> | --mismatch <envelope>\n       (both take [--workspace <name>] [--home <dir>])";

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
            seat: crate::xenia_terminal::inside_an_agent_seat(),
            now_ms: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0),
        }
    }
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

/// One printable line of a row: fixed words and validated fields; a message shows its envelope, route and subject.
fn line(seq: u64, ts: u64, b: &Body) -> String {
    let one = |s: &str| s.chars().filter(|c| !c.is_control()).collect::<String>();
    let what = match b {
        Body::Sent { envelope, from_host, to_host, subject, .. } => format!("sent {} {}:{} -> {}:{} \"{}\"", envelope.envelope_id, from_host, envelope.from.session, to_host, envelope.to.session, one(subject)),
        Body::Read { envelope_id, .. } => format!("read {envelope_id}"),
        Body::Mismatch { envelope_id, .. } => format!("mismatch {envelope_id}"),
        Body::Expired { envelope_id } => format!("expired {envelope_id}"),
        Body::Taint { host, session, senders, .. } => format!("taint {host}:{session} read {} message(s)", senders.len()),
        Body::Announced { host, session, last_announced_seq } => format!("announced {host}:{session} up to {last_announced_seq}"),
        Body::Subagent { host, .. } => format!("subagent inbox refused on {host}"),
        Body::Tombstone { target } => match target {
            Target::Taint { host, session } => format!("tombstone taint {host}:{session}"),
            Target::Mismatch { envelope_id } => format!("tombstone mismatch {envelope_id}"),
        },
    };
    format!("{seq:>6}  {ts}  {what}")
}

/// Run the command on the Delphi `home`, from `cwd`, with the workspace's `config.toml` text. Returns the exit code and what it printed.
pub fn run(args: &[String], home: &Path, cwd: &Path, config_toml: &str, ctx: Ctx) -> (i32, String) {
    if ctx.seat {
        return (2, "delphi messages: refused; this is the operator's and this process was started by an agent seat\n".into());
    }
    if !ctx.terminal {
        return (2, "delphi messages: refused; it needs a terminal (stdin and stdout) and shows an operator what agents said\n".into());
    }
    let Ok(on) = Messaging::from_config(config_toml) else {
        return (2, "delphi messages: messages between sessions are off ([mcp] session_messages = false)\n".into());
    };
    let keys: Vec<ProjectKey> = if args.iter().any(|a| a == "--all") {
        keys_in(home)
    } else {
        match ProjectKey::of(cwd, home, &Roots::from_env()) {
            Ok(k) => vec![k],
            Err(e) => return (2, format!("delphi messages: {e}\n")),
        }
    };
    if args.first().map(String::as_str) == Some("tombstone") {
        return tombstone(args, &on, home, &keys, ctx);
    }
    let json = args.iter().any(|a| a == "--json");
    let mut out = String::new();
    for k in &keys {
        let Ok(store) = Store::open(&on, home, k, false) else { continue };
        let Ok(rows) = store.transact(Access::Read, Duration::from_secs(2), ctx.now_ms, |tx| Ok((tx.rows().to_vec(), tx.presence().rows.clone()))) else {
            out.push_str(&format!("project {}: busy or unreadable\n", k.as_str()));
            continue;
        };
        if json {
            out.push_str(&serde_json::json!({"project": k.as_str(), "rows": rows.0, "sessions": rows.1}).to_string());
            out.push('\n');
        } else {
            out.push_str(&format!("project {} ({} rows, {} sessions)\n", k.as_str(), rows.0.len(), rows.1.len()));
            for r in &rows.0 {
                out.push_str(&line(r.seq, r.ts_ms, &r.body));
                out.push('\n');
            }
        }
    }
    if out.is_empty() {
        out.push_str("no message store\n");
    }
    (0, out)
}

fn tombstone(args: &[String], on: &Messaging, home: &Path, keys: &[ProjectKey], ctx: Ctx) -> (i32, String) {
    let taint = flag(args, "--taint");
    let mismatch = flag(args, "--mismatch");
    let (Some(k), true) = (keys.first(), taint.is_some() != mismatch.is_some()) else {
        return (2, format!("{USAGE}\n"));
    };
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
        Ok(seq) => (0, format!("tombstone written at row {seq}; nothing was deleted\n")),
        Err(e) => (2, format!("delphi messages: {e:?}\n")),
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

    /// A project folder with a store holding two sessions, one message and one read of it.
    fn fixture() -> (tempfile::TempDir, tempfile::TempDir, std::path::PathBuf, Messaging) {
        let home = tempfile::tempdir().unwrap();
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
                tx.send(&rows[0], &[&rows[1]], "hello", "body", None)?;
                tx.inbox(&rows[1], true)?;
                Ok(())
            })
            .unwrap();
        (home, project, cwd, on)
    }

    #[test]
    fn operator_sees_everything() {
        let (home, _p, cwd, _) = fixture();
        let (code, out) = run(&args(&["--project"]), home.path(), &cwd, "", ctx());
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("sent me_") && out.contains("\"hello\"") && out.contains("taint claude-code:b read 1 message(s)") && out.contains("read me_"), "{out}");
        let (_, all) = run(&args(&["--all", "--json"]), home.path(), &cwd, "", ctx());
        assert!(all.contains("\"rows\"") && all.contains("\"body\":\"body\""), "{all}");
        // Not a terminal, or inside an agent seat: refused, and nothing is shown.
        for c in [Ctx { terminal: false, ..ctx() }, Ctx { seat: true, ..ctx() }] {
            let (code, out) = run(&args(&["--project"]), home.path(), &cwd, "", c);
            assert_eq!(code, 2);
            assert!(!out.contains("hello"), "{out}");
        }
        // Off: refused in fixed words.
        assert_eq!(run(&[], home.path(), &cwd, "[mcp]\nsession_messages = false\n", ctx()).0, 2);
    }

    #[test]
    fn tombstone_appends_and_refuses_agents() {
        let (home, _p, cwd, on) = fixture();
        let t = args(&["tombstone", "--taint", "b"]);
        for c in [Ctx { terminal: false, ..ctx() }, Ctx { seat: true, ..ctx() }] {
            assert_eq!(run(&t, home.path(), &cwd, "", c).0, 2);
        }
        let key = ProjectKey::of(&cwd, home.path(), &Roots::from_env()).unwrap();
        let count = || Store::open(&on, home.path(), &key, false).unwrap().transact(Access::Read, Duration::ZERO, T0, |tx| Ok(tx.rows().len())).unwrap();
        let before = count();
        let (code, out) = run(&t, home.path(), &cwd, "", ctx());
        assert_eq!(code, 0, "{out}");
        assert_eq!(count(), before + 1, "a row is appended and none is deleted");
        let (_, shown) = run(&args(&["--project"]), home.path(), &cwd, "", ctx());
        assert!(shown.contains("tombstone taint claude-code:b") && shown.contains("taint claude-code:b read 1"), "the taint row is still shown: {shown}");
        // Both flags, or neither, or a name that matches nothing: refused.
        assert_eq!(run(&args(&["tombstone", "--taint", "b", "--mismatch", "x"]), home.path(), &cwd, "", ctx()).0, 2);
        assert_eq!(run(&args(&["tombstone"]), home.path(), &cwd, "", ctx()).0, 2);
        assert_eq!(run(&args(&["tombstone", "--mismatch", "me_nothing"]), home.path(), &cwd, "", ctx()).0, 2);
    }
}
