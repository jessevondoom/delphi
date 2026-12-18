//! AC-45 (`specs/138b` §20.5): the one writer's commit, rollback, indeterminate state, settlement, start-up recovery and `RatifyJournal`,
//! through the recording shim.

use super::shim::{fail, fail_after, fail_once, kill_at, Fault, Shim};
use super::*;
use delphi_core::durable::Real;
use delphi_core::lock::{access_blocks, hash, LockFile};

const OLD: &str = "[[endpoints]]\nid = \"direct\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:K\"\n";
const NEW: &str = "[[endpoints]]\nid = \"direct\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:K2\"\n";

struct Fx {
    _t: tempfile::TempDir,
    ws: PathBuf,
}

type Set = Vec<Option<Vec<u8>>>;

fn fixture() -> Fx {
    let t = tempfile::tempdir().unwrap();
    let ws = t.path().join("workspaces/w");
    std::fs::create_dir_all(ws.join("local/ratified")).unwrap();
    std::fs::write(ws.join("config.toml"), OLD).unwrap();
    let blocks = access_blocks(OLD);
    std::fs::write(ws.join(ratify::CONFIG_COPY_REL), &blocks).unwrap();
    let mut l = LockFile::default();
    l.files.insert(ratify::CONFIG_KEY.into(), hash(blocks.as_bytes()));
    delphi_core::lock::write(&ws.join(ratify::LOCK_REL), &l).unwrap();
    Fx { _t: t, ws }
}

fn snap(ws: &Path) -> Set {
    TARGETS.iter().map(|r| std::fs::read(ws.join(r)).ok()).collect()
}

/// The changes an app apply of `NEW` makes, as the app's writer plans them.
fn changes(ws: &Path) -> Vec<(&'static str, Option<Vec<u8>>)> {
    setting_changes(ws, ws, NEW).unwrap().0
}

fn after(ws: &Path) -> Set {
    changes(ws).into_iter().map(|(_, b)| b).collect()
}

fn keys() -> Vec<String> {
    vec!["endpoints.direct.credential".into()]
}

fn run(fx: &Fx, shim: &Shim, settle: &Settle) -> Result<(), Failed> {
    let c = changes(&fx.ws);
    commit(shim, &fx.ws, settle, &keys(), &c, None)
}

fn no_journal(ws: &Path) -> bool {
    !present(&ws.join(COMMIT_JOURNAL)) && !present(&ws.join(JOURNAL_TMP)) && !present(&ws.join(KEEP_RECORD)) && !present(&ws.join(KEEP_TMP))
}

fn no_tmp(ws: &Path) -> bool {
    [ws.to_path_buf(), ws.join("local"), ws.join("local/ratified")].iter().all(|d| std::fs::read_dir(d).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().ends_with(".tmp")))
}

fn pos(log: &[String], what: &str) -> usize {
    log.iter().position(|l| l == what).unwrap_or_else(|| panic!("`{what}` not in {log:#?}"))
}

/// The log of one data write: temporary file, fsync, rename, directory fsync.
fn write_ops(dir: &str, file: &str) -> Vec<String> {
    let tmp = if dir == "." { "~tmp".to_string() } else { format!("{dir}/~tmp") };
    let target = if dir == "." { file.to_string() } else { format!("{dir}/{file}") };
    vec![format!("create {tmp}"), format!("fsync {tmp}"), format!("rename {tmp} {target}"), format!("fsyncdir {}", if dir == "." { "." } else { dir })]
}

fn commit_ops() -> Vec<String> {
    let mut v = vec!["create local/ratify.commit.json.tmp".to_string(), "fsync local/ratify.commit.json.tmp".into(), "rename local/ratify.commit.json.tmp local/ratify.commit.json".into(), "fsyncdir local".into()];
    v.extend(write_ops(".", "config.toml"));
    v.extend(write_ops("local/ratified", "config.access.toml"));
    v.extend(write_ops("local", "ratified.lock"));
    v.extend(["unlink local/ratify.commit.json".to_string(), "fsyncdir local".into(), "note reply applied".into()]);
    v
}

fn rollback_ops() -> Vec<String> {
    let mut v = write_ops("local", "ratified.lock");
    v.extend(write_ops("local/ratified", "config.access.toml"));
    v.extend(write_ops(".", "config.toml"));
    v.extend(["unlink local/ratify.commit.json".to_string(), "fsyncdir local".into()]);
    v
}

#[test]
fn spec_138b_ac_45_the_commit_runs_in_exactly_the_protocol_order() {
    let fx = fixture();
    let (shim, settle) = (Shim::new(&fx.ws), Settle::default());
    run(&fx, &shim, &settle).unwrap();
    assert_eq!(shim.log(), commit_ops());
    assert_eq!(snap(&fx.ws), after(&fx.ws));
    assert!(no_journal(&fx.ws) && no_tmp(&fx.ws) && busy(&fx.ws, &settle).is_none());
}

/// The five fault points of AC-45, as the shim names the operation that fails there.
fn points() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        ("after the journal", "create", "~tmp"),
        ("after config.toml", "create", "local/ratified/~tmp"),
        ("after the ratified copy", "create", "local/~tmp"),
        ("after ratified.lock", "fsyncdir", "local#1"),
        ("before the journal's removal", "unlink", "local/ratify.commit.json"),
    ]
}

/// A fault at a point: `path#n` names the `n`th such operation (`local#1`: `ratified.lock`'s directory fsync, after the journal's).
fn point_fault(op: &'static str, path: &str, kill: bool) -> Fault {
    let (path, nth) = path.split_once('#').map(|(p, n)| (p, n.parse().unwrap())).unwrap_or((path, 0));
    let f = if kill { kill_at(op, path) } else { fail_once(op, path) };
    Fault { nth, ..f }
}

#[test]
fn spec_138b_ac_45_an_error_at_each_fault_point_leaves_before_and_the_rollback_runs_in_order() {
    for (point, op, path) in points() {
        let fx = fixture();
        let before = snap(&fx.ws);
        let (shim, settle) = (Shim::with(&fx.ws, &[point_fault(op, path, false)]), Settle::default());
        let out = run(&fx, &shim, &settle);
        assert!(matches!(out, Err(Failed::Before(_))), "{point}: {out:?}");
        assert_eq!(snap(&fx.ws), before, "{point}: a refusal means before");
        assert!(no_journal(&fx.ws) && no_tmp(&fx.ws), "{point}");
        assert!(busy(&fx.ws, &settle).is_none(), "{point}");
        // The rollback: the restores, the journal's unlink, the fsync of `local/`, then the reply.
        let log = shim.log();
        let tail: Vec<String> = log[log.len() - rollback_ops().len() - 1..].to_vec();
        let mut want = rollback_ops();
        want.push("note reply refused".into());
        assert_eq!(tail, want, "{point}: {log:#?}");
        // No data write before the first fsync of `local/`.
        assert!(pos(&log, "fsyncdir local") < log.iter().position(|l| l.starts_with("create ~tmp") || l.starts_with("create local/~tmp") || l.starts_with("create local/ratified/~tmp")).unwrap(), "{point}");
    }
}

#[test]
fn spec_138b_ac_45_a_kill_at_each_fault_point_then_a_restart_leaves_before_or_after() {
    for (point, op, path) in points() {
        let fx = fixture();
        let (before, after) = (snap(&fx.ws), after(&fx.ws));
        let (shim, settle) = (Shim::with(&fx.ws, &[point_fault(op, path, true)]), Settle::default());
        let out = run(&fx, &shim, &settle);
        assert!(out.is_err(), "{point}: a killed commit never replies applied");
        // The restart: a fresh daemon, the real file system.
        let fresh = Settle::default();
        recover_at_start(&Real, &fx.ws, &fresh).unwrap();
        let now = snap(&fx.ws);
        assert!(now == before || now == after, "{point}: a mix of before and after");
        let o = fresh.take_outcomes();
        assert_eq!(o.len(), 1, "{point}: {o:?}");
        if now == after {
            assert_eq!((o[0].event, o[0].outcome), ("ratify.resolved", "applied"), "{point}");
        } else {
            assert_eq!(o[0].event, "ratify.recovered", "{point}");
            assert!(o[0].notice.contains("interrupted and not applied") && o[0].notice.contains("endpoints.direct.credential"), "{point}: {}", o[0].notice);
        }
        assert!(no_journal(&fx.ws) && no_tmp(&fx.ws) && busy(&fx.ws, &fresh).is_none(), "{point}");
    }
}

/// The fsync of `local/` that makes the journal's removal durable (the commit point, AC-45), named by the trace: the first one after the
/// journal's unlink, never by a count a protocol change shifts (red-team #1297 round 3 P2-2). `times`: how often it fails.
fn commit_fsync(times: usize) -> Fault {
    fail_after("unlink local/ratify.commit.json", "fsyncdir", "local", times)
}

/// The record's publication again after a failed commit point (§20.5 3.2), failing at `op`: named by the trace as well.
fn republish_fails(op: &'static str) -> Fault {
    fail_after("unlink local/ratify.commit.json", op, if op == "create" { "local/ratify.commit.json.tmp" } else { "local/ratify.commit.json" }, usize::MAX)
}

fn fsync_local(nth: usize, times: usize) -> Fault {
    Fault { op: "fsyncdir", path: "local".into(), nth, times, kill: false, after: None }
}

