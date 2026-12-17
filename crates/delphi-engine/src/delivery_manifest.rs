//! The delivery manifest (spec 074, amendment 074-A1, item (b); slice S7 part 2).
//!
//! `delivery-manifest.json` records, per host and root, what Delphi itself delivered: the host, the root's real path and identity
//! (device and inode), the source (path, ref, source-tree sha256) and, for every payload file, its relative path, sha256 and
//! mode, with state `verified`. It is the only authority for removal, so it is never built from a scan of the tree:
//!
//! * [`deliver`] writes every payload file itself (temp file and rename), reads each destination back and compares its hash,
//!   and only then publishes the manifest (temp file, rename, directory fsync). A short or changed read-back publishes nothing
//!   and leaves the previous manifest as it was.
//! * Removal authority moves only when a new verified manifest is published. A journal (`pending_update`), a retry or an
//!   observation never moves it: [`authority`] reads the published manifest and nothing else.
//! * After an interruption that cannot be attributed, the old manifest stays, and [`removable`] covers only the files whose
//!   sha256 still equals the digest the old manifest recorded for them.
//! * [`read`] is strict: no symlink, a size cap, an owner-only file, a known shape and the state `verified`.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Write;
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
}

/// The published record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub host: String,
    pub root: String,
    pub root_dev: u64,
    pub root_ino: u64,
    pub source: Source,
    pub files: Vec<Payload>,
    pub state: String,
}

/// A file to deliver: its relative path, content and mode.
pub struct Item<'a> {
    pub path: &'a str,
    pub bytes: &'a [u8],
    pub mode: u32,
}

/// The sha256 of `bytes`, in hex.
pub fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn bad(msg: impl Into<String>) -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::InvalidData, msg.into())
}

/// Where the manifest of `host` for `root` lives under `data_dir`: one folder per host and root.
pub fn manifest_path(data_dir: &Path, host: &str, root: &Path) -> PathBuf {
    let host: String = host.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
    let key = sha256(root.to_string_lossy().as_bytes());
    data_dir.join("delivery").join(format!("{host}-{}", &key[..16])).join(FILE)
}

/// A relative path that stays inside the root: normal components only.
fn checked_rel(rel: &str) -> std::io::Result<&Path> {
    let p = Path::new(rel);
    if rel.is_empty() || !p.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(bad(format!("payload path {rel:?} is not a plain relative path")));
    }
    Ok(p)
}

#[cfg(unix)]
fn identity(meta: &std::fs::Metadata) -> (u64, u64) {
    use std::os::unix::fs::MetadataExt;
    (meta.dev(), meta.ino())
}
#[cfg(not(unix))]
fn identity(_: &std::fs::Metadata) -> (u64, u64) {
    (0, 0)
}

fn set_mode(file: &std::fs::File, mode: u32) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(std::fs::Permissions::from_mode(mode & 0o777))?;
    }
    #[cfg(not(unix))]
    let _ = (file, mode);
    Ok(())
}

fn fsync_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::fs::File::open(dir)?.sync_all()?;
    }
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

/// Writes `bytes` to `dest` through a fresh temp file in the same folder and renames it into place.
fn write_atomic(dest: &Path, bytes: &[u8], mode: u32) -> std::io::Result<()> {
    let dir = dest.parent().ok_or_else(|| bad("destination has no folder"))?;
    std::fs::create_dir_all(dir)?;
    let (tmp, mut f) = delphi_core::tempname::create_file(dir, ".delphi-deliver", ".tmp")?;
    let done = (|| {
        f.write_all(bytes)?;
        set_mode(&f, mode)?;
        f.sync_all()
    })();
    drop(f);
    if let Err(e) = done.and_then(|()| std::fs::rename(&tmp, dest)) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    fsync_dir(dir)
}

/// The hash of the regular file at `path`, or `None` when it is missing, a link or not a regular file.
fn hash_regular(path: &Path) -> Option<String> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    std::fs::read(path).ok().map(|b| sha256(&b))
}

