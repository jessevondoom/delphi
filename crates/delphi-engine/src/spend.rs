//! Session spend (`specs/149` §10): what one host session has spent, read live from the host's own local store, in both units.
//!
//! **Slice S1, part 1 of 3.** This part is the read path of the Copilot reader: the verified open (§10.6: `mode=ro&readonly_shm=1`,
//! `NOFOLLOW`, a preflight that refuses what SQLite would write to, a recheck), the start-up self-test that turns the reader off if
//! no-create is not enforced (§10.6.2a d2), the required-column schema
//! check and the bound `sessions` check (§10.2.6), the `initiator = 'user'` units rule and the AI-credit sum (§10.2.2 a, b), tokens,
//! `by_worker` and `by_model`, UTC time parsing of both stored forms (§10.2.1), the freshness of the rows, typed errors with fixed
//! messages (§10.2.7), and one deadline over everything on a worker thread (§10.6.2b). Part 2 adds the checkpoint reader, the cutoff
//! split, reconciliation, `lower_bound`/`estimate` and the per-session private mark; part 3 adds the CLI, the MCP tool, the doctor
//! line and the `host.spend_read` event. Nothing here is wired to a surface yet.
//!
//! A reading, never a permission (§5, §10.5.3): nothing here changes a worker, a seat, a tool level or a budget. Every string that
//! leaves this module is a fixed sentence, a fixed label, or a model or worker id capped at 64 characters; no path, SQLite text,
//! row value or OS error text is ever carried by an error (§10.2.7). No money is ever reported (§10.2.4).

use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The supported shape of the Copilot store, as one version string, with the Copilot version it was verified on (§10.2.6).
pub const SCHEMA_VERSION: &str = "copilot assistant_usage_events v1 (verified on GitHub Copilot CLI 1.0.127)";
/// A timestamp later than `read_at` by more than this is not a time the store could have written (§10.2.1).
pub const SKEW_MS: i64 = 5_000;
/// Model names and worker ids are cut at this many characters (§10.6.7).
pub const ID_CAP: usize = 64;

/// The failures, one allowlist (§10.2.7). Each has a fixed message and carries nothing else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SpendError {
    CallerUnbound,
    PrivateSession,
    SessionMissing,
    StoreMissing,
    StoreUntrusted,
    UnsupportedSchema,
    Unreadable,
    Deadline,
    InvalidTime,
    UnsupportedHost,
}

impl SpendError {
    pub fn code(self) -> &'static str {
        match self {
            Self::CallerUnbound => "caller_unbound",
            Self::PrivateSession => "private_session",
            Self::SessionMissing => "session_missing",
            Self::StoreMissing => "store_missing",
            Self::StoreUntrusted => "store_untrusted",
            Self::UnsupportedSchema => "unsupported_schema",
            Self::Unreadable => "unreadable",
            Self::Deadline => "deadline",
            Self::InvalidTime => "invalid_time",
            Self::UnsupportedHost => "unsupported_host",
        }
    }
    /// The fixed sentence for the error. No figure, path or id is ever in it.
    pub fn message(self) -> &'static str {
        match self {
            Self::CallerUnbound => "no host session binding: this process is not a recognised Copilot CLI session",
            Self::PrivateSession => "this session carries a private-read mark, so its spend is not read",
            Self::SessionMissing => "no such session in the host's store",
            Self::StoreMissing => "the host's session store was not found",
            Self::StoreUntrusted => "the host's session store failed the trust checks, so it was not read",
            Self::UnsupportedSchema => "the host's session store has a shape this reader does not support",
            Self::Unreadable => "the host's session store could not be read",
            Self::Deadline => "the read did not finish within the deadline, so no figure is given",
            Self::InvalidTime => "the store holds a time that is not valid, so no figure is given",
            Self::UnsupportedHost => "this host has no spend reader; Copilot CLI is the one that has",
        }
    }
}

impl std::fmt::Display for SpendError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code(), self.message())
    }
}

/// Knobs of the read (`[spend]` in S2; the defaults of §10.2 and §10.6.2b until then).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpendConfig {
    pub deadline_ms: u64,
    pub live_secs: i64,
    pub stale_secs: i64,
}

