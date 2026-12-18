//! The spend reader in a process that installs it before any other SQLite use, as the `delphi` program does first in `main`
//! (`specs/149` §10.12 item 4).
//!
//! These are ordinary libtest tests (so `cargo nextest list` and `--exact` work). Each runs its body in a fresh copy of this test binary
//! (`current_exe`, marked by an environment variable) that runs that one test alone: there the install is the first SQLite call of the
//! process, and no other test thread exists that could use SQLite concurrently.

use delphi_engine::spend::{SpendConfig, install_reader, no_create_enforced, read_copilot_spend};
use rusqlite::Connection;
use std::path::Path;

fn store(dir: &Path) -> std::path::PathBuf {
    let db = dir.join("session-store.db");
    let w = Connection::open(&db).unwrap();
    w.pragma_update(None, "journal_mode", "WAL").unwrap();
    w.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
    w.execute_batch(
        "CREATE TABLE sessions (id TEXT PRIMARY KEY, cwd TEXT, repository TEXT, summary TEXT, created_at TEXT);
         CREATE TABLE assistant_usage_events (id INTEGER PRIMARY KEY AUTOINCREMENT, session_id TEXT NOT NULL, turn_index INTEGER, agent_id TEXT,
         parent_tool_call_id TEXT, model TEXT NOT NULL, input_tokens INTEGER, output_tokens INTEGER, cache_read_tokens INTEGER,
         cache_write_tokens INTEGER, reasoning_tokens INTEGER, total_nano_aiu INTEGER, request_multiplier REAL, initiator TEXT, api_endpoint TEXT,
         token_details_json TEXT, created_at TEXT DEFAULT (datetime('now')), event_id TEXT);
         INSERT INTO assistant_usage_events (session_id, initiator, model, request_multiplier, total_nano_aiu, created_at)
         VALUES ('s1', 'user', 'm-a', 1.0, 1000000000, '2026-12-16T16:37:08.723Z');",
    )
    .unwrap();
    // The writer stays open, as beside a live host, so the sidecars stay.
    std::mem::forget(w);
    db
}

/// One second after the fixture's row, so the rows are live.
fn read_at() -> i64 {
    delphi_engine::spend::parse_utc_ms("2026-12-16T16:37:09.723Z").unwrap()
}

fn reads_after_the_early_install() {
    let dir = tempfile::tempdir().unwrap();
    let db = store(dir.path());
    assert!(no_create_enforced());
    let v = read_copilot_spend(&db, "s1", None, read_at(), SpendConfig::default()).unwrap();
    assert_eq!(v.units.unwrap().rows_total, Some(1.0));
}

/// Other threads use SQLite (the same store, read-write, and their own databases) while spend reads run: every one of their opens and
/// writes succeeds, and so does every read.
fn other_threads_use_sqlite_unchanged_while_reads_run() {
    let dir = tempfile::tempdir().unwrap();
    let db = store(dir.path());
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let others: Vec<_> = (0..4)
        .map(|i| {
            let (db, stop, own) = (db.clone(), stop.clone(), dir.path().join(format!("own-{i}.db")));
            std::thread::spawn(move || {
                let mut n = 0u32;
                while !stop.load(std::sync::atomic::Ordering::SeqCst) || n == 0 {
                    let c = Connection::open(&db).unwrap();
                    c.execute("INSERT INTO sessions (id) VALUES (?1)", [format!("t{i}-{n}")]).unwrap();
                    let o = Connection::open(&own).unwrap();
                    o.execute_batch("CREATE TABLE IF NOT EXISTS k (v); INSERT INTO k VALUES (1);").unwrap();
                    n += 1;
                }
                n
            })
        })
        .collect();
    for _ in 0..20 {
        let v = read_copilot_spend(&db, "s1", None, read_at(), SpendConfig::default()).unwrap();
        assert_eq!(v.units.unwrap().rows_total, Some(1.0));
    }
    stop.store(true, std::sync::atomic::Ordering::SeqCst);
    for h in others {
        assert!(h.join().unwrap() > 0);
    }
}

/// Set in the child process: install, then run the body.
const CHILD: &str = "DELPHI_SPEND_READER_INSTALLED_CHILD";

/// Run `body` in a child copy of this binary that runs only the test `name`, installing the reader first.
fn in_child(name: &str, body: fn()) {
    if std::env::var_os(CHILD).is_some() {
        // SAFETY: this process runs only this one test (`--exact`, one thread), and nothing before this line used SQLite.
        assert!(unsafe { install_reader() }, "the reader VFS installs on this platform");
        // SAFETY: a second call changes nothing and returns the first outcome.
        assert!(unsafe { install_reader() });
        body();
        return;
    }
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([name, "--exact", "--test-threads=1", "--nocapture"])
        .env(CHILD, "1")
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "child {name} failed:\n{stdout}\n{}", String::from_utf8_lossy(&out.stderr));
    assert!(stdout.contains("1 passed"), "the child ran exactly the test {name}:\n{stdout}");
}

#[test]
fn reads_work_after_the_install_at_process_start() {
    in_child("reads_work_after_the_install_at_process_start", reads_after_the_early_install);
}

#[test]
fn other_threads_use_sqlite_unchanged_while_reads_run_after_the_install() {
    in_child("other_threads_use_sqlite_unchanged_while_reads_run_after_the_install", other_threads_use_sqlite_unchanged_while_reads_run);
}
