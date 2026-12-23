//! Messages between host sessions: the store, presence, binding and provenance (`specs/001` §6H, amendment 001-A9; slice H1).
//!
//! **A library and nothing more.** No tool, hook output, command or gate calls this module yet: H2 builds the three tools
//! (`send_message`, `inbox`, `sessions`) on it, H3 the hook pointers. It is the substance they share, and every rule that can be
//! kept in code is kept here:
//!
//! * [`store`]: `$DELPHI_HOME/messages/<project key>/`, one append-only `messages.jsonl` with a `seq` on every row, assigned under
//!   the lock; the `openat`/`O_NOFOLLOW`/`fstat` hardening of §6H.4 item 2; expiry with its keep rules (§6H.4 item 5); the two
//!   hourly caps (§6H.6 item 4); the `taint` rows and the `store_id` and `taint_seq` of §6H.6 item 1.
//! * [`presence`]: the presence row per host session, its two clocks, explicit supersession, the resume rule, and the claim-key
//!   allowlist ([`claims`]) (§6H.2).
//! * [`binding`]: a call is bound to one live presence row by the host process found in the process tree (§6H.6 item 2), as a
//!   function; tested against a test host process, not live calls.
//! * [`provenance`]: the `writer` a record carries and the `after messages` line derived from it when it is shown (§6H.6 item 1).
//!   **A label, not a gate** (OD-13): nothing here refuses, asks or waits because of a read.
//!
//! What this module does not do, by design: it never reads a message as an instruction, an approval, a claim or a merge quote
//! (§6H.9); every `sent` row is stamped `source_type: external_untrusted` by code, whatever the sender wrote (§6H.6 item 1). Only
//! a closed list of modules may name it (AC-H4, checked in H2): the daemon, `merge`, ratification and the gates never read it.
//!
//! **The permission boundary.** The store checks the owner and mode bits (`0700`/`0600`) only. Extended ACLs (macOS) are not
//! inspected: only the owner or root can set one, so an ACL granting another user access is a sharing choice, not an attack.
//! Binding the project key to the admitted project or a verified linked worktree is left to H2, which first calls the resolver.
//!
//! **The switch.** `[mcp] session_messages` (default on, §6H.6 item 8). Every way into the store takes a [`Messaging`], which can
//! only be made from the workspace's `config.toml` text and only when messaging is on, so a switch that is off writes nothing.

pub mod binding;
pub mod claims;
pub mod hooks;
pub mod presence;
pub mod provenance;
pub mod store;
pub mod tools;

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

/// A message stays deliverable for 7 days (OD-4).
pub const DELIVERABLE_MS: u64 = 7 * 24 * 3600 * 1000;
/// `sent`, `read` and `expired` rows older than 30 days are dropped by the expiry pass (OD-4); `presence` tombstones too.
pub const KEEP_MS: u64 = 30 * 24 * 3600 * 1000;
/// A session is *shown as live* when it was active this recently (OD-17); display only, binding never reads it.
pub const LIVE_WINDOW_MS: u64 = 30 * 60 * 1000;
/// The two hourly caps (OD-3a): envelopes per session and per project in any rolling hour.
pub const SESSION_CAP: usize = 20;
pub const PROJECT_CAP: usize = 60;
pub const CAP_WINDOW_MS: u64 = 3600 * 1000;
/// A hook waits this long for the store lock, then reads nothing and prints nothing (§6H.4 item 2: 105 §2's 2 s deadline).
pub const HOOK_WAIT: std::time::Duration = std::time::Duration::from_millis(500);
/// A tool waits this long, then refuses.
pub const TOOL_WAIT: std::time::Duration = std::time::Duration::from_secs(2);
/// The stamp of every message row: Delphi cannot see what entered a host session's context (§6H.6 item 1).
pub const SOURCE_TYPE: &str = "external_untrusted";

/// The machine-wide binding lock (§6H.10 item 1, "exactly one binding"; red-team read of #1409, round 2): one file under the Delphi
/// home, `messages/bind.lock`, not per workspace and not per project. **Who takes it:** presence registration, and each messenger
/// tool for the whole of its check-then-write: the recheck of every other project and the write under its own store's lock. So no
/// registration under a second project can land between a tool's cross-project check and its write. **Order:** this lock first,
/// then store locks; nothing takes it while holding a store lock, so the two cannot deadlock. **Hold:** short (one transaction),
/// with a bounded `wait`; still held at the end, the caller gets [`Error::Busy`] and writes no message or presence state (only
/// `bind.lock` itself may have been created). The tools refuse; a registration is skipped (the next hook registers).
pub const BIND_LOCK: &str = "bind.lock";