impl Default for SpendConfig {
    fn default() -> Self {
        Self { deadline_ms: 1500, live_secs: 120, stale_secs: 900 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Freshness {
    Live,
    Lagging,
    Stale,
    Missing,
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Source {
    pub kind: &'static str,
    /// A fixed label, never a path.
    pub path_label: &'static str,
    pub mode: &'static str,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RowsEvidence {
    pub as_of: Option<String>,
    pub lag_secs: Option<i64>,
    pub freshness: Freshness,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Evidence {
    pub rows: RowsEvidence,
    /// The host's own total with its own time: the checkpoint reader is part 2, so `null` here.
    pub checkpoint: Option<RowsEvidence>,
}

/// One unit, reconciled alone and never converted. Part 1 fills the row side; the checkpoint side is `null` until part 2.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Unit {
    pub rows_total: Option<f64>,
    pub rows_at_cutoff: Option<f64>,
    pub rows_after_cutoff: Option<f64>,
    pub host_total: Option<f64>,
    pub reconciled: bool,
    pub unattributed: Option<f64>,
    pub incomplete_rows: u32,
    pub invalid_time_rows: u32,
}

/// Token totals. A field is `null` when any row of the group has NULL in that column (unknown is not zero); an observed 0 stays 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Tokens {
    pub input: Option<i64>,
    pub output: Option<i64>,
    pub cache_read: Option<i64>,
    pub cache_write: Option<i64>,
    pub reasoning: Option<i64>,
}

/// Rows with a NULL (or non-integer) value, per token field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct TokenGaps {
    pub input: u32,
    pub output: u32,
    pub cache_read: u32,
    pub cache_write: u32,
    pub reasoning: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct Incomplete {
    pub units: u32,
    pub aic: u32,
    /// Rows with at least one unknown token field; the per-field counts are in `token_fields`.
    pub tokens: u32,
    pub token_fields: TokenGaps,
}

/// Calls of one initiator inside a group: `agent`, `sub-agent` and `compaction` rows show here and are never added to `units` (§10.2.2a).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InitiatorLine {
    pub initiator: String,
    pub calls: u32,
    /// The sum of `request_multiplier` of these rows; `null` when one is NULL. Information only: not premium requests unless `user`.
    pub multiplier: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Group {
    /// The host's own id (`main` for NULL) in `by_worker`; the model name in `by_model`.
    pub key: String,
    pub units: Option<f64>,
    pub aic: Option<f64>,
    pub tokens: Tokens,
    pub calls: u32,
    pub incomplete_rows: Incomplete,
    pub initiators: Vec<InitiatorLine>,
}

/// The one struct the surfaces serialise (§10.2.7). `session_id` is on a successful answer only.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SpendView {
    pub host: &'static str,
    pub schema: &'static str,
    pub source: Source,
    pub session_id: String,
    pub read_at: String,
    pub as_of: Option<String>,
    pub lag_secs: Option<i64>,
    pub freshness: Freshness,
    pub evidence: Evidence,
    pub cutoff: Option<String>,
    pub units: Option<Unit>,
    pub aic: Option<Unit>,
    pub tokens: Option<Tokens>,
    /// Per token field, how many rows of the session had no value (so which `tokens` fields are `null`, and why).
    pub token_gaps: Option<TokenGaps>,
    pub by_worker: Option<Vec<Group>>,
    pub by_model: Option<Vec<Group>>,
    pub note: Option<String>,
}

/// Test seams (§10.9 AC-S21, AC-S23): a hook between the preflight and the open, one before the recheck, a forced self-test result, and
/// a trace of the stages the worker reaches (`open`, `query`, `done`).
#[derive(Default)]
pub(crate) struct Hooks {
    pub after_preflight: Option<Box<dyn Fn() + Send>>,
    /// Between the trust checks and the end of the preflight (the baseline of the recheck is already fixed).
    pub after_trust: Option<Box<dyn Fn() + Send>>,
    pub before_recheck: Option<Box<dyn Fn() + Send>>,
    pub selftest_override: Option<bool>,
    pub trace: Option<Arc<Mutex<Vec<&'static str>>>>,
}

impl Hooks {
    fn mark(&self, stage: &'static str) {
        if let Some(t) = &self.trace {
            if let Ok(mut g) = t.lock() {
                g.push(stage);
            }
        }
    }
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// Read the spend of one Copilot session from its store.
///
/// `cwd` is the caller's canonical cwd for the bound check of §10.4.1.6: with it, the `sessions` row of that id must exist with that
/// cwd, in the same snapshot, else `caller_unbound`. The operator-run CLI passes `None` (it names the session itself, §10.4.5).
/// `read_at_ms` is the one clock of the answer, taken by the caller before the call.
pub fn read_copilot_spend(store: &Path, session_id: &str, cwd: Option<&str>, read_at_ms: i64, cfg: SpendConfig) -> Result<SpendView, SpendError> {
    read_with_hooks(store, session_id, cwd, read_at_ms, cfg, Hooks::default())
}

pub(crate) fn read_with_hooks(store: &Path, session_id: &str, cwd: Option<&str>, read_at_ms: i64, cfg: SpendConfig, hooks: Hooks) -> Result<SpendView, SpendError> {
    let sid = crate::host_hooks::session_id(session_id).ok_or(SpendError::SessionMissing)?.to_string();
    let store = store.to_path_buf();
    let cwd = cwd.map(str::to_string);
    let deadline = Instant::now() + Duration::from_millis(cfg.deadline_ms);
    // One cancel flag, independent of any connection: the caller sets it at the deadline and the worker checks it before the
    // open and the query, and SQLite's progress handler checks it during the query (§10.6.2b).
    let cancel = Arc::new(AtomicBool::new(false));
    let interrupt: Arc<Mutex<Option<rusqlite::InterruptHandle>>> = Arc::new(Mutex::new(None));
    let (tx, rx) = mpsc::channel();
    let (worker_cancel, worker_interrupt) = (Arc::clone(&cancel), Arc::clone(&interrupt));
    std::thread::spawn(move || {
        let r = work(&store, &sid, cwd.as_deref(), read_at_ms, cfg, deadline, &worker_cancel, &worker_interrupt, &hooks);
        hooks.mark("done");
        let _ = tx.send(r);
    });
    match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
        Ok(r) => r,
        Err(mpsc::RecvTimeoutError::Timeout) => {
            cancel.store(true, Ordering::SeqCst);
            if let Ok(g) = interrupt.lock() {
                if let Some(h) = g.as_ref() {
                    h.interrupt();
                }
            }
            Err(SpendError::Deadline)
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => Err(SpendError::Unreadable),
    }
}

/// The lifecycle lock of `work` (see there).
static LIFECYCLE: Mutex<()> = Mutex::new(());

/// `Err(Deadline)` once the caller has cancelled or the absolute deadline has passed.
fn alive(cancel: &AtomicBool, deadline: Instant) -> Result<(), SpendError> {
    if cancel.load(Ordering::SeqCst) || Instant::now() >= deadline {
        Err(SpendError::Deadline)
    } else {
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
fn work(store: &Path, sid: &str, cwd: Option<&str>, read_at_ms: i64, cfg: SpendConfig, deadline: Instant, cancel: &Arc<AtomicBool>, interrupt: &Arc<Mutex<Option<rusqlite::InterruptHandle>>>, hooks: &Hooks) -> Result<SpendView, SpendError> {
    // The reader VFS and its guarded `open` are installed once at process start (`install_reader`), never here: without them the
    // reader is off.
    let enabled = reader_installed() && hooks.selftest_override.unwrap_or_else(no_create_enforced);
    if !enabled {
        return Err(SpendError::Unreadable);
    }
    alive(cancel, deadline)?;
    // One process-wide lock over the whole lifecycle (preflight, open, query, recheck, close): closing the preflight's descriptor
    // drops every POSIX lock this process holds on that inode, including another reader's. Serialising the lifecycle means no other
    // reader holds a lock while one closes. Waiting honours the deadline and the cancel flag.
    let _lifecycle = loop {
        match LIFECYCLE.try_lock() {
            Ok(g) => break g,
            Err(std::sync::TryLockError::Poisoned(p)) => break p.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => {
                alive(cancel, deadline)?;
                std::thread::sleep(Duration::from_millis(2));
            }
        }
    };
    alive(cancel, deadline)?;
    let pre = preflight_with(store, &|| {
        if let Some(h) = &hooks.after_trust {
            h();
        }
    })?;
    // From here until the end of the read, SQLite's own opens of the three files on this worker thread (and on no other thread) are
    // non-blocking and regular-file-only.
    let _guard = crate::spend_vfs::guard(&pre.canonical);
    if let Some(h) = &hooks.after_preflight {
        h();
    }
    // Nothing after this point starts once the deadline has passed, however long the hook or the disk took.
    alive(cancel, deadline)?;
    hooks.mark("open");
    // d. No-create is enforced at the open itself (§10.6.2a d, §10.12 item 4): the options of rule 1 through `delphi_ro`, nothing else.
    // An open that fails after the preflight is read against the files first: a lost sidecar is `unreadable`, a trust change is
    // `store_untrusted` (§10.12 item 4, Answers).
    let mut conn = match open_ro(&pre.canonical, cancel, deadline) {
        Ok(c) => c,
        Err(e) => return Err(recheck(&pre.canonical, &pre.identity).err().unwrap_or_else(|| map_sqlite(&e))),
    };
    if let Ok(mut g) = interrupt.lock() {
        *g = Some(conn.get_interrupt_handle());
    }
    alive(cancel, deadline)?;
    hooks.mark("query");
    let rows = match read_rows(&mut conn, sid, cwd) {
        Ok(r) => r,
        Err(SpendError::Deadline) => return Err(SpendError::Deadline),
        // A failed read after the files changed under us is a swap or a loss, not a schema fault.
        Err(e) => {
            drop(conn);
            return Err(recheck(&pre.canonical, &pre.identity).err().unwrap_or(e));
        }
    };
    drop(conn);
    if let Some(h) = &hooks.before_recheck {
        h();
    }
    // A change of the database or a sidecar between the preflight and now discards the result (§10.6.2a e).
    recheck(&pre.canonical, &pre.identity)?;
    alive(cancel, deadline)?;
    build_view(sid, rows, read_at_ms, cfg)
}


// ---------------------------------------------------------------------------------------------------------------------------------
// The verified open (§10.6.2a)
// ---------------------------------------------------------------------------------------------------------------------------------

/// What the preflight saw of one file: its identity, owner, group and permission bits (§10.6.2a c, e). Size is not part of it: a
/// change of size alone does not invalidate a snapshot (§10.12 item 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Facts {
    dev: u64,
    ino: u64,
    uid: u32,
    gid: u32,
    mode: u32,
}

/// The facts of the database and both sidecars (§10.6.2a b, c).
type Identity = [Facts; 3];

fn sidecar(path: &Path, suffix: &str) -> std::path::PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(suffix);
    s.into()
}

/// The recheck (§10.6.2a e, §10.12 item 6): the three files are what the preflight saw (type, identity, owner, group, permission bits).
/// An observed difference is `store_untrusted`; a required file now missing is `unreadable`. A difference wins over a missing file.
#[cfg(unix)]
fn recheck(db: &Path, seen: &Identity) -> Result<(), SpendError> {
    use std::os::unix::fs::MetadataExt;
    let mut missing = false;
    for (i, p) in [db.to_path_buf(), sidecar(db, "-wal"), sidecar(db, "-shm")].iter().enumerate() {
        match std::fs::symlink_metadata(p) {
            Ok(m) => {
                let now = Facts { dev: m.dev(), ino: m.ino(), uid: m.uid(), gid: m.gid(), mode: m.mode() & 0o777 };
                if !m.file_type().is_file() || now != seen[i] {
                    return Err(SpendError::StoreUntrusted);
                }
            }
            Err(_) => missing = true,
        }
    }
    if missing {
        Err(SpendError::Unreadable)
    } else {
        Ok(())
    }
}

#[cfg(not(unix))]
fn recheck(_db: &Path, _seen: &Identity) -> Result<(), SpendError> {
    Err(SpendError::Unreadable)
}

/// What the preflight established about the source: its canonical path and the identity of the files it saw.
struct Preflight {
    canonical: std::path::PathBuf,
    identity: Identity,
}

#[cfg(unix)]
fn preflight(store: &Path) -> Result<Preflight, SpendError> {
    preflight_with(store, &|| {})
}

#[cfg(unix)]
fn preflight_with(store: &Path, after_trust: &dyn Fn()) -> Result<Preflight, SpendError> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let euid = unsafe { libc::geteuid() };
    // b. A privileged open may change a file's owner, so the reader is off as root (§10.12 item 2).
    if euid == 0 {
        return Err(SpendError::Unreadable);
    }
    // a. The path comes from the daemon's host context; the final component is never a symlink.
    match std::fs::symlink_metadata(store) {
        Ok(m) if m.file_type().is_symlink() => return Err(SpendError::StoreUntrusted),
        Ok(m) if !m.file_type().is_file() => return Err(SpendError::StoreUntrusted),
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(SpendError::StoreMissing),
        Err(_) => return Err(SpendError::Unreadable),
    }
    let canonical = std::fs::canonicalize(store).map_err(|_| SpendError::Unreadable)?;
    // b. The database itself: a regular file, ours, not group- or world-writable, in a directory that is ours.
    let f = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(&canonical).map_err(|_| SpendError::Unreadable)?;
    let m = f.metadata().map_err(|_| SpendError::Unreadable)?;
    if !m.file_type().is_file() || m.uid() != euid || m.mode() & 0o022 != 0 {
        return Err(SpendError::StoreUntrusted);
    }
    // The no-follow stat of the same path must name the very file the descriptor does.
    let nf = std::fs::symlink_metadata(&canonical).map_err(|_| SpendError::Unreadable)?;
    if !nf.file_type().is_file() || (nf.dev(), nf.ino()) != (m.dev(), m.ino()) {
        return Err(SpendError::StoreUntrusted);
    }
    let facts_of = |s: &std::fs::Metadata| Facts { dev: s.dev(), ino: s.ino(), uid: s.uid(), gid: s.gid(), mode: s.mode() & 0o777 };
    // The recheck baseline is exactly what the trust checks saw (the `fstat` above and the no-follow stats below), never a later sample.
    let mut identity = [facts_of(&m); 3];
    if facts_of(&nf) != identity[0] {
        return Err(SpendError::StoreUntrusted);
    }
    let parent = canonical.parent().ok_or(SpendError::StoreUntrusted)?;
    if std::fs::metadata(parent).map_err(|_| SpendError::Unreadable)?.uid() != euid {
        return Err(SpendError::StoreUntrusted);
    }
    drop(f);
    // c. Preflight, an early refusal and never the guard: a missing sidecar reads as unreadable and nothing is opened. A sidecar that
    // is a symlink, or not ours, is untrusted.
    let mut empty_mismatch = false;
    for (i, suffix) in ["-wal", "-shm"].into_iter().enumerate() {
        match std::fs::symlink_metadata(sidecar(&canonical, suffix)) {
            Ok(sm) if !sm.file_type().is_file() || sm.uid() != euid => return Err(SpendError::StoreUntrusted),
            Ok(sm) => {
                identity[i + 1] = facts_of(&sm);
                // SQLite's unix open chmods a zero-length sidecar whose permission bits differ from the database's, even read-only and
                // whatever the VFS does (§10.12). A write to the host's file is never ours to cause, so that state is refused here.
                empty_mismatch |= sm.len() == 0 && sm.mode() & 0o777 != m.mode() & 0o777;
            }
            Err(_) => return Err(SpendError::Unreadable),
        }
    }
    if empty_mismatch {
        return Err(SpendError::Unreadable);
    }
    // A `-journal` beside the store, of any kind, is refused (§10.12 item 3): SQLite may re-mode an empty one.
    match std::fs::symlink_metadata(sidecar(&canonical, "-journal")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        _ => return Err(SpendError::Unreadable),
    }
    after_trust();
    Ok(Preflight { canonical, identity })
}

#[cfg(not(unix))]
fn preflight(_store: &Path) -> Result<Preflight, SpendError> {
    Err(SpendError::Unreadable)
}

#[cfg(not(unix))]
fn preflight_with(_store: &Path, _after_trust: &dyn Fn()) -> Result<Preflight, SpendError> {
    Err(SpendError::Unreadable)
}


/// The only way this module opens a store: `mode=ro&readonly_shm=1`, `NOFOLLOW`, read-only, `query_only`, through the reader-only VFS
/// `delphi_ro` (§10.6.1, §10.12 item 4). There is no other route, no `immutable=1`, and no copy of the file. Before the query it sets
/// `temp_store=MEMORY` and no-checkpoint-on-close and reads both back; a setting that does not read back is a failed open, so the
/// reader is off. The busy timeout is the time left on the deadline and a progress handler ends a running query at the same absolute
/// deadline or when the cancel flag is set.
#[cfg(unix)]
fn open_ro(canonical: &Path, cancel: &Arc<AtomicBool>, deadline: Instant) -> Result<rusqlite::Connection, rusqlite::Error> {
    use rusqlite::{config::DbConfig, OpenFlags};
    let refused = || rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_ERROR), None);
    if !crate::spend_vfs::installed() {
        return Err(refused());
    }
    let uri = format!("file:{}?mode=ro&readonly_shm=1&vfs={}", uri_path(canonical), crate::spend_vfs::NAME);
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI | OpenFlags::SQLITE_OPEN_NO_MUTEX | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    let mut conn = rusqlite::Connection::open_with_flags(uri, flags)?;
    conn.busy_timeout(deadline.saturating_duration_since(Instant::now()))?;
    conn.pragma_update(None, "query_only", 1)?;
    conn.pragma_update(None, "temp_store", "MEMORY")?;
    conn.set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)?;
    let temp: i64 = conn.pragma_query_value(None, "temp_store", |r| r.get(0))?;
    if temp != 2 || !conn.db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE)? {
        return Err(refused());
    }
    let c = Arc::clone(cancel);
    conn.progress_handler(1000, Some(move || c.load(Ordering::SeqCst) || Instant::now() >= deadline))?;
    Ok(conn)
}

