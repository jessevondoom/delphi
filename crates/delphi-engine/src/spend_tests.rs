//! Tests of the session-spend read path (`specs/149` §10.9, part 1 of slice S1): fixture stores only, no network, no model call.

use super::*;
use rusqlite::Connection;
use std::path::PathBuf;

const T0: &str = "2026-12-16T16:37:08.723Z";

fn t0_ms() -> i64 {
    parse_utc_ms(T0).unwrap()
}

/// A WAL store shaped like Copilot's, with the writer kept open so the sidecars stay (as they do beside a live host).
struct Fixture {
    _dir: tempfile::TempDir,
    db: PathBuf,
    w: Option<Connection>,
}

const USAGE_DDL: &str = "CREATE TABLE sessions (id TEXT PRIMARY KEY, cwd TEXT, repository TEXT, summary TEXT, created_at TEXT);
 CREATE TABLE assistant_usage_events (id INTEGER PRIMARY KEY AUTOINCREMENT, session_id TEXT NOT NULL, turn_index INTEGER, agent_id TEXT,
 parent_tool_call_id TEXT, model TEXT NOT NULL, input_tokens INTEGER, output_tokens INTEGER, cache_read_tokens INTEGER,
 cache_write_tokens INTEGER, reasoning_tokens INTEGER, total_nano_aiu INTEGER, request_multiplier REAL, initiator TEXT, api_endpoint TEXT,
 token_details_json TEXT, created_at TEXT DEFAULT (datetime('now')), event_id TEXT);";

fn fixture_with(ddl: &str) -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("session-store.db");
    let w = Connection::open(&db).unwrap();
    w.pragma_update(None, "journal_mode", "WAL").unwrap();
    w.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
    w.execute_batch(ddl).unwrap();
    Fixture { _dir: dir, db, w: Some(w) }
}

fn fixture() -> Fixture {
    fixture_with(USAGE_DDL)
}

impl Fixture {
    /// The same store with no writer: its three files copied as they are, in a new folder. A reader in the same process as a live
    /// writer shares the writer's read-write `-shm` mapping and writes read-marks into it, which the host's own process boundary
    /// prevents in production; so the byte-identity tests (AC-S8, AC-S23) read a cold copy.
    fn cold(self) -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("session-store.db");
        for suffix in ["", "-wal", "-shm"] {
            std::fs::copy(sidecar(&self.db, suffix), sidecar(&db, suffix)).unwrap();
        }
        Fixture { _dir: dir, db, w: None }
    }
    #[allow(clippy::too_many_arguments)]
    fn row(&self, sid: &str, agent: Option<&str>, init: &str, model: &str, mult: Option<f64>, nano: Option<i64>, at: &str) {
        self.w
            .as_ref()
            .unwrap()
            .execute(
                "INSERT INTO assistant_usage_events (session_id, agent_id, initiator, model, request_multiplier, total_nano_aiu, input_tokens, output_tokens, \
                 cache_read_tokens, cache_write_tokens, reasoning_tokens, created_at, token_details_json) VALUES (?1,?2,?3,?4,?5,?6,10,20,30,40,5,?7,'bait /etc/passwd')",
                rusqlite::params![sid, agent, init, model, mult, nano, at],
            )
            .unwrap();
    }
    fn read(&self, sid: &str, at_ms: i64) -> Result<SpendView, SpendError> {
        read_copilot_spend(&self.db, sid, None, at_ms, SpendConfig::default())
    }
    fn listing(&self) -> Snap {
        snapshot(self.db.parent().unwrap())
    }
}

fn plus(secs: i64) -> i64 {
    t0_ms() + secs * 1000
}

