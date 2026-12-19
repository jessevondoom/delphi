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
    // AC-S8: the source files' bytes, mode bits and mtimes are unchanged and no file is created.
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    let f = f.cold();
    let before = f.listing();
    assert!(before.iter().any(|e| e.0.ends_with("-wal")) && before.iter().any(|e| e.0.ends_with("-shm")), "the fixture has both sidecars");
    f.read("s1", plus(1)).unwrap();
    assert!(f.listing() == before, "database, -wal, -shm (bytes, mode, mtime) and the folder are identical after a read");
    // A missing sidecar is refused and nothing is created.
    std::fs::remove_file(sidecar(&f.db, "-shm")).unwrap();
    let before = f.listing();
    assert_eq!(f.read("s1", plus(1)).unwrap_err(), SpendError::Unreadable);
    assert!(f.listing() == before);
    // A read-only connection cannot write.
    let cancel = Arc::new(AtomicBool::new(false));
    let ro = open_ro(&std::fs::canonicalize(&f.db).unwrap(), &cancel, Instant::now() + Duration::from_secs(1));
    if let Ok(c) = ro {
        assert!(c.execute("CREATE TABLE x(y)", []).is_err());
    }
}

/// Everything a reader must not change about one file: inode, size, bytes, mode, mtime and ctime.
fn meta(p: &Path) -> (u64, u64, Vec<u8>, u32, i64, i64) {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(p).unwrap();
    (m.ino(), m.len(), std::fs::read(p).unwrap(), m.mode() & 0o777, m.mtime_nsec() + m.mtime() * 1_000_000_000, m.ctime_nsec() + m.ctime() * 1_000_000_000)
}

/// A cold store whose three files all have the database's mode (0644), with the writer gone and the sidecars still there.
fn cold_0644() -> Fixture {
    use std::os::unix::fs::PermissionsExt;
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    let f = f.cold();
    for suffix in ["", "-wal", "-shm"] {
        std::fs::set_permissions(sidecar(&f.db, suffix), std::fs::Permissions::from_mode(0o644)).unwrap();
    }
    f
}

#[test]
fn an_empty_sidecar_with_another_mode_is_refused_and_left_untouched() {
    // AC-S25 permission cases, and the reviewer's repro (a database at 0644 with an empty `-wal` at 0600). SQLite's unix open chmods a
    // zero-length sidecar whose mode differs from the database's, whatever the VFS does: the preflight returns `unreadable`, opens
    // nothing, and every property of all three files is unchanged.
    use std::os::unix::fs::PermissionsExt;
    for (wal_empty, shm_empty) in [(true, false), (false, true), (true, true)] {
        let f = cold_0644();
        let (db, wal, shm) = (f.db.clone(), sidecar(&f.db, "-wal"), sidecar(&f.db, "-shm"));
        for (p, empty) in [(&wal, wal_empty), (&shm, shm_empty)] {
            if empty {
                std::fs::write(p, b"").unwrap();
                std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600)).unwrap();
            }
        }
        let before = [meta(&db), meta(&wal), meta(&shm)];
        let trace = Arc::new(Mutex::new(Vec::new()));
        let r = read_with_hooks(&db, "s1", None, plus(1), SpendConfig::default(), Hooks { trace: Some(Arc::clone(&trace)), ..Default::default() });
        assert_eq!(r.unwrap_err(), SpendError::Unreadable, "wal empty: {wal_empty}, shm empty: {shm_empty}");
        assert!(!trace.lock().unwrap().contains(&"open"), "nothing is opened");
        assert!([meta(&db), meta(&wal), meta(&shm)] == before, "inode, size, bytes, mode, mtime and ctime are unchanged");
        // The same empty sidecars in the database's own mode are not refused by the preflight.
        for (p, empty) in [(&wal, wal_empty), (&shm, shm_empty)] {
            if empty {
                std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o644)).unwrap();
            }
        }
        assert!(preflight(&db).is_ok());
    }
}