/// Delivers `items` into `root`, reads every destination back by hash and, only when all match, publishes a new verified
/// manifest at [`manifest_path`]. On any failure nothing is published and the previous manifest (if any) is untouched.
pub fn deliver(data_dir: &Path, host: &str, root: &Path, source: Source, items: &[Item<'_>]) -> std::io::Result<Manifest> {
    let real = std::fs::canonicalize(root)?;
    let (root_dev, root_ino) = identity(&std::fs::metadata(&real)?);
    let mut files = Vec::with_capacity(items.len());
    for item in items {
        let rel = checked_rel(item.path)?;
        let dest = real.join(rel);
        if std::fs::symlink_metadata(&dest).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(bad(format!("{} is a link; Delphi does not write through it", item.path)));
        }
        write_atomic(&dest, item.bytes, item.mode)?;
        files.push(Payload { path: item.path.to_string(), sha256: sha256(item.bytes), mode: item.mode & 0o777 });
    }
    for p in &files {
        if hash_regular(&real.join(&p.path)).as_deref() != Some(p.sha256.as_str()) {
            return Err(bad(format!("{} did not read back as written; no manifest was published", p.path)));
        }
    }
    let m = Manifest {
        host: host.to_string(),
        root: real.to_string_lossy().into_owned(),
        root_dev,
        root_ino,
        source,
        files,
        state: VERIFIED.to_string(),
    };
    let mut json = serde_json::to_vec_pretty(&m).map_err(std::io::Error::other)?;
    json.push(b'\n');
    if json.len() as u64 > MAX_BYTES {
        return Err(bad("the manifest would exceed its size limit; none was published"));
    }
    write_atomic(&manifest_path(data_dir, host, &real), &json, 0o600)?;
    Ok(m)
}

/// Reads a manifest strictly: a regular file (never a link), within [`MAX_BYTES`], owner-only, of the known shape, state `verified`,
/// every payload path plain and relative.
pub fn read(path: &Path) -> std::io::Result<Manifest> {
    let meta = std::fs::symlink_metadata(path)?;
    if !meta.is_file() {
        return Err(bad("the delivery manifest is not a regular file"));
    }
    if meta.len() > MAX_BYTES {
        return Err(bad("the delivery manifest is over its size limit"));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o077 != 0 {
            return Err(bad("the delivery manifest is readable or writable by others"));
        }
    }
    let m: Manifest = serde_json::from_slice(&std::fs::read(path)?).map_err(|e| bad(format!("the delivery manifest is malformed: {e}")))?;
    if m.state != VERIFIED {
        return Err(bad(format!("the delivery manifest state is {:?}, not {VERIFIED:?}", m.state)));
    }
    for p in &m.files {
        checked_rel(&p.path)?;
    }
    Ok(m)
}

/// The removal authority for `host` and `root`: the published manifest, when it reads strictly and still names this very root
/// (same real path, same device and inode). Nothing else (journal, retry, observation) confers or moves it.
pub fn authority(data_dir: &Path, host: &str, root: &Path) -> Option<Manifest> {
    let real = std::fs::canonicalize(root).ok()?;
    let m = read(&manifest_path(data_dir, host, &real)).ok()?;
    let (dev, ino) = identity(&std::fs::metadata(&real).ok()?);
    (m.host == host && Path::new(&m.root) == real && m.root_dev == dev && m.root_ino == ino).then_some(m)
}