#[test]
fn sums_per_unit_worker_and_model() {
    // AC-S1
    let f = fixture();
    f.row("s1", None, "user", "m-a", Some(1.0), Some(2_000_000_000), T0);
    f.row("s1", None, "user", "m-a", Some(0.5), Some(1_000_000_000), T0);
    f.row("s1", Some("w1"), "sub-agent", "m-b", Some(1.0), Some(500_000_000), T0);
    f.row("s1", Some("w1"), "agent", "m-b", Some(3.0), Some(500_000_000), T0);
    f.row("other", None, "user", "m-z", Some(9.0), Some(9_000_000_000), T0);
    let v = f.read("s1", plus(10)).unwrap();
    assert_eq!(v.freshness, Freshness::Live);
    assert_eq!(v.units.as_ref().unwrap().rows_total, Some(1.5), "only initiator = user rows are premium requests");
    assert_eq!(v.aic.as_ref().unwrap().rows_total, Some(4.0));
    assert_eq!(v.tokens.unwrap(), Tokens { input: Some(40), output: Some(80), cache_read: Some(120), cache_write: Some(160), reasoning: Some(20) });
    let w = v.by_worker.clone().unwrap();
    let main = w.iter().find(|g| g.key == "main").unwrap();
    let w1 = w.iter().find(|g| g.key == "w1").unwrap();
    assert_eq!((main.units, main.aic, main.calls), (Some(1.5), Some(3.0), 2));
    assert_eq!((w1.units, w1.aic, w1.calls), (Some(0.0), Some(1.0), 2));
    let kinds: Vec<_> = w1.initiators.iter().map(|i| (i.initiator.as_str(), i.multiplier)).collect();
    assert_eq!(kinds, vec![("agent", Some(3.0)), ("sub-agent", Some(1.0))], "non-user multipliers show under their initiator");
    let m = v.by_model.clone().unwrap();
    assert_eq!(m.len(), 2);
    assert_eq!(m.iter().map(|g| g.calls).sum::<u32>(), 4, "the groups sum to the total");
    assert!(!serde_json::to_string(&v).unwrap().contains("m-z"), "another session's rows never appear");
}

#[test]
fn null_is_not_zero() {
    // AC-S2, AC-S14
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), None, T0);
    f.row("s1", None, "user", "m", Some(1.0), Some(1_000_000_000), T0);
    f.row("s1", Some("w"), "user", "m", None, Some(1_000_000_000), T0);
    let v = f.read("s1", plus(1)).unwrap();
    let (u, a) = (v.units.unwrap(), v.aic.unwrap());
    assert_eq!((a.rows_total, a.incomplete_rows), (None, 1));
    assert_eq!((u.rows_total, u.incomplete_rows), (None, 1), "a user row with a NULL multiplier nulls units");
    let w = v.by_worker.unwrap();
    let main = w.iter().find(|g| g.key == "main").unwrap();
    assert_eq!((main.units, main.aic, main.incomplete_rows.aic), (Some(2.0), None, 1), "a complete unit sits beside an incomplete one");
    let none = f.read("nobody", plus(1)).unwrap();
    assert_eq!(none.freshness, Freshness::Missing);
    assert!(none.units.is_none() && none.aic.is_none() && none.tokens.is_none() && none.note.is_some());
}

#[test]
fn null_tokens_are_unknown_not_zero_at_every_level() {
    // AC-S2 (tokens): a NULL count makes that field null in the session, the worker and the model; an observed 0 stays 0.
    let f = fixture();
    f.row("s1", None, "user", "m-a", Some(1.0), Some(1), T0);
    let w = f.w.as_ref().unwrap();
    w.execute(
        "INSERT INTO assistant_usage_events (session_id, agent_id, initiator, model, request_multiplier, total_nano_aiu, input_tokens, output_tokens, \
         cache_read_tokens, cache_write_tokens, reasoning_tokens, created_at) VALUES ('s1','w','user','m-b',1.0,1,NULL,0,NULL,0,0,?1)",
        rusqlite::params![T0],
    )
    .unwrap();
    let v = f.read("s1", plus(1)).unwrap();
    let t = v.tokens.unwrap();
    assert_eq!((t.input, t.cache_read), (None, None), "unknown, never 0");
    assert_eq!((t.output, t.cache_write, t.reasoning), (Some(20), Some(40), Some(5)), "known fields stay known");
    let gaps = v.token_gaps.unwrap();
    assert_eq!((gaps.input, gaps.cache_read, gaps.output), (1, 1, 0));
    let by_w = v.by_worker.unwrap();
    let main = by_w.iter().find(|g| g.key == "main").unwrap();
    let wk = by_w.iter().find(|g| g.key == "w").unwrap();
    assert_eq!(main.tokens.input, Some(10), "a complete group keeps its figure");
    assert_eq!((wk.tokens.input, wk.tokens.output, wk.tokens.reasoning), (None, Some(0), Some(0)), "null is unknown; an observed 0 is 0");
    assert_eq!((wk.incomplete_rows.tokens, wk.incomplete_rows.token_fields.input), (1, 1));
    let by_m = v.by_model.unwrap();
    assert_eq!(by_m.iter().find(|g| g.key == "m-a").unwrap().tokens.input, Some(10));
    assert_eq!(by_m.iter().find(|g| g.key == "m-b").unwrap().tokens.input, None);
    let json = serde_json::to_value(wk).unwrap();
    assert!(json["tokens"]["input"].is_null() && json["tokens"]["output"] == 0);
}