/// Run `f` holding [`BIND_LOCK`] of `home`, trying for `wait`. The `messages/` folder must already exist (a store was opened in
/// it); the lock file is made with mode 0600 and opened without following a link.
pub fn with_bind_lock<T>(home: &std::path::Path, wait: std::time::Duration, f: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let path = home.join("messages").join(BIND_LOCK);
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(&path)
        .map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { Error::NoStore(format!("{}: {e}", path.display())) } else { Error::Refused(format!("{}: {e}", path.display())) })?;
    let meta = file.metadata().map_err(|e| Error::Io(e.to_string()))?;
    // SAFETY: getuid has no preconditions.
    if !meta.is_file() || meta.uid() != unsafe { libc::getuid() } {
        return Err(Error::Refused(format!("{}: not a file of this user", path.display())));
    }
    match delphi_core::lock::with_locked_file(&file, wait, f) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::TimedOut => Err(Error::Busy),
        Err(e) => Err(Error::Io(e.to_string())),
    }
}

/// Why an operation did not run or did not finish.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// `[mcp] session_messages` is off, or the config cannot be read as written (fail closed).
    Off,
    /// No store is made for this root (a degenerate root, §6H.4 item 3), or there is none to read.
    NoStore(String),
    /// The folder or a file is not as §6H.4 item 2 requires (a symlink, another owner, a wrong mode). Names the path; nothing is
    /// repaired: Delphi never chmods or deletes, and `delphi doctor` shows the line.
    Refused(String),
    /// The lock stayed held for the whole wait.
    Busy,
    Io(String),
    /// A row in the middle of `messages.jsonl` does not parse, or the file's tail is torn: nothing is written and nothing derived
    /// from it is trusted.
    Corrupt(String),
    /// An hourly cap (§6H.6 item 4).
    Cap(CapRefused),
    /// An argument the library refuses (an unknown receiver, a self-send, an `in_reply_to` that names no message to the sender).
    Invalid(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Off => write!(f, "messages between sessions are off ([mcp] session_messages = false)"),
            Error::NoStore(s) => write!(f, "no message store: {s}"),
            Error::Refused(s) => write!(f, "message store refused: {s}"),
            Error::Busy => write!(f, "the message store is busy"),
            Error::Io(s) => write!(f, "message store I/O: {s}"),
            Error::Corrupt(s) => write!(f, "message store unreadable: {s}"),
            Error::Cap(c) => write!(f, "{c}"),
            Error::Invalid(s) => write!(f, "{s}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Error {
        if e.kind() == std::io::ErrorKind::TimedOut {
            Error::Busy
        } else {
            Error::Io(e.to_string())
        }
    }
}

/// An hourly cap that refused a send: the limit, the count and when it frees (§6H.6 item 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapRefused {
    pub scope: CapScope,
    pub limit: usize,
    pub count: usize,
    /// Milliseconds until enough of the window has passed for the send to fit.
    pub frees_in_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CapScope {
    Session,
    Project,
}

impl std::fmt::Display for CapRefused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let what = match self.scope {
            CapScope::Session => "this session",
            CapScope::Project => "this project",
        };
        write!(f, "messenger: limit of {} envelopes an hour for {what} reached ({} sent); it frees in {} s", self.limit, self.count, self.frees_in_ms.div_ceil(1000))
    }
}

/// Proof that `[mcp] session_messages` is on (§6H.6 item 8). Made only from a `config.toml`'s text; every way into the store
/// takes one, so with the switch off nothing opens, creates or writes the store.
#[derive(Debug, Clone, Copy)]
pub struct Messaging(());

impl Messaging {
    /// `Err(Off)` when `[mcp] enabled` or `[mcp] session_messages` is `false`, or the config cannot be read as written.
    pub fn from_config(config_toml: &str) -> Result<Messaging, Error> {
        match delphi_adapter::config::McpConfig::read(config_toml) {
            Some(c) if c.enabled && c.session_messages => Ok(Messaging(())),
            _ => Err(Error::Off),
        }
    }

    /// For tests of the library, which have no `config.toml`.
    #[cfg(test)]
    pub fn for_tests() -> Messaging {
        Messaging(())
    }
}

/// The project a store belongs to (§6H.4 item 3): the first 16 hex characters of the blake3 of the canonical path of the
/// repository's git common directory, so every worktree of one repository shares one store; outside git, of the canonical
/// project root. The folder name holds no path; `source` is what `project.json` records, for `delphi messages` only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectKey {
    key: String,
    source: String,
}