/// Percent-encode a path for a SQLite URI: every byte outside the unreserved set and `/` becomes `%HH`.
fn uri_path(p: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut out = String::new();
    for &b in p.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"/._-~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// A SQLite failure as one of the allowlisted errors; the text of the failure is dropped.
fn map_sqlite(e: &rusqlite::Error) -> SpendError {
    use rusqlite::ErrorCode;
    match e {
        rusqlite::Error::SqliteFailure(f, _) if f.code == ErrorCode::OperationInterrupted => SpendError::Deadline,
        rusqlite::Error::SqliteFailure(f, _) if matches!(f.code, ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => SpendError::Deadline,
        _ => SpendError::Unreadable,
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The start-up self-test (§10.6.2a d2)
// ---------------------------------------------------------------------------------------------------------------------------------

/// Once per process: does this SQLite build open a WAL store with the production options without ever creating or writing a file?
/// If not, or if the reader VFS was not installed at start-up (`install_reader`), the reader is off. Never installs.
pub fn no_create_enforced() -> bool {
    static RESULT: OnceLock<bool> = OnceLock::new();
    reader_installed() && *RESULT.get_or_init(self_test)
}

/// Install the reader-only VFS `delphi_ro` and its guarded `open` system call (§10.12 item 4), once per process. Without it every spend
/// read answers `unreadable`. `false` when it could not be installed (the reader is then off).
///
/// # Safety
///
/// Call it before any other thread exists, or at least before any thread can use SQLite: it replaces a function pointer that SQLite
/// reads, unsynchronised, on every open in the process. The `delphi` program calls it first thing in `main`.
#[cfg(unix)]
pub unsafe fn install_reader() -> bool {
    // SAFETY: the caller's contract is `install`'s.
    unsafe { crate::spend_vfs::install() }
}

/// No reader VFS off unix: the reader is off.
///
/// # Safety
///
/// None needed; `unsafe` only to match the unix signature.
#[cfg(not(unix))]
pub unsafe fn install_reader() -> bool {
    false
}

#[cfg(unix)]
fn reader_installed() -> bool {
    crate::spend_vfs::installed()
}

#[cfg(not(unix))]
fn reader_installed() -> bool {
    false
}

#[cfg(not(unix))]
fn self_test() -> bool {
    false
}

#[cfg(unix)]
fn self_test() -> bool {
    use std::os::unix::fs::DirBuilderExt;
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("delphi-spend-selftest-{}-{nanos}", std::process::id()));
    if std::fs::DirBuilder::new().mode(0o700).create(&dir).is_err() {
        return false;
    }
    let ok = self_test_stages(&dir).is_ok();
    let _ = std::fs::remove_dir_all(&dir);
    ok
}

/// Every file of the folder with its size, mtime, mode bits and bytes, for before/after comparison.
pub(crate) type Snap = Vec<(String, u64, Option<std::time::SystemTime>, Vec<u8>, u32)>;

fn snapshot(dir: &Path) -> Snap {
    use std::os::unix::fs::PermissionsExt;
    let mut v: Snap = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let m = e.metadata().ok()?;
                    let bytes = std::fs::read(e.path()).unwrap_or_default();
                    Some((e.file_name().to_string_lossy().into_owned(), m.len(), m.modified().ok(), bytes, m.permissions().mode()))
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| a.0.cmp(&b.0));
    v
}

/// The fixture schema of the self-test: the Copilot-shaped tables the production query reads (§10.2.6), as in `spend_tests`.
const SELFTEST_DDL: &str = "CREATE TABLE sessions (id TEXT PRIMARY KEY, cwd TEXT, repository TEXT, summary TEXT, created_at TEXT);
 CREATE TABLE assistant_usage_events (id INTEGER PRIMARY KEY AUTOINCREMENT, session_id TEXT NOT NULL, turn_index INTEGER, agent_id TEXT,
 parent_tool_call_id TEXT, model TEXT NOT NULL, input_tokens INTEGER, output_tokens INTEGER, cache_read_tokens INTEGER,
 cache_write_tokens INTEGER, reasoning_tokens INTEGER, total_nano_aiu INTEGER, request_multiplier REAL, initiator TEXT, api_endpoint TEXT,
 token_details_json TEXT, created_at TEXT DEFAULT (datetime('now')), event_id TEXT);";

/// The self-test's cases (§10.6.2a d2, §10.12 item 5): every open goes through `delphi_ro` with the production options, and every read
/// is the production query on a fixture with the real schema. The error names
/// the stage that failed (a fixed label, for the doctor line in part 3). Any case that differs turns the reader off.
///
/// 1. Both present: the rows (committed only in the WAL) are read and not one byte, mode bit or mtime of the files changes.
/// 2. `-wal` but no `-shm`: the open must fail and no file may appear.
/// 3. Neither: the open must fail and no file may appear (the bundled build's own open would have created an empty `-wal`).
/// 4. An empty `-wal`, then an empty `-shm`, whose mode differs from the database's: the production preflight refuses, nothing is
///    opened, and the files are untouched.
/// 5. A `-journal` beside the store: the production preflight refuses it, and accepts the same folder once it is gone.
#[cfg(unix)]
pub(crate) fn self_test_stages(root: &Path) -> Result<(), &'static str> {
    use std::os::unix::fs::DirBuilderExt;
    let far = Instant::now() + Duration::from_secs(5);
    let cancel = Arc::new(AtomicBool::new(false));
    // The fixture is built by a writer in `src`, then its three files are copied (bytes, while the writer is idle) to `cold` and the
    // writer is dropped. The reads run on the cold copy: a reader in the same process as a live writer shares the writer's
    // read-write `-shm` mapping and would write its read-marks, which a reader in another process (the host's) never does.
    let (src, cold) = (root.join("src"), root.join("cold"));
    for d in [&src, &cold] {
        std::fs::DirBuilder::new().mode(0o700).create(d).map_err(|_| "setup: folder")?;
    }
    let db_src = src.join("t.db");
    let writer = rusqlite::Connection::open(&db_src).map_err(|_| "setup: open")?;
    writer.pragma_update(None, "journal_mode", "WAL").map_err(|_| "setup: wal")?;
    writer.pragma_update(None, "wal_autocheckpoint", 0).map_err(|_| "setup: autocheckpoint")?;
    writer
        .execute_batch(&format!(
            "{SELFTEST_DDL} INSERT INTO assistant_usage_events (session_id, model, initiator, request_multiplier, total_nano_aiu, input_tokens, output_tokens, \
             cache_read_tokens, cache_write_tokens, reasoning_tokens, created_at) VALUES \
             ('selftest','m','user',1.0,1,1,1,1,1,1,'2026-01-01T00:00:00.000Z'), ('selftest','m','user',1.0,1,1,1,1,1,1,'2026-01-01T00:00:01.000Z');"
        ))
        .map_err(|_| "setup: rows")?;
    let db = cold.join("t.db");
    for suffix in ["", "-wal", "-shm"] {
        std::fs::copy(sidecar(&db_src, suffix), sidecar(&db, suffix)).map_err(|_| "setup: copy")?;
    }
    drop(writer);
    let (wal, shm) = (sidecar(&db, "-wal"), sidecar(&db, "-shm"));
    let canon = std::fs::canonicalize(&db).map_err(|_| "setup: path")?;
    // The production query (`read_rows`: schema check plus the fixed projection) through the production open, on the real schema.
    let read = |p: &Path| -> Result<usize, ()> {
        let mut c = open_ro(p, &cancel, far).map_err(|_| ())?;
        read_rows(&mut c, "selftest", None).map(|r| r.len()).map_err(|_| ())
    };
    // Case 1: both present.
    let before = snapshot(&cold);
    let n = preflight(&canon).map_err(|_| "both present: preflight refused").and_then(|p| read(&p.canonical).map_err(|_| "both present: read failed"))?;
    if n != 2 {
        return Err("both present: wrong rows");
    }
    if snapshot(&cold) != before {
        return Err("both present: files changed");
    }
    // Case 2: `-wal` but no `-shm`. The open (or the first read) must fail, and no file may appear.
    std::fs::remove_file(&shm).map_err(|_| "setup: remove shm")?;
    let before = snapshot(&cold);
    if read(&canon).is_ok() {
        return Err("no shm: read succeeded");
    }
    if snapshot(&cold) != before || shm.exists() {
        return Err("no shm: a file appeared or changed");
    }
    // Case 3: neither sidecar. The open must fail and nothing may be created.
    std::fs::remove_file(&wal).map_err(|_| "setup: remove wal")?;
    let before = snapshot(&cold);
    if read(&canon).is_ok() {
        return Err("neither: read succeeded");
    }
    if snapshot(&cold) != before || wal.exists() || shm.exists() {
        return Err("neither: a file appeared or changed");
    }
    // Case 4: an empty sidecar with a mode unlike the database's, the other sidecar in the database's mode. The preflight refuses.
    let db_mode = std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(&db).map_err(|_| "setup: mode")?.permissions()) & 0o777;
    let other = if db_mode == 0o600 { 0o640 } else { 0o600 };
    let mk = |p: &Path, mode: u32| -> Result<(), &'static str> {
        std::fs::OpenOptions::new().write(true).create_new(true).open(p).map_err(|_| "setup: empty file")?;
        std::fs::set_permissions(p, std::os::unix::fs::PermissionsExt::from_mode(mode)).map_err(|_| "setup: mode")
    };
    for (wal_mode, shm_mode, label) in [(other, db_mode, "empty wal: not refused"), (db_mode, other, "empty shm: not refused")] {
        mk(&wal, wal_mode)?;
        mk(&shm, shm_mode)?;
        let before = snapshot(&cold);
        if preflight(&canon).map(|_| ()) != Err(SpendError::Unreadable) {
            return Err(label);
        }
        if snapshot(&cold) != before {
            return Err("empty sidecar: a file changed");
        }
        std::fs::remove_file(&wal).map_err(|_| "setup: remove wal")?;
        std::fs::remove_file(&shm).map_err(|_| "setup: remove shm")?;
    }
    // Case 5: a `-journal` is refused; the control (same folder, journal gone) is accepted.
    let journal = sidecar(&db, "-journal");
    mk(&wal, db_mode)?;
    mk(&shm, db_mode)?;
    mk(&journal, db_mode)?;
    if preflight(&canon).map(|_| ()) != Err(SpendError::Unreadable) {
        return Err("journal: not refused");
    }
    std::fs::remove_file(&journal).map_err(|_| "setup: remove journal")?;
    if preflight(&canon).is_err() {
        return Err("journal: control refused");
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Schema, projection and rows (§10.2.6)
// ---------------------------------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Affinity {
    Text,
    Integer,
    Real,
    Numeric,
    Blob,
}