#[test]
fn freshness_of_the_rows() {
    // AC-S4 (rows side): 30 s live, 400 s lagging, 2000 s stale with null figures and a note.
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    let live = f.read("s1", plus(30)).unwrap();
    assert_eq!((live.freshness, live.lag_secs, live.evidence.rows.freshness), (Freshness::Live, Some(30), Freshness::Live));
    assert!(live.evidence.checkpoint.is_none());
    assert_eq!(f.read("s1", plus(400)).unwrap().freshness, Freshness::Lagging);
    let stale = f.read("s1", plus(2000)).unwrap();
    assert_eq!(stale.freshness, Freshness::Stale);
    assert!(stale.units.is_none() && stale.aic.is_none() && stale.by_worker.is_none());
    assert!(stale.note.unwrap().contains("no call since"));
    assert_eq!(stale.as_of.as_deref(), Some(T0));
}

#[test]
fn both_time_forms_parse_and_bad_ones_do_not() {
    // AC-S12, AC-S22(c)
    assert_eq!(parse_utc_ms("2026-12-16 16:37:08"), Some(parse_utc_ms("2026-12-16T16:37:08.000Z").unwrap()));
    assert_eq!(parse_utc_ms("2026-12-16T16:37:08.723Z").unwrap() - parse_utc_ms("2026-12-16 16:37:08").unwrap(), 723);
    assert_eq!(parse_utc_ms("1970-01-01 00:00:01"), Some(1000));
    for bad in ["", "yesterday", "2026-13-01 00:00:00", "2026-12-16T16:37:08+02:00", "2026-12-16T16:37:08.Z", "2026-12-16T16:37:0x", "2026-12-16T16:37:08.5Zjunk"] {
        assert_eq!(parse_utc_ms(bad), None, "{bad}");
    }
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), "2026-12-16 16:37:08");
    f.row("s1", None, "user", "m", Some(1.0), Some(1), "not a time");
    let v = f.read("s1", plus(5)).unwrap();
    assert_eq!(v.units.unwrap().invalid_time_rows, 1, "an unparseable time is counted, not clamped");
    // A future time (past the 5 s skew) is invalid_time with no figures; within the skew it is accepted.
    let g = fixture();
    g.row("s1", None, "user", "m", Some(1.0), Some(1), "2026-12-16T16:37:30.000Z");
    assert_eq!(g.read("s1", t0_ms()).unwrap_err(), SpendError::InvalidTime);
    assert!(g.read("s1", parse_utc_ms("2026-12-16T16:37:26.000Z").unwrap()).is_ok());
    let h = fixture();
    h.row("s1", None, "user", "m", Some(1.0), Some(1), "garbage");
    assert_eq!(h.read("s1", plus(1)).unwrap_err(), SpendError::InvalidTime);
}

#[test]
fn a_commit_to_the_wal_is_visible_at_once() {
    // AC-S6
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    assert_eq!(f.read("s1", plus(1)).unwrap().units.unwrap().rows_total, Some(1.0));
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    assert_eq!(f.read("s1", plus(1)).unwrap().units.unwrap().rows_total, Some(2.0), "no checkpoint ran, the row is in the WAL");
}

