//! A host-produced payload becomes a delivery input only by verification against the release (spec 074, amendment 074-A1, item
//! (b); slice S7 part 3).
//!
//! When a host's own command writes the plugin files, Delphi does not treat the tree it finds as authoritative:
//!
//! 1. [`prepare`], under the caller's `connections` lock and before the host command, snapshots the verified plugin tree. The
//!    plugin folder is a [`Root`]: a trusted base (the home folder) and a relative path below it, opened with no-follow on every
//!    component, and every folder below it is opened no-follow from its pinned parent. Each regular file's path and digest are
//!    recorded. A file whose digest is not the old manifest's, or that the old manifest does not list, is an operator edit: its
//!    bytes are copied to a durable conflicts folder in Delphi's data directory (temporary file checked like the manifest, fsync,
//!    rename, every folder synced), and the list of saved changes is written durably beside the manifest, before the host command
//!    may run. A snapshot that cannot be made completely (a name that is not UTF-8, an entry that vanished or changed between the
//!    look and the open, a read that failed) or durably refuses: nothing runs.
//! 2. The caller calls [`Prepared::revalidate`] right before the host command (the root still binds to the folder snapshotted, and
//!    the tree and the record are unchanged), then runs it.
//! 3. [`finish`] opens the root again from the trusted base and reads it. A file whose path and digest equal the release's expected
//!    payload for that host enters the new manifest with that digest; a file still holding the bytes the old verified manifest
//!    recorded keeps its entry under its original provenance (so an update that changed nothing loses no removal coverage, and old
//!    bytes are never credited to the new source). Nothing else does.
//! 4. Conflicts are reported from the snapshot, not from the final tree, including those an interrupted earlier run saved: an edit
//!    is reported whether the host kept it, replaced it with other content, or replaced it with the exact release bytes, with the
//!    path and the saved copy. A file that differs and is not in the manifest is kept and listed.
//! 5. Right before publication the root's binding is checked again; the new manifest is then published (temporary file, rename,
//!    folder fsync) after the conflicts copies are durable, which [`prepare`] already made them. Only then is the list of saved
//!    changes cleared.
//!
//! A symlink, a device change or anything that is not a regular file is skipped and listed, never followed or copied. The snapshot
//! is bounded by [`Limits::RELEASE`], checked while each folder is read: above it [`prepare`] stops before the host command.
//!
//! Only real absence is "no verified baseline": no manifest for this host and folder, or a manifest that names a folder since
//! replaced (it confers no removal authority either way). Then nothing is snapshotted or copied, no manifest is published, and no
//! removal authority comes from a scan. A manifest or list that is present but unusable refuses before the host command.

use crate::delivery_manifest::{self as dm, Manifest, Payload, Source};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{CStr, OsStr, OsString};
use std::io::Read;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};

/// The bound on a snapshot of a plugin tree: every entry counts against `entries`, every regular file's size against `bytes`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub entries: usize,
    pub bytes: u64,
}

impl Limits {
    /// The constant set at build (spec 074-A1 (b)): far above the plugin the release ships (a few dozen small files).
    pub const RELEASE: Limits = Limits { entries: 4096, bytes: 64 * 1024 * 1024 };
}

/// The plugin folder: `rel` below the trusted folder `base` (the home folder). `base` is the anchor; every component of `rel` is
/// opened with no-follow from its pinned parent, so a link anywhere below the base is never followed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root {
    pub base: PathBuf,
    pub rel: PathBuf,
}

impl Root {
    /// The real path of the base, and the folder's real path below it.
    fn real(&self) -> std::io::Result<(PathBuf, PathBuf)> {
        let base = std::fs::canonicalize(&self.base)?;
        let real = base.join(&self.rel);
        Ok((base, real))
    }
}

/// Opens `rel` below the real base `base`, no-follow on every component.
fn open_root(base: &Path, rel: &Path) -> std::io::Result<OwnedFd> {
    if !rel.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(dm::bad("the plugin folder is not a plain path below its base"));
    }
    dm::walk(&dm::open_dir(base)?, rel, false, false)
}

/// One regular file read from the tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    pub path: String,
    pub sha256: String,
    pub mode: u32,
}

