//! The start attempt's handoff file (`specs/137` §4.1 item 5, §4.2 item 4, slice S2a).
//!
//! Each start is one attempt with a public id and a private secret. The starter writes the secret (and, for a service-started
//! daemon, the values of its environment) into `<home>/run/<h>.<attempt>.handoff`: created with `O_EXCL`, mode 0600, readable only by
//! the operator's user. The daemon of that attempt reads it once and deletes it on read. A file whose attempt is not running is
//! removed by the next daemon that takes the workspace lock ([`sweep`]). Nothing here writes a value anywhere else.

use crate::spawn::Layout;
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

/// The largest handoff file the daemon reads.
pub const MAX_BYTES: u64 = 256 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handoff {
    /// The attempt this file belongs to (public: it is also in the job's arguments and the presence file).
    pub attempt: String,
    /// The attempt secret: the one `hello` that presents it gets a console token (§4.2 item 4).
    pub secret: String,
    /// The daemon's whole environment, for a backend that cannot set it on the process (launchd, systemd). `None`: the starter set
    /// the environment on the process itself (setsid), and the daemon keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub env: Option<Vec<(String, String)>>,
}

/// A new attempt: a public id (16 hex digits) and a secret (64 hex digits), both from `/dev/urandom`.
pub fn new_attempt() -> io::Result<(String, String)> {
    let id = crate::server::random_token()?[..16].to_string();
    Ok((id, crate::server::random_token()?))
}

