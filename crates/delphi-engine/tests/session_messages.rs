//! The message store through its public library surface, on a real folder, with no daemon (specs/001 §6H.4, AC-H2, H3, H7).

use delphi_engine::session_messages::binding::HostProc;
use delphi_engine::session_messages::presence::{Source, Start};
use delphi_engine::session_messages::provenance::{capture_writer, provenance, Provenance};
use delphi_engine::session_messages::store::{Access, Body, Store, Target};
use delphi_engine::session_messages::{Error, Messaging, ProjectKey, Roots};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::time::Duration;

const T0: u64 = 1_800_000_000_000;
const DAY: u64 = 24 * 3600 * 1000;
const W: Duration = Duration::from_secs(1);

fn on() -> Messaging {
    Messaging::from_config("").unwrap()
}

fn key() -> ProjectKey {
    ProjectKey::parse("0123456789abcdef").unwrap()
}

fn live(_: i32, _: u64) -> bool {
    true
}

fn register(store: &Store, session: &str, proc: HostProc, now: u64) {
    store
        .transact(Access::Write, W, now, |tx| {
            tx.presence_mut()?.register(&Start { host: "claude-code", session, proc, workspace: "ws_0123456789abcdef", source: Source::Startup, subagent: false, now_ms: now }, &live);
            Ok(())
        })
        .unwrap();
}

fn rows(store: &Store, now: u64) -> Vec<delphi_engine::session_messages::presence::Row> {
    store.transact(Access::Read, Duration::ZERO, now, |tx| Ok(tx.presence().rows.clone())).unwrap()
}

fn seqs(store: &Store, now: u64) -> Vec<u64> {
    store.transact(Access::Read, Duration::ZERO, now, |tx| Ok(tx.rows().iter().map(|r| r.seq).collect())).unwrap()
}

#[test]
fn store_end_to_end_no_daemon() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(&on(), home.path(), &key(), true).unwrap();
    register(&store, "a", HostProc { pid: 11, started: 1 }, T0);
    register(&store, "b", HostProc { pid: 12, started: 2 }, T0);
    let r = rows(&store, T0);
    let ids = store.transact(Access::Write, W, T0, |tx| tx.send(&r[0], &[&r[1]], "subject", "text", None)).unwrap();
    assert_eq!(ids.len(), 1);
    let inbox = store.transact(Access::Write, W, T0 + 1, |tx| tx.inbox(&r[1], true)).unwrap();
    assert_eq!(inbox.messages.len(), 1);
    assert_eq!(inbox.messages[0].body, "text");
    assert_eq!(inbox.messages[0].envelope.envelope_id, ids[0]);
    // The folder holds exactly the documented files, with the documented modes, and seq counts 1..n.
    let dir = home.path().join("messages").join(key().as_str());
    assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o7777, 0o700);
    for f in ["messages.jsonl", "presence.json", "project.json", "lock"] {
        assert_eq!(std::fs::metadata(dir.join(f)).unwrap().permissions().mode() & 0o7777, 0o600, "{f}");
    }
    let s = seqs(&store, T0 + 2);
    assert_eq!(s, (1..=s.len() as u64).collect::<Vec<_>>());
    // `kind: message`, `cross_session`, agent provenance, L0.
    let text = std::fs::read_to_string(dir.join("messages.jsonl")).unwrap();
    assert!(text.contains("\"kind\":\"message\"") && text.contains("\"route\":\"cross_session\"") && text.contains("external_untrusted"));
}