/// The relative paths under `root` that `old` may remove: regular files (never links) whose sha256 still equals the digest
/// `old` recorded for that path. A changed, replaced or missing file is left alone.
pub fn removable(old: &Manifest, root: &Path) -> Vec<String> {
    old.files
        .iter()
        .filter(|p| checked_rel(&p.path).is_ok() && hash_regular(&root.join(&p.path)).as_deref() == Some(p.sha256.as_str()))
        .map(|p| p.path.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src() -> Source {
        Source { path: "/src".into(), git_ref: "main".into(), tree_sha256: "t".into() }
    }
    fn item<'a>(path: &'a str, bytes: &'a [u8]) -> Item<'a> {
        Item { path, bytes, mode: 0o644 }
    }

    #[test]
    fn publishes_after_read_back_and_records_everything() {
        let (data, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let m = deliver(data.path(), "copilot", root.path(), src(), &[item("a.txt", b"one"), item("d/b.txt", b"two")]).unwrap();
        assert_eq!(m.state, VERIFIED);
        assert_eq!(m.files[1].path, "d/b.txt");
        assert_eq!(m.files[0].sha256, sha256(b"one"));
        assert_eq!(std::fs::read(root.path().join("d/b.txt")).unwrap(), b"two");
        let back = authority(data.path(), "copilot", root.path()).unwrap();
        assert_eq!(back, m);
        let (dev, ino) = identity(&std::fs::metadata(std::fs::canonicalize(root.path()).unwrap()).unwrap());
        assert_eq!((back.root_dev, back.root_ino), (dev, ino));
    }

    #[test]
    fn a_failed_delivery_publishes_nothing_and_keeps_the_old_manifest() {
        let (data, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let old = deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).unwrap();
        // a payload path through a link is refused before anything is published
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc/hosts", root.path().join("l")).unwrap();
            assert!(deliver(data.path(), "h", root.path(), src(), &[item("a", b"2"), item("l", b"x")]).is_err());
        }
        assert!(deliver(data.path(), "h", root.path(), src(), &[item("../up", b"x")]).is_err());
        assert!(deliver(data.path(), "h", root.path(), src(), &[item("/abs", b"x")]).is_err());
        assert_eq!(authority(data.path(), "h", root.path()).unwrap(), old);
    }

    #[test]
    fn a_changed_destination_fails_read_back() {
        let (root, base) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let dest = base.path().join("f");
        write_atomic(&dest, b"x", 0o644).unwrap();
        let _ = root;
        assert_eq!(hash_regular(&dest).unwrap(), sha256(b"x"));
        std::fs::write(&dest, b"y").unwrap();
        assert_ne!(hash_regular(&dest).unwrap(), sha256(b"x"));
        #[cfg(unix)]
        {
            let l = base.path().join("l");
            std::os::unix::fs::symlink(&dest, &l).unwrap();
            assert_eq!(hash_regular(&l), None, "a link never counts as read back");
        }
    }

    #[test]
    fn the_manifest_is_owner_only_and_leaves_no_temp_files() {
        let (data, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).unwrap();
        let real = std::fs::canonicalize(root.path()).unwrap();
        let path = manifest_path(data.path(), "h", &real);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        }
        for dir in [path.parent().unwrap(), root.path()] {
            let names: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
            assert!(names.iter().all(|n| !n.contains(".tmp")), "{names:?}");
        }
    }

    #[test]
    fn the_strict_reader_refuses_bad_files() {
        let (data, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let m = deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).unwrap();
        let path = manifest_path(data.path(), "h", Path::new(&m.root));
        assert!(read(&path).is_ok());
        let good = std::fs::read_to_string(&path).unwrap();
        // malformed, wrong state, unknown field, hostile payload path
        for text in [
            "{not json".to_string(),
            good.replace("\"verified\"", "\"pending\""),
            good.replace("\"state\"", "\"extra\": 1,\n  \"state\""),
            good.replace("\"a\"", "\"../a\""),
        ] {
            std::fs::write(&path, &text).unwrap();
            assert!(read(&path).is_err(), "{text}");
        }
        // oversize
        std::fs::write(&path, vec![b' '; MAX_BYTES as usize + 1]).unwrap();
        assert!(read(&path).is_err());
        std::fs::write(&path, &good).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
            assert!(read(&path).is_err(), "group/world access");
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
            assert!(read(&path).is_ok());
            let link = path.with_file_name("link.json");
            std::os::unix::fs::symlink(&path, &link).unwrap();
            assert!(read(&link).is_err(), "symlink");
        }
    }

    #[test]
    fn authority_needs_the_same_root_and_ignores_the_journal() {
        let (data, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let old = deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).unwrap();
        // a journal file beside the manifest, even one claiming other files, changes nothing
        let dir = manifest_path(data.path(), "h", Path::new(&old.root)).parent().unwrap().to_path_buf();
        std::fs::write(dir.join("pending_update.json"), r#"{"files":["z"]}"#).unwrap();
        assert_eq!(authority(data.path(), "h", root.path()).unwrap(), old);
        // another host has none
        assert!(authority(data.path(), "other", root.path()).is_none());
        // a manifest that names a different identity is no authority
        let path = manifest_path(data.path(), "h", Path::new(&old.root));
        let text = std::fs::read_to_string(&path).unwrap().replace(&format!("\"root_ino\": {}", old.root_ino), "\"root_ino\": 1");
        std::fs::write(&path, text).unwrap();
        assert!(authority(data.path(), "h", root.path()).is_none());
    }

    #[test]
    fn authority_moves_only_with_a_new_verified_manifest() {
        let (data, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let first = deliver(data.path(), "h", root.path(), src(), &[item("a", b"1")]).unwrap();
        let second = deliver(data.path(), "h", root.path(), src(), &[item("a", b"2"), item("b", b"3")]).unwrap();
        assert_ne!(first, second);
        assert_eq!(authority(data.path(), "h", root.path()).unwrap(), second);
    }

    #[test]
    fn removal_covers_only_files_still_matching_the_old_digest() {
        let (data, root) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let old = deliver(data.path(), "h", root.path(), src(), &[item("keep", b"k"), item("edit", b"e"), item("gone", b"g"), item("swap", b"s")]).unwrap();
        let r = root.path();
        std::fs::write(r.join("edit"), b"user edit").unwrap();
        std::fs::remove_file(r.join("gone")).unwrap();
        #[cfg(unix)]
        {
            std::fs::remove_file(r.join("swap")).unwrap();
            std::fs::write(r.join("elsewhere"), b"s").unwrap();
            std::os::unix::fs::symlink(r.join("elsewhere"), r.join("swap")).unwrap();
        }
        std::fs::write(r.join("unlisted"), b"mine").unwrap();
        let set = removable(&old, &std::fs::canonicalize(r).unwrap());
        assert_eq!(set, vec!["keep".to_string()], "edited, missing, linked and unlisted files are never removable");
    }
}