#[test]
fn spec_138b_ac_45_the_commit_fsync_fails_once_and_the_retry_replies_applied() {
    let fx = fixture();
    let (shim, settle) = (Shim::with(&fx.ws, &[commit_fsync(1)]), Settle::default());
    run(&fx, &shim, &settle).unwrap();
    assert_eq!(snap(&fx.ws), after(&fx.ws));
    assert!(no_journal(&fx.ws) && busy(&fx.ws, &settle).is_none());
    let log = shim.log();
    assert_eq!(&log[log.len() - 3..], ["fsyncdir local EIO", "fsyncdir local", "note reply applied"]);
}

#[test]
fn spec_138b_ac_45_the_commit_fsync_keeps_failing_and_the_record_is_published_again_before_any_restore() {
    let fx = fixture();
    let before = snap(&fx.ws);
    let (shim, settle) = (Shim::with(&fx.ws, &[commit_fsync(COMMIT_FSYNC_TRIES)]), Settle::default());
    let out = run(&fx, &shim, &settle);
    assert!(matches!(out, Err(Failed::CommitFailed(_))), "{out:?}");
    assert_eq!(snap(&fx.ws), before);
    assert!(no_journal(&fx.ws) && no_tmp(&fx.ws) && busy(&fx.ws, &settle).is_none());
    let log = shim.log();
    let last_eio = log.iter().rposition(|l| l == "fsyncdir local EIO").unwrap();
    let again: Vec<&str> = log[last_eio + 1..last_eio + 5].iter().map(String::as_str).collect();
    assert_eq!(again, ["create local/ratify.commit.json.tmp", "fsync local/ratify.commit.json.tmp", "rename local/ratify.commit.json.tmp local/ratify.commit.json", "fsyncdir local"], "{log:#?}");
    // The republished record already carries the rollback intent: marking it only re-fsyncs it before the first restore (#1298 round 2
    // item 1).
    let remark = vec!["fsync local/ratify.commit.json".to_string(), "fsyncdir local".into()];
    assert_eq!(log[last_eio + 5..].to_vec(), [remark, rollback_ops(), vec!["note reply refused".into()]].concat());
}

/// The commit point's fsync always fails, and the record's publication fails too at `op`.
fn indeterminate(fx: &Fx, op: &'static str) -> (Shim, Settle) {
    let mut faults = vec![commit_fsync(usize::MAX)];
    if op != "fsyncdir" {
        faults.push(republish_fails(op));
    }
    let (shim, settle) = (Shim::with(&fx.ws, &faults), Settle::default());
    assert!(matches!(run(fx, &shim, &settle), Err(Failed::Indeterminate(_))));
    let log = shim.log();
    assert!(pos(&log, "note fence commit_unsynced") < pos(&log, "note reply indeterminate"), "the fence is raised before the reply");
    assert!(busy(&fx.ws, &settle).is_some_and(|w| w.contains("commit_unsynced")), "the next app write is refused ratify_busy");
    (shim, settle)
}

#[test]
fn spec_138b_ac_45_a_failed_republication_is_indeterminate_and_settles_once_with_what_the_files_show() {
    // The record's create fails: no journal is visible; the files are "after".
    let fx = fixture();
    let (shim, settle) = indeterminate(&fx, "create");
    assert!(!present(&fx.ws.join(COMMIT_JOURNAL)));
    settle_once(&shim, &fx.ws, &settle);
    assert!(settle.take_outcomes().is_empty() && settle.phase() == Some(Phase::CommitUnsynced), "still failing: nothing settles");
    shim.heal();
    settle_once(&shim, &fx.ws, &settle);
    let o = settle.take_outcomes();
    assert_eq!(o.iter().map(|o| (o.event, o.outcome)).collect::<Vec<_>>(), [("ratify.resolved", "applied")]);
    assert_eq!(snap(&fx.ws), after(&fx.ws));
    assert!(busy(&fx.ws, &settle).is_none() && no_journal(&fx.ws));
    settle_once(&shim, &fx.ws, &settle);
    assert!(settle.take_outcomes().is_empty(), "exactly one ratify.resolved");
}

#[test]
fn spec_138b_ac_45_a_republication_whose_rename_fails_retries_the_fsync_first() {
    let fx = fixture();
    let (shim, settle) = indeterminate(&fx, "rename");
    assert!(!present(&fx.ws.join(COMMIT_JOURNAL)) && !present(&fx.ws.join(JOURNAL_TMP)), "no journal is visible");
    shim.heal();
    shim.clear_log();
    settle_once(&shim, &fx.ws, &settle);
    assert_eq!(shim.log().first().map(String::as_str), Some("fsyncdir local"), "the fsync again, before anything else");
    assert_eq!(settle.take_outcomes().iter().map(|o| o.outcome).collect::<Vec<_>>(), ["applied"]);
}

#[test]
fn spec_138b_ac_45_a_republication_left_visible_rolls_back_to_not_applied_never_applied() {
    let fx = fixture();
    let before = snap(&fx.ws);
    let (shim, settle) = indeterminate(&fx, "fsyncdir");
    assert!(present(&fx.ws.join(COMMIT_JOURNAL)), "the rename succeeded: the journal is visible");
    shim.heal();
    shim.clear_log();
    settle_once(&shim, &fx.ws, &settle);
    let log = shim.log();
    let first_restore = pos(&log, "create local/~tmp");
    assert!(pos(&log, "fsync local/ratify.commit.json") < first_restore && pos(&log, "fsyncdir local") < first_restore, "{log:#?}");
    assert_eq!(log.last().map(String::as_str), Some("fsyncdir local"), "local/ was fsynced last");
    assert_eq!(settle.take_outcomes().iter().map(|o| (o.event, o.outcome)).collect::<Vec<_>>(), [("ratify.resolved", "not_applied")]);
    assert_eq!(snap(&fx.ws), before);
    assert!(no_journal(&fx.ws) && no_tmp(&fx.ws) && busy(&fx.ws, &settle).is_none());
}

#[test]
fn spec_138b_ac_45_the_rollback_fsync_fails_the_refusal_stands_and_writes_are_fenced_until_it_returns() {
    let fx = fixture();
    let before = snap(&fx.ws);
    // config.toml's write fails once; the rollback's last fsync of `local/`, the one after its unlink of the journal, fails until healed.
    let (shim, settle) = (Shim::with(&fx.ws, &[fail_once("create", "~tmp"), commit_fsync(usize::MAX)]), Settle::default());
    let out = run(&fx, &shim, &settle);
    assert!(matches!(out, Err(Failed::Before(_))), "the original refusal: {out:?}");
    assert_eq!(snap(&fx.ws), before, "every file is already before");
    let log = shim.log();
    assert!(pos(&log, "note fence rollback_unsynced") < pos(&log, "note reply refused"), "the fence before the reply");
    assert!(busy(&fx.ws, &settle).is_some());
    settle_once(&shim, &fx.ws, &settle);
    assert!(busy(&fx.ws, &settle).is_some(), "still fenced while the fsync fails");
    shim.heal();
    settle_once(&shim, &fx.ws, &settle);
    assert!(busy(&fx.ws, &settle).is_none(), "lifted on the first fsync that returns");
    assert_eq!(settle.take_outcomes().iter().map(|o| o.outcome).collect::<Vec<_>>(), ["not_applied"]);
}

/// Each of the unlink-fsync cases again, with a power loss in place of the healed shim: the restart finds before or after, the notice
/// names which, and no reply is contradicted. Each fault is named by the trace (red-team #1297 round 3 P2-2), and each case asserts its
/// exact reply, the phase held when the power is lost, and that the fault landed where it is named.
#[test]
fn spec_138b_ac_45_a_power_loss_after_each_unsynced_case_never_contradicts_the_reply() {
    struct Case {
        name: &'static str,
        faults: Vec<Fault>,
        notes: &'static [&'static str],
        phase: Option<Phase>,
    }
    let cases = [
        Case { name: "commit fsync fails once", faults: vec![commit_fsync(1)], notes: &["note reply applied"], phase: None },
        Case { name: "republished and rolled back", faults: vec![commit_fsync(COMMIT_FSYNC_TRIES)], notes: &["note reply refused"], phase: None },
        Case { name: "republication fails", faults: vec![commit_fsync(usize::MAX), republish_fails("create")], notes: &["note fence commit_unsynced", "note reply indeterminate"], phase: Some(Phase::CommitUnsynced) },
        Case { name: "republication left visible", faults: vec![commit_fsync(usize::MAX)], notes: &["note fence commit_unsynced", "note reply indeterminate"], phase: Some(Phase::CommitUnsynced) },
        Case { name: "rollback fsync fails", faults: vec![fail_once("create", "~tmp"), commit_fsync(usize::MAX)], notes: &["note fence rollback_unsynced", "note reply refused"], phase: Some(Phase::RollbackUnsynced) },
    ];
    for c in cases {
        let name = c.name;
        let fx = fixture();
        let (before, after) = (snap(&fx.ws), after(&fx.ws));
        let (shim, settle) = (Shim::with(&fx.ws, &c.faults), Settle::default());
        let out = run(&fx, &shim, &settle);
        let log = shim.log();
        let unlink = pos(&log, "unlink local/ratify.commit.json");
        assert!(log[unlink + 1].starts_with("fsyncdir local"), "{name}: the fault is the fsync right after the journal's unlink: {log:#?}");
        assert_eq!(log[unlink + 1], "fsyncdir local EIO", "{name}: {log:#?}");
        assert_eq!(log.iter().filter(|l| l.starts_with("note ")).map(String::as_str).collect::<Vec<_>>(), c.notes, "{name}: {log:#?}");
        assert_eq!(settle.phase(), c.phase, "{name}");
        match (&out, c.notes.last().copied()) {
            (Ok(()), Some("note reply applied")) | (Err(Failed::Indeterminate(_)), Some("note reply indeterminate")) => {}
            (Err(Failed::Before(_) | Failed::CommitFailed(_)), Some("note reply refused")) => {}
            (o, n) => panic!("{name}: replied {o:?}, traced {n:?}"),
        }
        shim.power_loss();
        let fresh = Settle::default();
        recover_at_start(&Real, &fx.ws, &fresh).unwrap();
        let now = snap(&fx.ws);
        assert!(now == before || now == after, "{name}: a mix");
        match &out {
            Ok(()) => assert_eq!(now, after, "{name}: applied means after"),
            Err(Failed::Indeterminate(_)) => {}
            Err(_) => assert_eq!(now, before, "{name}: a refusal means before"),
        }
        let o = fresh.take_outcomes();
        // A journal that survived is settled and named; one that did not leaves the files as the reply said, with nothing to settle.
        for x in &o {
            let says_after = x.outcome == "applied";
            assert_eq!(says_after, now == after, "{name}: the notice names which: {x:?}");
        }
        assert!(no_journal(&fx.ws) && busy(&fx.ws, &fresh).is_none(), "{name}");
    }
}