#[test]
fn nothing_is_written_or_created() {
    // AC-S8: the source files' bytes, mode bits and mtimes are unchanged and no file is created, with a live writer beside them.
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    let before = f.listing();
    assert!(before.iter().any(|e| e.0.ends_with("-wal")) && before.iter().any(|e| e.0.ends_with("-shm")), "the fixture has both sidecars");
    assert_eq!(f.read("s1", plus(1)).unwrap().units.unwrap().rows_total, Some(1.0));
    assert!(f.listing() == before, "database, -wal, -shm (bytes, mode, mtime) and the folder are identical after a read");
    // A missing `-shm` is nothing to refuse: it is never read.
    std::fs::remove_file(sidecar(&f.db, "-shm")).unwrap();
    let before = f.listing();
    assert!(f.read("s1", plus(1)).is_ok());
    assert!(f.listing() == before, "no `-shm` is created");
}

#[test]
fn an_empty_wal_keeps_its_mode_and_no_sidecar_is_created() {
    // AC-S8, AC-S23: SQLite re-modes an empty `-wal` and creates a missing one when it opens the file; the reader never does.
    use std::os::unix::fs::PermissionsExt;
    let mut f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    f.w = None; // the last connection checkpoints and removes the sidecars
    let wal = sidecar(&f.db, "-wal");
    let _ = std::fs::remove_file(&wal);
    let _ = std::fs::remove_file(sidecar(&f.db, "-shm"));
    let before = f.listing();
    assert_eq!(f.read("s1", plus(1)).unwrap().units.unwrap().rows_total, Some(1.0));
    assert!(f.listing() == before, "no -wal and no -shm appear");
    std::fs::write(&wal, b"").unwrap();
    std::fs::set_permissions(&wal, std::fs::Permissions::from_mode(0o600)).unwrap();
    let before = f.listing();
    assert_eq!(f.read("s1", plus(1)).unwrap().units.unwrap().rows_total, Some(1.0));
    assert!(f.listing() == before, "the empty -wal keeps its bytes, mode and mtime");
    assert_eq!(std::fs::metadata(&wal).unwrap().permissions().mode() & 0o777, 0o600);
}

#[test]
fn a_sidecar_removed_after_the_preflight_creates_nothing() {
    // AC-S23: shm, wal, then both.
    for (rm_wal, rm_shm) in [(false, true), (true, false), (true, true)] {
        let f = fixture();
        f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
        let f = f.cold();
        let (wal, shm) = (sidecar(&f.db, "-wal"), sidecar(&f.db, "-shm"));
        let dir = f.db.parent().unwrap().to_path_buf();
        // What the folder holds once the hook has run, to compare with what it holds after the read.
        let after = std::sync::Arc::new(Mutex::new(Vec::new()));
        let after2 = std::sync::Arc::clone(&after);
        let hook = Box::new(move || {
            if rm_wal {
                std::fs::remove_file(&wal).unwrap();
            }
            if rm_shm {
                std::fs::remove_file(&shm).unwrap();
            }
            *after2.lock().unwrap() = snapshot(&dir);
        });
        let r = read_with_hooks(&f.db, "s1", None, plus(1), SpendConfig::default(), Hooks { after_preflight: Some(hook), ..Default::default() });
        if rm_wal {
            assert_eq!(r.unwrap_err(), SpendError::StoreUntrusted, "the `-wal` the preflight saw is gone: changed under us");
        } else {
            assert!(r.is_ok(), "the `-shm` is never read, so its removal changes nothing: {r:?}");
        }
        assert!(*after.lock().unwrap() == f.listing(), "nothing is created or changed beside the source, whatever was removed");
    }
}