#[test]
fn a_journal_beside_the_store_is_refused() {
    // AC-S25 journal: an existing empty `-journal` is refused before any open, and left untouched.
    use std::os::unix::fs::PermissionsExt;
    let f = cold_0644();
    let journal = sidecar(&f.db, "-journal");
    std::fs::write(&journal, b"").unwrap();
    std::fs::set_permissions(&journal, std::fs::Permissions::from_mode(0o600)).unwrap();
    let before = [meta(&f.db), meta(&sidecar(&f.db, "-wal")), meta(&sidecar(&f.db, "-shm")), meta(&journal)];
    let trace = Arc::new(Mutex::new(Vec::new()));
    let r = read_with_hooks(&f.db, "s1", None, plus(1), SpendConfig::default(), Hooks { trace: Some(Arc::clone(&trace)), ..Default::default() });
    assert_eq!(r.unwrap_err(), SpendError::Unreadable);
    assert!(!trace.lock().unwrap().contains(&"open"));
    assert!([meta(&f.db), meta(&sidecar(&f.db, "-wal")), meta(&sidecar(&f.db, "-shm")), meta(&journal)] == before);
}

#[test]
fn a_journal_added_after_the_preflight_is_never_opened() {
    // AC-S25 (post-preflight hook), two runs.
    use std::os::unix::fs::PermissionsExt;
    // An empty journal with a mismatched mode: the read may return figures, but the journal is never opened and nothing changes.
    let f = cold_0644();
    let journal = sidecar(&f.db, "-journal");
    let j = journal.clone();
    let hook = Box::new(move || {
        std::fs::write(&j, b"").unwrap();
        std::fs::set_permissions(&j, std::fs::Permissions::from_mode(0o600)).unwrap();
    });
    let _ = read_with_hooks(&f.db, "s1", None, plus(1), SpendConfig::default(), Hooks { after_preflight: Some(hook), ..Default::default() });
    let m = meta(&journal);
    assert_eq!((m.1, m.3), (0, 0o600), "the empty journal keeps its size and mode");
    // A non-empty journal: the pager reaches the refused journal open, no figures are returned, and the journal is untouched.
    let f = cold_0644();
    let journal = sidecar(&f.db, "-journal");
    let j = journal.clone();
    let hook = Box::new(move || {
        std::fs::write(&j, vec![0xd9u8; 512]).unwrap();
        std::fs::set_permissions(&j, std::fs::Permissions::from_mode(0o600)).unwrap();
    });
    let before = [meta(&f.db), meta(&sidecar(&f.db, "-wal")), meta(&sidecar(&f.db, "-shm"))];
    let r = read_with_hooks(&f.db, "s1", None, plus(1), SpendConfig::default(), Hooks { after_preflight: Some(hook), ..Default::default() });
    assert_eq!(r.unwrap_err(), SpendError::Unreadable, "the pager reaches the refused journal open: no figures, `unreadable`");
    let after = meta(&journal);
    assert_eq!((after.1, after.2.clone(), after.3), (512, vec![0xd9u8; 512], 0o600), "the journal's bytes and mode are unchanged");
    assert!([meta(&f.db), meta(&sidecar(&f.db, "-wal")), meta(&sidecar(&f.db, "-shm"))] == before, "the store's files are unchanged");
}

#[test]
fn a_sidecar_changed_after_the_preflight_is_store_untrusted() {
    // §10.12 item 6: permission bits are part of the recheck.
    use std::os::unix::fs::PermissionsExt;
    let f = cold_0644();
    let wal = sidecar(&f.db, "-wal");
    let hook = Box::new(move || std::fs::set_permissions(&wal, std::fs::Permissions::from_mode(0o640)).unwrap());
    let r = read_with_hooks(&f.db, "s1", None, plus(1), SpendConfig::default(), Hooks { before_recheck: Some(hook), ..Default::default() });
    assert_eq!(r.unwrap_err(), SpendError::StoreUntrusted);
}