#[test]
fn spec_138b_ac_45_a_journal_back_from_a_power_loss_never_overwrites_a_later_cli_write() {
    let fx = fixture();
    let (shim, _settle) = indeterminate(&fx, "create");
    // `delphi bridge setup` at a terminal: no journal is visible, so it writes.
    let cli = "[[endpoints]]\nid = \"bridge\"\nfamily = \"claude\"\npath = \"cli\"\n";
    registry_lock::write_config(&fx.ws.join("config.toml"), cli).unwrap();
    shim.power_loss();
    assert!(present(&fx.ws.join(COMMIT_JOURNAL)), "the unlink was never durable: the journal is back");
    let fresh = Settle::default();
    recover_at_start(&Real, &fx.ws, &fresh).unwrap();
    assert_eq!(std::fs::read_to_string(fx.ws.join("config.toml")).unwrap(), cli, "the CLI's bytes are unchanged");
    assert!(present(&fx.ws.join(COMMIT_JOURNAL)) && fresh.take_outcomes().is_empty(), "nothing restored; the journal is kept");
    let (at, problem) = doctor_problem(&fx.ws).unwrap();
    assert!(at == COMMIT_JOURNAL && problem.contains("config.toml: other"), "{problem}");
    assert!(busy(&fx.ws, &fresh).is_some());
}

#[test]
fn spec_138b_ac_45_a_retry_whose_files_became_other_restores_nothing_and_hands_over_to_ratify_journal() {
    let fx = fixture();
    let (shim, settle) = indeterminate(&fx, "create");
    let cli = "[mcp]\nsession_hooks = false\n";
    std::fs::write(fx.ws.join("config.toml"), cli).unwrap();
    shim.heal();
    shim.clear_log();
    settle_once(&shim, &fx.ws, &settle);
    assert!(!shim.log().iter().any(|l| l.starts_with("create ~tmp") || l.starts_with("create local/~tmp") || l.starts_with("create local/ratified/~tmp")), "nothing restored: {:#?}", shim.log());
    assert_eq!(std::fs::read_to_string(fx.ws.join("config.toml")).unwrap(), cli);
    assert!(settle.take_outcomes().is_empty());
    assert!(doctor_problem(&fx.ws).is_some_and(|(at, _)| at == COMMIT_JOURNAL), "the doctor problem is RatifyJournal's");
    assert!(busy(&fx.ws, &settle).is_some());
}

#[test]
fn spec_138b_ac_45_a_failed_restore_is_rollback_failed_keeps_the_journal_and_the_next_start_restores() {
    let fx = fixture();
    let before = snap(&fx.ws);
    // Every write of config.toml fails: its own write, then its restore.
    let (shim, settle) = (Shim::with(&fx.ws, &[fail("create", "~tmp")]), Settle::default());
    let out = run(&fx, &shim, &settle);
    assert!(matches!(out, Err(Failed::RollbackFailed(_))), "{out:?}");
    assert!(present(&fx.ws.join(COMMIT_JOURNAL)), "the journal stays");
    assert!(busy(&fx.ws, &settle).is_some_and(|w| w.contains("ratify.commit.json")), "the next app write is refused ratify_busy, naming it");
    assert!(doctor_problem(&fx.ws).is_some());
    let fresh = Settle::default();
    recover_at_start(&Real, &fx.ws, &fresh).unwrap();
    assert_eq!(snap(&fx.ws), before);
    assert_eq!(fresh.take_outcomes().iter().map(|o| o.event).collect::<Vec<_>>(), ["ratify.recovered"]);
    assert!(no_journal(&fx.ws) && busy(&fx.ws, &fresh).is_none());
}