/// A well-formed attempt id: 16 lowercase hex digits. Anything else is refused before it names a file.
pub fn valid_attempt(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The workspace hash a layout's files are named by.
pub fn stem(l: &Layout) -> String {
    l.lock.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Where attempt `id`'s handoff file lives.
pub fn path(l: &Layout, id: &str) -> PathBuf {
    l.run_dir.join(format!("{}.{}.handoff", stem(l), id))
}

/// Write the file: a new file (never an existing one or a link), 0600, synced.
pub fn write(path: &Path, h: &Handoff) -> io::Result<()> {
    let text = serde_json::to_vec(h).map_err(io::Error::other)?;
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(path)?;
    f.write_all(&text)?;
    f.sync_all()
}

/// Read the file once and delete it: a regular file (not a link) owned by this user with no group or other bits, at most
/// [`MAX_BYTES`], for attempt `id`. The file is deleted whatever it held, so a refused one is not read again.
pub fn take(path: &Path, id: &str) -> io::Result<Handoff> {
    let bad = |why: &str| io::Error::new(io::ErrorKind::InvalidData, format!("handoff file {}: {}", path.display(), why));
    let mut f = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(path)?;
    let _ = std::fs::remove_file(path);
    let meta = f.metadata()?;
    // SAFETY: geteuid has no preconditions.
    if !meta.file_type().is_file() || meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o077 != 0 {
        return Err(bad("not a private regular file of this user"));
    }
    if meta.len() > MAX_BYTES {
        return Err(bad("too large"));
    }
    let mut text = Vec::new();
    (&mut f).take(MAX_BYTES + 1).read_to_end(&mut text)?;
    let h: Handoff = serde_json::from_slice(&text).map_err(|_| bad("not a handoff record"))?;
    if h.attempt != id {
        return Err(bad("written for another attempt"));
    }
    Ok(h)
}

/// The part of a handoff's environment a daemon applies: well-formed names, never a reserved one but `PATH` (`specs/137` §4.1
/// item 4), so a tampered file cannot hand the daemon a loader variable or a marker Delphi sets itself.
pub fn applicable(env: &[(String, String)]) -> Vec<(&str, &str)> {
    env.iter().filter(|(k, _)| crate::daemon_env::valid_name(k) && (k == "PATH" || !crate::daemon_env::reserved(k))).map(|(k, v)| (k.as_str(), v.as_str())).collect()
}

/// Remove every handoff file of this workspace except attempt `keep`'s. Called only by the holder of the workspace lock: no other
/// attempt of this workspace is running then (§4.1 item 5).
pub fn sweep(l: &Layout, keep: &str) -> usize {
    let (prefix, own) = (format!("{}.", stem(l)), format!("{}.{}.handoff", stem(l), keep));
    let Ok(rd) = std::fs::read_dir(&l.run_dir) else { return 0 };
    rd.flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with(&prefix) && n.ends_with(".handoff") && *n != own)
        .filter(|n| std::fs::remove_file(l.run_dir.join(n)).is_ok())
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn fixture() -> (tempfile::TempDir, Layout) {
        let dir = tempfile::tempdir().unwrap();
        let ws = dir.path().join("w");
        std::fs::create_dir_all(&ws).unwrap();
        let l = crate::spawn::layout(&dir.path().join("h"), &ws).unwrap();
        crate::spawn::ensure_run_dir(&l.run_dir).unwrap();
        (dir, l)
    }

    /// specs/137 AC-8: the file is 0600 and new; the daemon's read deletes it; a second read finds nothing.
    #[test]
    fn specs_137_ac8_the_handoff_file_is_private_and_gone_after_the_read() {
        let (_d, l) = fixture();
        let (id, secret) = new_attempt().unwrap();
        assert!(valid_attempt(&id) && secret.len() == 64 && !valid_attempt("../x") && !valid_attempt(&secret));
        let p = path(&l, &id);
        let h = Handoff { attempt: id.clone(), secret, env: Some(vec![("FOO_TOKEN".into(), "x".into())]) };
        write(&p, &h).unwrap();
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(write(&p, &h).is_err(), "O_EXCL: an existing file is never reused");
        assert_eq!(take(&p, &id).unwrap(), h);
        assert!(!p.exists(), "deleted on read");
        assert!(take(&p, &id).is_err());
    }

    /// A file for another attempt, a loose mode or a link is refused, and deleted all the same.
    #[test]
    fn a_handoff_for_another_attempt_or_with_loose_bits_is_refused() {
        let (_d, l) = fixture();
        let (id, secret) = new_attempt().unwrap();
        let p = path(&l, &id);
        write(&p, &Handoff { attempt: "0000000000000000".into(), secret: secret.clone(), env: None }).unwrap();
        assert!(take(&p, &id).is_err() && !p.exists());
        write(&p, &Handoff { attempt: id.clone(), secret, env: None }).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(take(&p, &id).is_err() && !p.exists());
        std::os::unix::fs::symlink(l.run_dir.join("elsewhere"), &p).unwrap();
        assert!(take(&p, &id).is_err());
    }

    /// specs/137 AC-5 (service backends): a daemon applies PATH and the named variables of its handoff file, never a loader
    /// variable, the authorized-run marker or a malformed name.
    #[test]
    fn specs_137_ac5_a_daemon_applies_no_reserved_name_from_its_handoff() {
        let env: Vec<(String, String)> = [("PATH", "/usr/bin"), ("FOO_TOKEN", "x"), ("DYLD_INSERT_LIBRARIES", "y"), ("DELPHI_AUTHORIZED_RUN", "1"), ("BAD=NAME", "z")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        assert_eq!(applicable(&env), [("PATH", "/usr/bin"), ("FOO_TOKEN", "x")]);
    }

    /// specs/137 AC-8: a file left by a crashed attempt is removed by the next lock holder; its own file and other workspaces' stay.
    #[test]
    fn specs_137_ac8_a_crashed_attempts_handoff_is_swept_by_the_next_start() {
        let (_d, l) = fixture();
        let (old, s) = new_attempt().unwrap();
        let (mine, s2) = new_attempt().unwrap();
        write(&path(&l, &old), &Handoff { attempt: old.clone(), secret: s, env: None }).unwrap();
        write(&path(&l, &mine), &Handoff { attempt: mine.clone(), secret: s2, env: None }).unwrap();
        let other = l.run_dir.join("ffffffffffff.0123456789abcdef.handoff");
        std::fs::write(&other, "{}").unwrap();
        assert_eq!(sweep(&l, &mine), 1);
        assert!(!path(&l, &old).exists() && path(&l, &mine).exists() && other.exists());
    }
}
