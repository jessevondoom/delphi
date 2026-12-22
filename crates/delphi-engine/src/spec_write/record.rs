//! The provenance-first record and the per-path lock of `propose_spec` (`specs/126` §15 rules 5 and 9).
//!
//! Before the tool publishes a file it appends one line, `(path, sha256, tier = external_untrusted, capability, invocation,
//! time)`, to a daemon-owned file and flushes it to disk; only then is the file created. A crash between the two leaves a
//! record with no file, which is harmless. The file lives under the workspace's `local/` with a name that starts with
//! `provenance`, which no agent tool may read or write (`pathguard::never_readable`).

use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::{BufRead, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// Where the records are kept, relative to the workspace directory.
pub const RECORD_FILE: &str = "local/provenance-spec-writes.jsonl";
/// Where the per-path lock files are kept, relative to the workspace directory.
pub const LOCK_DIR: &str = "local/provenance-spec-locks";
/// The longest a caller waits for a per-path lock when it names no deadline of its own. The lock fails closed: a holder that never
/// lets go yields an error, never a wait without end.
pub const LOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(30);
/// The tier of everything the tool writes: Delphi cannot see what a host model read (rule 9).
pub const TIER: &str = "external_untrusted";

/// One file the tool wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// The project, by the daemon's record of it.
    pub project: String,
    /// The project-relative path of the file published.
    pub path: String,
    pub sha256: String,
    pub tier: String,
    pub capability: String,
    pub invocation: String,
    /// `new_spec`, `amendment`, `revision` or `research_note`.
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub amends: Option<String>,
    /// For a revision: the file it revises and the hash of the bytes it revised.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revises: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_sha256: Option<String>,
    /// The hash of the policy snapshot the write was allowed under (rule 3).
    pub policy: String,
    pub at: String,
}

/// What the records say about a file under a governed path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trust {
    /// No record names the file.
    NoRecord,
    /// The file's bytes match the latest record for its path: written by the tool, so `external_untrusted`.
    Recorded(Box<Record>),
    /// A record names the path and the bytes differ: `external_untrusted`.
    Mismatch,
}

/// The one spelling a path is recorded and looked up under: canonical (`.` and empty segments dropped, NFC) and case-folded, the
/// way the path guard resolves it. `specs/./A.md`, `./Specs/a.md` and `specs//a.md` are one file, so one record (rule 9); a path
/// that is not a logical path keeps its own spelling and matches no other.
pub fn resolved(path: &str) -> String {
    delphi_core::pathguard::canonical(path).map(|p| p.to_lowercase()).unwrap_or_else(|_| path.to_string())
}

/// The daemon's store of records and locks for one workspace.
#[derive(Debug, Clone)]
pub struct Store {
    ws_dir: PathBuf,
}

impl Store {
    pub fn new(ws_dir: &Path) -> Store {
        Store { ws_dir: ws_dir.to_path_buf() }
    }

    /// Append `r` and flush it to disk (file and directory) before returning.
    pub fn append(&self, r: &Record) -> std::io::Result<()> {
        let r = &Record { path: resolved(&r.path), revises: r.revises.as_deref().map(resolved), ..r.clone() };
        let path = self.ws_dir.join(RECORD_FILE);
        let dir = path.parent().expect("the record file has a parent");
        std::fs::create_dir_all(dir)?;
        let mut line = serde_json::to_string(r).map_err(std::io::Error::other)?;
        line.push('\n');
        let mut f = OpenOptions::new().create(true).append(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&path)?;
        f.write_all(line.as_bytes())?;
        f.sync_all()?;
        std::fs::File::open(dir)?.sync_all()
    }

    /// Every record, oldest first. A line that does not parse is skipped: it names nothing it can be trusted for.
    pub fn records(&self) -> Vec<Record> {
        let Ok(f) = OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW).open(self.ws_dir.join(RECORD_FILE)) else { return vec![] };
        std::io::BufReader::new(f).lines().map_while(Result::ok).filter_map(|l| serde_json::from_str(&l).ok()).collect()
    }

    /// The latest record for `path` in `project`.
    pub fn latest(&self, project: &str, path: &str) -> Option<Record> {
        let path = resolved(path);
        self.records().into_iter().rev().find(|r| r.project == project && resolved(&r.path) == path)
    }

    /// What the records say about `bytes` at `path` (rule 9). Only the latest record for the path counts, and the path is looked up
    /// by [`resolved`], not by the caller's spelling.
    pub fn trust(&self, project: &str, path: &str, bytes: &[u8]) -> Trust {
        match self.latest(project, path) {
            None => Trust::NoRecord,
            Some(r) if r.sha256 == super::sha256(bytes) => Trust::Recorded(Box::new(r)),
            Some(_) => Trust::Mismatch,
        }
    }

    /// Whether `bytes` at `path` read back as `external_untrusted`: always, whatever the records say (rule 9). A file with no record
    /// and one whose bytes differ from its record are untrusted because Delphi cannot see who wrote them; a recorded file is
    /// untrusted because the tool cannot see what its writer read. No outcome of [`Store::trust`] raises a governed file's tier.
    pub fn tier(&self, project: &str, path: &str, bytes: &[u8]) -> &'static str {
        match self.trust(project, path, bytes) {
            Trust::NoRecord | Trust::Mismatch | Trust::Recorded(_) => TIER,
        }
    }

    /// Take the per-path lock for `path` in `project`, waiting for a holder to release it until `deadline`, or [`LOCK_WAIT`] when there is none. Delphi's own
    /// promotion commands take the same lock (rule 5), so the daemon's writers of one path are serialized.
    pub fn lock(&self, project: &str, path: &str, deadline: Option<Instant>) -> std::io::Result<PathLock> {
        let dir = self.ws_dir.join(LOCK_DIR);
        std::fs::create_dir_all(&dir)?;
        let deadline = deadline.or_else(|| Some(Instant::now() + LOCK_WAIT));
        let name = blake3::hash(format!("{}\n{}", project, resolved(path)).as_bytes()).to_hex().to_string();
        let file = OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(dir.join(name))?;
        loop {
            // SAFETY: flock on a descriptor this function owns; it is released when the file is closed.
            if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
                return Ok(PathLock { _file: file });
            }
            let e = std::io::Error::last_os_error();
            if e.raw_os_error() != Some(libc::EWOULDBLOCK) {
                return Err(e);
            }
            if deadline.is_some_and(|d| Instant::now() >= d) {
                return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "another writer held it until the deadline"));
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

/// A held per-path lock; dropping it releases the lock.
#[derive(Debug)]
pub struct PathLock {
    _file: std::fs::File,
}
