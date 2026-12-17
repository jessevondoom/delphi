//! `delphi_ro`: the reader-only SQLite VFS of `specs/149` §10.12 item 4 (rule 2a.d).
//!
//! It delegates to SQLite's `unix-posix` VFS (POSIX advisory locks only; never the default `unix`, whose macOS lock finder may fall back
//! to dot-file or proxy locks that create `<db>.lock`) and changes two things, so that the spend reader can never create, delete or
//! write a file beside the host's store:
//! - `xOpen` delegates only the named main database and the WAL, with `CREATE` and `READWRITE` cleared and `READONLY` set (and
//!   `NOFOLLOW` added). Every other kind of file (the main journal, a temporary file, a super-journal), a null name, and the
//!   `EXCLUSIVE` and `DELETEONCLOSE` flags are refused with `SQLITE_CANTOPEN` before anything is delegated.
//! - `xDelete` refuses without delegating.
//!
//! It is registered once per process and never made SQLite's default, so no other connection in the process can reach it. The `-shm` is
//! not opened through `xOpen`; `readonly_shm=1` in the URI guards it (§10.6.1).

use rusqlite::ffi;
use std::os::raw::{c_char, c_int};
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::OnceLock;

/// The name the reader's URI carries: `vfs=delphi_ro`.
pub(crate) const NAME: &str = "delphi_ro";

/// The platform VFS this one delegates to, chosen at compile time: it must use POSIX advisory locks only, never a dot-file or proxy
/// lock (which would create `<db>.lock` beside the host's store).
/// - macOS: the default `unix` VFS may fall back to dot-file or proxy locking there, so `unix-posix` is named (it exists because
///   SQLite is built with `SQLITE_ENABLE_LOCKING_STYLE` on Apple platforms).
/// - Other unix (Linux): locking-style is off, so `unix-posix` is not registered, and the default `unix` VFS already uses POSIX locks
///   only, with no dot-file fallback.
///
/// There is no runtime fallback between them: a missing base keeps the reader off.
#[cfg(target_os = "macos")]
const BASE_NAME: &std::ffi::CStr = c"unix-posix";
#[cfg(not(target_os = "macos"))]
const BASE_NAME: &std::ffi::CStr = c"unix";

/// The platform VFS this one delegates to, set once at registration.
static BASE: AtomicPtr<ffi::sqlite3_vfs> = AtomicPtr::new(ptr::null_mut());

/// The file kinds a request can name (the `SQLITE_OPEN_*` type bits).
const KINDS: c_int = ffi::SQLITE_OPEN_MAIN_DB
    | ffi::SQLITE_OPEN_TEMP_DB
    | ffi::SQLITE_OPEN_TRANSIENT_DB
    | ffi::SQLITE_OPEN_MAIN_JOURNAL
    | ffi::SQLITE_OPEN_TEMP_JOURNAL
    | ffi::SQLITE_OPEN_SUBJOURNAL
    | ffi::SQLITE_OPEN_SUPER_JOURNAL
    | ffi::SQLITE_OPEN_WAL;

/// The open flags that are passed on, or `None` when the request is refused. Pure, so it is tested without SQLite.
pub(crate) fn delegated_flags(has_name: bool, flags: c_int) -> Option<c_int> {
    let kind = flags & KINDS;
    if !has_name || !(kind == ffi::SQLITE_OPEN_MAIN_DB || kind == ffi::SQLITE_OPEN_WAL) {
        return None;
    }
    if flags & (ffi::SQLITE_OPEN_EXCLUSIVE | ffi::SQLITE_OPEN_DELETEONCLOSE) != 0 {
        return None;
    }
    Some((flags & !(ffi::SQLITE_OPEN_CREATE | ffi::SQLITE_OPEN_READWRITE)) | ffi::SQLITE_OPEN_READONLY | ffi::SQLITE_OPEN_NOFOLLOW)
}

unsafe extern "C" fn ro_open(_vfs: *mut ffi::sqlite3_vfs, name: ffi::sqlite3_filename, file: *mut ffi::sqlite3_file, flags: c_int, out_flags: *mut c_int) -> c_int {
    let base = BASE.load(Ordering::SeqCst);
    let Some(new_flags) = delegated_flags(!name.is_null(), flags) else {
        if !file.is_null() {
            // SAFETY: SQLite passes a valid `sqlite3_file` it allocated; a null method table says "not open".
            unsafe { (*file).pMethods = ptr::null() };
        }
        return ffi::SQLITE_CANTOPEN;
    };
    // SAFETY: `base` is the `unix` VFS found at registration and never freed; its `xOpen` takes its own VFS, not ours.
    match unsafe { base.as_ref() }.and_then(|b| b.xOpen) {
        Some(open) => unsafe { open(base, name, file, new_flags, out_flags) },
        None => ffi::SQLITE_CANTOPEN,
    }
}

