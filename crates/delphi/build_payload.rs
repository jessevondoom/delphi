//! The release's expected plugin payload (spec 074-A1 (b), S7 part 3), generated from an explicit, checked-in list of the files
//! the release ships (`crates/delphi/release-payload.list`), never from whatever happens to be on disk: an untracked file in the
//! tree (`.DS_Store`, an editor's backup) cannot enter the table. Shared by `build.rs` and the tests (`tests/release_payload_list.rs`
//! checks the list against `git ls-files`; the build script starts no process). Everything is read through one pinned descriptor of the
//! repository root: each folder is opened with no-follow from its pinned parent, each file with no-follow and without blocking,
//! checked to be a regular file, and hashed from that same descriptor, so the file checked is the file hashed. Any error (an
//! unknown tree, a path that is not plain, a duplicate, a configured tree with no listed file, a missing file, a link anywhere on
//! the way, anything that is not a regular file, a read that fails) stops the build.
#![allow(dead_code)]

use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::ffi::CString;
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Component, Path};

/// The plugin trees the release ships, by name, relative to the repository root (today only the one the `delphi` marketplace
/// publishes).
pub const TREES: &[(&str, &str)] = &[("claude-code", "ecosystem/claude-code/delphi")];

/// The list, relative to the repository root.
pub const LIST: &str = "crates/delphi/release-payload.list";

/// Parses the list: one `<tree> <path>` per line, `path` relative to the tree's folder; blank lines and `#` comments are ignored.
pub fn parse(list: &str) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    for (n, line) in list.lines().enumerate() {
        let line = line.trim_end();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let at = || format!("{LIST} line {}", n + 1);
        let (tree, path) = line.split_once(' ').ok_or_else(|| format!("{}: not `<tree> <path>`", at()))?;
        if !TREES.iter().any(|(t, _)| *t == tree) {
            return Err(format!("{}: unknown tree {tree:?}", at()));
        }
        let plain = !path.is_empty() && !path.contains('\\') && !path.contains("//") && !path.ends_with('/') && Path::new(path).components().all(|c| matches!(c, Component::Normal(_)));
        if !plain {
            return Err(format!("{}: {path:?} is not a plain relative path", at()));
        }
        if !seen.insert((tree.to_string(), path.to_string())) {
            return Err(format!("{}: {path:?} is listed twice", at()));
        }
        out.push((tree.to_string(), path.to_string()));
    }
    Ok(out)
}