#[test]
fn a_sidecar_swapped_for_a_symlink_is_refused_and_the_planted_file_is_untouched() {
    // AC-S23 (fourth run): the `-wal` is swapped for a symlink to a planted file after the preflight.
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    let f = f.cold();
    let planted = f.db.parent().unwrap().join("planted");
    std::fs::write(&planted, b"planted").unwrap();
    let wal = sidecar(&f.db, "-wal");
    let hook = Box::new({
        let (wal, planted) = (wal.clone(), planted.clone());
        move || {
            std::fs::remove_file(&wal).unwrap();
            std::os::unix::fs::symlink(&planted, &wal).unwrap();
        }
    });
    let r = read_with_hooks(&f.db, "s1", None, plus(1), SpendConfig::default(), Hooks { after_preflight: Some(hook), ..Default::default() });
    assert!(matches!(r, Err(SpendError::Unreadable) | Err(SpendError::StoreUntrusted)), "{r:?}");
    assert_eq!(std::fs::read(&planted).unwrap(), b"planted");
}

#[test]
fn a_file_that_changes_during_the_copy_is_copied_once_more_then_refused() {
    // The copy is one moment or it is not used: a changed size or mtime means one retry, and a second change is `unreadable`.
    let mut calls = 0;
    assert_eq!(stable_after_one_retry(|| { calls += 1; Ok(calls == 2) }), Ok(()), "changed once: the second copy is used");
    assert_eq!(calls, 2);
    let mut calls = 0;
    assert_eq!(stable_after_one_retry(|| { calls += 1; Ok(false) }), Err(SpendError::Unreadable), "changed twice: refused");
    assert_eq!(calls, 2, "exactly one retry");
    let mut calls = 0;
    assert_eq!(stable_after_one_retry(|| { calls += 1; Ok(true) }), Ok(()));
    assert_eq!(calls, 1);
    // The copy compares what it saw: size and mtime (and identity) before and after.
    let a = Seen { dev: 1, ino: 2, len: 3, mtime: (4, 5) };
    assert!(a != Seen { mtime: (4, 6), ..a } && a != Seen { len: 4, ..a });
    // And it is bounded.
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    let pre = preflight(&f.db).unwrap();
    let cancel = AtomicBool::new(false);
    let dst = f.db.parent().unwrap().join("copy.bin");
    let far = Instant::now() + Duration::from_secs(5);
    assert_eq!(copy_file(&pre.canonical, &dst, MAX_DB_BYTES, true, &cancel, far), Ok(true), "an idle file is copied whole and stable");
    let _ = std::fs::remove_file(&dst);
    assert_eq!(copy_file(&pre.canonical, &dst, 16, true, &cancel, far), Err(SpendError::Unreadable), "a file over the bound is refused");
}

#[test]
fn after_the_deadline_the_worker_never_copies_opens_or_queries() {
    // §10.6.2b: the `after_preflight` hook is held past the deadline and then released; the cancel flag stops the worker at its next check.
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    let (release, held) = std::sync::mpsc::channel::<()>();
    let held = Mutex::new(held);
    let trace = Arc::new(Mutex::new(Vec::new()));
    let hooks = Hooks {
        after_preflight: Some(Box::new(move || {
            let _ = held.lock().unwrap().recv();
        })),
        trace: Some(Arc::clone(&trace)),
        ..Default::default()
    };
    let cfg = SpendConfig { deadline_ms: 50, ..SpendConfig::default() };
    let r = read_with_hooks(&f.db, "s1", None, plus(1), cfg, hooks);
    assert_eq!(r.unwrap_err(), SpendError::Deadline);
    release.send(()).unwrap();
    let end = Instant::now() + Duration::from_secs(5);
    while !trace.lock().unwrap().contains(&"done") && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    let seen = trace.lock().unwrap().clone();
    assert!(seen.contains(&"done"), "the worker finished: {seen:?}");
    assert!(!seen.iter().any(|s| ["copy", "open", "query"].contains(s)), "no copy, open or query after the deadline: {seen:?}");
}

#[test]
fn a_normal_read_reaches_each_stage() {
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    let trace = Arc::new(Mutex::new(Vec::new()));
    let r = read_with_hooks(&f.db, "s1", None, plus(1), SpendConfig::default(), Hooks { trace: Some(Arc::clone(&trace)), ..Default::default() });
    assert!(r.is_ok());
    assert_eq!(*trace.lock().unwrap(), vec!["copy", "open", "query", "done"]);
}