#[test]
fn spec_138b_ac_45_start_up_recovery_settles_all_after_and_all_before_and_keeps_an_unreadable_journal() {
    // All after: the journal is removed and `applied` resolved.
    let fx = fixture();
    let shim = Shim::with(&fx.ws, &[kill_at("unlink", "local/ratify.commit.json")]);
    let _ = run(&fx, &shim, &Settle::default());
    let fresh = Settle::default();
    recover_at_start(&Real, &fx.ws, &fresh).unwrap();
    assert_eq!(snap(&fx.ws), after(&fx.ws));
    assert_eq!(fresh.take_outcomes().iter().map(|o| (o.event, o.outcome)).collect::<Vec<_>>(), [("ratify.resolved", "applied")]);
    // A journal that cannot be parsed is kept, and fences.
    std::fs::write(fx.ws.join(COMMIT_JOURNAL), "{not json").unwrap();
    let fresh = Settle::default();
    recover_at_start(&Real, &fx.ws, &fresh).unwrap();
    assert!(present(&fx.ws.join(COMMIT_JOURNAL)) && busy(&fx.ws, &fresh).is_some());
    assert!(doctor_problem(&fx.ws).is_some_and(|(_, m)| m.contains("cannot be read")));
    // A journal naming a file the app never writes is kept too.
    std::fs::write(fx.ws.join(COMMIT_JOURNAL), r#"{"version":1,"id":"x","keys":[],"files":[{"path":"../../etc/passwd","before":null,"after":null}]}"#).unwrap();
    recover_at_start(&Real, &fx.ws, &fresh).unwrap();
    assert!(present(&fx.ws.join(COMMIT_JOURNAL)));
}

#[test]
fn spec_138b_ac_45_leftover_temporary_files_are_removed_at_start() {
    let fx = fixture();
    for t in [JOURNAL_TMP, KEEP_TMP, ".config.toml-1-0.tmp", "local/.ratified.lock-1-0.tmp", "local/ratified/.config.access.toml-1-0.tmp"] {
        std::fs::write(fx.ws.join(t), "x").unwrap();
    }
    recover_at_start(&Real, &fx.ws, &Settle::default()).unwrap();
    assert!(no_journal(&fx.ws) && no_tmp(&fx.ws));
}

/// A journal kept for the operator: the CLI wrote config.toml after the app's change became visible-but-not-durable.
fn kept(fx: &Fx) -> String {
    let (shim, _) = indeterminate(fx, "create");
    let cli = "[[endpoints]]\nid = \"bridge\"\nfamily = \"claude\"\npath = \"cli\"\n";
    registry_lock::write_config(&fx.ws.join("config.toml"), cli).unwrap();
    shim.power_loss();
    recover_at_start(&Real, &fx.ws, &Settle::default()).unwrap();
    assert!(present(&fx.ws.join(COMMIT_JOURNAL)));
    cli.to_string()
}

#[test]
fn spec_138b_ac_45_ratify_journal_keep_and_restore_are_bound_to_what_was_shown() {
    // The default: keep the CLI's bytes, discard the journal, lift the fence.
    let fx = fixture();
    let cli = kept(&fx);
    let shown = inspect(&fx.ws).unwrap().unwrap();
    assert_eq!(shown.targets.iter().map(|(p, s)| (p.as_str(), *s)).collect::<Vec<_>>(), [("config.toml", State::Other), (TARGETS[1], State::After), (TARGETS[2], State::After)]);
    let settle = Settle::default();
    assert_eq!(resolve(&Real, &fx.ws, &settle, &shown.digest, Choice::Keep).unwrap(), Resolved::Kept);
    assert_eq!(std::fs::read_to_string(fx.ws.join("config.toml")).unwrap(), cli);
    assert!(no_journal(&fx.ws) && busy(&fx.ws, &settle).is_none());
    assert_eq!(settle.take_outcomes().iter().map(|o| o.outcome).collect::<Vec<_>>(), ["kept"]);
    assert_eq!(resolve(&Real, &fx.ws, &settle, &shown.digest, Choice::Keep).unwrap(), Resolved::AlreadySettled, "a choice acts once");

    // Restore: before, byte-equal as a set.
    let fx = fixture();
    let before = snap(&fx.ws);
    kept(&fx);
    let shown = inspect(&fx.ws).unwrap().unwrap();
    assert_eq!(resolve(&Real, &fx.ws, &Settle::default(), &shown.digest, Choice::Restore).unwrap(), Resolved::Restored);
    assert_eq!(snap(&fx.ws), before);
    assert!(no_journal(&fx.ws));

    // A target changed between the showing and the choice: nothing is done, the new states are shown.
    let fx = fixture();
    kept(&fx);
    let shown = inspect(&fx.ws).unwrap().unwrap();
    std::fs::write(fx.ws.join(TARGETS[1]), "changed").unwrap();
    let snapshot = snap(&fx.ws);
    match resolve(&Real, &fx.ws, &Settle::default(), &shown.digest, Choice::Restore).unwrap() {
        Resolved::Changed(now) => assert_eq!(now.targets[1].1, State::Other),
        other => panic!("{other:?}"),
    }
    assert_eq!(snap(&fx.ws), snapshot);
    assert!(present(&fx.ws.join(COMMIT_JOURNAL)));

    // The journal settled meanwhile (by the daemon): "already settled".
    let fx = fixture();
    kept(&fx);
    let shown = inspect(&fx.ws).unwrap().unwrap();
    std::fs::remove_file(fx.ws.join(COMMIT_JOURNAL)).unwrap();
    let snapshot = snap(&fx.ws);
    assert_eq!(resolve(&Real, &fx.ws, &Settle::default(), &shown.digest, Choice::Keep).unwrap(), Resolved::AlreadySettled);
    assert_eq!(snap(&fx.ws), snapshot);
}

/// No target was written: no rename onto one (the receipt store's and the binding record's own writes in `local/` are not restores).
fn no_restore(log: &[String]) -> bool {
    !log.iter().any(|l| l.starts_with("rename ") && ["local/ratified.lock", "local/ratified/config.access.toml", " config.toml"].iter().any(|t| l.ends_with(t)))
}

#[test]
fn spec_138b_ac_45_keep_with_the_fsync_after_the_journal_unlink_failing_is_finished_by_the_daemon() {
    let fx = fixture();
    let cli = kept(&fx);
    let confirmed = snap(&fx.ws);
    let shown = inspect(&fx.ws).unwrap().unwrap();
    // The fsync after the journal's unlink, named by the trace (red-team #1297 round 3 P2-2).
    let shim = Shim::with(&fx.ws, &[fail_after("unlink local/ratify.commit.json", "fsyncdir", "local", usize::MAX)]);
    let settle = Settle::default();
    assert_eq!(resolve(&shim, &fx.ws, &settle, &shown.digest, Choice::Keep).unwrap(), Resolved::KeptFinishing);
    assert!(busy(&fx.ws, &settle).is_some(), "an app write is refused ratify_busy");
    shim.heal();
    shim.clear_log();
    settle_once(&shim, &fx.ws, &settle);
    // The `decided` receipt stored before the unlink becomes `final` only after the durable cleanup (#1298 round 3 item 1).
    assert_eq!(shim.log(), ["fsyncdir local", "unlink local/ratify.keep.json", "fsyncdir local", "create local/~tmp", "fsync local/~tmp", "rename local/~tmp local/ratify.outcomes.json", "fsyncdir local"]);
    assert_eq!(settle.take_outcomes().iter().map(|o| o.outcome).collect::<Vec<_>>(), ["kept"]);
    settle_once(&shim, &fx.ws, &settle);
    assert!(settle.take_outcomes().is_empty(), "exactly one");
    assert!(busy(&fx.ws, &settle).is_none());
    assert_eq!(snap(&fx.ws), confirmed);
    assert_eq!(std::fs::read_to_string(fx.ws.join("config.toml")).unwrap(), cli);
}

#[test]
fn spec_138b_ac_45_keep_then_a_power_loss_is_settled_at_start_when_the_binding_holds_and_asked_again_when_not() {
    for change in [false, true] {
        let fx = fixture();
        kept(&fx);
        let shown = inspect(&fx.ws).unwrap().unwrap();
        let shim = Shim::with(&fx.ws, &[fail_after("unlink local/ratify.commit.json", "fsyncdir", "local", usize::MAX)]);
        assert_eq!(resolve(&shim, &fx.ws, &Settle::default(), &shown.digest, Choice::Keep).unwrap(), Resolved::KeptFinishing);
        if change {
            std::fs::write(fx.ws.join(TARGETS[1]), "a later writer").unwrap();
        }
        let confirmed = snap(&fx.ws);
        shim.power_loss();
        assert!(present(&fx.ws.join(COMMIT_JOURNAL)) && present(&fx.ws.join(KEEP_RECORD)), "both reappear");
        let fresh = Shim::new(&fx.ws);
        let settle = Settle::default();
        recover_at_start(&fresh, &fx.ws, &settle).unwrap();
        assert!(no_restore(&fresh.log()), "nothing restored: {:#?}", fresh.log());
        assert_eq!(snap(&fx.ws), confirmed);
        if change {
            assert!(present(&fx.ws.join(COMMIT_JOURNAL)) && present(&fx.ws.join(KEEP_RECORD)), "the binding fails: nothing removed");
            assert!(settle.take_outcomes().is_empty());
            let again = inspect(&fx.ws).unwrap().unwrap();
            assert_ne!(again.digest, shown.digest, "RatifyJournal asks again, showing the new states");
            assert_eq!(again.targets[1].1, State::Other);
            // Asked again, the operator keeps: the earlier record is withdrawn, the new one acts.
            assert_eq!(resolve(&Real, &fx.ws, &settle, &again.digest, Choice::Keep).unwrap(), Resolved::Kept);
            assert_eq!(snap(&fx.ws), confirmed);
        } else {
            assert_eq!(settle.take_outcomes().iter().map(|o| o.outcome).collect::<Vec<_>>(), ["kept"]);
        }
        assert!(no_journal(&fx.ws) && busy(&fx.ws, &settle).is_none());
    }
}

#[test]
fn spec_138b_ac_45_a_keep_record_that_cannot_be_made_durable_changes_nothing() {
    for f in [fail("rename", "local/ratify.keep.json"), fsync_local(0, usize::MAX), fail("fsync", "local/ratify.keep.json.tmp")] {
        let fx = fixture();
        kept(&fx);
        let journal = std::fs::read(fx.ws.join(COMMIT_JOURNAL)).unwrap();
        let files = snap(&fx.ws);
        let shown = inspect(&fx.ws).unwrap().unwrap();
        let shim = Shim::with(&fx.ws, std::slice::from_ref(&f));
        let got = resolve(&shim, &fx.ws, &Settle::default(), &shown.digest, Choice::Keep).unwrap();
        assert_eq!(std::fs::read(fx.ws.join(COMMIT_JOURNAL)).unwrap(), journal, "{f:?}: the journal is untouched");
        if f.op == "fsyncdir" {
            // The record was published and its withdrawal cannot be made durable either (red-team #1297 P1-4): never "nothing changed".
            assert_eq!(got, Resolved::KeepMayFinish, "{f:?}");
        } else {
            assert_eq!(got, Resolved::NotDurable, "{f:?}");
            assert_eq!(snap(&fx.ws), files, "{f:?}");
        }
    }
}

#[test]
fn spec_138b_ac_45_keep_with_the_final_fsync_failing_is_keep_current_final_unlink_until_an_fsync_returns() {
    // Healed: the daemon retries only the fsync of `local/`, then settles once.
    let fx = fixture();
    kept(&fx);
    let confirmed = snap(&fx.ws);
    let shown = inspect(&fx.ws).unwrap().unwrap();
    let shim = Shim::with(&fx.ws, &[fail_after("unlink local/ratify.keep.json", "fsyncdir", "local", usize::MAX)]);
    let settle = Settle::default();
    assert_eq!(resolve(&shim, &fx.ws, &settle, &shown.digest, Choice::Keep).unwrap(), Resolved::KeptFinishing);
    assert!(!present(&fx.ws.join(COMMIT_JOURNAL)) && !present(&fx.ws.join(KEEP_RECORD)));
    assert_eq!(settle.phase(), Some(Phase::KeepCurrentFinalUnlink));
    assert!(busy(&fx.ws, &settle).is_some());
    shim.clear_log();
    settle_once(&shim, &fx.ws, &settle);
    settle_once(&shim, &fx.ws, &settle);
    assert_eq!(shim.log(), ["fsyncdir local EIO", "fsyncdir local EIO"], "only the fsync of local/");
    assert!(settle.take_outcomes().is_empty());
    shim.heal();
    settle_once(&shim, &fx.ws, &settle);
    assert_eq!(settle.take_outcomes().iter().map(|o| o.outcome).collect::<Vec<_>>(), ["kept"]);
    assert!(busy(&fx.ws, &settle).is_none());
    assert_eq!(snap(&fx.ws), confirmed);
    assert!(no_restore(&shim.log()));

    // A power loss instead: the keep record reappears and is settled at start without asking.
    let fx = fixture();
    kept(&fx);
    let confirmed = snap(&fx.ws);
    let shown = inspect(&fx.ws).unwrap().unwrap();
    let shim = Shim::with(&fx.ws, &[fail_after("unlink local/ratify.keep.json", "fsyncdir", "local", usize::MAX)]);
    assert_eq!(resolve(&shim, &fx.ws, &Settle::default(), &shown.digest, Choice::Keep).unwrap(), Resolved::KeptFinishing);
    shim.power_loss();
    assert!(present(&fx.ws.join(KEEP_RECORD)) && !present(&fx.ws.join(COMMIT_JOURNAL)));
    let (fresh, settle) = (Shim::new(&fx.ws), Settle::default());
    recover_at_start(&fresh, &fx.ws, &settle).unwrap();
    assert_eq!(settle.take_outcomes().iter().map(|o| o.outcome).collect::<Vec<_>>(), ["kept"]);
    assert!(no_restore(&fresh.log()) && no_journal(&fx.ws) && busy(&fx.ws, &settle).is_none());
    assert_eq!(snap(&fx.ws), confirmed);
}

#[test]
fn spec_138b_ac_45_a_relink_journal_or_a_kept_journal_fences_app_writes() {
    let fx = fixture();
    let settle = Settle::default();
    assert!(busy(&fx.ws, &settle).is_none());
    std::fs::write(fx.ws.join(RELINK_JOURNAL), "{}").unwrap();
    assert!(busy(&fx.ws, &settle).is_some_and(|w| w.contains("relink.journal.json")));
    std::fs::remove_file(fx.ws.join(RELINK_JOURNAL)).unwrap();
    for name in [COMMIT_JOURNAL, KEEP_RECORD] {
        std::os::unix::fs::symlink("/nonexistent", fx.ws.join(name)).unwrap();
        assert!(busy(&fx.ws, &settle).is_some_and(|w| w.contains(name.rsplit('/').next().unwrap())), "{name}: any entry counts, a dangling link too");
        std::fs::remove_file(fx.ws.join(name)).unwrap();
    }
}

// ---- red-team #1297 round 2 ----

/// Red-team #1297 P1-2: the journal's unlink fails (so the commit point is never reached) and then the first restore fails. The reply is not
/// `applied`, so a restart must not settle the change as applied even though every target is still "after": the rollback's intent was
/// recorded before the first restore, and start-up recovery honours it.
#[test]
fn spec_138b_ac_45_rt_p1_2_a_failed_rollback_never_restarts_as_applied() {
    let fx = fixture();
    let before = snap(&fx.ws);
    let faults = [fail_once("unlink", "local/ratify.commit.json"), Fault { nth: 1, ..fail_once("create", "local/~tmp") }];
    let (shim, settle) = (Shim::with(&fx.ws, &faults), Settle::default());
    let out = run(&fx, &shim, &settle);
    assert!(matches!(out, Err(Failed::RollbackFailed(_)) | Err(Failed::Indeterminate(_))), "{out:?}");
    assert_eq!(snap(&fx.ws), after(&fx.ws), "every target is still after: the restore failed at the first file");
    let fresh = Settle::default();
    recover_at_start(&Real, &fx.ws, &fresh).unwrap();
    assert_eq!(snap(&fx.ws), before, "the restart finishes the rollback");
    assert_eq!(fresh.take_outcomes().iter().map(|o| (o.event, o.outcome)).collect::<Vec<_>>(), [("ratify.recovered", "not_applied")]);
    assert!(no_journal(&fx.ws));
}

/// Red-team #1297 P1-3: an indeterminate commit whose record is visible again. Whoever settles it first, `delphi doctor --fix` (start-up
/// recovery in its own process) or the daemon's retry, the outcome is the same.
#[test]
fn spec_138b_ac_45_rt_p1_3_doctor_before_the_first_retry_decides_as_the_daemon_does() {
    let settled = |doctor_first: bool| {
        let fx = fixture();
        let (shim, settle) = indeterminate(&fx, "fsyncdir");
        shim.heal();
        let doctor = Settle::default();
        if doctor_first {
            recover_at_start(&Real, &fx.ws, &doctor).unwrap();
        }
        settle_once(&shim, &fx.ws, &settle);
        let outs: Vec<&str> = doctor.take_outcomes().into_iter().chain(settle.take_outcomes()).map(|o| o.outcome).collect();
        (snap(&fx.ws), outs, busy(&fx.ws, &settle).is_none())
    };
    let (daemon_files, daemon_outs, daemon_free) = settled(false);
    let (doctor_files, doctor_outs, doctor_free) = settled(true);
    assert_eq!(doctor_files, daemon_files, "the same files whoever settles first");
    assert!(daemon_outs.iter().all(|o| *o == "not_applied") && doctor_outs.iter().all(|o| *o == "not_applied"), "daemon {daemon_outs:?}, doctor {doctor_outs:?}");
    assert!(daemon_free && doctor_free);
}

/// Red-team #1297 P1-4: the keep record is published but its fsync fails, and withdrawing it fails too. The remedy must not say "nothing was
/// changed" when the daemon's next tick will act on that record; and the retry makes the record durable before it removes the journal.
#[test]
fn spec_138b_ac_45_rt_p1_4_a_keep_whose_withdrawal_failed_is_not_nothing_changed() {
    let fx = fixture();
    kept(&fx);
    let shown = inspect(&fx.ws).unwrap().unwrap();
    let shim = Shim::with(&fx.ws, &[fsync_local(0, 1), fail("unlink", "local/ratify.keep.json")]);
    let r = resolve(&shim, &fx.ws, &Settle::default(), &shown.digest, Choice::Keep).unwrap();
    assert!(present(&fx.ws.join(KEEP_RECORD)), "the withdrawal failed: the record is still there");
    let tick = Shim::new(&fx.ws);
    settle_once(&tick, &fx.ws, &Settle::default());
    let log = tick.log();
    if let Some(gone) = log.iter().position(|l| l == "unlink local/ratify.commit.json") {
        assert!(log[..gone].iter().any(|l| l == "fsyncdir local"), "the keep record is made durable before the journal goes: {log:#?}");
    }
    assert!(r != Resolved::NotDurable || present(&fx.ws.join(COMMIT_JOURNAL)), "\"nothing was changed\" ({r:?}), yet the next tick removed the journal");
}

/// The audit of AC-45: each writer of `config.toml` or of the ratified copy takes both registry locks before the ratify lock, and is refused
/// while `ratify.commit.json` exists, leaving every byte as it was. The order is shown by holding the ratify lock: the writer, blocked on it,
/// already holds the registry locks.
mod audit {
    use super::*;
    use std::time::Duration;

    fn ratify_lock(ws: &Path) -> std::fs::File {
        let p = ws.join("locks/ratify.lock");
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        let f = std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(p).unwrap();
        use std::os::fd::AsRawFd;
        assert_eq!(unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX) }, 0);
        f
    }

    /// `writer` blocks on the held ratify lock while holding the registry locks; released, it runs.
    pub(super) fn registry_then_ratify(ws: &Path, writer: impl FnOnce() + Send + 'static) {
        let held = ratify_lock(ws);
        let t = std::thread::spawn(writer);
        let start = std::time::Instant::now();
        loop {
            if registry_lock::lock_registries_within(ws, Duration::from_millis(20)).is_err() {
                break;
            }
            assert!(start.elapsed() < Duration::from_secs(10), "the writer never took the registry locks");
            std::thread::sleep(Duration::from_millis(20));
        }
        drop(held);
        t.join().unwrap();
    }

    /// With a commit journal in place, `writer` is refused and nothing changes.
    pub(super) fn honours_the_journal(ws: &Path, writer: impl FnOnce() -> Result<(), String>) {
        std::fs::write(ws.join(COMMIT_JOURNAL), "{}").unwrap();
        let before = snap(ws);
        let e = writer().expect_err("refused while ratify.commit.json exists");
        assert!(e.contains("ratify.commit.json"), "{e}");
        assert_eq!(snap(ws), before);
        std::fs::remove_file(ws.join(COMMIT_JOURNAL)).unwrap();
    }

    fn pending_config(ws: &Path) -> String {
        std::fs::write(ws.join("config.toml"), NEW).unwrap();
        hash(access_blocks(NEW).as_bytes())
    }

    #[test]
    fn spec_138b_ac_45_audit_delphi_ratify_and_update_ratify_apply() {
        let fx = fixture();
        let pin = pending_config(&fx.ws);
        let id = format!("ws:{}", ratify::CONFIG_KEY);
        let (ws, p, i) = (fx.ws.clone(), pin.clone(), id.clone());
        honours_the_journal(&fx.ws, || ratify::apply(&ws, &ws, &i, &p).map(|_| ()).map_err(|e| e.to_string()));
        let (ws, p, i) = (fx.ws.clone(), pin.clone(), id.clone());
        registry_then_ratify(&fx.ws, move || {
            ratify::apply(&ws, &ws, &i, &p).unwrap();
        });
        assert_eq!(std::fs::read(fx.ws.join(TARGETS[1])).unwrap(), access_blocks(NEW).as_bytes());
    }

    #[test]
    fn spec_138b_ac_45_audit_delphi_bridge_setup_apply_held() {
        let fx = fixture();
        let pin = pending_config(&fx.ws);
        let id = format!("ws:{}", ratify::CONFIG_KEY);
        let (ws, p, i) = (fx.ws.clone(), pin.clone(), id.clone());
        honours_the_journal(&fx.ws, || {
            let held = registry_lock::lock_registries(&ws)?;
            ratify::apply_held(&held, &ws, &ws, &i, &p).map(|_| ()).map_err(|e| e.to_string())
        });
        let (ws, p, i) = (fx.ws.clone(), pin, id);
        registry_then_ratify(&fx.ws, move || {
            let held = registry_lock::lock_registries(&ws).unwrap();
            ratify::apply_held(&held, &ws, &ws, &i, &p).unwrap();
        });
    }

    #[test]
    fn spec_138b_ac_45_audit_connectors_map_add_connector() {
        let fx = fixture();
        let entry: toml::value::Table = toml::from_str("command = \"x\"").unwrap();
        let (ws, e) = (fx.ws.clone(), entry.clone());
        honours_the_journal(&fx.ws, || ratify::add_connector(&ws, "c1", &e));
        let ws = fx.ws.clone();
        registry_then_ratify(&fx.ws, move || ratify::add_connector(&ws, "c1", &entry).unwrap());
    }

    #[test]
    fn spec_138b_ac_45_audit_mcp_hook_switch_and_update_config_writers() {
        let fx = fixture();
        let ws = fx.ws.clone();
        honours_the_journal(&fx.ws, || crate::host_rpc::set_enabled(&ws, false));
        honours_the_journal(&fx.ws, || crate::host_hooks::set_switch(&ws, false));
        honours_the_journal(&fx.ws, || registry_lock::update_config(&ws, |t| Ok(format!("{t}\n# x\n"))));
        honours_the_journal(&fx.ws, || registry_lock::write_config(&ws.join("config.toml"), "x = 1\n"));
        // They write config.toml alone, under the registry locks (no ratify lock): a held registry lock makes them wait, then fail.
        let held = registry_lock::lock_registries(&fx.ws).unwrap();
        let ws2 = fx.ws.clone();
        let t = std::thread::spawn(move || {
            let start = std::time::Instant::now();
            let r = crate::host_hooks::set_switch(&ws2, false);
            (r, start.elapsed())
        });
        std::thread::sleep(Duration::from_millis(300));
        assert!(!t.is_finished(), "set_switch waits for the registry locks");
        drop(held);
        let (r, _) = t.join().unwrap();
        r.unwrap();
    }

    #[test]
    fn spec_138b_ac_45_audit_edit_pinned_in_the_workspace() {
        let fx = fixture();
        let ws = fx.ws.clone();
        std::fs::create_dir_all(fx.ws.join("team")).unwrap();
        honours_the_journal(&fx.ws, || ratify::edit_pinned(&ws, &ws, ratify::Scope::Workspace, "heuristics.md", |_| Ok("x\n".into())).map(|_| ()).map_err(|e| e.to_string()));
    }

    /// The grep fence: `write_config_in_commit` is called from the one writer alone, and nothing outside the exempt scratch writers
    /// writes a workspace's `config.toml` but `registry_lock`.
    #[test]
    fn spec_138b_ac_45_only_the_one_writer_writes_config_toml_in_a_commit() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut hits = Vec::new();
        for dir in ["crates", "app/src-tauri/src"] {
            for e in walkdir::WalkDir::new(root.join(dir)).into_iter().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "rs")) {
                let rel = e.path().strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
                if rel.contains("/target/") || rel.ends_with("ratify_commit/tests.rs") {
                    continue;
                }
                let text = std::fs::read_to_string(e.path()).unwrap_or_default();
                for (n, line) in text.lines().enumerate() {
                    let l = line.trim_start();
                    if l.starts_with("//") {
                        continue;
                    }
                    if l.contains("write_config_in_commit(") && !rel.ends_with("ratify_commit.rs") && !rel.ends_with("registry_lock.rs") {
                        hits.push(format!("{rel}:{}: {l}", n + 1));
                    }
                    if l.contains("config.toml.tmp") {
                        hits.push(format!("{rel}:{}: {l}", n + 1));
                    }
                }
            }
        }
        assert!(hits.is_empty(), "{hits:#?}");
    }
}