#[test]
fn store_refuses_bad_modes_and_symlinks() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(&on(), home.path(), &key(), true).unwrap();
    register(&store, "a", HostProc { pid: 11, started: 1 }, T0);
    let dir = home.path().join("messages").join(key().as_str());
    // A file with a wider mode is refused, and not repaired.
    std::fs::set_permissions(dir.join("messages.jsonl"), std::fs::Permissions::from_mode(0o644)).unwrap();
    let e = store.transact(Access::Read, Duration::ZERO, T0, |tx| Ok(tx.rows().len())).unwrap_err();
    assert!(matches!(e, Error::Refused(_)), "{e:?}");
    assert_eq!(std::fs::metadata(dir.join("messages.jsonl")).unwrap().permissions().mode() & 0o777, 0o644);
    std::fs::set_permissions(dir.join("messages.jsonl"), std::fs::Permissions::from_mode(0o600)).unwrap();
    // A symlinked file is refused, and its target untouched.
    let target = home.path().join("elsewhere");
    std::fs::write(&target, "{}").unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o600)).unwrap();
    std::fs::remove_file(dir.join("presence.json")).unwrap();
    std::os::unix::fs::symlink(&target, dir.join("presence.json")).unwrap();
    let e = store.transact(Access::Write, W, T0, |_| Ok(())).unwrap_err();
    assert!(matches!(e, Error::Refused(_)), "{e:?}");
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "{}");
    // A symlinked store folder is refused at open.
    let other = tempfile::tempdir().unwrap();
    let h2 = tempfile::tempdir().unwrap();
    std::fs::create_dir(h2.path().join("messages")).unwrap();
    std::fs::set_permissions(h2.path().join("messages"), std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::set_permissions(other.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    std::os::unix::fs::symlink(other.path(), h2.path().join("messages").join(key().as_str())).unwrap();
    assert!(matches!(Store::open(&on(), h2.path(), &key(), true), Err(Error::Refused(_))));
    // A folder with a wide mode is refused.
    let h3 = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(h3.path().join("messages").join(key().as_str())).unwrap();
    std::fs::set_permissions(h3.path().join("messages"), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(matches!(Store::open(&on(), h3.path(), &key(), true), Err(Error::Refused(_))));
}

#[test]
fn no_store_at_degenerate_roots() {
    let home = tempfile::tempdir().unwrap();
    let env = Roots::from_env();
    assert!(matches!(ProjectKey::of(Path::new("/"), home.path(), &env), Err(Error::NoStore(_))));
    // A parent of the Delphi home, outside git, has no store.
    let parent = home.path().parent().unwrap();
    assert!(matches!(ProjectKey::of(parent, home.path(), &env), Err(Error::NoStore(_))));
    // A git project does: and a worktree shares its repository's key.
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir(repo.path().join(".git")).unwrap();
    let k = ProjectKey::of(repo.path(), home.path(), &env).unwrap();
    std::fs::create_dir(repo.path().join("sub")).unwrap();
    assert_eq!(ProjectKey::of(&repo.path().join("sub"), home.path(), &env).unwrap().as_str(), k.as_str());
    // Nothing was created for the refused roots.
    assert!(!home.path().join("messages").exists());
}

#[test]
fn off_switch_opens_nothing() {
    assert!(Messaging::from_config("[mcp]\nsession_messages = false\n").is_err());
}

#[test]
fn provenance_three_results() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(&on(), home.path(), &key(), true).unwrap();
    let me = HostProc { pid: std::process::id() as i32, started: delphi_core::peer::start_time(std::process::id() as i32).unwrap() };
    register(&store, "a", HostProc { pid: 11, started: 1 }, T0);
    register(&store, "b", me, T0);
    let r = rows(&store, T0);
    let w = capture_writer(&on(), home.path(), &key(), &me, T0).unwrap();
    assert_eq!(w.session, "b");
    assert_eq!(provenance(&on(), home.path(), Some(&w), W, T0), Provenance::NoMessagesRead);
    store.transact(Access::Write, W, T0, |tx| tx.send(&r[0], &[&r[1]], "s", "t", None)).unwrap();
    store.transact(Access::Write, W, T0 + 1, |tx| tx.inbox(&r[1], true)).unwrap();
    let w2 = capture_writer(&on(), home.path(), &key(), &me, T0 + 2).unwrap();
    assert!(matches!(provenance(&on(), home.path(), Some(&w2), W, T0 + 2), Provenance::After { count: 1, .. }));
    // Unknown: no writer.
    assert!(matches!(provenance(&on(), home.path(), None, W, T0 + 2), Provenance::Unknown(_)));
}

#[test]
fn provenance_survives_expiry_and_tombstone_and_unknown_cases() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(&on(), home.path(), &key(), true).unwrap();
    register(&store, "a", HostProc { pid: 11, started: 1 }, T0);
    register(&store, "b", HostProc { pid: 12, started: 2 }, T0);
    let r = rows(&store, T0);
    for i in 0..2u64 {
        store.transact(Access::Write, W, T0 + i, |tx| tx.send(&r[0], &[&r[1]], "s", "t", None)).unwrap();
        store.transact(Access::Write, W, T0 + i, |tx| tx.inbox(&r[1], true)).unwrap();
    }
    let writer = |seen: u64, id: Option<&str>| {
        let sid = store.transact(Access::Read, Duration::ZERO, T0, |tx| Ok(tx.store_id().unwrap().to_string())).unwrap();
        delphi_engine::session_messages::provenance::Writer { project_key: key().as_str().into(), store_id: id.map(str::to_string).unwrap_or(sid), host: "claude-code".into(), session: "b".into(), seen_taint_seq: seen, arrived_ms: T0 }
    };
    // Ordered by seq: count is the sum over taint rows 1..=seen only.
    assert!(matches!(provenance(&on(), home.path(), Some(&writer(1, None)), W, T0), Provenance::After { count: 1, .. }));
    assert!(matches!(provenance(&on(), home.path(), Some(&writer(2, None)), W, T0), Provenance::After { count: 2, .. }));
    // A seen counter beyond the store's: a gap, so unknown.
    assert!(matches!(provenance(&on(), home.path(), Some(&writer(5, None)), W, T0), Provenance::Unknown(_)));
    // A new store_id: unknown.
    assert!(matches!(provenance(&on(), home.path(), Some(&writer(2, Some("other"))), W, T0), Provenance::Unknown(_)));
    // A tombstone after the first read: the count is partial and says so.
    store.transact(Access::Write, W, T0 + 5, |tx| tx.tombstone(Target::Taint { host: "claude-code".into(), session: "b".into() })).unwrap();
    assert!(matches!(provenance(&on(), home.path(), Some(&writer(2, None)), W, T0 + 6), Provenance::Unknown(_)));
    // A read after the tombstone is counted; the two removed reads (one message each) are counted as removed.
    store.transact(Access::Write, W, T0 + 7, |tx| tx.send(&r[0], &[&r[1]], "s", "t", None)).unwrap();
    store.transact(Access::Write, W, T0 + 8, |tx| tx.inbox(&r[1], true)).unwrap();
    let p = provenance(&on(), home.path(), Some(&writer(3, None)), W, T0 + 9);
    assert!(matches!(p, Provenance::After { count: 1, removed: 2, .. }), "{p:?}");
    assert_eq!(p.to_string(), "after 1 messages (2 removed by the operator); from role unknown @ claude-code:a");
    // Expiry of every sent and read row changes nothing.
    store.transact(Access::Write, W, T0 + 10, |tx| tx.set_cursor(1000)).unwrap();
    store.transact(Access::Write, W, T0 + 40 * DAY, |_| Ok(())).unwrap();
    let n = store.transact(Access::Read, Duration::ZERO, T0 + 40 * DAY, |tx| Ok(tx.rows().iter().filter(|r| matches!(r.body, Body::Sent { .. })).count())).unwrap();
    assert_eq!(n, 0);
    assert_eq!(provenance(&on(), home.path(), Some(&writer(3, None)), W, T0 + 40 * DAY), p);
}