/// What a read of the tree found.
#[derive(Debug, Default)]
struct Tree {
    id: (u64, u64),
    files: Vec<Seen>,
    /// The bytes of the files the caller asked to keep, by path.
    kept: BTreeMap<String, Vec<u8>>,
    skipped: Vec<(String, &'static str)>,
}

#[derive(Debug)]
enum WalkError {
    OverCap,
    /// The tree could not be read completely: the path and why.
    Incomplete(String),
    Io(std::io::Error),
}

impl From<std::io::Error> for WalkError {
    fn from(e: std::io::Error) -> Self {
        WalkError::Io(e)
    }
}

impl WalkError {
    fn text(&self) -> String {
        match self {
            WalkError::OverCap => "it holds more than the snapshot limit".into(),
            WalkError::Incomplete(s) => s.clone(),
            WalkError::Io(e) => e.to_string(),
        }
    }
}

/// Why [`prepare`] or [`Prepared::revalidate`] stopped. The host command must not run.
#[derive(Debug)]
pub enum Stop {
    /// The plugin tree is above [`Limits`]; nothing was copied.
    OverCap { root: PathBuf, limits: Limits },
    /// The snapshot could not be made completely, or an operator edit's copy could not be made durable.
    Incomplete(String),
    /// A record of Delphi's own (the delivery manifest, or the list of saved changes) is present but unusable.
    Unusable { what: String, path: PathBuf },
    /// The plugin folder or its record changed between the snapshot and the host command.
    Changed(String),
}

impl Stop {
    /// The message, with the named repair; `host` is the host's name for the repair command.
    pub fn message(&self, host: &str) -> String {
        match self {
            Stop::OverCap { root, limits } => format!(
                "the plugin folder {} holds more than {} entries or {} MiB, the most Delphi snapshots before an update; nothing was run. Repair: move what you added out of that folder, then run `delphi connect {host} --update` again",
                show(root),
                limits.entries,
                limits.bytes / (1024 * 1024)
            ),
            Stop::Incomplete(e) => format!("Delphi could not read the plugin folder completely, or could not save a copy of your changes, before the update ({e}); nothing was run. Repair: run `delphi connect {host} --update` again"),
            Stop::Unusable { what, path } => format!("{what} ({}); nothing was run. Repair: move that file or folder aside (it is Delphi's own record), then run `delphi connect {host} --update` again", show(path)),
            Stop::Changed(e) => format!("the plugin folder changed while Delphi saved your changes ({e}); nothing was run. Repair: run `delphi connect {host} --update` again"),
        }
    }
}

/// A path for display only (never a command): every control or unusual character escaped.
fn show(p: &Path) -> String {
    p.to_string_lossy().escape_debug().to_string()
}

/// An operator edit found by a snapshot, with the durable copy of its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub path: String,
    pub copy: PathBuf,
    pub sha256: String,
}

/// What the host did to an operator edit, read from the final tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum After {
    /// The file still holds the edited bytes.
    Kept,
    /// The host wrote the release's own bytes over it.
    ReplacedWithRelease,
    /// The host wrote other bytes over it.
    Replaced,
    /// The file is gone (or is no longer a regular file).
    Gone,
    /// The folder could not be read back after the host command.
    Unknown,
    /// There is no verified baseline to read the folder against.
    NotChecked,
}

impl After {
    pub fn text(self) -> &'static str {
        match self {
            After::Kept => "the host kept your change",
            After::ReplacedWithRelease => "the host replaced it with this release's file",
            After::Replaced => "the host replaced it with other content",
            After::Gone => "the host removed it",
            After::Unknown => "the folder could not be read back after the update",
            After::NotChecked => "not checked: the folder has no delivery record to compare with",
        }
    }
}

/// The baseline a snapshot is read against.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Baseline {
    /// No manifest for this host and folder.
    Absent,
    /// A manifest names this folder's path, but the folder there now is another one (or none): it confers no authority.
    Replaced,
    /// The published manifest of this very folder.
    Verified(Box<Manifest>),
}

/// The list of saved changes, kept beside the manifest from the snapshot until a manifest is published (or the update ends with no
/// baseline): a rerun after an interruption reports them again. It names copies; it confers no removal authority.
const LIST: &str = "pending-conflicts.json";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedList {
    conflicts: Vec<Saved>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    path: String,
    sha256: String,
    /// The run folder below `conflicts/` that holds the copy.
    run: String,
}

/// The state between the snapshot and the host command; hand it to [`finish`].
#[derive(Debug)]
pub struct Prepared {
    host: String,
    data_dir: PathBuf,
    root: Root,
    real: PathBuf,
    baseline: Baseline,
    /// The pinned identity, files and skips the snapshot saw (empty with no baseline).
    id: (u64, u64),
    seen: Vec<Seen>,
    skipped: Vec<(String, &'static str)>,
    /// Every saved change to report: those of an interrupted earlier run, then this snapshot's.
    pub conflicts: Vec<Conflict>,
    /// Whether a list of saved changes is on disk.
    listed: bool,
}

impl Prepared {
    /// Whether a verified baseline (the published manifest of this very folder) was found.
    pub fn has_baseline(&self) -> bool {
        matches!(self.baseline, Baseline::Verified(_))
    }

