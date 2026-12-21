//! Unit tests of the message store: caps, expiry, taint rows, the off switch, the claim allowlist and presence rules.

use super::binding::HostProc;
use super::presence::{self, Action, Source, Start};
use super::provenance::{provenance, Provenance, Writer};
use super::store::{Access, Body, Store, Target};
use super::*;
use std::time::Duration;

const T0: u64 = 1_800_000_000_000;
const H: u64 = 3600 * 1000;
const DAY: u64 = 24 * H;
const W: Duration = Duration::from_secs(1);

fn key() -> ProjectKey {
    ProjectKey::parse("0123456789abcdef").unwrap()
}

fn live(_: i32, _: u64) -> bool {
    true
}

fn start(session: &str, pid: i32, source: Source, now: u64) -> Start<'_> {
    Start { host: "claude-code", session, proc: HostProc { pid, started: 1000 + pid as u64 }, workspace: "ws_0123456789abcdef", source, subagent: false, now_ms: now }
}

/// Register `sessions` (pid = 100 + index) and return their rows.
fn setup(home: &std::path::Path, sessions: &[&str], now: u64) -> Vec<presence::Row> {
    let store = open(home);
    store
        .transact(Access::Write, W, now, |tx| {
            for (i, s) in sessions.iter().enumerate() {
                let out = tx.presence_mut()?.register(&start(s, 100 + i as i32, Source::Startup, now), &live);
                assert_eq!(out.action, Action::Created);
            }
            Ok(())
        })
        .unwrap();
    store.transact(Access::Read, Duration::ZERO, now, |tx| Ok(tx.presence().rows.clone())).unwrap()
}

fn open(home: &std::path::Path) -> Store {
    Store::open(&Messaging::for_tests(), home, &key(), true).unwrap()
}

fn count(store: &Store, now: u64, f: fn(&Body) -> bool) -> usize {
    store.transact(Access::Read, Duration::ZERO, now, |tx| Ok(tx.rows().iter().filter(|r| f(&r.body)).count())).unwrap()
}

#[test]
fn caps() {
    let dir = tempfile::tempdir().unwrap();
    let rows = setup(dir.path(), &["a", "b", "c"], T0);
    let store = open(dir.path());
    for i in 0..SESSION_CAP {
        store.transact(Access::Write, W, T0 + i as u64, |tx| tx.send(&rows[0], &[&rows[1]], "s", "b", None)).unwrap();
    }
    let e = store.transact(Access::Write, W, T0 + 100, |tx| tx.send(&rows[0], &[&rows[1]], "s", "b", None)).unwrap_err();
    let Error::Cap(c) = e else { panic!("{e:?}") };
    assert_eq!((c.scope, c.limit, c.count), (CapScope::Session, 20, 20));
    assert!(c.frees_in_ms > 0 && c.frees_in_ms <= H);
    for i in 0..SESSION_CAP {
        store.transact(Access::Write, W, T0 + 200 + i as u64, |tx| tx.send(&rows[1], &[&rows[0]], "s", "b", None)).unwrap();
    }
    for i in 0..SESSION_CAP {
        store.transact(Access::Write, W, T0 + 300 + i as u64, |tx| tx.send(&rows[2], &[&rows[0]], "s", "b", None)).unwrap();
    }
    // 60 sent in the hour: the project cap refuses, and a refused send writes nothing.
    let e = store.transact(Access::Write, W, T0 + 400, |tx| tx.send(&rows[0], &[&rows[1], &rows[2]], "s", "b", None));
    assert!(matches!(e, Err(Error::Cap(_))));
    assert_eq!(count(&store, T0 + 500, |b| matches!(b, Body::Sent { .. })), 60);
    store.transact(Access::Write, W, T0 + H + 1000, |tx| tx.send(&rows[0], &[&rows[1]], "s", "b", None)).unwrap();
}

#[test]
fn self_send_and_reply_checks() {
    let dir = tempfile::tempdir().unwrap();
    let rows = setup(dir.path(), &["a", "b"], T0);
    let store = open(dir.path());
    let e = store.transact(Access::Write, W, T0, |tx| tx.send(&rows[0], &[&rows[0]], "s", "b", None));
    assert!(matches!(e, Err(Error::Invalid(_))));
    let e = store.transact(Access::Write, W, T0, |tx| tx.send(&rows[0], &[&rows[1]], "s", "b", Some("me_nothing")));
    assert!(matches!(e, Err(Error::Invalid(_))));
}