unsafe extern "C" fn ro_delete(_vfs: *mut ffi::sqlite3_vfs, _name: *const c_char, _sync: c_int) -> c_int {
    ffi::SQLITE_IOERR_DELETE
}

/// Register `delphi_ro` once. `false` when the platform VFS is missing or the registration fails: the reader is then off (rule 2a.d).
pub(crate) fn register() -> bool {
    static REGISTERED: OnceLock<bool> = OnceLock::new();
    *REGISTERED.get_or_init(|| {
        // SAFETY: plain SQLite calls on a name that outlives them; the copied struct is leaked, as a registered VFS must live for the
        // process.
        unsafe {
            if ffi::sqlite3_initialize() != ffi::SQLITE_OK {
                return false;
            }
            // POSIX advisory locks only: the default `unix` VFS may fall back to dot-file or proxy locking (`mkdir <db>.lock`) on
            // macOS, which would create a file beside the host's store. `unix-posix` never does. If it is absent the reader is off;
            // there is no fallback to `unix`, `unix-dotfile` or `unix-afp`.
            let base = ffi::sqlite3_vfs_find(BASE_NAME.as_ptr());
            if base.is_null() {
                return false;
            }
            let mut ours = *base;
            ours.zName = c"delphi_ro".as_ptr();
            ours.pNext = ptr::null_mut();
            ours.xOpen = Some(ro_open);
            ours.xDelete = Some(ro_delete);
            BASE.store(base, Ordering::SeqCst);
            let ours = Box::leak(Box::new(ours));
            ffi::sqlite3_vfs_register(ours, 0) == ffi::SQLITE_OK
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_database_and_the_wal_are_delegated_and_always_read_only() {
        let rw = ffi::SQLITE_OPEN_READWRITE | ffi::SQLITE_OPEN_CREATE;
        for kind in [ffi::SQLITE_OPEN_MAIN_DB, ffi::SQLITE_OPEN_WAL] {
            let f = delegated_flags(true, kind | rw).unwrap();
            assert_eq!(f & (ffi::SQLITE_OPEN_CREATE | ffi::SQLITE_OPEN_READWRITE), 0);
            assert_ne!(f & ffi::SQLITE_OPEN_READONLY, 0);
            assert_eq!(f & kind, kind);
        }
        for kind in [
            ffi::SQLITE_OPEN_MAIN_JOURNAL,
            ffi::SQLITE_OPEN_TEMP_DB,
            ffi::SQLITE_OPEN_TRANSIENT_DB,
            ffi::SQLITE_OPEN_TEMP_JOURNAL,
            ffi::SQLITE_OPEN_SUBJOURNAL,
            ffi::SQLITE_OPEN_SUPER_JOURNAL,
            ffi::SQLITE_OPEN_MAIN_DB | ffi::SQLITE_OPEN_WAL,
            0,
        ] {
            assert_eq!(delegated_flags(true, kind | rw), None, "kind {kind:#x}");
        }
        assert_eq!(delegated_flags(false, ffi::SQLITE_OPEN_MAIN_DB), None, "a nameless open");
        assert_eq!(delegated_flags(true, ffi::SQLITE_OPEN_WAL | ffi::SQLITE_OPEN_EXCLUSIVE), None);
        assert_eq!(delegated_flags(true, ffi::SQLITE_OPEN_WAL | ffi::SQLITE_OPEN_DELETEONCLOSE), None);
    }

    #[test]
    fn it_is_based_on_the_posix_lock_vfs_and_nothing_else() {
        assert!(register());
        // SAFETY: reads of the registered structs' names.
        unsafe {
            let base = BASE.load(Ordering::SeqCst);
            assert!(!base.is_null());
            assert_eq!(std::ffi::CStr::from_ptr((*base).zName), BASE_NAME);
            let expected = if cfg!(target_os = "macos") { "unix-posix" } else { "unix" };
            assert_eq!(BASE_NAME.to_str().unwrap(), expected);
            let found = ffi::sqlite3_vfs_find(BASE_NAME.as_ptr());
            assert_eq!(base, found);
            let ours = ffi::sqlite3_vfs_find(c"delphi_ro".as_ptr());
            // Its own name is ours; every other callback is inherited from the base apart from open and delete.
            assert_eq!(std::ffi::CStr::from_ptr((*ours).zName).to_str().unwrap(), NAME);
            assert_eq!((*ours).szOsFile, (*base).szOsFile);
        }
    }

    #[test]
    fn it_registers_and_is_not_the_default() {
        assert!(register());
        // SAFETY: lookups only.
        unsafe {
            let ours = ffi::sqlite3_vfs_find(c"delphi_ro".as_ptr());
            assert!(!ours.is_null());
            let default = ffi::sqlite3_vfs_find(ptr::null());
            assert!(!default.is_null() && default != ours);
        }
    }
}