/// SQLite's own rules for the affinity of a declared type (datatype3, section 3.1).
fn affinity(decl: &str) -> Affinity {
    let d = decl.to_ascii_uppercase();
    if d.contains("INT") {
        Affinity::Integer
    } else if d.contains("CHAR") || d.contains("CLOB") || d.contains("TEXT") {
        Affinity::Text
    } else if d.is_empty() || d.contains("BLOB") {
        Affinity::Blob
    } else if d.contains("REAL") || d.contains("FLOA") || d.contains("DOUB") {
        Affinity::Real
    } else {
        Affinity::Numeric
    }
}

fn table_columns(conn: &rusqlite::Connection, table: &str) -> Result<BTreeMap<String, Affinity>, SpendError> {
    // `table` is one of two fixed names in this module, never a caller value.
    let mut st = conn.prepare(&format!("PRAGMA table_info({table})")).map_err(|e| map_sqlite(&e))?;
    let rows = st.query_map([], |r| Ok((r.get::<_, String>(1)?, r.get::<_, String>(2).unwrap_or_default()))).map_err(|e| map_sqlite(&e))?;
    let mut out = BTreeMap::new();
    for r in rows {
        let (n, t) = r.map_err(|e| map_sqlite(&e))?;
        out.insert(n, affinity(&t));
    }
    Ok(out)
}