#[test]
fn torn_tail_is_unknown_and_refuses_appends() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(&on(), home.path(), &key(), true).unwrap();
    register(&store, "a", HostProc { pid: 11, started: 1 }, T0);
    register(&store, "b", HostProc { pid: 12, started: 2 }, T0);
    let r = rows(&store, T0);
    store.transact(Access::Write, W, T0, |tx| tx.send(&r[0], &[&r[1]], "s", "t", None)).unwrap();
    let path = home.path().join("messages").join(key().as_str()).join("messages.jsonl");
    let mut f = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
    std::io::Write::write_all(&mut f, b"{\"seq\":2,\"ts_ms\":1,\"row\":\"rea").unwrap();
    let e = store.transact(Access::Write, W, T0 + 1, |tx| tx.inbox(&r[1], true)).unwrap_err();
    assert!(matches!(e, Error::Corrupt(_)), "{e:?}");
}

#[test]
fn writer_omitted_when_lock_held() {
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(&on(), home.path(), &key(), true).unwrap();
    let me = HostProc { pid: std::process::id() as i32, started: delphi_core::peer::start_time(std::process::id() as i32).unwrap() };
    register(&store, "b", me, T0);
    let lock = std::fs::File::open(home.path().join("messages").join(key().as_str()).join("lock")).unwrap();
    delphi_core::lock::with_locked_file(&lock, Duration::ZERO, || {
        // Another descriptor, one try, no wait: omitted.
        assert!(capture_writer(&on(), home.path(), &key(), &me, T0).is_none());
    })
    .unwrap();
    assert!(capture_writer(&on(), home.path(), &key(), &me, T0).is_some());
}
