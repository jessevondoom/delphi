//! The team layer (LAYER-1, LAYER-8, SHARE-1, SHARE-3, SHARE-4): the joined team repository, served only where it verifies against
//! the roster pinned at the join.
//!
//! The repository carries a signed snapshot: `.delphi-team/files.txt` lists every file with its BLAKE3 and size, one per line in path
//! order, and `.delphi-team/sig.json` is a signature over those bytes in the team snapshot's own domain
//! (`delphi_xenia::team_sig`, bound to the pinned team id), so a member's signature on a bundle never passes as a snapshot.
//! A snapshot signed by a key outside the pinned roster, or not signed at all,
//! makes the whole layer `external`. A file that changed since it was signed, or is not in the snapshot, is `external` alone.

use crate::pins::TeamPin;
use crate::scan;
use crate::user::{meant_for, meant_in, name_of};
use crate::{Item, Layer, Origin, Record, Refused, Source, Status};
use std::collections::BTreeMap;
use std::os::fd::AsRawFd;
use std::path::Path;
use std::time::{Duration, Instant};

pub const SNAPSHOT_DIR: &str = ".delphi-team";
pub const SNAPSHOT_FILES: &str = ".delphi-team/files.txt";
pub const SNAPSHOT_SIG: &str = ".delphi-team/sig.json";
/// The name of the team's level wherever it is printed or read: `team:<name>` is the full name of the team's skill, and `team` in `off`
/// switches the team off (LAYER-4, SHARE-1). The team's id names the team and signs its snapshot, and is no part of a full name.
pub const TEAM_LABEL: &str = "team";

/// The snapshot bytes for the repository at `dir`, as `share publish` would sign them. Deterministic: the same tree gives the same bytes.
pub fn snapshot(dir: &Path) -> Result<String, String> {
    let (files, errors) = scan::walk(dir, &[SNAPSHOT_DIR]);
    if !errors.is_empty() {
        return Err(format!("cannot snapshot unreadable entries or links: {}", errors.join(", ")));
    }
    let mut out = String::new();
    for f in files {
        let bytes = scan::regular_bytes(&f.path).map_err(|e| format!("{}: {e}", f.rel))?;
        out.push_str(&format!("{} {} {}\n", scan::hash(&bytes), bytes.len(), f.rel));
    }
    Ok(out)
}

/// How long a read waits for another that is saving a newer state.
const WAIT: Duration = Duration::from_secs(2);

