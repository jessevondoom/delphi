//! The rooted, create-exclusive writer of `propose_spec` (`specs/126` §15 rule 5).
//!
//! The root is a directory the caller names from the daemon's project record, never the process's folder. Every segment
//! below it is opened with `O_NOFOLLOW` (missing directories are made one at a time and opened the same way), so a link
//! planted in the path before or during the call cannot redirect the write: the file is published in the directory that was
//! opened. The bytes go to a private temporary file in that directory, are flushed, and are published with a hard link, which fails
//! when the name exists, whoever made it and whenever; the temporary name is then removed. No file is ever replaced, and an
//! error or a passed deadline leaves no file at the name and no temporary file.

use delphi_core::pathguard::{resolve_nofollow_opts, Access, Denied};
use std::ffi::CString;
use std::io::Write;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::Path;
use std::time::Instant;

/// Why the writer did not publish.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    /// The name exists (before the call, or made by another writer during it).
    Exists,
    /// A segment of the path is a link, or not a directory.
    Link,
    /// The deadline passed before the file was published.
    Timeout,
    /// The record could not be written; nothing was created.
    Record(String),
    Io(String),
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::Exists => write!(f, "the file exists; this tool never replaces a file"),
            WriteError::Link => write!(f, "a segment of the path is a link or not a directory"),
            WriteError::Timeout => write!(f, "the write timed out; no file was created"),
            WriteError::Record(e) => write!(f, "the provenance record could not be written, so nothing was created: {}", e),
            WriteError::Io(e) => write!(f, "{}", e),
        }
    }
}

fn denied(d: Denied) -> WriteError {
    match d {
        Denied::Symlink => WriteError::Link,
        Denied::NotRegular | Denied::HardLink | Denied::ProtectedInode => WriteError::Exists,
        other => WriteError::Io(format!("{:?}", other)),
    }
}

/// A test's chance to act between the check and the publication.
pub(crate) type Between<'a> = Option<&'a dyn Fn()>;

/// Whether `rel` names an existing file under `root`, opened without following a link.
pub fn exists(root: &Path, rel: &str) -> Result<bool, WriteError> {
    match resolve_nofollow_opts(root, rel, Access::Write, &Default::default(), false) {
        Ok(r) => Ok(r.file.is_some()),
        Err(Denied::NotFound) => Ok(false),
        Err(d) => Err(denied(d)),
    }
}

/// Read the file `rel` under `root` without following a link.
pub fn read(root: &Path, rel: &str, max: usize) -> Result<Vec<u8>, WriteError> {
    let r = resolve_nofollow_opts(root, rel, Access::Read, &Default::default(), false).map_err(denied)?;
    let (bytes, truncated) = r.read(max).map_err(|e| WriteError::Io(e.to_string()))?;
    if truncated {
        return Err(WriteError::Io("the file is over the size limit".into()));
    }
    Ok(bytes)
}

/// Create `rel` under `root` with `bytes`, failing if it exists. `record` runs after the checks and before anything is
/// created; if it fails, nothing is created. Only [`super::publish`] calls this: it holds the destination's lock, and the
/// temporary file is named for this call alone, so two writers never share one.
pub(super) fn create_exclusive(root: &Path, rel: &str, bytes: &[u8], deadline: Option<Instant>, record: impl FnOnce() -> Result<(), String>, between: Between) -> Result<(), WriteError> {
    let late = || deadline.is_some_and(|d| Instant::now() >= d);
    if late() {
        return Err(WriteError::Timeout); // before any directory is made
    }
    let r = resolve_nofollow_opts(root, rel, Access::Write, &Default::default(), true).map_err(denied)?;
    if r.file.is_some() {
        return Err(WriteError::Exists);
    }
    if late() {
        return Err(WriteError::Timeout); // before the record
    }
    record().map_err(WriteError::Record)?;
    let dirfd = r.dir.as_raw_fd();
    // A private temporary name per call (process, then a counter), made with O_EXCL: it is never a name another writer holds, and
    // a file a crashed writer left is never reused or removed here. It is short and does not carry the target's name, so a long
    // target name cannot push it past the file-name limit.
    static CALLS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let tmpc = CString::new(format!(".dsw-{}-{}.tmp", std::process::id(), CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed))).map_err(|_| WriteError::Io("nul in name".into()))?;
    let namec = CString::new(r.name.as_bytes()).map_err(|_| WriteError::Io("nul in name".into()))?;
    // SAFETY: openat on a directory descriptor this function holds, with a NUL-terminated name.
    let fd = unsafe { libc::openat(dirfd, tmpc.as_ptr(), libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW | libc::O_CLOEXEC, 0o644 as libc::c_uint) };
    if fd < 0 {
        return Err(WriteError::Io(std::io::Error::last_os_error().to_string()));
    }
    // SAFETY: `fd` was just opened and is owned here alone.
    let mut f = std::fs::File::from(unsafe { OwnedFd::from_raw_fd(fd) });
    // SAFETY: unlinkat of the temporary name in the held directory.
    let remove_tmp = || unsafe {
        libc::unlinkat(dirfd, tmpc.as_ptr(), 0);
    };
    if let Err(e) = f.write_all(bytes).and_then(|_| f.sync_all()) {
        remove_tmp();
        return Err(WriteError::Io(e.to_string()));
    }
    drop(f);
    if let Some(hook) = between {
        hook();
    }
    if late() {
        remove_tmp();
        return Err(WriteError::Timeout);
    }
    // SAFETY: linkat within the held directory; it fails with EEXIST when the name exists, and never replaces it.
    let linked = unsafe { libc::linkat(dirfd, tmpc.as_ptr(), dirfd, namec.as_ptr(), 0) };
    let err = std::io::Error::last_os_error();
    remove_tmp();
    if linked != 0 {
        return Err(if err.raw_os_error() == Some(libc::EEXIST) { WriteError::Exists } else { WriteError::Io(err.to_string()) });
    }
    // SAFETY: fsync of the held directory, so the new name is durable.
    unsafe { libc::fsync(dirfd) };
    Ok(())
}