/// Every required column present with the expected affinity. Extra columns are allowed and never selected (§10.2.6).
fn check_schema(conn: &rusqlite::Connection) -> Result<(), SpendError> {
    use Affinity::*;
    let usage = table_columns(conn, "assistant_usage_events")?;
    let required: [(&str, &[Affinity]); 11] = [
        ("session_id", &[Text]),
        ("agent_id", &[Text]),
        ("initiator", &[Text]),
        ("model", &[Text]),
        ("request_multiplier", &[Real, Numeric]),
        ("total_nano_aiu", &[Integer]),
        ("input_tokens", &[Integer]),
        ("output_tokens", &[Integer]),
        ("cache_read_tokens", &[Integer]),
        ("cache_write_tokens", &[Integer]),
        ("created_at", &[Text]),
    ];
    for (c, ok) in required {
        if !usage.get(c).is_some_and(|a| ok.contains(a)) {
            return Err(SpendError::UnsupportedSchema);
        }
    }
    // The two token columns the list above has no room for.
    for c in ["cache_write_tokens", "reasoning_tokens"] {
        if usage.get(c) != Some(&Integer) {
            return Err(SpendError::UnsupportedSchema);
        }
    }
    let _ = Blob;
    let sessions = table_columns(conn, "sessions")?;
    if sessions.get("id") != Some(&Text) || sessions.get("cwd") != Some(&Text) {
        return Err(SpendError::UnsupportedSchema);
    }
    Ok(())
}