    /// Right before the host command: the root still binds (from the trusted base, no-follow) to the folder snapshotted, the tree
    /// reads exactly as the snapshot did, and the record is the one read. Anything else stops the update with nothing run.
    pub fn revalidate(&self, limits: Limits) -> Result<(), Stop> {
        let Baseline::Verified(old) = &self.baseline else { return Ok(()) };
        let changed = |e: String| Stop::Changed(e);
        let (base, _) = self.root.real().map_err(|e| changed(format!("the home folder: {e}")))?;
        let fd = open_root(&base, &self.root.rel).map_err(|e| changed(format!("{}: {e}", show(&self.real))))?;
        let tree = read_tree(&fd, limits, &|_, _| false).map_err(|e| match e {
            WalkError::OverCap => Stop::OverCap { root: self.real.clone(), limits },
            e => changed(e.text()),
        })?;
        if tree.id != self.id {
            return Err(changed(format!("{} was replaced", show(&self.real))));
        }
        if tree.files != self.seen || tree.skipped != self.skipped {
            return Err(changed("a file in it changed".into()));
        }
        match read_baseline(&self.data_dir, &self.host, &self.real) {
            Ok(Some(m)) if m == **old => Ok(()),
            _ => Err(changed("its delivery record changed".into())),
        }
    }
}

/// How the delivery record ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// A new verified manifest was published and synced.
    Published,
    /// There was no verified baseline, deliberately: nothing was published, and none was due.
    NoBaseline,
    /// A manifest was published, but its folder's sync failed: a rerun settles it.
    PublishedUnsynced,
    /// No manifest was published; the previous one stays. A rerun is the repair.
    NotPublished,
}

/// What the update did to the delivery record.
#[derive(Debug)]
pub struct Report {
    host: String,
    /// Operator edits from the snapshot (and from an interrupted earlier run), with what the host did to each.
    pub conflicts: Vec<(Conflict, After)>,
    /// Paths skipped and why (a link, another device, not a regular file).
    pub skipped: Vec<(String, &'static str)>,
    /// Files that differ from the release's payload and from the old manifest: kept, and not in the manifest.
    pub unlisted: Vec<String>,
    /// The new verified manifest, when one was published.
    pub manifest: Option<Manifest>,
    pub outcome: Outcome,
    /// Why no manifest was published, when none was, or what is left to settle.
    pub note: Option<String>,
    /// The root the report's paths are relative to.
    pub root: PathBuf,
}

impl Report {
    /// Whether the update's delivery work is done: a manifest published and synced, or deliberately none. Until then the caller
    /// keeps its progress marker, and the list of saved changes stays for the rerun.
    pub fn settled(&self) -> bool {
        matches!(self.outcome, Outcome::Published | Outcome::NoBaseline)
    }