#[test]
fn expiry_keeps_mismatch() {
    let dir = tempfile::tempdir().unwrap();
    let rows = setup(dir.path(), &["a", "b"], T0);
    let store = open(dir.path());
    let ids = store.transact(Access::Write, W, T0, |tx| tx.send(&rows[0], &[&rows[1]], "s", "b", None)).unwrap();
    // 8 days on, unread: not offered (AC-H7), and the next write records an `expired` row.
    let t8 = T0 + 8 * DAY;
    let offered = store.transact(Access::Read, Duration::ZERO, t8, |tx| Ok(tx.offered("claude-code", "b").len())).unwrap();
    assert_eq!(offered, 0);
    store.transact(Access::Write, W, t8, |_| Ok(())).unwrap();
    assert_eq!(count(&store, t8, |b| matches!(b, Body::Expired { .. })), 1);
    store
        .transact(Access::Write, W, t8, |tx| {
            tx.append(Body::Mismatch { envelope_id: ids[0].clone(), host: "claude-code".into(), session: "b".into() })?;
            tx.append(Body::Taint { taint_seq: 1, host: "claude-code".into(), session: "b".into(), senders: vec![] })?;
            let last = tx.last_seq();
            tx.set_cursor(last)
        })
        .unwrap();
    let t40 = T0 + 40 * DAY;
    store.transact(Access::Write, W, t40, |_| Ok(())).unwrap();
    assert_eq!(count(&store, t40, |b| matches!(b, Body::Sent { .. })), 0);
    assert_eq!(count(&store, t40, |b| matches!(b, Body::Mismatch { .. })), 1);
    assert_eq!(count(&store, t40, |b| matches!(b, Body::Taint { .. })), 1);
}

#[test]
fn rows_above_the_cursor_are_not_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let rows = setup(dir.path(), &["a", "b"], T0);
    let store = open(dir.path());
    store.transact(Access::Write, W, T0, |tx| tx.send(&rows[0], &[&rows[1]], "s", "b", None)).unwrap();
    let t40 = T0 + 40 * DAY;
    store.transact(Access::Write, W, t40, |_| Ok(())).unwrap();
    assert_eq!(count(&store, t40, |b| matches!(b, Body::Sent { .. })), 1);
}

fn writer_for(store: &Store, session: &str, now: u64) -> Writer {
    store
        .transact(Access::Read, Duration::ZERO, now, |tx| {
            Ok(Writer { project_key: key().as_str().into(), store_id: tx.store_id().unwrap().into(), host: "claude-code".into(), session: session.into(), seen_taint_seq: tx.last_taint_seq(), arrived_ms: now })
        })
        .unwrap()
}

#[test]
fn taint_row_survives_and_explains() {
    let dir = tempfile::tempdir().unwrap();
    let on = Messaging::for_tests();
    let rows = setup(dir.path(), &["a", "b"], T0);
    let store = open(dir.path());
    store.transact(Access::Write, W, T0, |tx| tx.send(&rows[0], &[&rows[1]], "hello", "body", None)).unwrap();
    let w0 = writer_for(&store, "b", T0);
    assert_eq!(provenance(&on, dir.path(), Some(&w0), W, T0), Provenance::NoMessagesRead);
    let inbox = store.transact(Access::Write, W, T0 + 1, |tx| tx.inbox(&rows[1], true)).unwrap();
    assert_eq!(inbox.messages.len(), 1);
    assert_eq!(inbox.taint_seq, Some(1));
    let w1 = writer_for(&store, "b", T0 + 2);
    let p = provenance(&on, dir.path(), Some(&w1), W, T0 + 2);
    let Provenance::After { count, senders, .. } = &p else { panic!("{p:?}") };
    assert_eq!(*count, 1);
    assert!(senders[0].contains("claude-code:a"));
    // Nothing unread: no taint row.
    let again = store.transact(Access::Write, W, T0 + 3, |tx| tx.inbox(&rows[1], true)).unwrap();
    assert!(again.messages.is_empty() && again.taint_seq.is_none());
    // The label holds after the sent and read rows are gone (AC-H3).
    store.transact(Access::Write, W, T0 + 4, |tx| tx.set_cursor(100)).unwrap();
    let t40 = T0 + 40 * DAY;
    store.transact(Access::Write, W, t40, |_| Ok(())).unwrap();
    assert_eq!(count_sent(&store, t40), 0);
    assert_eq!(provenance(&on, dir.path(), Some(&w1), W, t40), p);
    // A tombstone removes the read: unknown, never "none".
    store.transact(Access::Write, W, t40, |tx| tx.tombstone(Target::Taint { host: "claude-code".into(), session: "b".into() })).unwrap();
    assert!(matches!(provenance(&on, dir.path(), Some(&w1), W, t40), Provenance::Unknown(_)));
    assert!(matches!(provenance(&on, dir.path(), None, W, t40), Provenance::Unknown(_)));
}