#[test]
fn a_swap_between_the_open_and_the_recheck_discards_the_result() {
    // AC-S21
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    let wal = sidecar(&f.db, "-wal");
    let hook = Box::new(move || {
        let bytes = std::fs::read(&wal).unwrap();
        std::fs::remove_file(&wal).unwrap();
        std::fs::write(&wal, bytes).unwrap();
    });
    let r = read_with_hooks(&f.db, "s1", None, plus(1), SpendConfig::default(), Hooks { before_recheck: Some(hook), ..Default::default() });
    assert_eq!(r.unwrap_err(), SpendError::StoreUntrusted);
}

#[test]
fn the_self_test_passes_here_and_a_forced_failure_turns_the_reader_off() {
    // AC-S23 (fifth run), §10.6.2a d2
    assert!(no_create_enforced(), "this SQLite build must enforce no-create, or the reader is off for everyone");
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    let before = f.listing();
    let r = read_with_hooks(&f.db, "s1", None, plus(1), SpendConfig::default(), Hooks { selftest_override: Some(false), ..Default::default() });
    assert_eq!(r.unwrap_err(), SpendError::Unreadable);
    assert!(f.listing() == before);
}

#[test]
fn untrusted_stores_are_refused() {
    // AC-S11
    use std::os::unix::fs::PermissionsExt;
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    let link = f.db.parent().unwrap().join("link.db");
    std::os::unix::fs::symlink(&f.db, &link).unwrap();
    assert_eq!(read_copilot_spend(&link, "s1", None, plus(1), SpendConfig::default()).unwrap_err(), SpendError::StoreUntrusted);
    assert_eq!(read_copilot_spend(&f.db.with_file_name("absent.db"), "s1", None, plus(1), SpendConfig::default()).unwrap_err(), SpendError::StoreMissing);
    let mode = std::fs::metadata(&f.db).unwrap().permissions().mode();
    std::fs::set_permissions(&f.db, std::fs::Permissions::from_mode(0o666)).unwrap();
    assert_eq!(f.read("s1", plus(1)).unwrap_err(), SpendError::StoreUntrusted, "group- or world-writable");
    std::fs::set_permissions(&f.db, std::fs::Permissions::from_mode(mode & 0o7755)).unwrap();
    assert!(f.read("s1", plus(1)).is_ok());
    assert_eq!(f.read("../etc", plus(1)).unwrap_err(), SpendError::SessionMissing, "an id that could name a path is refused");
}

#[test]
fn a_changed_schema_is_unsupported_and_extra_columns_are_fine() {
    // AC-S11
    let missing = fixture_with("CREATE TABLE sessions (id TEXT PRIMARY KEY, cwd TEXT); CREATE TABLE assistant_usage_events (session_id TEXT, model TEXT);");
    assert_eq!(missing.read("s1", plus(1)).unwrap_err(), SpendError::UnsupportedSchema);
    let wrong = USAGE_DDL.replace("total_nano_aiu INTEGER", "total_nano_aiu TEXT");
    assert_eq!(fixture_with(&wrong).read("s1", plus(1)).unwrap_err(), SpendError::UnsupportedSchema);
    let extra = USAGE_DDL.replace("event_id TEXT", "event_id TEXT, brand_new_column TEXT");
    let f = fixture_with(&extra);
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    assert!(f.read("s1", plus(1)).is_ok());
}

#[test]
fn the_caller_cwd_must_match_the_sessions_row() {
    // §10.4.1.6, AC-S17
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    f.w.as_ref().unwrap().execute("INSERT INTO sessions (id, cwd) VALUES ('s1', '/work/a')", []).unwrap();
    let ok = read_copilot_spend(&f.db, "s1", Some("/work/a"), plus(1), SpendConfig::default());
    assert!(ok.is_ok());
    for bad in [Some("/work/b"), Some("")] {
        let r = read_copilot_spend(&f.db, "s1", bad, plus(1), SpendConfig::default());
        assert_eq!(r.unwrap_err(), SpendError::CallerUnbound);
    }
    f.row("s2", None, "user", "m", Some(1.0), Some(1), T0);
    assert_eq!(read_copilot_spend(&f.db, "s2", Some("/work/a"), plus(1), SpendConfig::default()).unwrap_err(), SpendError::CallerUnbound, "no sessions row");
}