// ---- red-team #1297 round 3, erratum 138b-A9-E4 (§20.17) and #1298 rounds 2 to 4: the bound apply ----

fn bind_to() -> BindTo {
    BindTo { request: "r-1".into(), mission: "m-1".into(), record: serde_json::json!({"name": "app", "request": "r-1", "method": "app.ratify_apply", "ids": {}, "state": "running"}) }
}

fn run_bound(fx: &Fx, shim: &Shim, settle: &Settle) -> Result<(), Failed> {
    let c = changes(&fx.ws);
    commit(shim, &fx.ws, settle, &keys(), &c, Some(&bind_to()))
}

fn binding(ws: &Path) -> Bound {
    let all = Bound::load(ws).unwrap();
    assert_eq!(all.len(), 1, "{all:?}");
    all.into_iter().next().unwrap()
}

/// A bound apply whose commit point's fsync (the first fsync of `local/` after the journal's unlink, AC-45) keeps failing: the reply is
/// indeterminate, its fence is raised, its binding has durably decided `forward`, and every target is "after".
fn bound_indeterminate(fx: &Fx) -> (Shim, Settle) {
    let (shim, settle) = (Shim::with(&fx.ws, &[commit_fsync(usize::MAX)]), Settle::default());
    let out = run_bound(fx, &shim, &settle);
    assert!(matches!(out, Err(Failed::Indeterminate(_))), "{out:?}");
    assert_eq!(settle.phase(), Some(Phase::CommitUnsynced));
    assert_eq!(binding(&fx.ws).state, FORWARD);
    assert_eq!(snap(&fx.ws), after(&fx.ws));
    (shim, settle)
}