#[test]
fn a_wal_swapped_for_a_symlink_after_the_preflight_is_not_followed() {
    let f = cold_0644();
    let planted = f.db.parent().unwrap().join("planted");
    std::fs::write(&planted, b"planted").unwrap();
    let before = meta(&planted);
    let wal = sidecar(&f.db, "-wal");
    let hook = Box::new({
        let (wal, planted) = (wal.clone(), planted.clone());
        move || {
            std::fs::remove_file(&wal).unwrap();
            std::os::unix::fs::symlink(&planted, &wal).unwrap();
        }
    });
    let r = read_with_hooks(&f.db, "s1", None, plus(1), SpendConfig::default(), Hooks { after_preflight: Some(hook), ..Default::default() });
    assert_eq!(r.unwrap_err(), SpendError::StoreUntrusted);
    assert!(meta(&planted) == before, "the planted file is untouched");
}

#[test]
fn the_reader_vfs_never_deletes_and_queries_needing_temp_storage_stay_in_memory() {
    // AC-S25 temp: a production connection runs a sort far larger than a one-page cache, so SQLite would spill to a temporary file;
    // `delphi_ro` refuses every temporary-file open, so the query succeeding shows `temp_store=MEMORY` holds. The folder is unchanged.
    let f = cold_0644();
    let before = f.listing();
    let cancel = Arc::new(AtomicBool::new(false));
    let conn = open_ro(&std::fs::canonicalize(&f.db).unwrap(), &cancel, Instant::now() + Duration::from_secs(20)).unwrap();
    conn.pragma_update(None, "cache_size", 1).unwrap();
    let n: i64 = conn
        .query_row(
            "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x+1 FROM c WHERE x < 200000) SELECT count(*) FROM (SELECT x FROM c ORDER BY hex(x) DESC)",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 200_000);
    assert_eq!(conn.pragma_query_value(None, "temp_store", |r| r.get::<_, i64>(0)).unwrap(), 2);
    drop(conn);
    assert!(f.listing() == before, "no file was created, deleted or changed, including at close");
}

