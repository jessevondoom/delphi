//! A host-produced payload becomes a delivery input only by verification against the release (spec 074, amendment 074-A1, item
//! (b); slice S7 part 3).
//!
//! When a host's own command writes the plugin files, Delphi does not treat the tree it finds as authoritative:
//!
//! 1. [`prepare`], under the caller's `connections` lock and before the host command, snapshots the verified plugin tree: it opens
//!    the root the previous verified manifest recorded and walks it with no-follow on every component, regular files only, each
//!    file's path and digest recorded. A file whose digest is not the old manifest's, or that the old manifest does not list, is an
//!    operator edit: its bytes are copied to a durable conflicts folder in Delphi's data directory (temporary file, fsync, rename,
//!    every folder synced) before the host command may run.
//! 2. The caller runs the host command.
//! 3. [`finish`] reads the root again. A file whose path and digest equal the release's expected payload for that host goes into the
//!    new manifest with that digest; a file still holding the bytes the old verified manifest recorded keeps its entry (those are
//!    Delphi's verified bytes too, so an update that changed nothing loses no removal coverage). Nothing else does.
//! 4. Conflicts are reported from the snapshot, not from the final tree: an edit is reported whether the host kept it, replaced it
//!    with other content, or replaced it with the exact release bytes, with the path and the saved copy. A file that differs and is
//!    not in the manifest is kept and listed.
//! 5. The new manifest is published (temporary file, rename, folder fsync) after the conflicts copies are durable, which [`prepare`]
//!    already made them.
//!
//! A symlink, a device change or anything that is not a regular file is skipped and listed, never followed or copied. The snapshot
//! is bounded by [`Limits::RELEASE`]: above it [`prepare`] stops before the host command, with the named repair.
//!
//! With no previous verified manifest there is no verified baseline: nothing is snapshotted or copied, no manifest is published,
//! and no removal authority comes from a scan.

use crate::delivery_manifest::{self as dm, Manifest, Payload, Source};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{CStr, OsStr, OsString};
use std::io::Read;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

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
    Io(std::io::Error),
}

impl From<std::io::Error> for WalkError {
    fn from(e: std::io::Error) -> Self {
        WalkError::Io(e)
    }
}

/// Why [`prepare`] stopped. The host command must not run.
#[derive(Debug)]
pub enum Stop {
    /// The plugin tree is above [`Limits`]; nothing was copied.
    OverCap { root: PathBuf, limits: Limits },
    /// The snapshot or an operator edit's copy could not be made durable.
    Io(String),
}

impl Stop {
    /// The message, with the named repair; `host` is the host's name for the repair command.
    pub fn message(&self, host: &str) -> String {
        match self {
            Stop::OverCap { root, limits } => format!(
                "the plugin folder {} holds more than {} entries or {} MiB, the most Delphi snapshots before an update; nothing was run. Repair: move what you added out of that folder, then run `delphi connect {host} --update` again",
                root.display(),
                limits.entries,
                limits.bytes / (1024 * 1024)
            ),
            Stop::Io(e) => format!("Delphi could not save a copy of the plugin folder's changed files before the update ({e}); nothing was run. Repair: run `delphi connect {host} --update` again"),
        }
    }
}

/// An operator edit found by the snapshot, with the durable copy of its bytes.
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
}

impl After {
    pub fn text(self) -> &'static str {
        match self {
            After::Kept => "the host kept your change",
            After::ReplacedWithRelease => "the host replaced it with this release's file",
            After::Replaced => "the host replaced it with other content",
            After::Gone => "the host removed it",
            After::Unknown => "the folder could not be read back after the update",
        }
    }
}

