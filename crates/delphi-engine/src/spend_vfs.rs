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
//! It is installed once per process, at start-up before any other thread exists (`install`, called first in the `delphi` program's
//! `main`), never lazily, and never made SQLite's default, so no other connection in the process can reach it. The `-shm` is
//! not opened through `xOpen`; `readonly_shm=1` in the URI guards it (§10.6.1).

use rusqlite::ffi;
use std::os::raw::{c_char, c_int};
use std::ptr;
use std::cell::RefCell;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering};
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

// ---------------------------------------------------------------------------------------------------------------------------------
// Safe opens of the store's own files
// ---------------------------------------------------------------------------------------------------------------------------------
//
// SQLite opens the database, the WAL and the `-shm` with a plain blocking `open`, and the `-shm` outside `xOpen`. A file swapped for a
// FIFO after the preflight would block that open for ever, with the reader's lifecycle lock held. So the base VFS's `open` system call
// is replaced (`xSetSystemCall`, the documented seam) by one that, for the three exact paths of the read in progress and nothing else,
// opens non-blocking, requires `fstat` to show a regular file, and then clears the non-blocking flag. Every other path (directories
// for fsync, `/dev/urandom`, any other SQLite user in the process) goes straight to the original call.

thread_local! {
    /// The three paths (database, `-wal`, `-shm`) of the read in progress on this thread, as the bytes SQLite passes to `open`. Set
    /// only on the spend reader's worker thread, for the duration of its read, so every other thread's opens (the ledger, the knowledge
    /// base, any other connection to the same path) pass through with their flags unchanged.
    static GUARDED: RefCell<Option<[Vec<u8>; 3]>> = const { RefCell::new(None) };
}

/// The base VFS's own `open` system call, saved at installation (0 until then).
static ORIG_OPEN: AtomicUsize = AtomicUsize::new(0);

type OpenFn = unsafe extern "C" fn(*const c_char, c_int, c_int) -> c_int;

/// Ends the guarding of the store's paths on this thread when dropped. Not `Send`: it is dropped on the thread that set it.
pub(crate) struct Guard(PhantomData<*const ()>);

/// Guard the three files of the store at `canonical`, on the calling thread only, until the returned value is dropped.
pub(crate) fn guard(canonical: &std::path::Path) -> Guard {
    use std::os::unix::ffi::OsStrExt;
    let db = canonical.as_os_str().as_bytes().to_vec();
    let with = |s: &[u8]| [db.as_slice(), s].concat();
    let paths = [db.clone(), with(b"-wal"), with(b"-shm")];
    GUARDED.with(|g| *g.borrow_mut() = Some(paths));
    Guard(PhantomData)
}

impl Drop for Guard {
    fn drop(&mut self) {
        let _ = GUARDED.try_with(|g| *g.borrow_mut() = None);
    }
}

/// Is `path` one of the files guarded on this thread? Never panics (it runs inside SQLite's C call): a thread-local that is being torn
/// down or borrowed reads as "not guarded", which only happens off the reader's worker thread.
fn guarded_here(path: &[u8]) -> bool {
    GUARDED.try_with(|g| g.try_borrow().map(|g| g.as_ref().is_some_and(|ps| ps.iter().any(|p| p == path))).unwrap_or(false)).unwrap_or(false)
}