fn count_sent(store: &Store, now: u64) -> usize {
    count(store, now, |b| matches!(b, Body::Sent { .. }))
}

#[test]
fn inbox_refuses_a_changed_body() {
    let dir = tempfile::tempdir().unwrap();
    let rows = setup(dir.path(), &["a", "b"], T0);
    let store = open(dir.path());
    store.transact(Access::Write, W, T0, |tx| tx.send(&rows[0], &[&rows[1]], "hello", "body", None)).unwrap();
    let path = dir.path().join("messages").join(key().as_str()).join("messages.jsonl");
    let text = std::fs::read_to_string(&path).unwrap().replace("\"body\":\"body\"", "\"body\":\"changed\"");
    std::fs::write(&path, text).unwrap();
    let inbox = store.transact(Access::Write, W, T0 + 1, |tx| tx.inbox(&rows[1], true)).unwrap();
    assert!(inbox.messages.is_empty() && inbox.taint_seq.is_none());
    assert_eq!(inbox.refusals.len(), 1);
    assert_eq!(count(&store, T0 + 2, |b| matches!(b, Body::Mismatch { .. })), 1);
}

#[test]
fn switch_off() {
    assert!(matches!(Messaging::from_config("[mcp]\nsession_messages = false\n"), Err(Error::Off)));
    assert!(matches!(Messaging::from_config("[mcp]\nenabled = false\n"), Err(Error::Off)));
    assert!(matches!(Messaging::from_config("this is = not [toml"), Err(Error::Off)));
    assert!(Messaging::from_config("").is_ok());
    assert!(Messaging::from_config("[mcp]\nsession_messages = true\n").is_ok());
}

#[test]
fn presence_rules() {
    let mut f = presence::File::default();
    assert_eq!(f.register(&start("a", 1, Source::Startup, T0), &live).action, Action::Created);
    let out = f.register(&start("b", 1, Source::Clear, T0 + 1), &live);
    assert_eq!(out.superseded, vec!["a".to_string()]);
    assert!(f.find("claude-code", "a").unwrap().superseded_by.is_some());
    let mut s = start("c", 1, Source::Startup, T0);
    s.subagent = true;
    assert_eq!(f.register(&s, &live).action, Action::NoRow(presence::Why::Subagent));
    assert!(f.find("claude-code", "c").is_none());
    let out = f.register(&start("a", 2, Source::Resume, T0 + 2), &|p, _| p != 1);
    assert_eq!(out.action, Action::Moved);
}

#[test]
fn claim_allowlist() {
    assert!(claims::check_key("001 H1").is_some());
    assert_eq!(claims::check_key("FIX:Thing-1").as_deref(), Some("fix:thing-1"));
    assert!(claims::check_key("../../etc/passwd").is_none());
    assert!(claims::check_key("fix:a..b").is_none());
    let keys: Vec<String> = ["001 H1", "001 H2", "001 H3", "001 H4"].iter().map(|s| s.to_string()).collect();
    assert_eq!(claims::shown(&keys).unwrap(), "001 H1, 001 H2, 001 H3, +1");
}
