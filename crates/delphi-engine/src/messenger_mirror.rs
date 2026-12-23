//! The daemon's mirror of the message store (`specs/001` §6H.4 item 4, AC-H17; slice H2).
//!
//! Messaging never needs the daemon: the MCP process and the hooks read and write the store themselves. When a daemon runs, it
//! logs each row of the stores of its workspace's projects as one `messenger.*` event in the operator's mission, and attached
//! clients (the app, `delphi chat`) get it as a push. **Catch-up:** the store's `cursor` holds `last_logged_seq`; on start and on
//! each notice (`host.messages_appended`, which carries nothing) the daemon logs every row with a larger `seq` and then moves the
//! cursor, so rows written while it was down are logged once. The expiry rewrite never drops a row above the cursor.
//!
//! What an event holds: the row's kind, `seq`, time and its validated fields, and for a `sent` row the envelope (its hash, never its
//! text). **No subject or body is copied into the event log**: the operator reads them with `delphi messages`, fenced. Nothing
//! here sends, answers or decides anything (§6H.9).

use crate::session_messages::store::{Access, Body, Row, Store};
use crate::session_messages::{Messaging, ProjectKey, Roots};
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

/// The rows of one store not yet logged, as events, and the `seq` to move the cursor to once they are.
pub struct Batch {
    pub key: ProjectKey,
    /// The `store_id` of the store the rows were read from: the cursor is moved only in that same store.
    pub store_id: String,
    pub events: Vec<(String, Value)>,
    pub last: u64,
}

/// The event of one row: `messenger.<kind>`, with `read` logged as `messenger.delivered` (§6E.3's word for a delivery).
pub fn event_of(key: &str, store_id: &str, r: &Row) -> (String, Value) {
    let base = |kind: &str, mut extra: Value| {
        extra["project_key"] = json!(key);
        extra["store_id"] = json!(store_id);
        extra["seq"] = json!(r.seq);
        extra["ts_ms"] = json!(r.ts_ms);
        (format!("messenger.{kind}"), extra)
    };
    match &r.body {
        Body::Sent { envelope, from_host, to_host, source_type, .. } => base("sent", json!({"envelope": envelope, "from_host": from_host, "to_host": to_host, "source_type": source_type})),
        Body::Read { envelope_id, host, session, hash } => base("delivered", json!({"envelope_id": envelope_id, "host": host, "session": session, "content_blake3": hash})),
        Body::Mismatch { envelope_id, host, session } => base("mismatch", json!({"envelope_id": envelope_id, "host": host, "session": session})),
        Body::Expired { envelope_id } => base("expired", json!({"envelope_id": envelope_id})),
        Body::Taint { taint_seq, host, session, senders } => base("taint", json!({"taint_seq": taint_seq, "host": host, "session": session, "senders": senders})),
        Body::Announced { host, session, last_announced_seq } => base("announced", json!({"host": host, "session": session, "last_announced_seq": last_announced_seq})),
        Body::Subagent { host, refusal } => base("subagent", json!({"host": host, "refusal": refusal})),
        Body::Tombstone { target } => base("tombstone", json!({"target": target})),
    }
}

/// The project keys of the workspace's registered projects (each worktree of a repository shares one key).
pub fn keys_of(ws_dir: &Path, home: &Path) -> Vec<ProjectKey> {
    let roots = Roots::from_env();
    let mut keys: Vec<ProjectKey> = Vec::new();
    for (_, root) in crate::scope::project_list(ws_dir) {
        if let Ok(k) = ProjectKey::of(&root, home, &roots) {
            if !keys.iter().any(|x| x.as_str() == k.as_str()) {
                keys.push(k);
            }
        }
    }
    keys
}

