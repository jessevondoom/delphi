//! The file operations a durable write is made of, behind one seam (`specs/138b` §20.5, slice A9-W0).
//!
//! Every write of `config.toml` and of the ratified copy that the app's one writer makes goes through an [`Fs`], so a test can record the
//! order of the operations, fail any one of them, and drop the directory operations that were never fsynced (a power loss). [`Real`] is
//! the only implementation outside tests. Reads are plain reads: a read changes nothing a crash could leave half done.

use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

/// The operations of a durable write. Each is one system call or one fixed group of them, so a recording names exactly what ran.
pub trait Fs: Send + Sync {
    /// Create `path` exclusively (never through a link, never over an entry already there), write `bytes` and set `mode`. The bytes are
    /// not fsynced here: [`Fs::fsync_file`] is its own step.
    fn create_new(&self, path: &Path, bytes: &[u8], mode: u32) -> io::Result<()>;
    /// Rename `from` over `to`.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// Rename `from` to `to` only when nothing is at `to` (`renamex_np(RENAME_EXCL)` on macOS, `renameat2(RENAME_NOREPLACE)` on Linux).
    fn rename_noreplace(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// Remove `path`.
    fn unlink(&self, path: &Path) -> io::Result<()>;
    /// Fsync the directory `dir`, so the names created, renamed and removed in it survive a power loss.
    fn fsync_dir(&self, dir: &Path) -> io::Result<()>;
    /// Fsync the file at `path` (its bytes and its metadata).
    fn fsync_file(&self, path: &Path) -> io::Result<()>;
    /// A step that is not a file operation, named where it happens (the write fence raised, a reply decided), so a recording shows
    /// where it falls among the operations. Nothing is done.
    fn note(&self, _what: &str) {}
}

/// The file system itself.
#[derive(Debug, Default, Clone, Copy)]
pub struct Real;

impl Fs for Real {
    fn create_new(&self, path: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
        let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(path)?;
        f.write_all(bytes)?;
        f.set_permissions(std::fs::Permissions::from_mode(mode))
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }

    fn rename_noreplace(&self, from: &Path, to: &Path) -> io::Result<()> {
        rename_noreplace(from, to)
    }

    fn unlink(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    fn fsync_dir(&self, dir: &Path) -> io::Result<()> {
        std::fs::File::open(dir)?.sync_all()
    }

    fn fsync_file(&self, path: &Path) -> io::Result<()> {
        std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW).open(path)?.sync_all()
    }
}

fn c_path(p: &Path) -> io::Result<std::ffi::CString> {
    use std::os::unix::ffi::OsStrExt;
    std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "a path holds a NUL byte"))
}

/// A rename that never replaces an entry: `EEXIST` when one is at `to`.
pub fn rename_noreplace(from: &Path, to: &Path) -> io::Result<()> {
    let (f, t) = (c_path(from)?, c_path(to)?);
    #[cfg(target_vendor = "apple")]
    // SAFETY: two NUL-terminated paths that live across the call.
    let rc = unsafe { libc::renamex_np(f.as_ptr(), t.as_ptr(), libc::RENAME_EXCL) };
    #[cfg(any(target_os = "linux", target_os = "android"))]
    // SAFETY: as above; `AT_FDCWD` makes both paths relative to the working directory as `rename` does.
    let rc = unsafe { libc::renameat2(libc::AT_FDCWD, f.as_ptr(), libc::AT_FDCWD, t.as_ptr(), libc::RENAME_NOREPLACE as _) };
    #[cfg(not(any(target_vendor = "apple", target_os = "linux", target_os = "android")))]
    // SAFETY: as above. A hard link fails with `EEXIST` when `to` exists, and the unlink below then removes the old name.
    let rc = unsafe {
        let r = libc::link(f.as_ptr(), t.as_ptr());
        if r == 0 {
            libc::unlink(f.as_ptr())
        } else {
            r
        }
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Replace `path` by a temporary file in the same directory: create it, fsync it, rename it over `path`, fsync the directory. The
/// temporary file is removed again when a step fails before the rename.
pub fn replace(fs: &dyn Fs, path: &Path, bytes: &[u8], mode: u32) -> io::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = crate::tempname::fresh_path(dir, &format!(".{name}"), ".tmp");
    if let Err(e) = fs.create_new(&tmp, bytes, mode).and_then(|_| fs.fsync_file(&tmp)).and_then(|_| fs.rename(&tmp, path)) {
        let _ = fs.unlink(&tmp);
        return Err(e);
    }
    fs.fsync_dir(dir)
}

/// Remove `path` (nothing there is fine), then fsync its directory.
pub fn remove(fs: &dyn Fs, path: &Path) -> io::Result<()> {
    match fs.unlink(path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    fs.fsync_dir(path.parent().unwrap_or_else(|| Path::new(".")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rename_that_cannot_replace_refuses_an_existing_entry_and_leaves_both() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (d.path().join("a"), d.path().join("b"));
        std::fs::write(&a, "new").unwrap();
        std::fs::write(&b, "old").unwrap();
        let e = rename_noreplace(&a, &b).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AlreadyExists, "{e}");
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "old");
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "new");
        std::fs::remove_file(&b).unwrap();
        rename_noreplace(&a, &b).unwrap();
        assert!(!a.exists());
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "new");
    }

    #[test]
    fn replace_keeps_the_mode_asked_for_and_leaves_no_temporary_file() {
        use std::os::unix::fs::MetadataExt;
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("f.toml");
        std::fs::write(&p, "a").unwrap();
        replace(&Real, &p, b"b", 0o640).unwrap();
        assert_eq!(std::fs::read(&p).unwrap(), b"b");
        assert_eq!(std::fs::metadata(&p).unwrap().mode() & 0o777, 0o640);
        assert_eq!(std::fs::read_dir(d.path()).unwrap().count(), 1);
        remove(&Real, &p).unwrap();
        remove(&Real, &p).unwrap();
        assert!(!p.exists());
    }
}