#[test]
fn a_live_writer_in_another_process_does_not_disturb_the_snapshot() {
    // AC-S25 live writer: a separate process appends to the WAL while this one reads. Skipped when python3 is absent.
    // The writer keeps writing until this test kills it (60 s at most, so an orphan ends): a writer that stopped on its own clock
    // would close its connection, and the last connection's close checkpoints and deletes `-wal` and `-shm`. A later read then
    // rightly answers `unreadable`, which failed this test on slow runners whose 20 reads outlasted a fixed 3 s writer.
    let Ok(py) = std::process::Command::new("python3").arg("--version").output() else { return };
    if !py.status.success() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("session-store.db");
    let script = "import sqlite3,sys,time\n\
        c=sqlite3.connect(sys.argv[1],isolation_level=None)\n\
        c.execute('pragma journal_mode=wal')\n\
        c.execute('pragma wal_autocheckpoint=0')\n\
        c.executescript(sys.argv[2])\n\
        print('ready',flush=True)\n\
        end=time.time()+60\n\
        while time.time()<end:\n\
        \tc.execute(\"insert into assistant_usage_events(session_id,model,initiator,request_multiplier,total_nano_aiu,created_at) values('s1','m','user',1.0,1,'2026-12-16T16:37:08.723Z')\")\n\
        \ttime.sleep(0.05)\n";
    // Killed on every exit, a failed assertion included, so the writer never outlives the test.
    struct Writer(std::process::Child);
    impl Drop for Writer {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut child = Writer(
        std::process::Command::new("python3")
            .args(["-c", script, db.to_str().unwrap(), USAGE_DDL])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap(),
    );
    let mut line = String::new();
    std::io::BufRead::read_line(&mut std::io::BufReader::new(child.0.stdout.take().unwrap()), &mut line).unwrap();
    assert!(line.starts_with("ready"));
    let mut last = 0.0;
    for _ in 0..20 {
        let v = read_copilot_spend(&db, "s1", None, plus(1), SpendConfig::default());
        match v {
            Ok(v) => {
                let n = v.units.and_then(|u| u.rows_total).unwrap_or(0.0);
                assert!(n >= last, "the snapshot never goes backwards");
                last = n;
            }
            Err(e) => panic!("a read beside a live writer failed: {e}"),
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    drop(child);
    assert!(last > 0.0, "the reader saw the writer's rows");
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
        // AC-S25: `unreadable`, and `delphi_ro` creates nothing: not an empty `-wal` either, through the connection's close.
        assert_eq!(r.unwrap_err(), SpendError::Unreadable, "wal removed: {rm_wal}, shm removed: {rm_shm}");
        assert!(*after.lock().unwrap() == f.listing(), "the folder is exactly as the hook left it: nothing created, deleted or changed");
        assert_eq!(sidecar(&f.db, "-wal").exists(), !rm_wal);
        assert_eq!(sidecar(&f.db, "-shm").exists(), !rm_shm);
    }
}

#[test]
fn a_sidecar_swapped_for_a_symlink_is_refused_and_the_planted_file_is_untouched() {
    // AC-S23 (fourth run)
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    let f = f.cold();
    let planted = f.db.parent().unwrap().join("planted");
    std::fs::write(&planted, b"planted").unwrap();
    let shm = sidecar(&f.db, "-shm");
    let hook = Box::new({
        let (shm, planted) = (shm.clone(), planted.clone());
        move || {
            std::fs::remove_file(&shm).unwrap();
            std::os::unix::fs::symlink(&planted, &shm).unwrap();
        }
    });
    let r = read_with_hooks(&f.db, "s1", None, plus(1), SpendConfig::default(), Hooks { after_preflight: Some(hook), ..Default::default() });
    assert!(matches!(r, Err(SpendError::Unreadable) | Err(SpendError::StoreUntrusted)), "{r:?}");
    assert_eq!(std::fs::read(&planted).unwrap(), b"planted");
}

#[test]
fn after_the_deadline_the_worker_never_opens_or_queries() {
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
    assert!(!seen.iter().any(|s| ["open", "query"].contains(s)), "no open or query after the deadline: {seen:?}");
}

#[test]
fn a_normal_read_reaches_each_stage() {
    let f = fixture();
    f.row("s1", None, "user", "m", Some(1.0), Some(1), T0);
    let trace = Arc::new(Mutex::new(Vec::new()));
    let r = read_with_hooks(&f.db, "s1", None, plus(1), SpendConfig::default(), Hooks { trace: Some(Arc::clone(&trace)), ..Default::default() });
    assert!(r.is_ok());
    assert_eq!(*trace.lock().unwrap(), vec!["open", "query", "done"]);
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
fn no_code_path_opens_the_store_other_than_read_only_with_readonly_shm() {
    // AC-S6, AC-S8: a source-level check that the one open is the guarded one.
    let src = include_str!("spend.rs");
    let code = src.split("#[cfg(test)]").next().unwrap();
    let opens = code.matches("Connection::open").count();
    assert_eq!(opens, 2, "the guarded open and the self-test's own writer, nothing else");
    assert!(code.contains("mode=ro&readonly_shm=1&vfs="), "the one open names the reader-only VFS");
    let vfs = include_str!("spend_vfs.rs").split("#[cfg(test)]").next().unwrap();
    assert!(vfs.contains("SQLITE_OPEN_CREATE | ffi::SQLITE_OPEN_READWRITE") && vfs.contains("sqlite3_vfs_register(ours, 0)"), "created and read-write cleared; never the default");
    assert!(!code.replace("`immutable=1`", "").contains("immutable"), "no code path says immutable");
    assert!(!code.contains("fn copy_file") && !code.contains("PrivateCopy"), "the store is never copied (§10.6.2)");
}

#[test]
fn the_self_test_names_no_failed_stage_here() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(self_test_stages(dir.path()), Ok(()));
}


#[test]
fn two_concurrent_readers_never_overlap_their_lifecycles() {
    // Closing one reader's preflight descriptor would drop the POSIX locks another reader holds on the same inode, so the whole
    // lifecycle (preflight to close) is serialised process-wide: the second reader's preflight starts only after the first has ended.
    use std::sync::atomic::AtomicBool;
    let f = cold_0644();
    let (started, a_done, b_saw_a_done) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let ha = Hooks {
        after_preflight: Some(Box::new({
            let s = Arc::clone(&started);
            move || {
                s.store(true, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(300));
            }
        })),
        before_recheck: Some(Box::new({
            let d = Arc::clone(&a_done);
            move || d.store(true, Ordering::SeqCst)
        })),
        ..Default::default()
    };
    let hb = Hooks {
        after_trust: Some(Box::new({
            let (d, saw) = (Arc::clone(&a_done), Arc::clone(&b_saw_a_done));
            move || saw.store(d.load(Ordering::SeqCst), Ordering::SeqCst)
        })),
        ..Default::default()
    };
    let db = f.db.clone();
    let a = std::thread::spawn({
        let db = db.clone();
        move || read_with_hooks(&db, "s1", None, plus(1), SpendConfig::default(), ha)
    });
    // Every wait is bounded, so a failure fails instead of hanging.
    let limit = Instant::now() + Duration::from_secs(20);
    while !started.load(Ordering::SeqCst) {
        assert!(Instant::now() < limit, "the first reader never reached its hook");
        std::thread::sleep(Duration::from_millis(1));
    }
    let b = read_with_hooks(&db, "s1", None, plus(1), SpendConfig::default(), hb);
    while !a.is_finished() {
        assert!(Instant::now() < limit, "the first reader never finished");
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(a.join().unwrap().is_ok() && b.is_ok(), "both readers answer");
    assert!(b_saw_a_done.load(Ordering::SeqCst), "the second preflight began only after the first lifecycle's work was done");
}

#[test]
fn many_concurrent_readers_all_answer() {
    let f = cold_0644();
    let handles: Vec<_> = (0..8)
        .map(|_| {
            let db = f.db.clone();
            std::thread::spawn(move || read_copilot_spend(&db, "s1", None, plus(1), SpendConfig::default()))
        })
        .collect();
    let limit = Instant::now() + Duration::from_secs(30);
    for h in handles {
        while !h.is_finished() {
            assert!(Instant::now() < limit, "a reader never finished");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(h.join().unwrap().is_ok());
    }
}

/// Replace `path` with a FIFO (the host swapping a file after the preflight).
fn swap_for_fifo(path: &Path) {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    std::fs::remove_file(path).unwrap();
    let c = CString::new(path.as_os_str().as_bytes()).unwrap();
    // SAFETY: a plain mkfifo on a path in a private temp dir.
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
}

fn fifo_after_the_preflight(suffix: &'static str) {
    let f = cold_0644();
    let target = sidecar(&f.db, suffix);
    let hook = Box::new(move || swap_for_fifo(&target));
    let t = Instant::now();
    let r = read_with_hooks(&f.db, "s1", None, plus(1), SpendConfig::default(), Hooks { after_preflight: Some(hook), ..Default::default() });
    assert!(t.elapsed() < Duration::from_secs(5), "SQLite's own open of a FIFO must not block ({suffix:?})");
    assert_eq!(r.unwrap_err(), SpendError::StoreUntrusted, "{suffix:?}");
    // The lifecycle lock was released and the guard cleared: a healthy store reads straight after.
    let g = cold_0644();
    let t = Instant::now();
    assert!(g.read("s1", plus(1)).is_ok());
    assert!(t.elapsed() < Duration::from_secs(5));
}

#[test]
fn a_database_swapped_for_a_fifo_after_the_preflight_does_not_block() {
    fifo_after_the_preflight("");
}

#[test]
fn a_wal_swapped_for_a_fifo_after_the_preflight_does_not_block() {
    fifo_after_the_preflight("-wal");
}

#[test]
fn a_shm_swapped_for_a_fifo_after_the_preflight_does_not_block() {
    fifo_after_the_preflight("-shm");
}

#[test]
fn a_fifo_in_place_of_the_store_returns_quickly_and_does_not_block_the_next_reader() {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let dir = tempfile::tempdir().unwrap();
    let fifo = dir.path().join("session-store.db");
    let c = CString::new(fifo.as_os_str().as_bytes()).unwrap();
    // SAFETY: a plain mkfifo on a path in a private temp dir.
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    let t = Instant::now();
    let r = read_copilot_spend(&fifo, "s1", None, plus(1), SpendConfig::default());
    assert!(t.elapsed() < Duration::from_secs(5), "the preflight must not block on a FIFO");
    assert_eq!(r.unwrap_err(), SpendError::StoreUntrusted);
    // The lifecycle lock was released: a healthy store reads straight after.
    let f = cold_0644();
    assert!(f.read("s1", plus(1)).is_ok());
}

#[test]
fn a_mode_change_between_the_trust_checks_and_the_recheck_is_refused() {
    // The recheck baseline is what the trust checks saw, never a later sample: a change right after the checks is compared against it.
    use std::os::unix::fs::PermissionsExt;
    let f = cold_0644();
    let wal = sidecar(&f.db, "-wal");
    let hook = Box::new(move || std::fs::set_permissions(&wal, std::fs::Permissions::from_mode(0o640)).unwrap());
    let r = read_with_hooks(&f.db, "s1", None, plus(1), SpendConfig::default(), Hooks { after_trust: Some(hook), ..Default::default() });
    assert_eq!(r.unwrap_err(), SpendError::StoreUntrusted);
}

#[test]
fn another_thread_using_sqlite_on_the_same_store_during_a_read_is_unaffected() {
    // The guard is the reader's worker thread's alone: a connection on another thread opens and writes the very same store, while the
    // read is between its preflight and its open, with its own flags (it is not refused, made non-blocking or read-only).
    let f = fixture();
    f.row("s1", None, "user", "m-a", Some(1.0), Some(1_000_000_000), T0);
    let db = f.db.clone();
    let hook = Box::new(move || {
        let db = db.clone();
        let n = std::thread::spawn(move || {
            let c = Connection::open(&db).unwrap();
            c.execute("INSERT INTO sessions (id, cwd) VALUES ('other-thread', '/x')", []).unwrap();
            c.query_row("SELECT count(*) FROM sessions", [], |r| r.get::<_, i64>(0)).unwrap()
        })
        .join()
        .unwrap();
        assert_eq!(n, 1);
    });
    let r = read_with_hooks(&f.db, "s1", None, plus(1), SpendConfig::default(), Hooks { after_preflight: Some(hook), ..Default::default() });
    assert_eq!(r.unwrap().units.unwrap().rows_total, Some(1.0));
}

#[test]
fn the_reader_is_installed_first_in_main_and_never_lazily() {
    // The `delphi` program (and so `delphi __core`, the daemon) and the `delphi-core` executable install before anything else runs.
    for (name, src) in [("delphi", include_str!("../../delphi/src/main.rs")), ("delphi-core", include_str!("bin/delphi-core.rs"))] {
        let body = src.split("fn main() {").nth(1).unwrap_or_else(|| panic!("{name}: no main"));
        let first = body.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with("//")).unwrap();
        assert_eq!(first, "unsafe { delphi_engine::spend::install_reader() };", "{name}: the install is the first statement of main");
    }
    // Inside the engine, the install is reached only from `install_reader` (and the unit tests' before-main initialiser): the read path
    // only asks whether it happened.
    let code = include_str!("spend.rs").split("#[cfg(test)]").next().unwrap();
    assert_eq!(code.matches("spend_vfs::install()").count(), 1, "only install_reader installs");
    assert!(!code.contains("register()"), "no lazy registration on the read path");
    let vfs = include_str!("spend_vfs.rs").split("#[cfg(test)]").next().unwrap();
    assert_eq!(vfs.matches("unsafe { install() }").count(), 1, "the one other caller is the test build's before-main initialiser");
}
