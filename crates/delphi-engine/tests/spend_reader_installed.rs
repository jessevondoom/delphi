//! The spend reader in a process that installs it the way the `delphi` program does: first thing in `main`, before any thread exists
//! (`specs/149` §10.12 item 4). `harness = false`, so this `main` is the process's own and no test thread starts before the install.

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

fn main() {
    // SAFETY: first statement of `main`; no other thread exists yet.
    let installed = unsafe { install_reader() };
    assert!(installed, "the reader VFS installs on this platform");
    // SAFETY: a second call changes nothing and returns the first outcome.
    assert!(unsafe { install_reader() });
    let tests: [(&str, fn()); 2] = [
        ("reads_after_the_early_install", reads_after_the_early_install),
        ("other_threads_use_sqlite_unchanged_while_reads_run", other_threads_use_sqlite_unchanged_while_reads_run),
    ];
    for (name, t) in tests {
        t();
        println!("test {name} ... ok");
    }
    println!("test result: ok. {} passed", tests.len());
}
