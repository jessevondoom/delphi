//! The delivery manifest (spec 074, amendment 074-A1, item (b); slice S7 part 2).
//!
//! `delivery-manifest.json` records, per host and root, what Delphi itself delivered: the host, the root's real path and identity
//! (device and inode), the source (path, ref, source-tree sha256) and, for every payload file, its relative path, sha256 and
//! mode, with state `verified`. It is the only authority for removal, so it is never built from a scan of the tree:
//!
//! * [`deliver`] pins the root directory, walks every parent with no-follow `openat`, and creates each payload file (temp file,
//!   rename) and reads it back by hash relative to those verified directory descriptors, so a link planted in a parent never
//!   leads a write, a rename or a read-back out of the root. Only when every destination reads back as written does it publish
//!   the manifest (temp file, rename, directory fsync). Any failure before the rename leaves the previous manifest as it was.
//! * The rename is the publication point. If the directory sync after it fails, [`DeliverError::PublishedDurabilityUncertain`]
//!   says so: the manifest is published, only its durability is unproven.
//! * Removal authority moves only when a new verified manifest is published. A journal (`pending_update`), a retry or an
//!   observation never moves it: [`authority`] reads the published manifest and nothing else.
//! * After an interruption that cannot be attributed, the old manifest stays, and [`removable`] covers only the files whose
//!   sha256 still equals the digest the old manifest recorded for them.
//! * [`read`] is strict: one no-follow, non-blocking open, then the file type, owner (the current user), permissions and the
//!   parent's owner are checked on that descriptor, and at most `MAX_BYTES + 1` are read from it.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::ffi::CString;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};

/// The manifest's file name.
pub const FILE: &str = "delivery-manifest.json";
/// The state of a manifest that was published after read-back.
pub const VERIFIED: &str = "verified";
/// The most a manifest may hold; a larger file is refused on read and never published.
pub const MAX_BYTES: u64 = 4 * 1024 * 1024;

/// Where the delivered tree came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    pub path: String,
    #[serde(rename = "ref")]
    pub git_ref: String,
    /// The sha256 of the source tree (the digest of the sorted payload list), as the caller computed it.
    pub tree_sha256: String,
}

/// One delivered file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Payload {
    /// Relative to the root, with no `..` and no absolute prefix.
    pub path: String,
    pub sha256: String,
    pub mode: u32,
    /// Where this file's verified bytes came from, when that is not the manifest's own `source`: an entry carried forward from an
    /// earlier verified manifest keeps that manifest's provenance (spec 074-A1 (b), S7 part 3), so old bytes are never credited
    /// to a newer source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<Source>,
}

/// The published record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub host: String,
    /// The root's real path as text. When the path is not valid UTF-8 this is only a lossy display form and `root_b64` holds the
    /// exact bytes; use [`Manifest::root_path`] to compare.
    pub root: String,
    /// The root's exact bytes (standard base64), present only when the path is not valid UTF-8.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_b64: Option<String>,
    pub root_dev: u64,
    pub root_ino: u64,
    pub source: Source,
    pub files: Vec<Payload>,
    pub state: String,
}

impl Manifest {
    /// The root exactly as recorded: the exact bytes when stored, else the text. `None` when the bytes field is not valid base64.
    pub fn root_path(&self) -> Option<PathBuf> {
        use base64::Engine as _;
        use std::os::unix::ffi::OsStringExt;
        match &self.root_b64 {
            Some(b) => base64::engine::general_purpose::STANDARD.decode(b).ok().map(|v| PathBuf::from(std::ffi::OsString::from_vec(v))),
            None => Some(PathBuf::from(&self.root)),
        }
    }
}

/// The (text, exact-bytes) forms of a root: the bytes are stored only when the text does not round-trip.
fn root_forms(real: &Path) -> (String, Option<String>) {
    use base64::Engine as _;
    use std::os::unix::ffi::OsStrExt;
    match real.to_str() {
        Some(s) => (s.to_string(), None),
        None => (real.to_string_lossy().into_owned(), Some(base64::engine::general_purpose::STANDARD.encode(real.as_os_str().as_bytes()))),
    }
}

/// A file to deliver: its relative path, content and mode.
pub struct Item<'a> {
    pub path: &'a str,
    pub bytes: &'a [u8],
    pub mode: u32,
}

/// Why [`deliver`] did not return a manifest.
#[derive(Debug)]
pub enum DeliverError {
    /// Nothing was published; the previous manifest, if any, stands.
    Failed(std::io::Error),
    /// The manifest was renamed into place (it is now the authority), but syncing its directory failed, so a crash could still
    /// lose it. Retrying the delivery is safe and settles it.
    PublishedDurabilityUncertain(Box<Manifest>, std::io::Error),
}

impl From<std::io::Error> for DeliverError {
    fn from(e: std::io::Error) -> Self {
        DeliverError::Failed(e)
    }
}

impl std::fmt::Display for DeliverError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DeliverError::Failed(e) => write!(f, "the delivery failed and no manifest was published: {e}"),
            DeliverError::PublishedDurabilityUncertain(_, e) => {
                write!(f, "the delivery manifest was published, but syncing its folder failed ({e}); its durability is uncertain, repeat the delivery")
            }
        }
    }
}

impl std::error::Error for DeliverError {}

/// Test seams of [`deliver_with`]; the public [`deliver`] uses none.
#[derive(Default)]
struct Hooks<'a> {
    /// Runs after every payload file is written and before any is read back.
    after_writes: Option<&'a dyn Fn()>,
    /// Makes the sync of the manifest's folder fail.
    fail_manifest_sync: bool,
}

