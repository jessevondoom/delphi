//! A process that never calls `install_reader` at start-up (`specs/149` §10.12 item 4): the spend reader stays off and answers
//! `unreadable`, and it never installs its VFS or replaces SQLite's `open` lazily.

use delphi_engine::spend::{SpendConfig, SpendError, no_create_enforced, read_copilot_spend};
use rusqlite::ffi;

/// The `open` system call of the platform VFS the reader would wrap.
fn sqlite_open_ptr() -> usize {
    let name = if cfg!(target_os = "macos") { c"unix-posix" } else { c"unix" };
    // SAFETY: lookups of a registered VFS and its system call.
    unsafe {
        assert_eq!(ffi::sqlite3_initialize(), ffi::SQLITE_OK);
        let base = ffi::sqlite3_vfs_find(name.as_ptr());
        assert!(!base.is_null());
        ((*base).xGetSystemCall.unwrap())(base, c"open".as_ptr()).map(|f| f as usize).unwrap()
    }
}

#[test]
fn without_the_early_install_reads_are_disabled_and_nothing_is_installed_lazily() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("session-store.db");
    let w = rusqlite::Connection::open(&db).unwrap();
    w.pragma_update(None, "journal_mode", "WAL").unwrap();
    w.pragma_update(None, "wal_autocheckpoint", 0).unwrap();
    w.execute_batch("CREATE TABLE t (x); INSERT INTO t VALUES (1);").unwrap();
    let before = sqlite_open_ptr();
    let r = read_copilot_spend(&db, "s1", None, 0, SpendConfig::default());
    assert_eq!(r.unwrap_err(), SpendError::Unreadable);
    assert!(!no_create_enforced(), "the self-test does not run, or pass, without the install");
    // SAFETY: lookups only.
    let ours = unsafe { ffi::sqlite3_vfs_find(c"delphi_ro".as_ptr()) };
    assert!(ours.is_null(), "the reader VFS is never registered lazily");
    assert_eq!(sqlite_open_ptr(), before, "SQLite's open is never replaced lazily");
}