/// An exclusive lock on the file at `path`, which ends with this process whatever ends it. The standard library has one from Rust 1.89.
fn lock(path: &Path) -> Result<std::fs::File, String> {
    unsafe extern "C" {
        fn flock(fd: i32, operation: i32) -> i32;
    }
    #[cfg(unix)]
    use std::os::unix::fs::OpenOptionsExt;
    let failed = |why: String| format!("cannot lock {}: {why}", path.display());
    if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(failed("symbolic link; never followed".into()));
    }
    let mut options = std::fs::OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        #[cfg(target_os = "macos")]
        const O_NOFOLLOW: i32 = 0x0100;
        #[cfg(target_os = "linux")]
        const O_NOFOLLOW: i32 = 0x0002_0000;
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        const O_NOFOLLOW: i32 = 0;
        if O_NOFOLLOW != 0 {
            options.custom_flags(O_NOFOLLOW);
        }
        options.mode(0o600);
    }
    let file = options.open(path).map_err(|e| failed(e.to_string()))?;
    let until = Instant::now() + WAIT;
    // SAFETY: the descriptor stays open in `file`; LOCK_EX | LOCK_NB is a bounded try.
    while unsafe { flock(file.as_raw_fd(), 2 | 4) } != 0 {
        // Only a lock that is held is worth a wait; a drive that has none says so.
        let why = std::io::Error::last_os_error();
        if !matches!(why.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted) {
            return Err(failed(why.to_string()));
        }
        if Instant::now() >= until {
            return Err(failed("another Delphi command still holds it".into()));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(file)
}

/// Accept a snapshot that is not older than the last one accepted, and save its state (SHARE-3). Workers start side by side, so a state
/// that is saved already is only read; the comparison and the replacement of an older one are one step, under a lock.
pub fn accept_snapshot(library: &Path, team: &str, at: &str, hash: &str) -> Result<(), String> {
    let key = blake3::hash(team.as_bytes()).to_hex();
    let path = library.join(".local").join(format!("team-{key}.watermark"));
    let parse = |s: &str| delphi_xenia::time::parse_utc(s).ok_or("invalid snapshot time");
    let time = parse(at)?;
    // Whether the saved state is this one. An unreadable one must not reset trust.
    let saved = || -> Result<bool, String> {
        let bytes = match scan::regular_bytes(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(format!("cannot read snapshot watermark: {e}")),
        };
        let state = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
        let (last, previous) = state.split_once(' ').ok_or("invalid snapshot watermark")?;
        if !previous.strip_prefix("blake3:").is_some_and(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit())) {
            return Err("invalid snapshot watermark hash".into());
        }
        let last = parse(last)?;
        if time < last || (time == last && previous != hash) {
            return Err("snapshot rollback or conflicting snapshot at the same time (SHARE-3)".into());
        }
        Ok(time == last)
    };
    if saved()? {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    // Not `.lock`: an earlier release made a folder of that name, and left it when it was stopped.
    let _held = lock(&path.with_extension("write-lock"))?;
    if saved()? {
        return Ok(());
    }
    delphi_xenia::pins::write_atomic(&path, format!("{at} {hash}").as_bytes()).map_err(|e| format!("cannot save snapshot watermark: {e}"))
}

/// The signed snapshot: path to (hash, size).
type Listed = BTreeMap<String, (String, u64)>;

fn parse_snapshot(text: &str) -> Result<Listed, String> {
    let mut out = BTreeMap::new();
    let mut last: Option<String> = None;
    for (i, line) in text.lines().enumerate() {
        let mut parts = line.splitn(3, ' ');
        let (Some(h), Some(n), Some(rel)) = (parts.next(), parts.next(), parts.next()) else {
            return Err(format!("files.txt line {} is malformed", i + 1));
        };
        let n: u64 = n.parse().map_err(|_| format!("files.txt line {}: size is not a number", i + 1))?;
        if last.as_deref().is_some_and(|l| l >= rel) {
            return Err(format!("files.txt line {}: paths are not in strictly increasing order", i + 1));
        }
        last = Some(rel.to_string());
        out.insert(rel.to_string(), (h.to_string(), n));
    }
    Ok(out)
}

pub(crate) struct Team {
    pub sources: Vec<Source>,
    pub items: Vec<Item>,
    pub refused: Vec<Refused>,
    pub records: Vec<Record>,
}

pub(crate) fn load_with_label(pin: &TeamPin, library: &Path, label: &str) -> Team {
    let mut t = Team { sources: Vec::new(), items: Vec::new(), refused: Vec::new(), records: Vec::new() };
    let source = |status: Status, signer: Option<String>, hash: Option<String>| Source { layer: Layer::Team, label: label.into(), detail: format!("{} at {}", pin.id, pin.dir.display()), dir: pin.dir.clone(), signer, hash, status };
    if !std::fs::symlink_metadata(&pin.dir).is_ok_and(|m| m.is_dir()) {
        t.sources.push(source(Status::Skipped("joined, but the team directory is missing".into()), None, None));
        return t;
    }
    // The snapshot and its signature against the pinned roster (SHARE-3). Any failure here makes the whole layer external.
    let verified: Result<(String, Listed, String), String> = (|| {
        if !std::fs::symlink_metadata(pin.dir.join(SNAPSHOT_DIR)).is_ok_and(|m| m.is_dir()) {
            return Err("no signed snapshot: .delphi-team is not a real directory".into());
        }
        let files = scan::regular_bytes(&pin.dir.join(SNAPSHOT_FILES)).map_err(|e| format!("{SNAPSHOT_FILES}: {e}"))?;
        let sig = scan::regular_bytes(&pin.dir.join(SNAPSHOT_SIG)).map_err(|e| format!("{SNAPSHOT_SIG}: {e}"))?;
        let car = delphi_xenia::team_sig::verify(&pin.id, &files, &sig).map_err(|e| format!("the snapshot signature does not verify for team `{}`: {}", pin.id, e))?;
        if !pin.roster.contains(&car.kid) {
            return Err(format!("the snapshot is signed by `{}`, who is not in the pinned roster", car.kid));
        }
        let listed = parse_snapshot(std::str::from_utf8(&files).map_err(|e| e.to_string())?)?;
        let hash = scan::hash(&files);
        accept_snapshot(library, &pin.id, &car.signed_at, &hash)?;
        Ok((car.kid, listed, hash))
    })();
    let (signer, listed, snap_hash) = match verified {
        Ok((k, l, h)) => (Some(k), l, Some(h)),
        Err(why) => {
            t.sources.push(source(Status::Skipped(format!("{}; its content is external, never served as instructions", why)), None, None));
            (None, BTreeMap::new(), None)
        }
    };
    if signer.is_some() {
        t.sources.push(source(Status::Served, signer.clone(), snap_hash));
    }
    let (files, links) = scan::walk(&pin.dir, &[SNAPSHOT_DIR]);
    for l in links {
        t.refused.push(Refused { layer: Some(Layer::Team), name: name_of(label, &l), roles: meant_in(&pin.dir, &l, None), rel: l, reason: "unreadable entry or symbolic link; never followed".into() });
    }
    for rel in listed.keys() {
        if !files.iter().any(|f| &f.rel == rel) {
            t.refused.push(Refused { layer: Some(Layer::Team), name: name_of(label, rel), roles: meant_in(&pin.dir, rel, None), rel: rel.clone(), reason: "listed in the signed snapshot but missing".into() });
        }
    }
    for f in files {
        let refuse = |why: String, t: &mut Team| t.refused.push(Refused { layer: Some(Layer::Team), name: name_of(label, &f.rel), roles: meant_in(&pin.dir, &f.rel, std::fs::read_to_string(&f.path).ok().as_deref()), rel: f.rel.clone(), reason: why });
        let bytes = match scan::regular_bytes(&f.path) {
            Ok(bytes) => bytes,
            Err(e) => {
                refuse(format!("cannot read: {e}"), &mut t);
                continue;
            }
        };
        let origin = match (&signer, listed.get(&f.rel)) {
            (Some(_), Some((h, n))) if *h == scan::hash(&bytes) && *n == bytes.len() as u64 => Origin::Team,
            _ => Origin::External,
        };
        if let Some(why) = scan::path_refusal(&f.rel, &f.path) {
            refuse(why, &mut t);
            continue;
        }
        if !f.rel.ends_with(".md") {
            continue;
        }
        if origin == Origin::External {
            let why = if signer.is_none() {
                "the team snapshot does not verify"
            } else if listed.contains_key(&f.rel) {
                "changed since the snapshot was signed"
            } else {
                "not in the signed snapshot"
            };
            refuse(format!("external: {}; never served as instructions", why), &mut t);
        }
        let Some((kind, bare)) = crate::user::classify(&f.rel) else {
            // Projected docs/ and pointers.md under updates/**/ are strictly data-only (SHARE-15, GUARD-10).
            t.records.push(Record { layer: Layer::Team, source: label.into(), rel: f.rel.clone(), path: f.path.clone(), origin, sender: None, text: String::from_utf8_lossy(&bytes).into_owned() });
            continue;
        };
        if origin == Origin::External {
            continue;
        }
        let text = String::from_utf8_lossy(&bytes).to_string();
        let roles = meant_for(&f.rel, Some(&text));
        match crate::user::item(Layer::Team, label, &format!("{} at {}", pin.id, pin.dir.display()), kind, &bare, &f.rel, text, signer.clone(), origin) {
            Ok(item) => t.items.push(item),
            Err(why) => t.refused.push(Refused { layer: Some(Layer::Team), name: format!("{}:{}", label, bare), rel: f.rel.clone(), reason: why, roles }),
        }
    }
    t
}

#[cfg(test)]
mod tests {
    /// A pipe cannot be locked on macOS; on Linux it can, and then there is no error to look at.
    #[test]
    fn share_3_a_lock_that_is_refused_is_not_waited_for() {
        let tmp = tempfile::tempdir().unwrap();
        let pipe = tmp.path().join("pipe");
        assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
        let from = std::time::Instant::now();
        let got = super::lock(&pipe);
        assert!(from.elapsed() < super::WAIT, "it waited: {got:?}");
        assert!(!cfg!(target_os = "macos") || got.unwrap_err().contains("not supported"));
    }

    #[cfg(unix)]
    #[test]
    fn share_3_a_symlink_lock_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("target");
        std::fs::write(&target, "").unwrap();
        let link = tmp.path().join("team.write-lock");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let err = super::lock(&link).unwrap_err();
        assert!(err.contains("symbolic link"), "{err}");
    }
}