/// The sha256 of `bytes`, in hex.
pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn bad(msg: impl Into<String>) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, msg.into())
}

/// The folder (relative to the data directory) and file of the manifest of `host` for `root`: one folder per host and root.
pub(crate) fn manifest_rel(host: &str, root: &Path) -> PathBuf {
    let host: String = host.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
    let key = sha256(std::os::unix::ffi::OsStrExt::as_bytes(root.as_os_str()));
    Path::new("delivery").join(format!("{host}-{}", &key[..16])).join(FILE)
}

/// Where the manifest of `host` for `root` lives under `data_dir`.
pub fn manifest_path(data_dir: &Path, host: &str, root: &Path) -> PathBuf {
    data_dir.join(manifest_rel(host, root))
}

/// A relative path that stays inside the root: normal components only.
pub(crate) fn checked_rel(rel: &str) -> std::io::Result<&Path> {
    let p = Path::new(rel);
    if rel.is_empty() || !p.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(bad(format!("payload path {rel:?} is not a plain relative path")));
    }
    Ok(p)
}

// ---- descriptor-relative file system access -------------------------------------------------------------------------------

pub(crate) fn cstr(name: &std::ffi::OsStr) -> std::io::Result<CString> {
    use std::os::unix::ffi::OsStrExt;
    CString::new(name.as_bytes()).map_err(|_| bad("a path holds a NUL byte"))
}