/// AC-45 at its exact fault position, for a bound apply (#1298 round 2 item 6, round 4 item 1: E4 overrides §20.5 here): the binding then
/// the journal record `forward` before the unlink; the fsync after the unlink fails; the reply is indeterminate, never a refusal, and
/// nothing is rolled back. Healed, the retry finishes forward once; after a power loss instead, start-up recovery finishes forward too.
#[test]
fn spec_138b_ac_45_rt_r3_a_bound_commit_point_fsync_failure_retries_forward_only() {
    let fx = fixture();
    let (shim, settle) = bound_indeterminate(&fx);
    let log = shim.log();
    let unlink = pos(&log, "unlink local/ratify.commit.json");
    assert_eq!(log[unlink + 1], "fsyncdir local EIO", "{log:#?}");
    let forward = log.iter().rposition(|l| l == "rename local/ratify.commit.json.tmp local/ratify.commit.json").unwrap();
    let bound = log.iter().rposition(|l| l == "rename local/~tmp local/ratify.bindings.json").unwrap();
    assert!(bound < forward && forward < unlink, "the binding, then the journal, record forward before the unlink: {log:#?}");
    assert!(no_restore(&log[unlink..]), "nothing is rolled back: {log:#?}");
    assert_eq!(log.iter().filter(|l| l.starts_with("note ")).map(String::as_str).collect::<Vec<_>>(), ["note fence commit_unsynced", "note reply indeterminate"]);
    assert!(busy(&fx.ws, &settle).is_some());
    // Still failing: nothing settles, nothing is restored.
    settle_once(&shim, &fx.ws, &settle);
    assert!(settle.take_outcomes().is_empty() && busy(&fx.ws, &settle).is_some());
    shim.heal();
    settle_once(&shim, &fx.ws, &settle);
    assert_eq!(settle.take_outcomes().iter().map(|o| (o.event, o.outcome)).collect::<Vec<_>>(), [("ratify.resolved", "applied")]);
    assert_eq!(snap(&fx.ws), after(&fx.ws));
    assert!(busy(&fx.ws, &settle).is_none() && no_journal(&fx.ws));
    assert!(receipt(&fx.ws, &binding(&fx.ws).journal_id).is_some_and(|r| r.is_final()));
    settle_once(&shim, &fx.ws, &settle);
    assert!(settle.take_outcomes().is_empty(), "exactly one");

    // A power loss instead of the heal: the journal is back with its forward intent, and the start finishes it forward.
    let fx = fixture();
    let (shim, _) = bound_indeterminate(&fx);
    shim.power_loss();
    assert!(present(&fx.ws.join(COMMIT_JOURNAL)), "the unlink was never durable");
    let (fresh, settle) = (Shim::new(&fx.ws), Settle::default());
    recover_at_start(&fresh, &fx.ws, &settle).unwrap();
    assert!(no_restore(&fresh.log()), "{:#?}", fresh.log());
    assert_eq!(settle.take_outcomes().iter().map(|o| o.outcome).collect::<Vec<_>>(), ["applied"]);
    assert_eq!(snap(&fx.ws), after(&fx.ws));
    assert!(no_journal(&fx.ws) && busy(&fx.ws, &settle).is_none());
}

/// AC-55 (#1298 round 4 item 2): a durably committed change whose files are then reverted by another writer is the operator's, never
/// `not_applied` inferred from the bytes.
#[test]
fn spec_138b_ac_55_a_durable_forward_then_reverted_files_is_operator_only() {
    let fx = fixture();
    let before = snap(&fx.ws);
    let (shim, settle) = bound_indeterminate(&fx);
    for (rel, b) in TARGETS.iter().zip(&before) {
        std::fs::write(fx.ws.join(rel), b.as_ref().unwrap()).unwrap();
    }
    shim.heal();
    settle_once(&shim, &fx.ws, &settle);
    assert!(settle.take_outcomes().is_empty(), "no outcome is inferred from the bytes");
    let fresh = Settle::default();
    recover_at_start(&Real, &fx.ws, &fresh).unwrap();
    assert!(fresh.take_outcomes().is_empty());
    assert!(matches!(snapshot(&fx.ws, &fresh), Snapshot::Operator(_)), "{:?}", snapshot(&fx.ws, &fresh));
    assert!(busy(&fx.ws, &fresh).is_some(), "the next writer is not admitted");
    let (at, problem) = doctor_problem(&fx.ws).unwrap();
    assert!(at == BINDINGS && problem.contains("decided forward"), "{problem}");
    assert_eq!(snap(&fx.ws), before, "nothing was written");
}