fn set_errno(e: c_int) {
    // SAFETY: the thread's own errno location.
    #[cfg(target_os = "macos")]
    unsafe {
        *libc::__error() = e;
    }
    // SAFETY: the thread's own errno location.
    #[cfg(target_os = "linux")]
    unsafe {
        *libc::__errno_location() = e;
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let _ = e;
}

unsafe extern "C" fn guarded_open(path: *const c_char, flags: c_int, mode: c_int) -> c_int {
    let orig_ptr = ORIG_OPEN.load(Ordering::SeqCst);
    if orig_ptr == 0 {
        set_errno(libc::ENOSYS);
        return -1;
    }
    // SAFETY: `orig_ptr` is the base VFS's `open` system call, saved at registration, with the contract `(path, flags, mode)`.
    let orig: OpenFn = unsafe { std::mem::transmute::<usize, OpenFn>(orig_ptr) };
    // SAFETY: SQLite passes a NUL-terminated path (checked for null first).
    let guarded = !path.is_null() && guarded_here(unsafe { std::ffi::CStr::from_ptr(path) }.to_bytes());
    if !guarded {
        return unsafe { orig(path, flags, mode) };
    }
    let fd = unsafe { orig(path, flags | libc::O_NONBLOCK | libc::O_NOFOLLOW, mode) };
    if fd < 0 {
        return fd;
    }
    // SAFETY: `fd` is the descriptor just opened; `st` is plain data filled by `fstat`.
    unsafe {
        let mut st: libc::stat = std::mem::zeroed();
        if libc::fstat(fd, &mut st) != 0 || (st.st_mode & libc::S_IFMT) != libc::S_IFREG {
            libc::close(fd);
            set_errno(libc::ENXIO);
            return -1;
        }
        let fl = libc::fcntl(fd, libc::F_GETFL);
        if fl < 0 || libc::fcntl(fd, libc::F_SETFL, fl & !libc::O_NONBLOCK) < 0 {
            libc::close(fd);
            set_errno(libc::EIO);
            return -1;
        }
    }
    fd
}

/// The outcome of [`install`], set once; unset in a process that never installed.
static INSTALLED: OnceLock<bool> = OnceLock::new();

/// Install `delphi_ro` and the guarded `open` system call, once per process. `false` when the platform VFS is missing, its system call
/// cannot be read or replaced, or the registration fails: the reader is then off (rule 2a.d). A second call returns the first outcome
/// and changes nothing.
///
/// # Safety
///
/// SQLite's `xSetSystemCall` is a plain, unsynchronised write to a function pointer that every unix VFS reads on every open, in every
/// thread. The caller must call this before any other thread exists, or at least before any thread can use SQLite: in the `delphi`
/// program, first thing in `main`. It is never called lazily; a process that did not call it has the reader off.
pub(crate) unsafe fn install() -> bool {
    *INSTALLED.get_or_init(|| {
        // SAFETY: plain SQLite calls on names that outlive them, with no other SQLite user running (the caller's contract); the copied
        // struct is leaked, as a registered VFS must live for the process.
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
            // Safe opens of the store's own files (see `guarded_open`). Fail closed if the system call cannot be read or replaced.
            let Some(get) = (*base).xGetSystemCall else { return false };
            let Some(set) = (*base).xSetSystemCall else { return false };
            let Some(orig) = get(base, c"open".as_ptr()) else { return false };
            ORIG_OPEN.store(orig as usize, Ordering::SeqCst);
            // SAFETY: SQLite's `open` system call has the fixed contract `(path, flags, mode) -> fd`; `guarded_open` has it too, and
            // SQLite casts the pointer back to that type before calling it.
            let ours_fn: unsafe extern "C" fn() = std::mem::transmute::<OpenFn, unsafe extern "C" fn()>(guarded_open);
            if set(base, c"open".as_ptr(), Some(ours_fn)) != ffi::SQLITE_OK {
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

/// Did this process install `delphi_ro` successfully, at start-up? Never installs.
pub(crate) fn installed() -> bool {
    INSTALLED.get().copied().unwrap_or(false)
}

/// The unit tests share one process with every other test of this crate, many of which use SQLite on their own threads, so the install
/// runs before `main`, before any thread exists (a platform initialiser, test builds only).
#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
#[used]
#[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__mod_init_func"))]
#[cfg_attr(target_os = "linux", unsafe(link_section = ".init_array"))]
static INSTALL_BEFORE_MAIN: extern "C" fn() = {
    extern "C" fn install_before_main() {
        // SAFETY: runs before `main`, so no other thread exists.
        unsafe { install() };
    }
    install_before_main
};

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
        assert!(installed());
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
        assert!(installed());
        // SAFETY: lookups only.
        unsafe {
            let ours = ffi::sqlite3_vfs_find(c"delphi_ro".as_ptr());
            assert!(!ours.is_null());
            let default = ffi::sqlite3_vfs_find(ptr::null());
            assert!(!default.is_null() && default != ours);
        }
    }

    /// The `open` system call SQLite's base VFS uses now.
    fn sqlite_open() -> OpenFn {
        // SAFETY: lookups of a registered VFS's system call; the pointer has the `open` contract (path, flags, mode).
        unsafe {
            let base = ffi::sqlite3_vfs_find(BASE_NAME.as_ptr());
            let f = ((*base).xGetSystemCall.unwrap())(base, c"open".as_ptr()).unwrap();
            std::mem::transmute::<unsafe extern "C" fn(), OpenFn>(f)
        }
    }

    fn cpath(p: &std::path::Path) -> std::ffi::CString {
        use std::os::unix::ffi::OsStrExt;
        std::ffi::CString::new(p.as_os_str().as_bytes()).unwrap()
    }

    /// Open through SQLite's current `open`; the descriptor is closed. `Ok` when it opened, else the errno.
    fn open_via_sqlite(p: &std::path::Path, flags: c_int) -> Result<(), c_int> {
        let c = cpath(p);
        // SAFETY: a NUL-terminated path; a descriptor we own is closed at once.
        let fd = unsafe { sqlite_open()(c.as_ptr(), flags, 0) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error().raw_os_error().unwrap_or(0));
        }
        // SAFETY: `fd` was just opened by us.
        unsafe { libc::close(fd) };
        Ok(())
    }

    #[test]
    fn the_guarded_open_is_installed_before_main_and_is_what_sqlite_calls() {
        assert!(installed(), "the test build installs before main, as the delphi program does first in main");
        assert_eq!(sqlite_open() as usize, guarded_open as OpenFn as usize);
        assert_ne!(ORIG_OPEN.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn only_the_reader_thread_gets_the_guarded_flags_another_thread_opening_the_same_path_does_not() {
        let dir = tempfile::tempdir().unwrap();
        let canon = std::fs::canonicalize(dir.path()).unwrap();
        let db = canon.join("store.db");
        // The database is a FIFO and the `-wal` a symlink to a regular file: the guard refuses both, a plain open does not.
        // SAFETY: a plain mkfifo in a private temp dir.
        assert_eq!(unsafe { libc::mkfifo(cpath(&db).as_ptr(), 0o600) }, 0);
        let real = canon.join("real");
        std::fs::write(&real, b"x").unwrap();
        let wal = canon.join("store.db-wal");
        std::os::unix::fs::symlink(&real, &wal).unwrap();
        let rd = libc::O_RDONLY | libc::O_NONBLOCK;

        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();
        let reader = {
            let (db, wal) = (db.clone(), wal.clone());
            std::thread::spawn(move || {
                let _g = guard(&db);
                // On the reader's thread: the FIFO is not a regular file and the symlink is not followed.
                assert_eq!(open_via_sqlite(&db, rd), Err(libc::ENXIO));
                assert!(open_via_sqlite(&wal, libc::O_RDONLY).is_err(), "NOFOLLOW is added on the reader thread");
                ready_tx.send(()).unwrap();
                // Keep the guard while the other thread opens the same paths.
                done_rx.recv().unwrap();
            })
        };
        ready_rx.recv().unwrap();
        // Another thread, while the guard is held: its own flags, unchanged (the FIFO opens non-blocking for read, the symlink is
        // followed).
        assert_eq!(open_via_sqlite(&db, rd), Ok(()), "a non-reader thread's open of the guarded database path is untouched");
        assert_eq!(open_via_sqlite(&wal, libc::O_RDONLY), Ok(()), "a non-reader thread's open of the guarded -wal path is untouched");
        done_tx.send(()).unwrap();
        reader.join().unwrap();
        // After the guard is dropped, nothing on any thread is guarded.
        assert!(!guarded_here(cpath(&db).as_bytes()));
    }

    #[test]
    fn the_guard_is_cleared_on_drop_on_its_own_thread() {
        let p = std::path::Path::new("/nonexistent-delphi/store.db");
        {
            let _g = guard(p);
            assert!(guarded_here(b"/nonexistent-delphi/store.db"));
            assert!(guarded_here(b"/nonexistent-delphi/store.db-wal"));
            assert!(guarded_here(b"/nonexistent-delphi/store.db-shm"));
            assert!(!guarded_here(b"/nonexistent-delphi/store.db-journal"));
        }
        assert!(!guarded_here(b"/nonexistent-delphi/store.db"));
    }
}