pub(crate) fn openat(dir: RawFd, name: &std::ffi::OsStr, flags: libc::c_int, mode: u32) -> std::io::Result<OwnedFd> {
    let c = cstr(name)?;
    // SAFETY: `c` is a valid NUL-terminated string and the descriptor returned is owned here.
    let fd = unsafe { libc::openat(dir, c.as_ptr(), flags | libc::O_CLOEXEC, mode as libc::c_uint) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: `fd` is a fresh, valid descriptor nobody else owns.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

pub(crate) fn meta(fd: &OwnedFd) -> std::io::Result<std::fs::Metadata> {
    std::fs::File::from(fd.try_clone()?).metadata()
}

fn euid() -> u32 {
    // SAFETY: geteuid has no preconditions.
    unsafe { libc::geteuid() }
}

/// A directory opened by path (the final component never a link), to be used as the pinned base of everything after it.
pub(crate) fn open_dir(path: &Path) -> std::io::Result<OwnedFd> {
    openat(libc::AT_FDCWD, path.as_os_str(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW, 0)
}

/// The one rule for a folder that holds the manifest (the data directory and every folder below it), used by the writer and the
/// reader alike so the writer never publishes what [`authority`] would refuse: owned by the current user, no group or other write.
pub(crate) fn check_dir(dir: &OwnedFd) -> std::io::Result<()> {
    let m = meta(dir)?;
    if m.uid() != euid() {
        return Err(bad("a delivery manifest folder is owned by someone else"));
    }
    if m.mode() & 0o022 != 0 {
        return Err(bad("a delivery manifest folder is writable by group or others"));
    }
    if crate::host_install::acl_grants_write(dir) {
        return Err(bad("a delivery manifest folder has an access list that lets another user write it"));
    }
    Ok(())
}

/// The same rule for the manifest file itself (the reader checks it, and the writer checks the staged file before the rename):
/// a regular file, ours, owner-only, and with no access list that lets another user write or read it.
pub(crate) fn check_file(fd: &OwnedFd) -> std::io::Result<()> {
    let md = meta(fd)?;
    if !md.is_file() {
        return Err(bad("the delivery manifest is not a regular file"));
    }
    if md.uid() != euid() {
        return Err(bad("the delivery manifest is owned by someone else"));
    }
    if md.permissions().mode() & 0o077 != 0 {
        return Err(bad("the delivery manifest is readable or writable by others"));
    }
    if crate::host_install::acl_grants_write(fd) {
        return Err(bad("the delivery manifest has an access list that lets another user write it"));
    }
    if crate::host_install::acl_grants_read(fd) {
        return Err(bad("the delivery manifest has an access list that lets another user read it"));
    }
    Ok(())
}

#[cfg(test)]
thread_local! {
    /// Test seams of [`sync_parent`]: fail the next sync, and count the syncs made.
    static FAIL_NEXT_PARENT_SYNC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static PARENT_SYNCS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Syncs a folder that gained an entry on the write path.
fn sync_parent(dir: &OwnedFd) -> std::io::Result<()> {
    #[cfg(test)]
    {
        PARENT_SYNCS.with(|c| c.set(c.get() + 1));
        if FAIL_NEXT_PARENT_SYNC.with(|c| c.replace(false)) {
            return Err(std::io::Error::other("injected parent sync failure"));
        }
    }
    fsync_dir(dir)
}

/// Walks `rel` below `base` one component at a time with `openat(O_NOFOLLOW)`, making missing folders (owner-only) when `create`.
/// On the creating walk every parent is synced, whether the child was made now or already there: an earlier try may have made it
/// and failed its sync, and a retry must not skip it. With `trusted`, every folder opened must pass [`check_dir`].
pub(crate) fn walk(base: &OwnedFd, rel: &Path, create: bool, trusted: bool) -> std::io::Result<OwnedFd> {
    let mut dir = base.try_clone()?;
    for c in rel.components() {
        let Component::Normal(name) = c else { return Err(bad("a path is not plain and relative")) };
        if create {
            let cn = cstr(name)?;
            // SAFETY: `cn` is a valid C string and `dir` a live descriptor.
            if unsafe { libc::mkdirat(dir.as_raw_fd(), cn.as_ptr(), 0o700) } != 0 {
                let e = std::io::Error::last_os_error();
                if e.kind() != std::io::ErrorKind::AlreadyExists {
                    return Err(e);
                }
            }
            sync_parent(&dir)?;
        }
        dir = openat(dir.as_raw_fd(), name, libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW, 0)?;
        if trusted {
            check_dir(&dir)?;
        }
    }
    Ok(dir)
}

fn is_link_at(dir: &OwnedFd, leaf: &std::ffi::OsStr) -> bool {
    let Ok(c) = cstr(leaf) else { return false };
    // SAFETY: a zeroed `stat` is valid output storage; `c` and `dir` are valid.
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    let r = unsafe { libc::fstatat(dir.as_raw_fd(), c.as_ptr(), &mut st, libc::AT_SYMLINK_NOFOLLOW) };
    r == 0 && (st.st_mode & libc::S_IFMT) == libc::S_IFLNK
}

pub(crate) fn fsync_dir(dir: &OwnedFd) -> std::io::Result<()> {
    std::fs::File::from(dir.try_clone()?).sync_all()
}

/// Writes `bytes` as `leaf` in `dir` through a fresh exclusive temp file in the same folder and renames it into place (the
/// publication point). The folder is not synced here. With `check`, the staged file must pass [`check_file`] before the rename, so
/// a file the reader would refuse (for instance one that inherited an access list from its folder) is never published.
pub(crate) fn stage_and_rename(dir: &OwnedFd, leaf: &std::ffi::OsStr, bytes: &[u8], mode: u32, check: bool) -> std::io::Result<()> {
    stage_and_rename_if(dir, leaf, bytes, mode, check, &|| Ok(()))
}

/// [`stage_and_rename`], with `ready` asked once the staged file is complete and synced, immediately before the rename: an error
/// there removes the staged file and renames nothing.
pub(crate) fn stage_and_rename_if(dir: &OwnedFd, leaf: &std::ffi::OsStr, bytes: &[u8], mode: u32, check: bool, ready: &dyn Fn() -> std::io::Result<()>) -> std::io::Result<()> {
    let flags = libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL | libc::O_NOFOLLOW;
    let mut last = None;
    let (tmp, fd) = 'name: {
        for _ in 0..64 {
            let tmp = delphi_core::tempname::fresh_path(Path::new(""), ".delphi-deliver", ".tmp").into_os_string();
            match openat(dir.as_raw_fd(), &tmp, flags, 0o600) {
                Ok(fd) => break 'name (tmp, fd),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => last = Some(e),
                Err(e) => return Err(e),
            }
        }
        return Err(last.unwrap_or_else(|| bad("no fresh temporary name")));
    };
    let mut f = std::fs::File::from(fd);
    let done = (|| {
        // right after creation, before any byte is written: an access list inherited from the folder must not expose the temp copy
        if check {
            check_file(&OwnedFd::from(f.try_clone()?))?;
        }
        f.write_all(bytes)?;
        f.set_permissions(std::fs::Permissions::from_mode(mode & 0o777))?;
        f.sync_all()?;
        if check {
            check_file(&OwnedFd::from(f.try_clone()?))?;
        }
        Ok(())
    })();
    drop(f);
    let renamed = done.and_then(|()| ready()).and_then(|()| {
        let (from, to) = (cstr(&tmp)?, cstr(leaf)?);
        // SAFETY: both are valid C strings and `dir` is a live descriptor for both ends.
        if unsafe { libc::renameat(dir.as_raw_fd(), from.as_ptr(), dir.as_raw_fd(), to.as_ptr()) } < 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    });
    if renamed.is_err() {
        if let Ok(c) = cstr(&tmp) {
            // SAFETY: valid C string and live descriptor; the result is not needed.
            unsafe { libc::unlinkat(dir.as_raw_fd(), c.as_ptr(), 0) };
        }
    }
    renamed
}

/// The hash of the regular file `leaf` in `dir`, opened no-follow and non-blocking and typed on the descriptor; `None` for
/// anything else (missing, a link, a pipe, a folder).
fn hash_at(dir: &OwnedFd, leaf: &std::ffi::OsStr) -> Option<String> {
    let fd = openat(dir.as_raw_fd(), leaf, libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK, 0).ok()?;
    if !meta(&fd).ok()?.is_file() {
        return None;
    }
    let mut buf = Vec::new();
    std::fs::File::from(fd).read_to_end(&mut buf).ok()?;
    Some(sha256(&buf))
}

/// The hash of the regular file `rel` below the pinned `root`, every parent walked no-follow.
fn hash_below(root: &OwnedFd, rel: &Path) -> Option<String> {
    let dir = walk(root, rel.parent()?, false, false).ok()?;
    hash_at(&dir, rel.file_name()?)
}

// ---- the manifest -----------------------------------------------------------------------------------------------------------

/// Delivers `items` into `root`, reads every destination back by hash and, only when all match, publishes a new verified
/// manifest at [`manifest_path`]. On any failure before the rename nothing is published and the previous manifest is untouched.
pub fn deliver(data_dir: &Path, host: &str, root: &Path, source: Source, items: &[Item<'_>]) -> Result<Manifest, DeliverError> {
    deliver_with(data_dir, host, root, source, items, &Hooks::default())
}

fn deliver_with(data_dir: &Path, host: &str, root: &Path, source: Source, items: &[Item<'_>], hooks: &Hooks<'_>) -> Result<Manifest, DeliverError> {
    let real = std::fs::canonicalize(root)?;
    // the manifest's folder chain is made and checked first, with the reader's own rule, so nothing is written to the root when
    // the manifest could not be published (or would be refused by `authority`) anyway
    let folder = manifest_folder(data_dir, host, &real)?;
    let root_fd = open_dir(&real)?;
    let rm = meta(&root_fd)?;
    let mut dirs: HashMap<PathBuf, OwnedFd> = HashMap::new();
    let mut ids: HashMap<PathBuf, (u64, u64)> = HashMap::new();
    let mut files = Vec::with_capacity(items.len());
    for item in items {
        let rel = checked_rel(item.path)?;
        let (parent, leaf) = (rel.parent().unwrap_or(Path::new("")), rel.file_name().ok_or_else(|| bad("a payload has no file name"))?);
        if !dirs.contains_key(parent) {
            let fd = walk(&root_fd, parent, true, false)?;
            let md = meta(&fd)?;
            ids.insert(parent.to_path_buf(), (md.dev(), md.ino()));
            dirs.insert(parent.to_path_buf(), fd);
        }
        let dir = &dirs[parent];
        if is_link_at(dir, leaf) {
            return Err(bad(format!("{} is a link; Delphi does not write through it", item.path)).into());
        }
        stage_and_rename(dir, leaf, item.bytes, item.mode, false)?;
        fsync_dir(dir)?;
        files.push(Payload { path: item.path.to_string(), sha256: sha256(item.bytes), mode: item.mode & 0o777, source: None });
    }
    if let Some(f) = hooks.after_writes {
        f();
    }
    // read-back from scratch: the root path must still name the pinned root, and every destination is reached again from the pinned
    // root by no-follow opens, through a parent that is the very directory written into (same device and inode), then hashed
    let again = meta(&open_dir(&real)?)?;
    if (again.dev(), again.ino()) != (rm.dev(), rm.ino()) {
        return Err(bad("the root no longer names the folder that was written into; no manifest was published").into());
    }
    for p in &files {
        let rel = Path::new(&p.path);
        let parent = rel.parent().unwrap_or(Path::new(""));
        let dir = walk(&root_fd, parent, false, false)?;
        let md = meta(&dir)?;
        if ids.get(parent) != Some(&(md.dev(), md.ino())) {
            return Err(bad(format!("the folder of {} was moved or replaced during the delivery; no manifest was published", p.path)).into());
        }
        if hash_at(&dir, rel.file_name().unwrap_or_default()).as_deref() != Some(p.sha256.as_str()) {
            return Err(bad(format!("{} did not read back as written; no manifest was published", p.path)).into());
        }
    }
    let (root_text, root_b64) = root_forms(&real);
    let m = Manifest {
        host: host.to_string(),
        root: root_text,
        root_b64,
        root_dev: rm.dev(),
        root_ino: rm.ino(),
        source,
        files,
        state: VERIFIED.to_string(),
    };
    publish(&folder, m, hooks.fail_manifest_sync, &|| Ok(()))
}

/// Publishes `m` in its pinned, checked `folder`: temp file, the reader's file rule on the staged copy, rename, folder fsync.
fn publish(folder: &OwnedFd, m: Manifest, fail_sync: bool, ready: &dyn Fn() -> std::io::Result<()>) -> Result<Manifest, DeliverError> {
    let mut json = serde_json::to_vec_pretty(&m).map_err(std::io::Error::other)?;
    json.push(b'\n');
    if json.len() as u64 > MAX_BYTES {
        return Err(bad("the manifest would exceed its size limit; none was published").into());
    }
    stage_and_rename_if(folder, std::ffi::OsStr::new(FILE), &json, 0o600, true, ready)?;
    // published: from here on a failure is no longer "nothing was published"
    let synced = if fail_sync { Err(std::io::Error::other("injected folder sync failure")) } else { fsync_dir(folder) };
    match synced {
        Ok(()) => Ok(m),
        Err(e) => Err(DeliverError::PublishedDurabilityUncertain(Box::new(m), e)),
    }
}

/// The pinned, checked folder that holds the manifest of `host` for the real root `real` (made when missing, every parent synced).
pub(crate) fn manifest_folder(data_dir: &Path, host: &str, real: &Path) -> std::io::Result<OwnedFd> {
    let data_fd = open_dir(data_dir)?;
    check_dir(&data_fd)?;
    let rel = manifest_rel(host, real);
    walk(&data_fd, rel.parent().unwrap_or(Path::new("")), true, true)
}

/// Spec 074-A1 (b), a host-produced payload: publishes a verified manifest for files the host's own command wrote. The caller
/// ([`crate::host_payload::finish`]) passes only files it read back, no-follow from the pinned root whose identity is `root_id`,
/// with the digest of the release's expected payload for that path (or the digest the previous verified manifest recorded for
/// it): never a file only because a scan found it. Published by temp file, rename and folder fsync, like [`deliver`]; `ready` is
/// asked immediately before the rename (the caller's last check that the root still binds), and an error there publishes nothing.
pub(crate) fn publish_verified(data_dir: &Path, host: &str, real: &Path, root_id: (u64, u64), source: Source, files: Vec<Payload>, ready: &dyn Fn() -> std::io::Result<()>) -> Result<Manifest, DeliverError> {
    for p in &files {
        checked_rel(&p.path)?;
    }
    let folder = manifest_folder(data_dir, host, real)?;
    let (root_text, root_b64) = root_forms(real);
    let m = Manifest { host: host.to_string(), root: root_text, root_b64, root_dev: root_id.0, root_ino: root_id.1, source, files, state: VERIFIED.to_string() };
    publish(&folder, m, false, ready)
}

/// Reads the manifest `name` in the pinned folder `dir` strictly: one no-follow, non-blocking open; then on that descriptor the
/// type (regular), owner (the current user) and permissions (owner-only) are checked, as is the folder's owner; at most
/// `MAX_BYTES + 1` bytes are read from it, and more is refused. The shape is known and the state is `verified`.
pub(crate) fn read_in(dir: &OwnedFd, name: &std::ffi::OsStr) -> std::io::Result<Manifest> {
    check_dir(dir)?;
    let fd = openat(dir.as_raw_fd(), name, libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK, 0)?;
    check_file(&fd)?;
    let mut buf = Vec::new();
    std::fs::File::from(fd).take(MAX_BYTES + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > MAX_BYTES {
        return Err(bad("the delivery manifest is over its size limit"));
    }
    let m: Manifest = serde_json::from_slice(&buf).map_err(|e| bad(format!("the delivery manifest is malformed: {e}")))?;
    if m.state != VERIFIED {
        return Err(bad(format!("the delivery manifest state is {:?}, not {VERIFIED:?}", m.state)));
    }
    for p in &m.files {
        checked_rel(&p.path)?;
    }
    Ok(m)
}

/// Reads a manifest strictly (see [`read_in`]); the folder holding it is opened with no-follow on its last component.
pub fn read(path: &Path) -> std::io::Result<Manifest> {
    let dir = open_dir(path.parent().ok_or_else(|| bad("the manifest path has no folder"))?)?;
    read_in(&dir, path.file_name().ok_or_else(|| bad("the manifest path has no file name"))?)
}

/// Reads the regular file `rel` below the folder `base` (a trusted anchor, such as the home folder), confined: every component of
/// `rel` opened with no-follow from its pinned parent, the file opened no-follow and non-blocking, its type checked on that very
/// descriptor (a FIFO, device, folder or link is refused, never read), and at most `max` bytes read (more is refused).
pub fn read_below(base: &Path, rel: &Path, max: u64) -> std::io::Result<Vec<u8>> {
    let base = std::fs::canonicalize(base)?;
    let p = checked_rel(rel.to_str().ok_or_else(|| bad("a path that is not UTF-8"))?)?;
    let leaf = p.file_name().ok_or_else(|| bad("a path with no file name"))?;
    let dir = walk(&open_dir(&base)?, p.parent().unwrap_or(Path::new("")), false, false)?;
    let fd = openat(dir.as_raw_fd(), leaf, libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK, 0)?;
    if !meta(&fd)?.is_file() {
        return Err(bad("not a regular file"));
    }
    let mut buf = Vec::new();
    std::fs::File::from(fd).take(max.saturating_add(1)).read_to_end(&mut buf)?;
    if buf.len() as u64 > max {
        return Err(bad("over its size limit"));
    }
    Ok(buf)
}

/// The removal authority for `host` and `root`: the published manifest, when it reads strictly (every folder below the data
/// directory walked no-follow) and still names this very root (same real path, same device and inode). Nothing else (journal,
/// retry, observation) confers or moves it.
pub fn authority(data_dir: &Path, host: &str, root: &Path) -> Option<Manifest> {
    let real = std::fs::canonicalize(root).ok()?;
    let rel = manifest_rel(host, &real);
    let data_fd = open_dir(data_dir).ok()?;
    check_dir(&data_fd).ok()?;
    let folder = walk(&data_fd, rel.parent()?, false, true).ok()?;
    let m = read_in(&folder, rel.file_name()?).ok()?;
    let md = meta(&open_dir(&real).ok()?).ok()?;
    (m.host == host && m.root_path().as_deref() == Some(real.as_path()) && m.root_dev == md.dev() && m.root_ino == md.ino()).then_some(m)
}

/// The relative paths under `root` that `old` may remove: regular files (never links, no parent a link) whose sha256 still
/// equals the digest `old` recorded for that path. A changed, replaced or missing file is left alone.
pub fn removable(old: &Manifest, root: &Path) -> Vec<String> {
    let Ok(root_fd) = open_dir(root) else { return Vec::new() };
    old.files
        .iter()
        .filter(|p| checked_rel(&p.path).is_ok() && hash_below(&root_fd, Path::new(&p.path)).as_deref() == Some(p.sha256.as_str()))
        .map(|p| p.path.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn src() -> Source {
        Source { path: "/src".into(), git_ref: "main".into(), tree_sha256: "t".into() }
    }
    fn item<'a>(path: &'a str, bytes: &'a [u8]) -> Item<'a> {
        Item { path, bytes, mode: 0o644 }
    }
    fn dirs() -> (tempfile::TempDir, tempfile::TempDir) {
        (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap())
    }

    #[test]
    fn publishes_after_read_back_and_records_everything() {
        let (data, root) = dirs();
        let m = deliver(data.path(), "copilot", root.path(), src(), &[item("a.txt", b"one"), item("d/b.txt", b"two")]).unwrap();
        assert_eq!(m.state, VERIFIED);
        assert_eq!(m.files[1].path, "d/b.txt");
        assert_eq!(m.files[0].sha256, sha256(b"one"));
        assert_eq!(std::fs::read(root.path().join("d/b.txt")).unwrap(), b"two");
        let back = authority(data.path(), "copilot", root.path()).unwrap();
        assert_eq!(back, m);
        let md = std::fs::metadata(std::fs::canonicalize(root.path()).unwrap()).unwrap();
        assert_eq!((back.root_dev, back.root_ino), (md.dev(), md.ino()));
    }

    #[test]
    fn a_failed_delivery_publishes_nothing_and_keeps_the_old_manifest() {
        let (data, root) = dirs();
        let old = deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).unwrap();
        symlink("/etc/hosts", root.path().join("l")).unwrap();
        assert!(deliver(data.path(), "h", root.path(), src(), &[item("a", b"2"), item("l", b"x")]).is_err());
        assert!(deliver(data.path(), "h", root.path(), src(), &[item("../up", b"x")]).is_err());
        assert!(deliver(data.path(), "h", root.path(), src(), &[item("/abs", b"x")]).is_err());
        assert_eq!(authority(data.path(), "h", root.path()).unwrap(), old);
    }

    #[test]
    fn a_linked_parent_never_leads_a_write_a_rename_or_a_read_back_out_of_the_root() {
        let (data, root) = dirs();
        let outside = tempfile::tempdir().unwrap();
        let old = deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).unwrap();
        let manifest = manifest_path(data.path(), "h", Path::new(&old.root));
        let before = std::fs::read(&manifest).unwrap();
        std::fs::write(outside.path().join("f"), b"outside original").unwrap();
        symlink(outside.path(), root.path().join("sub")).unwrap();
        for rel in ["sub/f", "sub/new", "sub/deep/f"] {
            assert!(deliver(data.path(), "h", root.path(), src(), &[item(rel, b"payload")]).is_err(), "{rel}");
        }
        assert_eq!(std::fs::read(outside.path().join("f")).unwrap(), b"outside original");
        let names: Vec<_> = std::fs::read_dir(outside.path()).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(names, vec![std::ffi::OsString::from("f")], "nothing was created outside: {names:?}");
        assert_eq!(std::fs::read(&manifest).unwrap(), before);
        assert_eq!(authority(data.path(), "h", root.path()).unwrap(), old);
    }

    #[test]
    fn a_destination_changed_between_the_writes_and_the_read_back_fails_and_keeps_the_old_manifest() {
        let (data, root) = dirs();
        let old = deliver(data.path(), "h", root.path(), src(), &[item("a", b"1"), item("d/b", b"2")]).unwrap();
        let before = std::fs::read(manifest_path(data.path(), "h", Path::new(&old.root))).unwrap();
        let r = root.path().to_path_buf();
        let tamper = move || std::fs::write(r.join("d/b"), b"changed by someone else").unwrap();
        let hooks = Hooks { after_writes: Some(&tamper), fail_manifest_sync: false };
        let err = deliver_with(data.path(), "h", root.path(), src(), &[item("a", b"3"), item("d/b", b"4")], &hooks).unwrap_err();
        assert!(matches!(err, DeliverError::Failed(_)), "{err}");
        assert_eq!(authority(data.path(), "h", root.path()).unwrap(), old);
        assert_eq!(std::fs::read(manifest_path(data.path(), "h", Path::new(&old.root))).unwrap(), before);
    }

    #[test]
    fn a_parent_moved_and_replaced_by_an_identical_folder_during_the_delivery_fails_the_read_back() {
        let (data, root) = dirs();
        let old = deliver(data.path(), "h", root.path(), src(), &[item("d/b", b"2")]).unwrap();
        let r = root.path().to_path_buf();
        // the written folder is moved away and a new one with the same file and bytes takes its place: the hash alone would pass
        let swap = move || {
            std::fs::rename(r.join("d"), r.join("d-moved")).unwrap();
            std::fs::create_dir(r.join("d")).unwrap();
            std::fs::write(r.join("d/b"), b"4").unwrap();
        };
        let hooks = Hooks { after_writes: Some(&swap), fail_manifest_sync: false };
        let err = deliver_with(data.path(), "h", root.path(), src(), &[item("d/b", b"4")], &hooks).unwrap_err();
        assert!(matches!(err, DeliverError::Failed(_)) && err.to_string().contains("moved or replaced"), "{err}");
        assert_eq!(authority(data.path(), "h", root.path()).unwrap(), old);
    }

    #[test]
    fn a_root_replaced_during_the_delivery_fails_the_read_back() {
        let (data, base) = dirs();
        let root = base.path().join("root");
        std::fs::create_dir(&root).unwrap();
        let r = root.clone();
        let swap = move || {
            std::fs::rename(&r, r.with_file_name("root-moved")).unwrap();
            std::fs::create_dir(&r).unwrap();
        };
        let hooks = Hooks { after_writes: Some(&swap), fail_manifest_sync: false };
        let err = deliver_with(data.path(), "h", &root, src(), &[item("a", b"1")], &hooks).unwrap_err();
        assert!(err.to_string().contains("no longer names"), "{err}");
        assert!(authority(data.path(), "h", &root).is_none());
    }

    #[test]
    fn a_manifest_folder_chain_that_the_reader_would_refuse_is_refused_by_the_writer_before_any_payload_is_written() {
        // a data directory writable by others, a delivery folder found writable by others, and a manifest folder found so
        for (depth, mode) in [(0, 0o775), (1, 0o777), (2, 0o770)] {
            let (data, root) = dirs();
            let mut dir = data.path().to_path_buf();
            let rel = manifest_rel("h", &std::fs::canonicalize(root.path()).unwrap());
            let chain: Vec<_> = rel.parent().unwrap().components().collect();
            for c in chain.iter().take(depth) {
                dir.push(c);
                std::fs::create_dir(&dir).unwrap();
            }
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).unwrap();
            assert!(deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).is_err(), "depth {depth}");
            assert!(!root.path().join("a").exists(), "nothing was written to the root at depth {depth}");
            assert!(authority(data.path(), "h", root.path()).is_none());
            // and the reader and writer agree: once it is made private again, both accept
            std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
            let m = deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).unwrap();
            assert_eq!(authority(data.path(), "h", root.path()).unwrap(), m);
        }
    }

    #[test]
    fn a_retry_after_a_failed_parent_sync_syncs_every_parent_again_even_though_the_folders_exist() {
        let (data, root) = dirs();
        FAIL_NEXT_PARENT_SYNC.with(|c| c.set(true));
        // the first sync (after the data directory gained `delivery`) fails; `delivery` now exists
        assert!(deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).is_err());
        assert!(data.path().join("delivery").is_dir(), "the folder was made before its sync failed");
        assert!(authority(data.path(), "h", root.path()).is_none());
        // the retry meets `EEXIST` for it, and still syncs its parent, and the next one too
        PARENT_SYNCS.with(|c| c.set(0));
        let m = deliver(data.path(), "h", root.path(), src(), &[item("a", b"1"), item("d/e/f", b"2")]).unwrap();
        // data dir and `delivery` for the manifest chain, then the root and `d` for the payload folders `d` and `d/e`
        assert_eq!(PARENT_SYNCS.with(|c| c.get()), 2 + 2, "every parent on the creating walks is synced");
        assert_eq!(authority(data.path(), "h", root.path()).unwrap(), m);
    }

    #[cfg(target_os = "macos")]
    fn acl(path: &Path, rule: &str) {
        let ok = std::process::Command::new("chmod").arg("+a").arg(rule).arg(path).status().unwrap().success();
        assert!(ok, "chmod +a {rule:?} {}", path.display());
    }
    #[cfg(target_os = "macos")]
    fn no_acl(path: &Path) {
        assert!(std::process::Command::new("chmod").arg("-N").arg(path).status().unwrap().success());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_access_list_that_lets_another_user_write_a_folder_or_the_manifest_is_refused_by_writer_and_reader() {
        // a folder: on the data directory, then on the delivery folder
        for depth in 0..2 {
            let (data, root) = dirs();
            let rel = manifest_rel("h", &std::fs::canonicalize(root.path()).unwrap());
            let delivery = data.path().join(rel.components().next().unwrap());
            let target = if depth == 0 {
                data.path().to_path_buf()
            } else {
                std::fs::create_dir(&delivery).unwrap();
                delivery.clone()
            };
            acl(&target, "everyone allow add_file,add_subdirectory,delete_child");
            assert!(deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).is_err(), "depth {depth}");
            assert!(!root.path().join("a").exists(), "nothing was written to the root");
            no_acl(&target);
            let m = deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).unwrap();
            assert_eq!(authority(data.path(), "h", root.path()).unwrap(), m);
            // the reader refuses the same folder once the list is back
            acl(&target, "everyone allow add_file");
            assert!(authority(data.path(), "h", root.path()).is_none(), "depth {depth}");
            no_acl(&target);
        }
        // the manifest file: the reader refuses it, and check_file is what the writer runs on the staged file
        let (data, root) = dirs();
        let m = deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).unwrap();
        let path = manifest_path(data.path(), "h", Path::new(&m.root));
        acl(&path, "everyone allow write");
        assert!(read(&path).is_err());
        assert!(authority(data.path(), "h", root.path()).is_none());
        let fd = OwnedFd::from(std::fs::File::open(&path).unwrap());
        assert!(check_file(&fd).is_err());
        no_acl(&path);
        assert!(check_file(&OwnedFd::from(std::fs::File::open(&path).unwrap())).is_ok());
        assert_eq!(authority(data.path(), "h", root.path()).unwrap(), m);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_access_list_that_lets_another_user_read_the_manifest_is_refused_even_on_the_staged_copy() {
        // the manifest file itself
        let (data, root) = dirs();
        let m = deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).unwrap();
        let path = manifest_path(data.path(), "h", Path::new(&m.root));
        acl(&path, "everyone allow read");
        assert!(read(&path).is_err());
        assert!(authority(data.path(), "h", root.path()).is_none());
        assert!(check_file(&OwnedFd::from(std::fs::File::open(&path).unwrap())).is_err());
        no_acl(&path);
        assert_eq!(authority(data.path(), "h", root.path()).unwrap(), m);
        // a read-only inheritable list on the delivery folder passes the folder rule (it grants no write) but would give the staged
        // copy a read entry: refused before any byte is written, nothing published, no temp file left
        let (data, root) = dirs();
        let rel = manifest_rel("h", &std::fs::canonicalize(root.path()).unwrap());
        let delivery = data.path().join(rel.components().next().unwrap());
        let folder = delivery.join(rel.components().nth(1).unwrap());
        std::fs::create_dir_all(&folder).unwrap();
        acl(&folder, "everyone allow list,file_inherit");
        assert!(deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).is_err());
        assert!(authority(data.path(), "h", root.path()).is_none());
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0, "no manifest and no temp copy");
        no_acl(&folder);
        let m = deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).unwrap();
        assert_eq!(authority(data.path(), "h", root.path()).unwrap(), m);
    }

    #[test]
    fn a_root_that_is_not_utf8_is_recorded_losslessly_and_matched_by_bytes() {
        use std::os::unix::ffi::OsStrExt;
        let bad_name = std::ffi::OsStr::from_bytes(b"h\xffme");
        // the encoding round-trips whatever the file system allows
        let odd = Path::new("/tmp").join(bad_name);
        let (text, b64) = root_forms(&odd);
        assert!(b64.is_some() && text.contains('\u{FFFD}'));
        let (data, _r) = dirs();
        let m = Manifest { host: "h".into(), root: text, root_b64: b64, root_dev: 1, root_ino: 2, source: src(), files: vec![], state: VERIFIED.into() };
        let back: Manifest = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
        assert_eq!(back.root_path().unwrap(), odd);
        assert_ne!(Path::new(&back.root), odd, "the text alone is lossy; the bytes decide");
        assert!(root_forms(Path::new("/tmp/ok")).1.is_none(), "a UTF-8 root stays plain text");
        assert_ne!(manifest_rel("h", &odd), manifest_rel("h", &Path::new("/tmp").join(std::ffi::OsStr::from_bytes(b"h\xfeme"))), "two odd roots never share a manifest");
        // end to end, where the file system takes a non-UTF-8 name (APFS does not)
        let base = tempfile::tempdir().unwrap();
        let root = base.path().join(bad_name);
        if std::fs::create_dir(&root).is_err() {
            return;
        }
        let m = deliver(data.path(), "h", &root, src(), &[item("a", b"1")]).unwrap();
        assert!(m.root_b64.is_some());
        assert_eq!(authority(data.path(), "h", &root).unwrap(), m);
        assert_eq!(removable(&m, &root), vec!["a".to_string()]);
    }

    #[test]
    fn a_failed_folder_sync_after_the_rename_is_published_with_durability_uncertain() {
        let (data, root) = dirs();
        let hooks = Hooks { after_writes: None, fail_manifest_sync: true };
        let err = deliver_with(data.path(), "h", root.path(), src(), &[item("a", b"1")], &hooks).unwrap_err();
        let DeliverError::PublishedDurabilityUncertain(m, _) = &err else { panic!("{err}") };
        assert!(err.to_string().contains("durability is uncertain"));
        // it is published: the authority is this very manifest
        assert_eq!(authority(data.path(), "h", root.path()).unwrap(), **m);
    }

    #[test]
    fn the_manifest_is_owner_only_and_leaves_no_temp_files() {
        let (data, root) = dirs();
        deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).unwrap();
        let real = std::fs::canonicalize(root.path()).unwrap();
        let path = manifest_path(data.path(), "h", &real);
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        for dir in [path.parent().unwrap(), root.path()] {
            let names: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
            assert!(names.iter().all(|n| !n.contains(".tmp")), "{names:?}");
        }
    }

    #[test]
    fn the_strict_reader_refuses_bad_files() {
        let (data, root) = dirs();
        let m = deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).unwrap();
        let path = manifest_path(data.path(), "h", Path::new(&m.root));
        assert!(read(&path).is_ok());
        let good = std::fs::read_to_string(&path).unwrap();
        for text in [
            "{not json".to_string(),
            good.replace("\"verified\"", "\"pending\""),
            good.replace("\"state\"", "\"extra\": 1,\n  \"state\""),
            good.replace("\"a\"", "\"../a\""),
        ] {
            std::fs::write(&path, &text).unwrap();
            assert!(read(&path).is_err(), "{text}");
        }
        std::fs::write(&path, vec![b' '; MAX_BYTES as usize + 1]).unwrap();
        assert!(read(&path).is_err(), "oversize");
        std::fs::write(&path, &good).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(read(&path).is_err(), "group/world access");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert!(read(&path).is_ok());
        let link = path.with_file_name("link.json");
        symlink(&path, &link).unwrap();
        assert!(read(&link).is_err(), "symlink");
        let fifo = path.with_file_name("fifo.json");
        let c = CString::new(fifo.to_str().unwrap()).unwrap();
        // SAFETY: valid C string; a fifo is made only to prove the reader does not block on or accept it.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        assert!(read(&fifo).is_err(), "fifo");
    }

    #[test]
    fn authority_needs_the_same_root_and_ignores_the_journal() {
        let (data, root) = dirs();
        let old = deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).unwrap();
        let path = manifest_path(data.path(), "h", Path::new(&old.root));
        std::fs::write(path.with_file_name("pending_update.json"), r#"{"files":["z"]}"#).unwrap();
        assert_eq!(authority(data.path(), "h", root.path()).unwrap(), old);
        assert!(authority(data.path(), "other", root.path()).is_none());
        let text = std::fs::read_to_string(&path).unwrap().replace(&format!("\"root_ino\": {}", old.root_ino), "\"root_ino\": 1");
        std::fs::write(&path, text).unwrap();
        assert!(authority(data.path(), "h", root.path()).is_none());
    }

    #[test]
    fn authority_moves_only_with_a_new_verified_manifest() {
        let (data, root) = dirs();
        let first = deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).unwrap();
        let second = deliver(data.path(), "h", root.path(), src(), &[item("a", b"2"), item("b", b"3")]).unwrap();
        assert_ne!(first, second);
        assert_eq!(authority(data.path(), "h", root.path()).unwrap(), second);
    }

    #[test]
    fn removal_covers_only_files_still_matching_the_old_digest() {
        let (data, root) = dirs();
        let old = deliver(data.path(), "h", root.path(), src(), &[item("keep", b"k"), item("edit", b"e"), item("gone", b"g"), item("swap", b"s"), item("d/x", b"x")]).unwrap();
        let r = root.path();
        std::fs::write(r.join("edit"), b"user edit").unwrap();
        std::fs::remove_file(r.join("gone")).unwrap();
        std::fs::remove_file(r.join("swap")).unwrap();
        std::fs::write(r.join("elsewhere"), b"s").unwrap();
        symlink(r.join("elsewhere"), r.join("swap")).unwrap();
        // the folder `d` replaced by a link to a folder that holds an identical file
        let other = tempfile::tempdir().unwrap();
        std::fs::write(other.path().join("x"), b"x").unwrap();
        std::fs::remove_dir_all(r.join("d")).unwrap();
        symlink(other.path(), r.join("d")).unwrap();
        std::fs::write(r.join("unlisted"), b"mine").unwrap();
        let set = removable(&old, &std::fs::canonicalize(r).unwrap());
        assert_eq!(set, vec!["keep".to_string()], "edited, missing, linked, link-parented and unlisted files are never removable");
    }
}