/// The unlogged rows of each store of `keys`. A store that is off, absent, busy (2 s) or unreadable is skipped this time.
pub fn pending(ws_dir: &Path, home: &Path, keys: &[ProjectKey], now_ms: u64) -> Vec<Batch> {
    let text = std::fs::read_to_string(ws_dir.join("config.toml")).unwrap_or_default();
    let Ok(on) = Messaging::from_config(&text) else { return Vec::new() };
    let mut out = Vec::new();
    for k in keys {
        let Ok(store) = Store::open(&on, home, k, false) else { continue };
        let got = store.transact(Access::Read, Duration::from_secs(2), now_ms, |tx| {
            let id = tx.store_id().unwrap_or_default().to_string();
            let cursor = tx.cursor();
            let events: Vec<(String, Value)> = tx.rows().iter().filter(|r| r.seq > cursor).map(|r| event_of(k.as_str(), &id, r)).collect();
            Ok((id, events, tx.last_seq()))
        });
        if let Ok((store_id, events, last)) = got {
            if !events.is_empty() {
                out.push(Batch { key: k.clone(), store_id, events, last });
            }
        }
    }
    out
}

/// Move a store's cursor to `seq` once its rows are logged (only ever forward), and only if the store under `key` is still the
/// one the rows were read from (`store_id`, checked under the store's lock; confirming read of #1409, P1): a store recreated in
/// between keeps its own cursor, so none of its rows is skipped.
pub fn mark_logged(ws_dir: &Path, home: &Path, key: &ProjectKey, store_id: &str, seq: u64, now_ms: u64) -> bool {
    let text = std::fs::read_to_string(ws_dir.join("config.toml")).unwrap_or_default();
    let Ok(on) = Messaging::from_config(&text) else { return false };
    let Ok(store) = Store::open(&on, home, key, false) else { return false };
    store
        .transact_checked(
            Access::Write,
            Duration::from_secs(2),
            now_ms,
            |tx| if tx.store_id() == Some(store_id) { Ok(()) } else { Err(crate::session_messages::Error::Invalid("another store".into())) },
            |tx| tx.set_cursor(seq),
        )
        .is_ok()
}

/// The last `seq` of each store this daemon process logged, kept in memory so a failed cursor move does not log rows twice.
static LOGGED: std::sync::Mutex<Option<std::collections::HashMap<String, u64>>> = std::sync::Mutex::new(None);

/// The last `seq` of the store of `key` this process logged (0 when none).
pub fn logged_up_to(key: &str) -> u64 {
    LOGGED.lock().map(|m| m.as_ref().and_then(|m| m.get(key).copied()).unwrap_or(0)).unwrap_or(0)
}

/// Note that the rows of `key` up to `seq` are logged (only ever forward).
pub fn note_logged(key: &str, seq: u64) {
    if let Ok(mut m) = LOGGED.lock() {
        let e = m.get_or_insert_with(Default::default).entry(key.to_string()).or_insert(0);
        *e = (*e).max(seq);
    }
}