/// The repository root, pinned: every later read is relative to this descriptor, so moving or relinking the path after this point
/// changes nothing that is read.
pub fn pin(root: &Path) -> Result<OwnedFd, String> {
    let c = CString::new(root.as_os_str().as_bytes()).map_err(|e| format!("{}: {e}", root.display()))?;
    // SAFETY: a valid NUL-terminated path; the descriptor is owned below.
    let fd = unsafe { libc::open(c.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC) };
    if fd < 0 {
        return Err(format!("{}: {}", root.display(), std::io::Error::last_os_error()));
    }
    // SAFETY: `fd` was just opened and is owned by nobody else.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

fn openat(dir: &OwnedFd, name: &std::ffi::OsStr, flags: libc::c_int) -> std::io::Result<OwnedFd> {
    let c = CString::new(name.as_bytes()).map_err(std::io::Error::other)?;
    // SAFETY: a valid descriptor and a NUL-terminated name; the result is owned below.
    let fd = unsafe { libc::openat(dir.as_raw_fd(), c.as_ptr(), flags | libc::O_CLOEXEC) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: `fd` was just opened and is owned by nobody else.
    Ok(unsafe { OwnedFd::from_raw_fd(fd) })
}

/// Opens `rel` (plain, relative) below the pinned `root`: every folder with no-follow, the leaf with no-follow and without blocking,
/// and the descriptor returned only when it is a regular file. The caller reads from this same descriptor.
fn open_rel(root: &OwnedFd, rel: &Path) -> Result<std::fs::File, String> {
    let parts: Vec<_> = rel.components().collect();
    if parts.is_empty() || !parts.iter().all(|c| matches!(c, Component::Normal(_))) {
        return Err(format!("{} is not a plain relative path", rel.display()));
    }
    let n = parts.len();
    let mut dir: Option<OwnedFd> = None;
    for (i, c) in parts.iter().enumerate() {
        let at = dir.as_ref().unwrap_or(root);
        let last = i + 1 == n;
        let flags = if last { libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK } else { libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_DIRECTORY };
        let fd = openat(at, c.as_os_str(), flags).map_err(|e| format!("{} (listed in {LIST}): {e}; a link or a missing {} on the way", rel.display(), if last { "file" } else { "folder" }))?;
        if last {
            let f = std::fs::File::from(fd);
            let md = f.metadata().map_err(|e| format!("{}: {e}", rel.display()))?;
            if !md.file_type().is_file() {
                return Err(format!("{} (listed in {LIST}) is not a regular file", rel.display()));
            }
            return Ok(f);
        }
        dir = Some(fd);
    }
    unreachable!("a non-empty path ends in a leaf")
}

/// The bytes of `rel` below the pinned `root`, read from the descriptor that passed the regular-file check, at most `max`.
pub fn read_file(root: &OwnedFd, rel: &Path, max: u64) -> Result<Vec<u8>, String> {
    let f = open_rel(root, rel)?;
    let mut bytes = Vec::new();
    f.take(max.saturating_add(1)).read_to_end(&mut bytes).map_err(|e| format!("{}: {e}", rel.display()))?;
    if bytes.len() as u64 > max {
        return Err(format!("{} is larger than {max} bytes", rel.display()));
    }
    Ok(bytes)
}

/// The cap on one shipped file (the release's snapshot bound per file is the same order).
pub const MAX_FILE: u64 = 64 << 20;

/// Exact membership: the list's files of `tree` are exactly `tracked` (paths relative to the repository root, as `git ls-files`
/// prints them). Anything tracked and unlisted, or listed and untracked, is named.
pub fn membership(entries: &[(String, String)], tree: &str, tracked: &[String]) -> Result<(), String> {
    let Some((_, dir)) = TREES.iter().find(|(t, _)| *t == tree) else { return Err(format!("unknown tree {tree:?}")) };
    let prefix = format!("{dir}/");
    let listed: BTreeSet<String> = entries.iter().filter(|(t, _)| t == tree).map(|(_, p)| p.clone()).collect();
    let mut have = BTreeSet::new();
    for t in tracked {
        let Some(rel) = t.strip_prefix(&prefix) else { return Err(format!("git lists {t:?} outside {dir}")) };
        have.insert(rel.to_string());
    }
    let unlisted: Vec<_> = have.difference(&listed).collect();
    let untracked: Vec<_> = listed.difference(&have).collect();
    if unlisted.is_empty() && untracked.is_empty() {
        return Ok(());
    }
    Err(format!("{LIST} must name exactly the tracked files of {dir}: tracked but not listed {unlisted:?}; listed but not tracked {untracked:?}"))
}

/// The generated Rust source of the table: per tree, every listed file's path and sha256, sorted, each hashed from the descriptor
/// that passed the regular-file check below the pinned `root`. `on_file` is told every file read (the build script's
/// `rerun-if-changed`). A configured tree with no listed file is refused: an empty table would make every host file unverifiable.
pub fn table(root: &OwnedFd, root_path: &Path, entries: &[(String, String)], on_file: &mut dyn FnMut(&Path)) -> Result<String, String> {
    let mut out = String::from("/// The release's expected plugin payload, per shipped tree: (tree, [(path, sha256)]). Generated by build.rs from the checked-in list.\npub static RELEASE_PAYLOAD: &[(&str, &[(&str, &str)])] = &[\n");
    for (name, dir) in TREES {
        let mut files: Vec<&str> = entries.iter().filter(|(t, _)| t == name).map(|(_, p)| p.as_str()).collect();
        if files.is_empty() {
            return Err(format!("{LIST} names no file of the shipped tree {name} ({dir})"));
        }
        files.sort_unstable();
        out.push_str(&format!("    ({name:?}, &[\n"));
        for rel in files {
            let full_rel = Path::new(dir).join(rel);
            let bytes = read_file(root, &full_rel, MAX_FILE)?;
            on_file(&root_path.join(&full_rel));
            let sha: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
            out.push_str(&format!("        ({rel:?}, {sha:?}),\n"));
        }
        out.push_str("    ]),\n");
    }
    out.push_str("];\n");
    Ok(out)
}