/// AC-55 (#1298 round 4 item 2): a crash before the journal is published leaves an `open` binding; an edit that happens to produce the
/// "after" bytes does not make it applied: it is `not_applied`, the edit is reported as another writer's, and the start is not blocked.
#[test]
fn spec_138b_ac_55_a_crash_before_publish_then_an_after_edit_is_not_applied_and_reported() {
    let fx = fixture();
    let shim = Shim::with(&fx.ws, &[kill_at("create", "local/ratify.commit.json.tmp")]);
    let out = run_bound(&fx, &shim, &Settle::default());
    assert!(out.is_err(), "{out:?}");
    assert_eq!(binding(&fx.ws).state, OPEN);
    assert!(!present(&fx.ws.join(COMMIT_JOURNAL)));
    let want = after(&fx.ws);
    for (rel, b) in TARGETS.iter().zip(&want) {
        std::fs::write(fx.ws.join(rel), b.as_ref().unwrap()).unwrap();
    }
    let settle = Settle::default();
    recover_at_start(&Real, &fx.ws, &settle).unwrap();
    assert_eq!(settle.take_outcomes().iter().map(|o| (o.event, o.outcome)).collect::<Vec<_>>(), [("ratify.resolved", "not_applied")]);
    assert_eq!(snap(&fx.ws), want, "nothing restored");
    let (at, problem) = doctor_problem(&fx.ws).unwrap();
    assert!(at == BINDINGS && problem.contains("another writer"), "{problem}");
    assert_eq!(snapshot(&fx.ws, &settle), Snapshot::Committed, "the doctor problem does not block the start");
    assert!(busy(&fx.ws, &settle).is_none());
}

/// #1298 round 3 item 1 and round 4 item 3: a decision whose finalization fails with no journal left (the receipt store's fsync) blocks
/// both an activation and the next writer until its cleanup is durable.
#[test]
fn spec_138b_ac_55_a_failed_finalization_with_no_journal_blocks_activation_and_writes() {
    let fx = fixture();
    let (shim, settle) = bound_indeterminate(&fx);
    shim.heal();
    let shim = Shim::with(&fx.ws, &[fail_after("rename local/~tmp local/ratify.outcomes.json", "fsyncdir", "local", usize::MAX)]);
    settle_once(&shim, &fx.ws, &settle);
    assert!(settle.take_outcomes().is_empty(), "{:#?}", shim.log());
    assert!(!matches!(snapshot(&fx.ws, &settle), Snapshot::Committed), "no activation");
    assert!(busy(&fx.ws, &settle).is_some(), "no write");
    assert!(registry_lock::commit_pending(&fx.ws).is_some(), "another process's writer is refused too");
    let fresh = Settle::default();
    assert!(!matches!(snapshot(&fx.ws, &fresh), Snapshot::Committed), "nor after a restart");
    shim.heal();
    settle_once(&shim, &fx.ws, &settle);
    assert_eq!(settle.take_outcomes().iter().map(|o| o.outcome).collect::<Vec<_>>(), ["applied"]);
    assert_eq!(snapshot(&fx.ws, &settle), Snapshot::Committed);
    assert!(busy(&fx.ws, &settle).is_none());
}

/// #1298 round 4 item 4: the `RatifyJournal` keep with the journal present and its cleanup's fsync faulted is never final: its receipt
/// stays `decided` and the fence stays until the cleanup is durable; then it is final once.
#[test]
fn spec_138b_ac_54_the_remedys_keep_with_its_cleanup_fsync_faulted_is_not_final() {
    let fx = fixture();
    kept(&fx);
    let shown = inspect(&fx.ws).unwrap().unwrap();
    let id = Journal::read(&fx.ws).unwrap().unwrap().0.id;
    let shim = Shim::with(&fx.ws, &[fail_after("unlink local/ratify.keep.json", "fsyncdir", "local", usize::MAX)]);
    let settle = Settle::default();
    assert_eq!(resolve(&shim, &fx.ws, &settle, &shown.digest, Choice::Keep).unwrap(), Resolved::KeptFinishing);
    assert!(receipt(&fx.ws, &id).is_some_and(|r| !r.is_final()), "decided, not final");
    assert!(settle.take_outcomes().is_empty());
    assert!(busy(&fx.ws, &settle).is_some() && !matches!(snapshot(&fx.ws, &settle), Snapshot::Committed));
    shim.heal();
    settle_once(&shim, &fx.ws, &settle);
    assert_eq!(settle.take_outcomes().iter().map(|o| o.outcome).collect::<Vec<_>>(), ["kept"]);
    assert!(receipt(&fx.ws, &id).is_some_and(|r| r.is_final()));
    assert!(busy(&fx.ws, &settle).is_none());
}

/// #1298 round 4 item 5: a target the change leaves as it is (before and after one digest) is neutral only while it still matches; changed
/// by another writer meanwhile, it is "other", and the change is the operator's.
#[test]
fn spec_138b_ac_55_a_neutral_target_that_changed_is_other() {
    let fx = fixture();
    // The lock and the ratified copy change; config.toml is left as it is: a neutral target.
    let c: Vec<(&str, Option<Vec<u8>>)> = changes(&fx.ws).into_iter().map(|(r, b)| if r == "config.toml" { (r, std::fs::read(fx.ws.join(r)).ok()) } else { (r, b) }).collect();
    let (shim, settle) = (Shim::with(&fx.ws, &[commit_fsync(usize::MAX)]), Settle::default());
    assert!(matches!(commit(&shim, &fx.ws, &settle, &keys(), &c, Some(&bind_to())), Err(Failed::Indeterminate(_))));
    let b = binding(&fx.ws);
    assert!(b.files.iter().any(|(p, x, y)| p == "config.toml" && x == y), "the neutral target is bound: {b:?}");
    std::fs::write(fx.ws.join("config.toml"), "# another writer\n").unwrap();
    shim.heal();
    settle_once(&shim, &fx.ws, &settle);
    assert!(settle.take_outcomes().is_empty(), "never applied over another writer's change");
    assert!(matches!(snapshot(&fx.ws, &settle), Snapshot::Operator(_)), "{:?}", snapshot(&fx.ws, &settle));
}

/// Red-team #1297 round 3 P2-1 (§20.17.3): one terminal outcome per journal. A start-up rollback whose last fsync fails emits nothing; the
/// next start finishes it with the same outcome, once; a third start emits nothing.
#[test]
fn spec_138b_ac_55_one_terminal_outcome_per_journal_across_restarts() {
    let fx = fixture();
    let before = snap(&fx.ws);
    // A journal left visible with every target "after" and the rollback intent.
    let (shim, _) = indeterminate(&fx, "fsyncdir");
    shim.heal();
    let first = Shim::with(&fx.ws, &[commit_fsync(usize::MAX)]);
    let s1 = Settle::default();
    recover_at_start(&first, &fx.ws, &s1).unwrap();
    assert!(s1.take_outcomes().is_empty(), "an unsynced start-up rollback emits nothing: {:#?}", first.log());
    let s2 = Settle::default();
    recover_at_start(&Real, &fx.ws, &s2).unwrap();
    let o = s2.take_outcomes();
    assert_eq!(o.len(), 1, "{o:?}");
    assert_eq!(o[0].outcome, "not_applied");
    assert_eq!(stored_outcomes(&fx.ws).len(), 1, "one in the outbox");
    let s3 = Settle::default();
    recover_at_start(&Real, &fx.ws, &s3).unwrap();
    assert!(s3.take_outcomes().is_empty(), "exactly one");
    assert_eq!(stored_outcomes(&fx.ws).len(), 1);
    assert_eq!(snap(&fx.ws), before);
}

/// Red-team #1297 round 3 P1-C (§20.17.1 item 3): a decision marked visible but not confirmed durable is fsynced again, journal then
/// `local/`, before the first restore, by a process that did not mark it; then a power loss keeps what was done.
#[test]
fn spec_138b_ac_52_a_visible_unconfirmed_mark_is_fsynced_before_the_first_restore() {
    let fx = fixture();
    let before = snap(&fx.ws);
    let (shim, _) = indeterminate(&fx, "fsyncdir");
    shim.heal();
    // The restart: a fresh process, which did not mark it.
    let fresh = Shim::new(&fx.ws);
    recover_at_start(&fresh, &fx.ws, &Settle::default()).unwrap();
    let log = fresh.log();
    let first_restore = log.iter().position(|l| l.starts_with("rename ") && !l.contains("ratify.")).unwrap();
    let (f, d) = (pos(&log, "fsync local/ratify.commit.json"), pos(&log, "fsyncdir local"));
    assert!(f < d && d < first_restore, "{log:#?}");
    fresh.power_loss();
    assert_eq!(snap(&fx.ws), before);
    assert!(no_journal(&fx.ws));
}