struct Row {
    worker: String,
    initiator: String,
    model: String,
    mult: Option<f64>,
    nano: Option<i64>,
    tok: [Option<i64>; 5],
    created_at: Option<String>,
}

/// A stored value as a number, or `None` for NULL or a type the column should not hold (an incomplete row, never an error text).
fn num(v: rusqlite::types::ValueRef<'_>) -> Option<f64> {
    use rusqlite::types::ValueRef::*;
    match v {
        Integer(i) => Some(i as f64),
        Real(f) if f.is_finite() => Some(f),
        _ => None,
    }
}

fn int(v: rusqlite::types::ValueRef<'_>) -> Option<i64> {
    match v {
        rusqlite::types::ValueRef::Integer(i) => Some(i),
        _ => None,
    }
}

fn text(v: rusqlite::types::ValueRef<'_>) -> Option<String> {
    match v {
        rusqlite::types::ValueRef::Text(b) => std::str::from_utf8(b).ok().map(str::to_string),
        _ => None,
    }
}

/// A store value as a displayable id: control characters replaced, cut at [`ID_CAP`]. It is data, never an instruction (§10.6.7).
fn clean(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { '?' } else { c }).take(ID_CAP).collect()
}

/// One read transaction, one snapshot: the bound check, the schema, and the fixed projection (§10.2.6, §10.9 AC-S12).
fn read_rows(conn: &mut rusqlite::Connection, sid: &str, cwd: Option<&str>) -> Result<Vec<Row>, SpendError> {
    let tx = conn.transaction().map_err(|e| map_sqlite(&e))?;
    check_schema(&tx)?;
    if let Some(cwd) = cwd {
        let bound: Option<i64> = tx
            .query_row("SELECT 1 FROM sessions WHERE id = ?1 AND cwd = ?2", rusqlite::params![sid, cwd], |r| r.get(0))
            .map(Some)
            .or_else(|e| if matches!(e, rusqlite::Error::QueryReturnedNoRows) { Ok(None) } else { Err(e) })
            .map_err(|e| map_sqlite(&e))?;
        if bound.is_none() {
            return Err(SpendError::CallerUnbound);
        }
    }
    let mut st = tx
        .prepare(
            "SELECT agent_id, initiator, model, request_multiplier, total_nano_aiu, input_tokens, output_tokens, cache_read_tokens, \
             cache_write_tokens, reasoning_tokens, created_at FROM assistant_usage_events WHERE session_id = ?1",
        )
        .map_err(|e| map_sqlite(&e))?;
    let mut q = st.query(rusqlite::params![sid]).map_err(|e| map_sqlite(&e))?;
    let mut out = Vec::new();
    while let Some(r) = q.next().map_err(|e| map_sqlite(&e))? {
        let g = |i: usize| r.get_ref(i).map_err(|e| map_sqlite(&e));
        out.push(Row {
            worker: text(g(0)?).map(|s| clean(&s)).unwrap_or_else(|| "main".to_string()),
            initiator: text(g(1)?).map(|s| clean(&s)).unwrap_or_else(|| "unknown".to_string()),
            model: text(g(2)?).map(|s| clean(&s)).unwrap_or_else(|| "unknown".to_string()),
            mult: num(g(3)?),
            nano: int(g(4)?),
            tok: [int(g(5)?), int(g(6)?), int(g(7)?), int(g(8)?), int(g(9)?)],
            created_at: text(g(10)?),
        });
    }
    drop(q);
    drop(st);
    tx.finish().map_err(|e| map_sqlite(&e))?;
    Ok(out)
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Time (§10.2.1)
// ---------------------------------------------------------------------------------------------------------------------------------

/// A stored time as milliseconds since the epoch, UTC. Both forms the store holds: `YYYY-MM-DD HH:MM:SS` and ISO-8601 with `T`, an
/// optional fraction and `Z`. Anything else, including a numeric offset, is `None`; it is never guessed and never clamped.
pub fn parse_utc_ms(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || !(b[10] == b'T' || b[10] == b' ') || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let n = |r: std::ops::Range<usize>| -> Option<i64> {
        let t = s.get(r)?;
        t.bytes().all(|c| c.is_ascii_digit()).then(|| t.parse().ok()).flatten()
    };
    let (y, mo, d, h, mi, sec) = (n(0..4)?, n(5..7)?, n(8..10)?, n(11..13)?, n(14..16)?, n(17..19)?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || sec > 59 {
        return None;
    }
    let mut i = 19;
    let mut ms = 0;
    if b.get(i) == Some(&b'.') {
        let start = i + 1;
        i = start;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        if i == start {
            return None;
        }
        let frac: String = s[start..i].chars().take(3).collect();
        ms = format!("{frac:0<3}").parse::<i64>().ok()?;
    }
    match &b[i..] {
        b"" | b"Z" => {}
        _ => return None,
    }
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * (if mo > 2 { mo - 3 } else { mo + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(((days * 86_400 + h * 3_600 + mi * 60 + sec) * 1_000) + ms)
}

fn fmt_ms(ms: i64) -> String {
    delphi_core::time::format_unix_millis(ms.div_euclid(1000), ms.rem_euclid(1000) as u32)
}

// ---------------------------------------------------------------------------------------------------------------------------------
// The reading (§10.2)
// ---------------------------------------------------------------------------------------------------------------------------------

#[derive(Default)]
struct Acc {
    calls: u32,
    units: f64,
    units_null: u32,
    nano: i128,
    nano_null: u32,
    tok: [i64; 5],
    /// Per field, the rows with no value there.
    tok_null: [u32; 5],
    /// Rows with at least one unknown token field.
    tok_rows_null: u32,
    inits: BTreeMap<String, (u32, f64, u32)>,
}

impl Acc {
    fn add(&mut self, r: &Row) {
        self.calls += 1;
        if r.initiator == "user" {
            match r.mult {
                Some(m) => self.units += m,
                None => self.units_null += 1,
            }
        }
        match r.nano {
            Some(n) => self.nano += n as i128,
            None => self.nano_null += 1,
        }
        let mut missing = false;
        for ((slot, gap), v) in self.tok.iter_mut().zip(self.tok_null.iter_mut()).zip(r.tok) {
            match v {
                Some(v) => *slot = slot.saturating_add(v),
                None => {
                    *gap += 1;
                    missing = true;
                }
            }
        }
        if missing {
            self.tok_rows_null += 1;
        }
        let e = self.inits.entry(r.initiator.clone()).or_default();
        e.0 += 1;
        match r.mult {
            Some(m) => e.1 += m,
            None => e.2 += 1,
        }
    }
    fn units(&self) -> Option<f64> {
        (self.units_null == 0).then_some(self.units)
    }
    fn aic(&self) -> Option<f64> {
        (self.nano_null == 0).then_some(self.nano as f64 / 1e9)
    }
    fn tokens(&self) -> Tokens {
        let f = |i: usize| (self.tok_null[i] == 0).then_some(self.tok[i]);
        Tokens { input: f(0), output: f(1), cache_read: f(2), cache_write: f(3), reasoning: f(4) }
    }
    fn gaps(&self) -> TokenGaps {
        let [input, output, cache_read, cache_write, reasoning] = self.tok_null;
        TokenGaps { input, output, cache_read, cache_write, reasoning }
    }
    fn group(&self, key: &str) -> Group {
        Group {
            key: key.to_string(),
            units: self.units(),
            aic: self.aic(),
            tokens: self.tokens(),
            calls: self.calls,
            incomplete_rows: Incomplete { units: self.units_null, aic: self.nano_null, tokens: self.tok_rows_null, token_fields: self.gaps() },
            initiators: self.inits.iter().map(|(k, v)| InitiatorLine { initiator: k.clone(), calls: v.0, multiplier: (v.2 == 0).then_some(v.1) }).collect(),
        }
    }
}

fn freshness_of(lag_secs: i64, cfg: SpendConfig) -> Freshness {
    if lag_secs <= cfg.live_secs {
        Freshness::Live
    } else if lag_secs <= cfg.stale_secs {
        Freshness::Lagging
    } else {
        Freshness::Stale
    }
}

fn build_view(sid: &str, rows: Vec<Row>, read_at_ms: i64, cfg: SpendConfig) -> Result<SpendView, SpendError> {
    let mut view = SpendView {
        host: "copilot",
        schema: SCHEMA_VERSION,
        source: Source { kind: "copilot_session_store", path_label: "copilot session store", mode: "ro" },
        session_id: sid.to_string(),
        read_at: fmt_ms(read_at_ms),
        as_of: None,
        lag_secs: None,
        freshness: Freshness::Missing,
        evidence: Evidence { rows: RowsEvidence { as_of: None, lag_secs: None, freshness: Freshness::Missing }, checkpoint: None },
        cutoff: None,
        units: None,
        aic: None,
        tokens: None,
        token_gaps: None,
        by_worker: None,
        by_model: None,
        note: None,
    };
    if rows.is_empty() {
        view.note = Some("no usage rows for this session in the store; nothing is reported as zero".to_string());
        return Ok(view);
    }
    // One clock: a time past `read_at` plus the skew is not a time the store could have written, and is never clamped. A row whose
    // time does not parse is counted and left out of the freshness; if none parses there is nothing to date the answer by.
    let mut newest: Option<i64> = None;
    let mut invalid = 0u32;
    for r in &rows {
        match r.created_at.as_deref().and_then(parse_utc_ms) {
            Some(t) if t > read_at_ms + SKEW_MS => return Err(SpendError::InvalidTime),
            Some(t) => newest = Some(newest.map_or(t, |n| n.max(t))),
            None => invalid += 1,
        }
    }
    let Some(newest) = newest else { return Err(SpendError::InvalidTime) };
    let lag = ((read_at_ms - newest) / 1000).max(0);
    let fresh = freshness_of(lag, cfg);
    let as_of = fmt_ms(newest);
    view.as_of = Some(as_of.clone());
    view.lag_secs = Some(lag);
    view.freshness = fresh;
    view.evidence.rows = RowsEvidence { as_of: Some(as_of.clone()), lag_secs: Some(lag), freshness: fresh };
    if fresh == Freshness::Stale {
        // A stale source is never reported as zero: its figures are null and the note says why (§10.2.1).
        view.note = Some(format!("no call since {as_of} (UTC); the rows are older than the stale line, so no figure is given. The source is not broken"));
        return Ok(view);
    }
    let (mut total, mut by_w, mut by_m): (Acc, BTreeMap<String, Acc>, BTreeMap<String, Acc>) = Default::default();
    for r in &rows {
        total.add(r);
        by_w.entry(r.worker.clone()).or_default().add(r);
        by_m.entry(r.model.clone()).or_default().add(r);
    }
    view.units = Some(Unit { rows_total: total.units(), rows_at_cutoff: None, rows_after_cutoff: None, host_total: None, reconciled: false, unattributed: None, incomplete_rows: total.units_null, invalid_time_rows: invalid });
    view.aic = Some(Unit { rows_total: total.aic(), rows_at_cutoff: None, rows_after_cutoff: None, host_total: None, reconciled: false, unattributed: None, incomplete_rows: total.nano_null, invalid_time_rows: invalid });
    view.tokens = Some(total.tokens());
    view.token_gaps = Some(total.gaps());
    view.by_worker = Some(by_w.iter().map(|(k, a)| a.group(k)).collect());
    view.by_model = Some(by_m.iter().map(|(k, a)| a.group(k)).collect());
    view.note = Some(format!(
        "recorded spend: rows as of {as_of} (UTC), read at {}; not a meter, a bill or a total of what the account owes; calls in flight are not in it. The host's own total is not read yet",
        view.read_at
    ));
    Ok(view)
}

#[cfg(test)]
#[path = "spend_tests.rs"]
mod spend_tests;