#[test]
fn a_read_over_the_deadline_returns_deadline_and_no_figure() {
    // AC-S7 (the single deadline)
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    let cfg = SpendConfig { deadline_ms: 0, ..SpendConfig::default() };
    let started = Instant::now();
    assert_eq!(read_copilot_spend(&f.db, "s1", None, plus(1), cfg).unwrap_err(), SpendError::Deadline);
    assert!(started.elapsed() < Duration::from_millis(100));
}

#[test]
fn a_writer_in_a_loop_is_not_disturbed() {
    // AC-S7 (writer impact)
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    let mut writes = 0;
    for _ in 0..100 {
        f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
        writes += 1;
        assert!(f.read("s1", plus(1)).is_ok());
    }
    assert_eq!(writes, 100);
    assert_eq!(f.read("s1", plus(1)).unwrap().units.unwrap().rows_total, Some(101.0));
}

#[test]
fn errors_and_output_carry_only_fixed_text_and_allowlisted_fields() {
    // AC-S11: no path, SQLite text, row value or other id in an error; no bait from the store in the output.
    let f = fixture();
    f.row("s1", Some("w\u{7}x"), "user", &"M".repeat(200), Some(1.0), Some(1), T0);
    let v = f.read("s1", plus(1)).unwrap();
    let json = serde_json::to_string(&v).unwrap();
    for bait in ["bait", "/etc/passwd", "session-store.db", "tmp", "\u{7}"] {
        assert!(!json.contains(bait), "{bait}");
    }
    assert!(v.by_model.unwrap()[0].key.chars().count() == ID_CAP);
    let allowed = ["host", "schema", "source", "session_id", "read_at", "as_of", "lag_secs", "freshness", "evidence", "cutoff", "units", "aic", "tokens", "token_gaps", "by_worker", "by_model", "note"];
    let obj: serde_json::Value = serde_json::from_str(&json).unwrap();
    for k in obj.as_object().unwrap().keys() {
        assert!(allowed.contains(&k.as_str()), "{k}");
    }
    let errs = [SpendError::CallerUnbound, SpendError::PrivateSession, SpendError::SessionMissing, SpendError::StoreMissing, SpendError::StoreUntrusted, SpendError::UnsupportedSchema, SpendError::Unreadable, SpendError::Deadline, SpendError::InvalidTime, SpendError::UnsupportedHost];
    for e in errs {
        let s = e.to_string();
        assert!(!s.contains('/') && !s.contains("s1") && !s.to_lowercase().contains("sqlite"), "{s}");
    }
    let miss = f.read("s1", plus(1));
    assert!(miss.is_ok());
    let bad = read_copilot_spend(&f.db.with_file_name("nope.db"), "s1", None, plus(1), SpendConfig::default()).unwrap_err();
    assert!(!bad.to_string().contains("nope"));
}

#[test]
fn the_host_store_is_never_opened_with_sqlite() {
    // AC-S6, AC-S8: a source-level check. SQLite opens only the private copy and the self-test's own fixture; the host's path never
    // reaches `rusqlite`, which is how a WAL's `-wal` could be created or re-moded.
    let src = include_str!("spend.rs");
    let code = src.split("#[cfg(test)]").next().unwrap();
    assert_eq!(code.matches("Connection::open").count(), 2, "the copy's open and the self-test's own writer, nothing else");
    assert!(code.contains("fn open_copy(db: &Path"), "the one open of host data takes the copy's path");
    assert_eq!(code.matches("open_copy(&").count(), 2, "called with the private copy's path, in the read and in the self-test");
    for banned in ["immutable", "mode=ro", "readonly_shm", "SQLITE_OPEN_URI"] {
        assert!(!code.replace("`immutable`", "").replace("`-wal`", "").contains(banned) || code.lines().filter(|l| l.contains(banned)).all(|l| l.trim_start().starts_with("//")), "{banned}");
    }
}

#[test]
fn the_self_test_names_no_failed_stage_here() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(self_test_stages(dir.path()), Ok(()));
}