    /// The report as lines for the operator: each conflict with its copy, each skipped path, each kept file (with the one command
    /// that removes it by hand, only where that command can be shown byte-exact), why no manifest was published, and the repair.
    pub fn lines(&self) -> Vec<String> {
        let mut o = Vec::new();
        for (c, after) in &self.conflicts {
            o.push(format!("changed before this update: {} ({}); your version is saved at {}", c.path.escape_debug(), after.text(), show(&c.copy)));
        }
        for (p, why) in &self.skipped {
            o.push(format!("skipped: {} ({why})", p.escape_debug()));
        }
        for p in &self.unlisted {
            o.push(kept_line(&self.root, p));
        }
        if let Some(n) = &self.note {
            o.push(n.clone());
        }
        if !self.settled() {
            o.push(format!("repair: delphi connect {} --update (safe to repeat; your saved copies are kept and reported again)", self.host));
        }
        o
    }
}

/// The line for a kept file. A removal command is given only when the full path is plain printable ASCII, so what is shown is the
/// exact path and the command removes exactly that file; any other path is listed, escaped for display, with no command.
fn kept_line(root: &Path, rel: &str) -> String {
    let full = root.join(rel);
    match full.to_str().filter(|s| s.chars().all(|c| c.is_ascii_graphic() || c == ' ')) {
        Some(s) => format!("kept: {rel} is not this release's file, so it is not in the delivery record; to remove it by hand: rm -- '{}'", s.replace('\'', r"'\''")),
        None => format!("kept: {} is not this release's file, so it is not in the delivery record (its path holds characters that cannot be shown exactly, so no removal command is given)", rel.escape_debug()),
    }
}

// ---- reading a tree --------------------------------------------------------------------------------------------------------

#[cfg(target_os = "macos")]
fn errno_ptr() -> *mut libc::c_int {
    // SAFETY: returns the calling thread's errno slot.
    unsafe { libc::__error() }
}
#[cfg(not(target_os = "macos"))]
fn errno_ptr() -> *mut libc::c_int {
    // SAFETY: returns the calling thread's errno slot.
    unsafe { libc::__errno_location() }
}

/// `st_dev` as the `u64` [`MetadataExt::dev`] gives (it is `i32` on macOS and `u64` on Linux).
#[allow(clippy::unnecessary_cast)]
fn dev_of(st: &libc::stat) -> u64 {
    st.st_dev as u64
}

/// The names in the pinned folder `dir`, read through a fresh descriptor of it (so `dir` keeps its own offset). More than `budget`
/// names stops the read there, before anything is collected or sorted: [`WalkError::OverCap`].
fn names(dir: &OwnedFd, budget: usize) -> Result<Vec<OsString>, WalkError> {
    let fd = dm::openat(dir.as_raw_fd(), OsStr::new("."), libc::O_RDONLY | libc::O_DIRECTORY, 0)?;
    // SAFETY: `fd` is a fresh, owned directory descriptor; fdopendir takes it over and closedir releases it.
    let d = unsafe { libc::fdopendir(fd.as_raw_fd()) };
    if d.is_null() {
        return Err(std::io::Error::last_os_error().into());
    }
    std::mem::forget(fd);
    let mut out = Vec::new();
    let result = loop {
        // SAFETY: errno is thread-local; zeroing it tells the end of the folder from an error.
        unsafe { *errno_ptr() = 0 };
        // SAFETY: `d` is a live DIR stream.
        let e = unsafe { libc::readdir(d) };
        if e.is_null() {
            // SAFETY: as above.
            let err = unsafe { *errno_ptr() };
            break if err == 0 { Ok(()) } else { Err(WalkError::Io(std::io::Error::from_raw_os_error(err))) };
        }
        // SAFETY: `d_name` of a live entry is a NUL-terminated name.
        let name = unsafe { CStr::from_ptr((*e).d_name.as_ptr()) }.to_bytes();
        if name == b"." || name == b".." {
            continue;
        }
        if out.len() >= budget {
            break Err(WalkError::OverCap);
        }
        out.push(OsStr::from_bytes(name).to_os_string());
    };
    // SAFETY: `d` is live and closed once.
    unsafe { libc::closedir(d) };
    result.map(|()| out)
}

/// `fstatat(dir, name, AT_SYMLINK_NOFOLLOW)`.
fn lstat_at(dir: &OwnedFd, name: &OsStr) -> std::io::Result<libc::stat> {
    let c = dm::cstr(name)?;
    // SAFETY: a zeroed `stat` is valid output storage; `c` and `dir` are valid.
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    if unsafe { libc::fstatat(dir.as_raw_fd(), c.as_ptr(), &mut st, libc::AT_SYMLINK_NOFOLLOW) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(st)
}

/// Reads the tree below the pinned folder `root` from scratch: every folder opened no-follow from its pinned parent, regular files
/// only, all on the root's device. Links, other devices and non-regular files are skipped and listed. The read is complete or it
/// fails: a name that is not UTF-8, an entry that vanished, or one that changed between the look and the open is
/// [`WalkError::Incomplete`]. `keep` decides, by path and digest, whose bytes to return. Above `limits` the walk stops with
/// [`WalkError::OverCap`], counted while each folder is read.
fn read_tree(root: &OwnedFd, limits: Limits, keep: &dyn Fn(&str, &str) -> bool) -> Result<Tree, WalkError> {
    let rm = dm::meta(root)?;
    let mut tree = Tree { id: (rm.dev(), rm.ino()), ..Tree::default() };
    let (mut entries, mut bytes) = (0usize, 0u64);
    let mut stack: Vec<(String, OwnedFd)> = vec![(String::new(), root.try_clone()?)];
    while let Some((prefix, dir)) = stack.pop() {
        let mut list = names(&dir, limits.entries.saturating_sub(entries))?;
        entries += list.len();
        list.sort();
        for name in list {
            let Some(text) = name.to_str() else {
                return Err(WalkError::Incomplete(format!("{prefix}{} has a name that is not UTF-8", name.to_string_lossy().escape_debug())));
            };
            let rel = format!("{prefix}{text}");
            let shown = rel.escape_debug().to_string();
            let st = match lstat_at(&dir, &name) {
                Ok(st) => st,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(WalkError::Incomplete(format!("{shown} vanished while it was read"))),
                Err(e) => return Err(WalkError::Incomplete(format!("{shown}: {e}"))),
            };
            let kind = st.st_mode & libc::S_IFMT;
            if kind == libc::S_IFLNK {
                tree.skipped.push((rel, "a link; not followed"));
                continue;
            }
            if dev_of(&st) != tree.id.0 {
                tree.skipped.push((rel, "on another device; not followed"));
                continue;
            }
            if kind == libc::S_IFDIR {
                let sub = dm::openat(dir.as_raw_fd(), &name, libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW, 0).map_err(|e| WalkError::Incomplete(format!("{shown} could not be opened ({e})")))?;
                let m = dm::meta(&sub)?;
                if m.dev() != dev_of(&st) || m.ino() != st.st_ino {
                    return Err(WalkError::Incomplete(format!("{shown} changed while it was read")));
                }
                stack.push((format!("{rel}/"), sub));
                continue;
            }
            if kind != libc::S_IFREG {
                tree.skipped.push((rel, "not a regular file"));
                continue;
            }
            let fd = dm::openat(dir.as_raw_fd(), &name, libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK, 0).map_err(|e| WalkError::Incomplete(format!("{shown} could not be opened ({e})")))?;
            let m = dm::meta(&fd)?;
            if !m.is_file() || m.dev() != dev_of(&st) || m.ino() != st.st_ino {
                return Err(WalkError::Incomplete(format!("{shown} changed while it was read")));
            }
            let room = limits.bytes.saturating_sub(bytes);
            let mut buf = Vec::new();
            std::fs::File::from(fd).take(room + 1).read_to_end(&mut buf).map_err(|e| WalkError::Incomplete(format!("{shown} could not be read ({e})")))?;
            bytes += buf.len() as u64;
            if bytes > limits.bytes {
                return Err(WalkError::OverCap);
            }
            let sha = dm::sha256(&buf);
            if keep(&rel, &sha) {
                tree.kept.insert(rel.clone(), buf);
            }
            tree.files.push(Seen { path: rel, sha256: sha, mode: m.mode() & 0o777 });
        }
    }
    tree.files.sort_by(|a, b| a.path.cmp(&b.path));
    tree.skipped.sort();
    Ok(tree)
}

// ---- Delphi's own records ---------------------------------------------------------------------------------------------------

/// The manifest folder of `host` for `real`, when it exists (every folder walked no-follow and checked); `None` only when a part
/// of it is missing.
fn existing_folder(data_dir: &Path, host: &str, real: &Path) -> std::io::Result<Option<OwnedFd>> {
    let not_found = |e: &std::io::Error| e.kind() == std::io::ErrorKind::NotFound;
    let data_fd = match dm::open_dir(data_dir) {
        Ok(f) => f,
        Err(e) if not_found(&e) => return Ok(None),
        Err(e) => return Err(e),
    };
    dm::check_dir(&data_fd)?;
    let rel = dm::manifest_rel(host, real);
    match dm::walk(&data_fd, rel.parent().unwrap_or(Path::new("")), false, true) {
        Ok(f) => Ok(Some(f)),
        Err(e) if not_found(&e) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The manifest of `host` for `real`, read strictly: `Ok(None)` only when it is absent; one that is unreadable, malformed, not
/// private or naming another host or folder is an error.
fn read_baseline(data_dir: &Path, host: &str, real: &Path) -> std::io::Result<Option<Manifest>> {
    let Some(folder) = existing_folder(data_dir, host, real)? else { return Ok(None) };
    let m = match dm::read_in(&folder, OsStr::new(dm::FILE)) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    if m.host != host || m.root_path().as_deref() != Some(real) {
        return Err(dm::bad("the delivery manifest names another host or folder"));
    }
    Ok(Some(m))
}

/// The list of saved changes, read strictly; empty when absent.
fn read_list(folder: &OwnedFd) -> std::io::Result<Vec<Saved>> {
    let fd = match dm::openat(folder.as_raw_fd(), OsStr::new(LIST), libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK, 0) {
        Ok(fd) => fd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    dm::check_file(&fd)?;
    let mut buf = Vec::new();
    std::fs::File::from(fd).take(dm::MAX_BYTES + 1).read_to_end(&mut buf)?;
    if buf.len() as u64 > dm::MAX_BYTES {
        return Err(dm::bad("the list of saved changes is over its size limit"));
    }
    let list: SavedList = serde_json::from_slice(&buf).map_err(|e| dm::bad(format!("the list of saved changes is malformed: {e}")))?;
    for s in &list.conflicts {
        dm::checked_rel(&s.path)?;
        if s.run.is_empty() || s.run.contains('/') || s.run.starts_with('.') {
            return Err(dm::bad("the list of saved changes names a run folder that is not plain"));
        }
    }
    Ok(list.conflicts)
}

/// Writes the list of saved changes beside the manifest (checked staged file, rename, folder fsync).
fn write_list(data_dir: &Path, host: &str, real: &Path, list: &[Saved]) -> std::io::Result<()> {
    let folder = dm::manifest_folder(data_dir, host, real)?;
    let mut json = serde_json::to_vec_pretty(&SavedList { conflicts: list.to_vec() }).map_err(std::io::Error::other)?;
    json.push(b'\n');
    dm::stage_and_rename(&folder, OsStr::new(LIST), &json, 0o600, true)?;
    dm::fsync_dir(&folder)
}

/// Removes the list of saved changes (the copies stay); absent is done.
fn clear_list(data_dir: &Path, host: &str, real: &Path) -> std::io::Result<()> {
    let Some(folder) = existing_folder(data_dir, host, real)? else { return Ok(()) };
    let c = dm::cstr(OsStr::new(LIST))?;
    // SAFETY: valid C string and live descriptor.
    if unsafe { libc::unlinkat(folder.as_raw_fd(), c.as_ptr(), 0) } != 0 {
        let e = std::io::Error::last_os_error();
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err(e);
        }
    }
    dm::fsync_dir(&folder)
}

/// Where the run folders of saved copies live.
fn conflicts_base(data_dir: &Path, host: &str, real: &Path) -> PathBuf {
    dm::manifest_path(data_dir, host, real).parent().map(|p| p.join("conflicts")).unwrap_or_default()
}

/// Copies each kept file into a fresh run folder below the manifest's folder (`conflicts/<run>/<path>`): a temporary file checked
/// like the manifest (owner-only, no access list that lets another user read or write it), fsync, rename, then every folder on the
/// way synced. Returns the run folder's name and the saved entries.
fn save_copies(data_dir: &Path, host: &str, real: &Path, kept: &BTreeMap<String, Vec<u8>>) -> std::io::Result<Vec<Saved>> {
    if kept.is_empty() {
        return Ok(Vec::new());
    }
    let folder = dm::manifest_folder(data_dir, host, real)?;
    let conflicts = dm::walk(&folder, Path::new("conflicts"), true, true)?;
    // a fresh run folder, made exclusively (never named by the clock, spec 125 R7)
    let mut run = None;
    for _ in 0..64 {
        let name = delphi_core::tempname::fresh_path(Path::new(""), "run", "").into_os_string();
        let c = dm::cstr(&name)?;
        // SAFETY: valid C string and live descriptor.
        if unsafe { libc::mkdirat(conflicts.as_raw_fd(), c.as_ptr(), 0o700) } == 0 {
            run = Some(name);
            break;
        }
        let e = std::io::Error::last_os_error();
        if e.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(e);
        }
    }
    let run = run.ok_or_else(|| std::io::Error::other("no fresh name for the conflicts folder"))?;
    let run_text = run.to_str().ok_or_else(|| dm::bad("a run folder name that is not UTF-8"))?.to_string();
    dm::fsync_dir(&conflicts)?;
    let run_fd = dm::walk(&conflicts, Path::new(&run), false, true)?;
    let mut out = Vec::new();
    for (rel, bytes) in kept {
        let p = dm::checked_rel(rel)?;
        let parent = p.parent().unwrap_or(Path::new(""));
        let dir = dm::walk(&run_fd, parent, true, true)?;
        let leaf = p.file_name().ok_or_else(|| dm::bad("a path with no file name"))?;
        dm::stage_and_rename(&dir, leaf, bytes, 0o600, true)?;
        dm::fsync_dir(&dir)?;
        out.push(Saved { path: rel.clone(), sha256: dm::sha256(bytes), run: run_text.clone() });
    }
    dm::fsync_dir(&run_fd)?;
    Ok(out)
}

fn as_conflicts(base: &Path, list: &[Saved]) -> Vec<Conflict> {
    list.iter().map(|s| Conflict { path: s.path.clone(), copy: base.join(&s.run).join(&s.path), sha256: s.sha256.clone() }).collect()
}

// ---- the two phases ---------------------------------------------------------------------------------------------------------

/// Step 1: under the caller's `connections` lock and before the host command. With a verified baseline (the published manifest of
/// `host` for this very folder), snapshot the tree and copy every operator edit durably, then write the list of saved changes. A
/// list left by an interrupted earlier run is read and kept: its changes are reported again, and a file it saved that now holds the
/// saved bytes or the release's bytes (`expected`) is not copied twice. On [`Stop`] the host command must not run.
pub fn prepare(data_dir: &Path, host: &str, root: &Root, expected: &[(&str, &str)], limits: Limits) -> Result<Prepared, Stop> {
    let (base, real) = root.real().map_err(|e| Stop::Incomplete(format!("the home folder {}: {e}", show(&root.base))))?;
    let record = dm::manifest_path(data_dir, host, &real);
    let unusable = |what: &str, e: std::io::Error, path: &Path| Stop::Unusable { what: format!("{what} is unusable: {e}"), path: path.to_path_buf() };
    let folder = existing_folder(data_dir, host, &real).map_err(|e| unusable("Delphi's delivery record folder for this plugin folder", e, record.parent().unwrap_or(&record)))?;
    let old = read_baseline(data_dir, host, &real).map_err(|e| unusable("the delivery manifest of this plugin folder", e, &record))?;
    let earlier = match &folder {
        Some(f) => read_list(f).map_err(|e| unusable("the list of your changes saved by an interrupted update", e, &record.with_file_name(LIST)))?,
        None => Vec::new(),
    };
    let saved_base = conflicts_base(data_dir, host, &real);
    let opened = match open_root(&base, &root.rel) {
        Ok(fd) => Some(fd),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(Stop::Incomplete(format!("the plugin folder {} could not be opened without following a link ({e})", show(&real)))),
    };
    let baseline = match (old, &opened) {
        (None, _) => Baseline::Absent,
        (Some(_), None) => Baseline::Replaced,
        (Some(m), Some(fd)) => {
            let md = dm::meta(fd).map_err(|e| Stop::Incomplete(e.to_string()))?;
            if (md.dev(), md.ino()) == (m.root_dev, m.root_ino) { Baseline::Verified(Box::new(m)) } else { Baseline::Replaced }
        }
    };
    let mut prep = Prepared {
        host: host.to_string(),
        data_dir: data_dir.to_path_buf(),
        root: root.clone(),
        real: real.clone(),
        baseline,
        id: (0, 0),
        seen: Vec::new(),
        skipped: Vec::new(),
        conflicts: as_conflicts(&saved_base, &earlier),
        listed: !earlier.is_empty(),
    };
    let (Baseline::Verified(old), Some(fd)) = (&prep.baseline, opened) else { return Ok(prep) };
    let digests: BTreeMap<String, String> = old.files.iter().map(|p| (p.path.clone(), p.sha256.clone())).collect();
    let release: BTreeMap<&str, &str> = expected.iter().copied().collect();
    let saved: BTreeSet<(&str, &str)> = earlier.iter().map(|s| (s.path.as_str(), s.sha256.as_str())).collect();
    let saved_paths: BTreeSet<&str> = earlier.iter().map(|s| s.path.as_str()).collect();
    let is_edit = |path: &str, sha: &str| {
        let verified = digests.get(path).map(String::as_str) == Some(sha);
        let already = saved.contains(&(path, sha)) || (saved_paths.contains(path) && release.get(path) == Some(&sha));
        !verified && !already
    };
    let tree = read_tree(&fd, limits, &is_edit).map_err(|e| match e {
        WalkError::OverCap => Stop::OverCap { root: real.clone(), limits },
        e => Stop::Incomplete(format!("{}: {}", show(&real), e.text())),
    })?;
    let new = save_copies(data_dir, host, &real, &tree.kept).map_err(|e| Stop::Incomplete(e.to_string()))?;
    if !new.is_empty() {
        let all: Vec<Saved> = earlier.iter().chain(&new).cloned().collect();
        write_list(data_dir, host, &real, &all).map_err(|e| Stop::Incomplete(e.to_string()))?;
        prep.listed = true;
        prep.conflicts.extend(as_conflicts(&saved_base, &new));
    }
    prep.id = tree.id;
    prep.seen = tree.files;
    prep.skipped = tree.skipped;
    Ok(prep)
}

/// Steps 3 to 5, after the host command: verify the tree against `expected` (the release's payload for this host, path and
/// sha256), report the saved conflicts with what the host did to each, check the root's binding again, and publish the new verified
/// manifest. The list of saved changes is cleared only once the outcome is settled.
pub fn finish(prep: Prepared, expected: &[(&str, &str)], source: Source, limits: Limits) -> Report {
    let mut report = Report { host: prep.host.clone(), conflicts: Vec::new(), skipped: prep.skipped.clone(), unlisted: Vec::new(), manifest: None, outcome: Outcome::NotPublished, note: None, root: prep.real.clone() };
    let clear = |report: &mut Report| {
        if prep.listed {
            if let Err(e) = clear_list(&prep.data_dir, &prep.host, &prep.real) {
                let more = format!("the list of your saved changes could not be cleared ({e}), so the next update reports them again");
                report.note = Some(match report.note.take() {
                    Some(n) => format!("{n}; {more}"),
                    None => more,
                });
            }
        }
    };
    let old = match &prep.baseline {
        Baseline::Verified(m) => (**m).clone(),
        absent => {
            // no verified baseline: nothing was snapshotted or copied now, and no removal authority comes from what is there
            report.conflicts = prep.conflicts.iter().cloned().map(|c| (c, After::NotChecked)).collect();
            report.note = Some(if *absent == Baseline::Absent {
                "no delivery record of this plugin folder existed before this update, so none is made from what is there now; its files are kept and listed at removal".into()
            } else {
                "the plugin folder was replaced since its delivery record was made, so that record no longer applies and none is made from what is there now; its files are kept and listed at removal".into()
            });
            report.outcome = Outcome::NoBaseline;
            clear(&mut report);
            return report;
        }
    };
    let not_published = |mut report: Report, conflicts: Vec<(Conflict, After)>, why: String| {
        report.conflicts = conflicts;
        report.note = Some(format!("{why}; no delivery record was published and the previous one stays"));
        report.outcome = Outcome::NotPublished;
        report
    };
    let unknown: Vec<(Conflict, After)> = prep.conflicts.iter().cloned().map(|c| (c, After::Unknown)).collect();
    let base = match prep.root.real() {
        Ok((base, _)) => base,
        Err(e) => return not_published(report, unknown, format!("the home folder could not be read after the update ({e})")),
    };
    let fd = match open_root(&base, &prep.root.rel) {
        Ok(fd) => fd,
        Err(e) => return not_published(report, unknown, format!("the plugin folder could not be opened without following a link after the update ({e})")),
    };
    let after = match read_tree(&fd, limits, &|_, _| false) {
        Ok(t) => t,
        Err(e) => return not_published(report, unknown, format!("the plugin folder could not be read back completely after the update ({})", e.text())),
    };
    let release: BTreeMap<&str, &str> = expected.iter().copied().collect();
    let previous: BTreeMap<&str, &Payload> = old.files.iter().map(|p| (p.path.as_str(), p)).collect();
    let now: BTreeMap<&str, &Seen> = after.files.iter().map(|s| (s.path.as_str(), s)).collect();
    let mut files = Vec::new();
    for s in &after.files {
        let p = s.path.as_str();
        if release.get(p) == Some(&s.sha256.as_str()) {
            files.push(Payload { path: s.path.clone(), sha256: s.sha256.clone(), mode: s.mode, source: None });
        } else if let Some(o) = previous.get(p).filter(|o| o.sha256 == s.sha256) {
            // old verified bytes keep the provenance they were verified under, never the new source
            let was = o.source.clone().unwrap_or_else(|| old.source.clone());
            files.push(Payload { path: s.path.clone(), sha256: s.sha256.clone(), mode: s.mode, source: (was != source).then_some(was) });
        } else {
            report.unlisted.push(s.path.clone());
        }
    }
    let fates: Vec<(Conflict, After)> = prep
        .conflicts
        .iter()
        .cloned()
        .map(|c| {
            let state = match now.get(c.path.as_str()) {
                None => After::Gone,
                Some(s) if s.sha256 == c.sha256 => After::Kept,
                Some(s) if release.get(c.path.as_str()) == Some(&s.sha256.as_str()) => After::ReplacedWithRelease,
                Some(_) => After::Replaced,
            };
            (c, state)
        })
        .collect();
    let seen: BTreeSet<(String, &'static str)> = report.skipped.iter().cloned().chain(after.skipped.iter().cloned()).collect();
    report.skipped = seen.into_iter().collect();
    // the root's binding, again, right before publication: the path from the trusted base still names the folder just read
    let bound = open_root(&base, &prep.root.rel).and_then(|f| dm::meta(&f)).map(|m| (m.dev(), m.ino()));
    if bound.ok() != Some(after.id) {
        return not_published(report, fates, "the plugin folder was moved or replaced while it was read back".into());
    }
    report.conflicts = fates;
    match dm::publish_verified(&prep.data_dir, &prep.host, &prep.real, after.id, source, files) {
        Ok(m) => {
            report.manifest = Some(m);
            report.outcome = Outcome::Published;
            clear(&mut report);
        }
        Err(dm::DeliverError::PublishedDurabilityUncertain(m, e)) => {
            report.note = Some(format!("the delivery record was published, but syncing its folder failed ({e})"));
            report.manifest = Some(*m);
            report.outcome = Outcome::PublishedUnsynced;
        }
        Err(e) => {
            let conflicts = std::mem::take(&mut report.conflicts);
            return not_published(report, conflicts, e.to_string());
        }
    }
    report
}

/// The sha256 of a payload table (the digest of its sorted `path sha256` lines), for [`Source::tree_sha256`].
pub fn table_sha256(expected: &[(&str, &str)]) -> String {
    let mut lines: Vec<String> = expected.iter().map(|(p, s)| format!("{p} {s}\n")).collect();
    lines.sort();
    dm::sha256(lines.concat().as_bytes())
}

#[cfg(test)]
mod tests;