/// §20.17.3 item 1: a journal's id is 128 random bits, 32 hex digits, never derived from the change.
#[test]
fn spec_138b_ac_55_the_journal_id_is_random() {
    let ids: Vec<String> = (0..2)
        .map(|_| {
            let fx = fixture();
            let (shim, _) = bound_indeterminate(&fx);
            drop(shim);
            binding(&fx.ws).journal_id
        })
        .collect();
    for id in &ids {
        assert!(id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()), "{id}");
    }
    assert_ne!(ids[0], ids[1], "the same change twice has two ids");
}

/// #1298 round 3 item 3 and round 4 item 3: an `other` target blocks every automatic action, whatever the intent: a journal marked
/// `rollback` restores nothing when one of its targets is another writer's.
#[test]
fn spec_138b_ac_53_other_blocks_a_rollback_intent_too() {
    let fx = fixture();
    let (shim, settle) = indeterminate(&fx, "fsyncdir");
    assert_eq!(Journal::read(&fx.ws).unwrap().unwrap().0.intent.as_deref(), Some(ROLLBACK));
    std::fs::write(fx.ws.join("config.toml"), "# another writer\n").unwrap();
    let now = snap(&fx.ws);
    shim.heal();
    shim.clear_log();
    settle_once(&shim, &fx.ws, &settle);
    assert!(no_restore(&shim.log()), "{:#?}", shim.log());
    assert!(settle.take_outcomes().is_empty());
    assert_eq!(snap(&fx.ws), now);
    assert!(matches!(snapshot(&fx.ws, &settle), Snapshot::Operator(_)));
}

/// The home a start gate locks under, for a fixture's workspace (`<home>/workspaces/w`).
fn home(fx: &Fx) -> PathBuf {
    fx.ws.parent().unwrap().parent().unwrap().to_path_buf()
}

/// Red-team #1297 round 3 P1-A (§20.17.5 item 3, #1298 round 2 item 3): a start whose recovery cannot finish a durably forward change (its
/// journal's unlink fails at start) builds nothing: no snapshot, so no policy and no setting read only at start; the forward decision
/// survives the failed cleanup, so nothing is rolled back; once the cleanup succeeds, the start is built from the committed "after".
#[test]
fn spec_138b_ac_57_rt_r3_p1_a_a_start_whose_recovery_cannot_settle_builds_nothing() {
    let fx = fixture();
    let (shim, _) = bound_indeterminate(&fx);
    shim.power_loss();
    assert!(present(&fx.ws.join(COMMIT_JOURNAL)));
    let start = Shim::with(&fx.ws, &[fail("unlink", "local/ratify.commit.json")]);
    let settle = Settle::default();
    let began = std::time::Instant::now();
    let out = crate::boot::start_gate_within(&home(&fx), &fx.ws, &settle, &start, std::time::Duration::from_millis(300));
    let err = out.err().expect("no snapshot while the change is unsettled");
    assert!(err.contains("doctor --fix"), "{err}");
    assert!(began.elapsed() < std::time::Duration::from_secs(3), "one deadline bounds it");
    assert!(no_restore(&start.log()), "the forward decision is kept: {:#?}", start.log());
    assert_eq!(Journal::read(&fx.ws).unwrap().unwrap().0.intent.as_deref(), Some(FORWARD));
    assert_eq!(snap(&fx.ws), after(&fx.ws));
    // The next start, the cleanup now working: built from the committed "after", once.
    start.heal();
    let snapshot = crate::boot::start_gate_within(&home(&fx), &fx.ws, &settle, &start, std::time::Duration::from_millis(300)).unwrap();
    assert!(snapshot.text.contains("env:K2"), "{}", snapshot.text);
    assert_eq!(settle.take_outcomes().iter().map(|o| o.outcome).collect::<Vec<_>>(), ["applied"]);
    assert!(no_restore(&start.log()));
}

/// AC-57 (OD-A9-13 a, §20.17.5 item 3): a start whose recovery leaves a change only the operator can settle (a target another writer
/// changed) refuses at once, before any policy is built, and names `delphi doctor --fix`; nothing is written.
#[test]
fn spec_138b_ac_57_a_start_refuses_at_once_while_the_operator_must_settle() {
    let fx = fixture();
    let (shim, _) = indeterminate(&fx, "fsyncdir");
    shim.heal();
    std::fs::write(fx.ws.join("config.toml"), "# another writer\n").unwrap();
    let now = snap(&fx.ws);
    let start = Shim::new(&fx.ws);
    let began = std::time::Instant::now();
    let err = crate::boot::start_gate_within(&home(&fx), &fx.ws, &Settle::default(), &start, std::time::Duration::from_secs(5)).err().expect("refused");
    assert!(began.elapsed() < std::time::Duration::from_secs(2), "at once, not at the deadline");
    assert!(err.contains("doctor --fix"), "{err}");
    assert!(no_restore(&start.log()), "{:#?}", start.log());
    assert_eq!(snap(&fx.ws), now);
}

/// #1298 round 2 item 3: the start gate's one deadline bounds its lock waits too: the writer locks held by another writer end the start
/// with its reason, within the limit, rather than at the launcher's timeout.
#[test]
fn spec_138b_ac_57_the_start_gate_lock_wait_is_inside_its_one_deadline() {
    let fx = fixture();
    let held = registry_lock::lock_registries(&fx.ws).unwrap();
    let limit = std::time::Duration::from_millis(300);
    let began = std::time::Instant::now();
    let err = std::thread::scope(|s| s.spawn(|| crate::boot::start_gate_within(&home(&fx), &fx.ws, &Settle::default(), &Real, limit).err()).join().unwrap()).expect("refused");
    assert!(began.elapsed() < limit + std::time::Duration::from_secs(1), "{:?}", began.elapsed());
    assert!(err.contains("writer locks"), "{err}");
    drop(held);
    assert!(crate::boot::start_gate_within(&home(&fx), &fx.ws, &Settle::default(), &Real, limit).is_ok());
}

/// §20.17.5 item 2: every reload of a running daemon goes through the committed-snapshot gate. The unchecked load is called from
/// `boot.rs`'s gate alone; a new caller anywhere else fails this fence.
#[test]
fn spec_138b_ac_57_the_unchecked_reload_has_one_caller() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut stack = vec![src];
    let mut hits = Vec::new();
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") {
                let text = std::fs::read_to_string(&p).unwrap();
                for (n, line) in text.lines().enumerate() {
                    if line.contains("reload_unchecked(") && !line.trim_start().starts_with("//") && !line.contains("contains(\"reload_unchecked(\")") {
                        hits.push(format!("{}:{}", p.file_name().unwrap().to_string_lossy(), n + 1));
                    }
                }
            }
        }
    }
    assert!(hits.iter().all(|h| h.starts_with("boot.rs:")), "{hits:?}");
    assert_eq!(hits.len(), 3, "the definition and the two calls inside the committed-snapshot gate: {hits:?}");
}

/// AC-55 "never served", as a source fence (#1298 round 3: both files): the outbox and the binding record are read by this module alone,
/// and by the daemon's event delivery, so no `app.*` method or bridge frame names them. A partial check: it does not prove that no generic file read can reach `local/`.
#[test]
fn spec_138b_ac_55_the_outbox_and_the_bindings_are_read_by_this_module_alone() {
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut stack = vec![src];
    let mut hits = Vec::new();
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("ratify_commit.rs") && !p.ends_with("ratify_commit/tests.rs") {
                let text = std::fs::read_to_string(&p).unwrap();
                for (n, line) in text.lines().enumerate() {
                    let code = line.trim_start();
                    // The daemon's own delivery (`Service::emit_ratify_outcomes`) reads the outbox to append its events: the one reader allowed.
                    let delivery = p.ends_with("service.rs") && code.contains("rc::stored_outcomes(&ws)");
                    if !delivery && !code.starts_with("//") && ["::OUTCOMES", "::BINDINGS", "ratify.outcomes", "ratify.bindings", "Bound::load", "stored_outcomes("].iter().any(|w| code.contains(w)) {
                        hits.push(format!("{}:{}", p.display(), n + 1));
                    }
                }
            }
        }
    }
    assert!(hits.is_empty(), "{hits:?}");
}

/// Review of round 3 (fail closed): a bound apply killed after its first data write leaves an `open` binding and a journal with no intent;
/// that journal then unreadable, no recovery settles the binding from the store (it would say `not_applied` over "after" bytes), nothing is
/// emitted, and the start stays the operator's.
#[test]
fn spec_138b_ac_55_an_unreadable_journal_settles_no_binding() {
    let fx = fixture();
    let shim = Shim::with(&fx.ws, &[kill_at("create", "local/ratified/~tmp")]);
    assert!(run_bound(&fx, &shim, &Settle::default()).is_err());
    assert_eq!(binding(&fx.ws).state, OPEN);
    assert!(present(&fx.ws.join(COMMIT_JOURNAL)));
    std::fs::write(fx.ws.join(COMMIT_JOURNAL), "{not json").unwrap();
    let settle = Settle::default();
    let _ = recover_at_start(&Real, &fx.ws, &settle);
    settle_once(&Real, &fx.ws, &settle);
    assert!(settle.take_outcomes().is_empty() && stored_outcomes(&fx.ws).is_empty(), "nothing emitted");
    assert_eq!(binding(&fx.ws).state, OPEN, "the binding is left open");
    assert!(!matches!(snapshot(&fx.ws, &settle), Snapshot::Committed));
}