impl ProjectKey {
    pub fn as_str(&self) -> &str {
        &self.key
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    /// A key read back from a record (a `writer`, a `project.json`): 16 lowercase hex, nothing else, so it can name a folder.
    pub fn parse(key: &str) -> Option<ProjectKey> {
        let ok = key.len() == 16 && key.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c));
        ok.then(|| ProjectKey { key: key.to_string(), source: String::new() })
    }

    /// The key of the project at `root`, with `home` the Delphi home (a parent of it gets no store outside git).
    pub fn of(root: &Path, home: &Path, env: &Roots) -> Result<ProjectKey, Error> {
        let canon = root.canonicalize().map_err(|e| Error::NoStore(format!("the project root cannot be read: {e}")))?;
        let (basis, source) = match git_common_dir(&canon) {
            Some(g) => (g.clone(), format!("git:{}", g.display())),
            None => {
                if env.is_degenerate(&canon, home) {
                    return Err(Error::NoStore("a project root outside git that is `/`, the home folder or its parent, a temporary folder or a parent of the Delphi home has no store (§6H.4 item 3)".into()));
                }
                (canon.clone(), format!("root:{}", canon.display()))
            }
        };
        let hex = blake3::hash(basis.as_os_str().as_encoded_bytes()).to_hex().to_string();
        Ok(ProjectKey { key: hex[..16].to_string(), source })
    }
}

/// The folders a store is never made at, outside git (§6H.4 item 3), from the environment.
#[derive(Debug, Clone, Default)]
pub struct Roots {
    pub home_dir: Option<PathBuf>,
    pub tmpdir: Option<PathBuf>,
}

impl Roots {
    pub fn from_env() -> Roots {
        Roots { home_dir: std::env::var_os("HOME").map(PathBuf::from), tmpdir: std::env::var_os("TMPDIR").map(PathBuf::from) }
    }

    fn is_degenerate(&self, canon: &Path, delphi_home: &Path) -> bool {
        let same = |p: &Path| p.canonicalize().map(|c| c == canon).unwrap_or(false);
        if canon == Path::new("/") {
            return true;
        }
        if let Some(h) = &self.home_dir {
            if same(h) || h.parent().is_some_and(same) {
                return true;
            }
        }
        if self.tmpdir.as_deref().is_some_and(same) {
            return true;
        }
        if ["/tmp", "/private/tmp", "/var/tmp"].iter().any(|p| same(Path::new(p))) {
            return true;
        }
        // A parent of $DELPHI_HOME: the root or any folder that holds it.
        delphi_home.canonicalize().map(|c| c.starts_with(canon)).unwrap_or(false)
    }
}

/// The git common directory of the repository `dir` is in, found by reading `.git` (no process): a folder is its own common
/// directory; a file `gitdir: <path>` names a worktree's folder, whose `commondir` file names the common one.
fn git_common_dir(dir: &Path) -> Option<PathBuf> {
    let mut cur = Some(dir);
    while let Some(d) = cur {
        let dot = d.join(".git");
        if let Ok(meta) = std::fs::symlink_metadata(&dot) {
            if meta.is_dir() {
                return dot.canonicalize().ok();
            }
            if meta.is_file() {
                let text = std::fs::read_to_string(&dot).ok()?;
                let gitdir = text.lines().find_map(|l| l.strip_prefix("gitdir:"))?.trim();
                let gitdir = if Path::new(gitdir).is_absolute() { PathBuf::from(gitdir) } else { d.join(gitdir) };
                let gitdir = gitdir.canonicalize().ok()?;
                return match std::fs::read_to_string(gitdir.join("commondir")) {
                    Ok(c) => gitdir.join(c.trim()).canonicalize().ok(),
                    Err(_) => Some(gitdir),
                };
            }
        }
        cur = d.parent();
    }
    None
}

/// The host-ID charset (§6H.2): lowercase letters, digits and `-`, at most 40.
pub fn host_id_ok(h: &str) -> bool {
    !h.is_empty() && h.len() <= 40 && h.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// A session id (105 A3): `[A-Za-z0-9_-]{1,64}`.
pub fn session_id_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

/// A role ID as §6.1 shapes it, for a role shown in a line.
pub fn role_id_ok(r: &str) -> bool {
    let b = r.as_bytes();
    !b.is_empty() && b.len() <= 64 && b[0].is_ascii_lowercase() && b.iter().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-')
}

/// `ws_` and 16 lowercase hex, the workspace a hook resolved (§6H.2).
pub fn workspace_id_ok(w: &str) -> bool {
    w.strip_prefix("ws_").is_some_and(|h| h.len() == 16 && h.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)))
}