/// The state between the snapshot and the host command; hand it to [`finish`].
#[derive(Debug)]
pub struct Prepared {
    host: String,
    data_dir: PathBuf,
    /// The root's real path; `None` when it does not exist or cannot be resolved.
    real: Option<PathBuf>,
    /// The previous verified manifest: the baseline. `None`: no verified baseline.
    old: Option<Manifest>,
    pub conflicts: Vec<Conflict>,
    skipped: Vec<(String, &'static str)>,
}

impl Prepared {
    /// Whether a verified baseline (a previous verified manifest for this host and root) was found.
    pub fn has_baseline(&self) -> bool {
        self.old.is_some()
    }
}

/// What the update did to the delivery record.
#[derive(Debug)]
pub struct Report {
    /// Operator edits from the snapshot, with what the host did to each.
    pub conflicts: Vec<(Conflict, After)>,
    /// Paths skipped and why (a link, another device, not a regular file).
    pub skipped: Vec<(String, &'static str)>,
    /// Files that differ from the release's payload and from the old manifest: kept, and not in the manifest.
    pub unlisted: Vec<String>,
    /// The new verified manifest, when one was published.
    pub manifest: Option<Manifest>,
    /// Why no manifest was published, when none was.
    pub note: Option<String>,
    /// The root the report's paths are relative to.
    pub root: Option<PathBuf>,
}

impl Report {
    /// The report as lines for the operator: each conflict with its copy, each skipped path, each kept file with the one command
    /// that removes it by hand, and why no manifest was published.
    pub fn lines(&self) -> Vec<String> {
        let mut o = Vec::new();
        let root = self.root.as_deref().unwrap_or(Path::new(""));
        for (c, after) in &self.conflicts {
            o.push(format!("changed before this update: {} ({}); your version is saved at {}", c.path, after.text(), c.copy.display()));
        }
        for (p, why) in &self.skipped {
            o.push(format!("skipped: {p} ({why})"));
        }
        for p in &self.unlisted {
            o.push(format!("kept: {p} is not this release's file, so it is not in the delivery record; to remove it by hand: rm {}", shell_quote(&root.join(p))));
        }
        if let Some(n) = &self.note {
            o.push(n.clone());
        }
        o
    }
}

fn shell_quote(p: &Path) -> String {
    format!("'{}'", p.to_string_lossy().replace('\'', "'\\''"))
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

/// The names in the pinned folder `dir`, read through a fresh descriptor of it (so `dir` keeps its own offset).
fn names(dir: &OwnedFd) -> std::io::Result<Vec<OsString>> {
    let fd = dm::openat(dir.as_raw_fd(), OsStr::new("."), libc::O_RDONLY | libc::O_DIRECTORY, 0)?;
    // SAFETY: `fd` is a fresh, owned directory descriptor; fdopendir takes it over and closedir releases it.
    let d = unsafe { libc::fdopendir(fd.as_raw_fd()) };
    if d.is_null() {
        return Err(std::io::Error::last_os_error());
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
            break if err == 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(err)) };
        }
        // SAFETY: `d_name` of a live entry is a NUL-terminated name.
        let name = unsafe { CStr::from_ptr((*e).d_name.as_ptr()) }.to_bytes();
        if name != b"." && name != b".." {
            out.push(OsStr::from_bytes(name).to_os_string());
        }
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

/// Reads the tree below `real` from scratch: the root opened no-follow and pinned, every folder below it opened no-follow from
/// its pinned parent, regular files only, all on the root's device. Links, other devices, non-regular files, names that are not
/// UTF-8 and entries that changed between the look and the open are skipped and listed. `keep` decides, by path and digest,
/// whose bytes to return. Above `limits` the walk stops with [`WalkError::OverCap`].
fn read_tree(real: &Path, limits: Limits, keep: &dyn Fn(&str, &str) -> bool) -> Result<Tree, WalkError> {
    let root = dm::open_dir(real)?;
    let rm = dm::meta(&root)?;
    let mut tree = Tree { id: (rm.dev(), rm.ino()), ..Tree::default() };
    let (mut entries, mut bytes) = (0usize, 0u64);
    let mut stack: Vec<(String, OwnedFd)> = vec![(String::new(), root)];
    while let Some((prefix, dir)) = stack.pop() {
        let mut list = names(&dir)?;
        list.sort();
        for name in list {
            entries += 1;
            if entries > limits.entries {
                return Err(WalkError::OverCap);
            }
            let Some(text) = name.to_str() else {
                tree.skipped.push((format!("{prefix}{}", name.to_string_lossy()), "a name that is not UTF-8"));
                continue;
            };
            let rel = format!("{prefix}{text}");
            let st = match lstat_at(&dir, &name) {
                Ok(st) => st,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(e) => return Err(e.into()),
            };
            let kind = st.st_mode & libc::S_IFMT;
            if kind == libc::S_IFLNK {
                tree.skipped.push((rel, "a link; not followed"));
                continue;
            }
            if st.st_dev as u64 != tree.id.0 {
                tree.skipped.push((rel, "on another device; not followed"));
                continue;
            }
            if kind == libc::S_IFDIR {
                let Ok(sub) = dm::openat(dir.as_raw_fd(), &name, libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW, 0) else {
                    tree.skipped.push((rel, "a folder that changed while it was read"));
                    continue;
                };
                let m = dm::meta(&sub)?;
                if (m.dev(), m.ino()) != (st.st_dev as u64, st.st_ino as u64) {
                    tree.skipped.push((rel, "a folder that changed while it was read"));
                    continue;
                }
                stack.push((format!("{rel}/"), sub));
                continue;
            }
            if kind != libc::S_IFREG {
                tree.skipped.push((rel, "not a regular file"));
                continue;
            }
            let Ok(fd) = dm::openat(dir.as_raw_fd(), &name, libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK, 0) else {
                tree.skipped.push((rel, "a file that changed while it was read"));
                continue;
            };
            let m = dm::meta(&fd)?;
            if !m.is_file() || (m.dev(), m.ino()) != (st.st_dev as u64, st.st_ino as u64) {
                tree.skipped.push((rel, "a file that changed while it was read"));
                continue;
            }
            let room = limits.bytes.saturating_sub(bytes);
            let mut buf = Vec::new();
            std::fs::File::from(fd).take(room + 1).read_to_end(&mut buf)?;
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

// ---- the conflicts copies --------------------------------------------------------------------------------------------------

/// Copies each kept file into a fresh run folder below the manifest's folder (`conflicts/<run>/<path>`): temporary file, fsync,
/// rename, then every folder on the way synced. Returns the conflicts with their copies.
fn save_copies(data_dir: &Path, host: &str, real: &Path, kept: &BTreeMap<String, Vec<u8>>) -> std::io::Result<Vec<Conflict>> {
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
    dm::fsync_dir(&conflicts)?;
    let run_fd = dm::walk(&conflicts, Path::new(&run), false, true)?;
    let base = dm::manifest_path(data_dir, host, real).parent().map(|p| p.join("conflicts").join(&run)).unwrap_or_default();
    let mut out = Vec::new();
    for (rel, bytes) in kept {
        let p = Path::new(rel);
        let parent = p.parent().unwrap_or(Path::new(""));
        let dir = dm::walk(&run_fd, parent, true, true)?;
        let leaf = p.file_name().ok_or_else(|| std::io::Error::other("a path with no file name"))?;
        dm::stage_and_rename(&dir, leaf, bytes, 0o600, false)?;
        dm::fsync_dir(&dir)?;
        out.push(Conflict { path: rel.clone(), copy: base.join(p), sha256: dm::sha256(bytes) });
    }
    dm::fsync_dir(&run_fd)?;
    Ok(out)
}

// ---- the two phases ---------------------------------------------------------------------------------------------------------

/// Step 1: under the caller's `connections` lock and before the host command. With a verified baseline (the published manifest
/// of `host` for `root`), snapshot the tree and copy every operator edit durably. On [`Stop`] the host command must not run.
pub fn prepare(data_dir: &Path, host: &str, root: &Path, limits: Limits) -> Result<Prepared, Stop> {
    let real = std::fs::canonicalize(root).ok();
    let old = real.as_deref().and_then(|r| dm::authority(data_dir, host, r));
    let mut prep = Prepared { host: host.to_string(), data_dir: data_dir.to_path_buf(), real, old, conflicts: Vec::new(), skipped: Vec::new() };
    let (Some(real), Some(old)) = (prep.real.clone(), prep.old.as_ref()) else { return Ok(prep) };
    let digests: BTreeMap<&str, &str> = old.files.iter().map(|p| (p.path.as_str(), p.sha256.as_str())).collect();
    let is_edit = |path: &str, sha: &str| digests.get(path) != Some(&sha);
    let tree = match read_tree(&real, limits, &is_edit) {
        Ok(t) => t,
        Err(WalkError::OverCap) => return Err(Stop::OverCap { root: real, limits }),
        Err(WalkError::Io(e)) => return Err(Stop::Io(e.to_string())),
    };
    if tree.id != (old.root_dev, old.root_ino) {
        // the root changed between the authority check and the snapshot: no baseline for this run
        prep.old = None;
        return Ok(prep);
    }
    prep.conflicts = save_copies(data_dir, host, &real, &tree.kept).map_err(|e| Stop::Io(e.to_string()))?;
    prep.skipped = tree.skipped;
    Ok(prep)
}

/// Steps 3 to 5, after the host command: verify the tree against `expected` (the release's payload for this host, path and
/// sha256), report the snapshot's conflicts with what the host did to each, and publish the new verified manifest.
pub fn finish(prep: Prepared, expected: &[(&str, &str)], source: Source, limits: Limits) -> Report {
    let mut report = Report { conflicts: Vec::new(), skipped: prep.skipped.clone(), unlisted: Vec::new(), manifest: None, note: None, root: prep.real.clone() };
    let (Some(real), Some(old)) = (prep.real.as_deref(), prep.old.as_ref()) else {
        // no verified baseline: nothing was snapshotted or copied, and no removal authority comes from what is there now
        report.note = Some("no delivery record of this plugin folder existed before this update, so none is made from what is there now; its files are kept and listed at removal".into());
        return report;
    };
    let after = match read_tree(real, limits, &|_, _| false) {
        Ok(t) => t,
        Err(e) => {
            let why = match e {
                WalkError::OverCap => "the plugin folder grew past the snapshot limit".to_string(),
                WalkError::Io(e) => e.to_string(),
            };
            report.note = Some(format!("the plugin folder could not be read back after the update ({why}); the previous delivery record stays"));
            report.conflicts = prep.conflicts.into_iter().map(|c| (c, After::Unknown)).collect();
            return report;
        }
    };
    let release: BTreeMap<&str, &str> = expected.iter().copied().collect();
    let previous: BTreeMap<&str, &str> = old.files.iter().map(|p| (p.path.as_str(), p.sha256.as_str())).collect();
    let now: BTreeMap<&str, &Seen> = after.files.iter().map(|s| (s.path.as_str(), s)).collect();
    let mut files = Vec::new();
    for s in &after.files {
        let p = s.path.as_str();
        if release.get(p) == Some(&s.sha256.as_str()) || previous.get(p) == Some(&s.sha256.as_str()) {
            files.push(Payload { path: s.path.clone(), sha256: s.sha256.clone(), mode: s.mode });
        } else {
            report.unlisted.push(s.path.clone());
        }
    }
    for c in prep.conflicts {
        let state = match now.get(c.path.as_str()) {
            None => After::Gone,
            Some(s) if s.sha256 == c.sha256 => After::Kept,
            Some(s) if release.get(c.path.as_str()) == Some(&s.sha256.as_str()) => After::ReplacedWithRelease,
            Some(_) => After::Replaced,
        };
        report.conflicts.push((c, state));
    }
    let seen: BTreeSet<(String, &'static str)> = report.skipped.iter().cloned().chain(after.skipped.iter().cloned()).collect();
    report.skipped = seen.into_iter().collect();
    match dm::publish_verified(&prep.data_dir, &prep.host, real, after.id, source, files) {
        Ok(m) => report.manifest = Some(m),
        Err(dm::DeliverError::PublishedDurabilityUncertain(m, e)) => {
            report.note = Some(format!("the delivery record was published, but syncing its folder failed ({e}); run the update again to settle it"));
            report.manifest = Some(*m);
        }
        Err(e) => report.note = Some(format!("{e}; the previous delivery record stays")),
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
mod tests {
    use super::*;
    use std::os::unix::fs::{symlink, PermissionsExt};

    const L: Limits = Limits { entries: 64, bytes: 64 * 1024 };

    fn src() -> Source {
        Source { path: "owner/repo".into(), git_ref: "stable".into(), tree_sha256: "t".into() }
    }
    fn item<'a>(path: &'a str, bytes: &'a [u8]) -> dm::Item<'a> {
        dm::Item { path, bytes, mode: 0o644 }
    }
    /// A data directory and a plugin root holding a verified old payload (`a`, `d/b`, `c`).
    fn baseline() -> (tempfile::TempDir, tempfile::TempDir, PathBuf) {
        let (data, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        dm::deliver(data.path(), "h", root.path(), src(), &[item("a", b"old a"), item("d/b", b"old b"), item("c", b"old c")]).unwrap();
        let real = std::fs::canonicalize(root.path()).unwrap();
        (data, root, real)
    }
    fn sha(b: &[u8]) -> String {
        dm::sha256(b)
    }

    #[test]
    fn an_edit_the_host_replaces_with_the_exact_release_bytes_is_reported_with_its_copy() {
        let (data, _root, real) = baseline();
        std::fs::write(real.join("a"), b"my edit").unwrap();
        let prep = prepare(data.path(), "h", &real, L).unwrap();
        assert!(prep.has_baseline());
        assert_eq!(prep.conflicts.len(), 1);
        // the copy is durable before the host command runs, owner-only
        let copy = prep.conflicts[0].copy.clone();
        assert_eq!(std::fs::read(&copy).unwrap(), b"my edit");
        assert_eq!(std::fs::metadata(&copy).unwrap().permissions().mode() & 0o777, 0o600);
        // the host writes the release's exact bytes over the edit
        std::fs::write(real.join("a"), b"new a").unwrap();
        let (na, nb) = (sha(b"new a"), sha(b"new b"));
        let expected = [("a", na.as_str()), ("d/b", nb.as_str())];
        let r = finish(prep, &expected, src(), L);
        assert_eq!(r.conflicts.len(), 1, "the edit is reported from the snapshot, though the final file is the release's");
        assert_eq!((r.conflicts[0].0.path.as_str(), r.conflicts[0].1), ("a", After::ReplacedWithRelease));
        assert_eq!(std::fs::read(&r.conflicts[0].0.copy).unwrap(), b"my edit", "the copy keeps the edit");
        let lines = r.lines().join("\n");
        assert!(lines.contains("changed before this update: a") && lines.contains(&copy.display().to_string()), "{lines}");
        let m = r.manifest.expect("a new verified manifest");
        assert!(m.files.iter().any(|p| p.path == "a" && p.sha256 == na));
        assert_eq!(dm::authority(data.path(), "h", &real).unwrap(), m);
    }

    #[test]
    fn every_fate_of_an_edit_is_reported_and_only_release_or_old_verified_bytes_enter_the_manifest() {
        let (data, _root, real) = baseline();
        std::fs::write(real.join("a"), b"edit a").unwrap();
        std::fs::write(real.join("d/b"), b"edit b").unwrap();
        std::fs::write(real.join("c"), b"edit c").unwrap();
        std::fs::write(real.join("mine"), b"unlisted").unwrap();
        let prep = prepare(data.path(), "h", &real, L).unwrap();
        let paths: Vec<_> = prep.conflicts.iter().map(|c| c.path.as_str()).collect();
        assert_eq!(paths, ["a", "c", "d/b", "mine"], "an edit, and a file the old manifest does not list, are both copied");
        // the host keeps `a`, overwrites `d/b` with other bytes, removes `c`, adds the release's `e`, and leaves `mine`
        std::fs::write(real.join("d/b"), b"host other").unwrap();
        std::fs::remove_file(real.join("c")).unwrap();
        std::fs::write(real.join("e"), b"new e").unwrap();
        let ne = sha(b"new e");
        let nb = sha(b"new b");
        let r = finish(prep, &[("e", ne.as_str()), ("d/b", nb.as_str())], src(), L);
        let fates: BTreeMap<_, _> = r.conflicts.iter().map(|(c, a)| (c.path.as_str(), *a)).collect();
        assert_eq!(fates["a"], After::Kept);
        assert_eq!(fates["d/b"], After::Replaced);
        assert_eq!(fates["c"], After::Gone);
        assert_eq!(fates["mine"], After::Kept);
        let m = r.manifest.as_ref().unwrap();
        let listed: Vec<_> = m.files.iter().map(|p| p.path.as_str()).collect();
        assert_eq!(listed, ["e"], "only the release's bytes (and old verified bytes) are delivery inputs");
        assert_eq!(r.unlisted, ["a", "d/b", "mine"]);
        assert!(r.lines().iter().any(|l| l.starts_with("kept: mine") && l.contains("rm '")));
    }

    #[test]
    fn an_update_that_changed_nothing_keeps_the_old_verified_files_removable() {
        let (data, _root, real) = baseline();
        let prep = prepare(data.path(), "h", &real, L).unwrap();
        assert!(prep.conflicts.is_empty());
        let r = finish(prep, &[], src(), L);
        let m = r.manifest.unwrap();
        assert_eq!(m.files.len(), 3, "no removal capability is lost when the host published nothing new");
        assert_eq!(dm::removable(&m, &real).len(), 3);
    }

    #[test]
    fn a_symlink_in_the_tree_is_skipped_and_listed_never_followed_or_copied() {
        let (data, _root, real) = baseline();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("secret"), b"outside").unwrap();
        symlink(outside.path().join("secret"), real.join("link-file")).unwrap();
        symlink(outside.path(), real.join("d/link-dir")).unwrap();
        let prep = prepare(data.path(), "h", &real, L).unwrap();
        assert!(prep.conflicts.is_empty(), "a link is not an edit to copy: {:?}", prep.conflicts);
        let r = finish(prep, &[], src(), L);
        let skipped: Vec<_> = r.skipped.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(skipped, ["d/link-dir", "link-file"]);
        assert!(r.skipped.iter().all(|(_, why)| why.contains("link")));
        assert!(r.manifest.as_ref().unwrap().files.iter().all(|p| !p.path.contains("link")));
        assert!(r.lines().iter().any(|l| l == "skipped: link-file (a link; not followed)"));
    }

    #[test]
    fn a_fifo_is_skipped_without_blocking() {
        let (data, _root, real) = baseline();
        let c = std::ffi::CString::new(real.join("fifo").to_str().unwrap()).unwrap();
        // SAFETY: valid C string.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        let prep = prepare(data.path(), "h", &real, L).unwrap();
        assert!(prep.conflicts.is_empty());
        let r = finish(prep, &[], src(), L);
        assert_eq!(r.skipped, vec![("fifo".to_string(), "not a regular file")]);
    }

    #[test]
    fn a_tree_above_the_cap_stops_before_the_host_command_and_copies_nothing() {
        // too many entries
        let (data, _root, real) = baseline();
        for i in 0..8 {
            std::fs::write(real.join(format!("extra{i}")), b"x").unwrap();
        }
        let few = Limits { entries: 8, bytes: 1 << 20 };
        let stop = prepare(data.path(), "h", &real, few).unwrap_err();
        assert!(matches!(stop, Stop::OverCap { .. }));
        let msg = stop.message("copilot");
        assert!(msg.contains("nothing was run") && msg.contains("delphi connect copilot --update"), "{msg}");
        let folder = dm::manifest_path(data.path(), "h", &real).parent().unwrap().to_path_buf();
        assert!(!folder.join("conflicts").exists(), "nothing was copied");
        // too many bytes
        let (data, _root, real) = baseline();
        std::fs::write(real.join("big"), vec![b'x'; 2048]).unwrap();
        let small = Limits { entries: 64, bytes: 1024 };
        assert!(matches!(prepare(data.path(), "h", &real, small), Err(Stop::OverCap { .. })));
    }

    #[test]
    fn a_concurrent_writer_matching_the_new_payload_is_not_removable_until_the_new_manifest_is_published() {
        let (data, _root, real) = baseline();
        let prep = prepare(data.path(), "h", &real, L).unwrap();
        // mid-update, a writer (the host's own updater, or anyone) makes `a` match the new payload exactly
        std::fs::write(real.join("a"), b"new a").unwrap();
        let old = dm::authority(data.path(), "h", &real).unwrap();
        assert!(!dm::removable(&old, &real).contains(&"a".to_string()), "matching bytes confer no removal authority before publication");
        let na = sha(b"new a");
        let r = finish(prep, &[("a", na.as_str())], src(), L);
        let now = dm::authority(data.path(), "h", &real).unwrap();
        assert_eq!(Some(&now), r.manifest.as_ref());
        assert!(dm::removable(&now, &real).contains(&"a".to_string()), "once the new manifest is published it is removable");
    }

    #[test]
    fn with_no_verified_baseline_nothing_is_copied_and_no_manifest_is_made_from_the_tree() {
        let (data, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        std::fs::write(root.path().join("a"), b"whatever").unwrap();
        let prep = prepare(data.path(), "h", root.path(), L).unwrap();
        assert!(!prep.has_baseline() && prep.conflicts.is_empty());
        let a = sha(b"whatever");
        let r = finish(prep, &[("a", a.as_str())], src(), L);
        assert!(r.manifest.is_none() && r.note.is_some());
        assert!(dm::authority(data.path(), "h", root.path()).is_none());
        assert_eq!(std::fs::read_dir(data.path()).unwrap().count(), 0, "nothing written to the data directory");
    }

    #[test]
    fn the_table_digest_ignores_order() {
        assert_eq!(table_sha256(&[("a", "1"), ("b", "2")]), table_sha256(&[("b", "2"), ("a", "1")]));
        assert_ne!(table_sha256(&[("a", "1")]), table_sha256(&[("a", "2")]));
    }
}