/// One mirror pass at a time per daemon process: a notice that arrives during a pass waits, then finds what is left.
pub static GATE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session_messages::binding::HostProc;
    use crate::session_messages::presence::{Source, Start};

    /// AC-H17: rows above the cursor become one event each, with no message text; after the cursor moves they are not offered
    /// again, and a row written while nothing logged is offered once.
    #[test]
    fn rows_above_the_cursor_are_logged_once_without_text() {
        let home = tempfile::tempdir().unwrap();
        let ws = home.path().join("workspaces/w1");
        std::fs::create_dir_all(&ws).unwrap();
        let key = ProjectKey::parse("0123456789abcdef").unwrap();
        let on = Messaging::from_config("").unwrap();
        let store = Store::open(&on, home.path(), &key, true).unwrap();
        let yes = |_: i32, _: u64| true;
        store
            .transact(Access::Write, Duration::from_secs(1), 1, |tx| {
                for (s, pid) in [("a", 101), ("b", 102)] {
                    let st = Start { host: "claude-code", session: s, proc: HostProc { pid, started: 1 }, workspace: "ws_0123456789abcdef", source: Source::Startup, subagent: false, now_ms: 1 };
                    tx.presence_mut()?.register(&st, &yes);
                }
                let rows = tx.presence().rows.clone();
                tx.send(&rows[0], &[&rows[1]], "secret subject", "secret body", None)?;
                tx.inbox(&rows[1], true)?;
                Ok(())
            })
            .unwrap();
        let keys = vec![key.clone()];
        let b = pending(&ws, home.path(), &keys, 2);
        assert_eq!(b.len(), 1);
        let kinds: Vec<&str> = b[0].events.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(kinds, [crate::messenger_route::SENT, "messenger.taint", crate::messenger_route::DELIVERED]);
        let all = serde_json::to_string(&b[0].events).unwrap();
        assert!(!all.contains("secret"), "no subject or body in the log: {all}");
        assert!(!mark_logged(&ws, home.path(), &key, "00000000000000000000000000000000", b[0].last, 3), "another store id moves nothing");
        assert_eq!(pending(&ws, home.path(), &keys, 3).len(), 1, "the rows are still offered");
        assert!(mark_logged(&ws, home.path(), &key, &b[0].store_id, b[0].last, 3));
        assert!(pending(&ws, home.path(), &keys, 4).is_empty(), "logged once");
        store
            .transact(Access::Write, Duration::from_secs(1), 5, |tx| {
                let rows = tx.presence().rows.clone();
                tx.send(&rows[1], &[&rows[0]], "s", "b", None).map(|_| ())
            })
            .unwrap();
        let b = pending(&ws, home.path(), &keys, 6);
        assert_eq!(b[0].events.len(), 1, "only the new row");
        std::fs::write(ws.join("config.toml"), "[mcp]\nsession_messages = false\n").unwrap();
        assert!(pending(&ws, home.path(), &keys, 7).is_empty(), "off: nothing is read");
    }

    /// Confirming read of #1409, P1: a store recreated between the snapshot and the cursor move keeps its own cursor, so its rows
    /// (which start again from 1) are all offered on the next pass.
    #[test]
    fn a_store_recreated_before_the_cursor_moves_loses_no_row() {
        let home = tempfile::tempdir().unwrap();
        let ws = home.path().join("workspaces/w1");
        std::fs::create_dir_all(&ws).unwrap();
        let key = ProjectKey::parse("0123456789abcdef").unwrap();
        let on = Messaging::from_config("").unwrap();
        let yes = |_: i32, _: u64| true;
        let fill = |subjects: &[&str]| {
            let store = Store::open(&on, home.path(), &key, true).unwrap();
            store
                .transact(Access::Write, Duration::from_secs(1), 1, |tx| {
                    for (s, pid) in [("a", 101), ("b", 102)] {
                        let st = Start { host: "claude-code", session: s, proc: HostProc { pid, started: 1 }, workspace: "ws_0123456789abcdef", source: Source::Startup, subagent: false, now_ms: 1 };
                        tx.presence_mut()?.register(&st, &yes);
                    }
                    let rows = tx.presence().rows.clone();
                    for sub in subjects {
                        tx.send(&rows[0], &[&rows[1]], sub, "b", None)?;
                    }
                    Ok(())
                })
                .unwrap();
        };
        fill(&["one", "two", "three"]);
        let keys = vec![key.clone()];
        let old = pending(&ws, home.path(), &keys, 2).remove(0);
        // The store is recreated in the window: a new store id, rows from 1 again.
        std::fs::remove_dir_all(home.path().join("messages").join(key.as_str())).unwrap();
        fill(&["new"]);
        assert!(!mark_logged(&ws, home.path(), &key, &old.store_id, old.last, 3), "the cursor of the new store is not moved");
        let now = pending(&ws, home.path(), &keys, 4);
        assert_eq!(now.len(), 1);
        assert_ne!(now[0].store_id, old.store_id);
        assert_eq!(now[0].events.len(), 1, "the new store's row is offered");
    }
}
