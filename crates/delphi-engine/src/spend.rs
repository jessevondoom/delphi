//! Session spend (`specs/149` §10): what one host session has spent, read live from the host's own local store, in both units.
//!
//! **Slice S1, part 1 of 3.** This part is the read path of the Copilot reader: the verified, never-touch-the-host's-store read (§10.6;
//! the reader never opens Copilot's files with SQLite, it copies the database and its `-wal` with plain reads into a private 0700 folder
//! and opens the copy), the start-up self-test that turns the reader off if that guarantee does not hold (§10.6.2a d2), the required-column schema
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

/// Test seams (§10.9 AC-S21, AC-S23): a hook between the preflight and the copy, one before the recheck, a forced self-test result, and
/// a trace of the stages the worker reaches (`copy`, `open`, `query`, `done`).
#[derive(Default)]
pub(crate) struct Hooks {
    pub after_preflight: Option<Box<dyn Fn() + Send>>,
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
    // One cancel flag, independent of any connection: the caller sets it at the deadline and the worker checks it before the copy, the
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
    let enabled = hooks.selftest_override.unwrap_or_else(no_create_enforced);
    if !enabled {
        return Err(SpendError::Unreadable);
    }
    alive(cancel, deadline)?;
    let pre = preflight(store)?;
    if let Some(h) = &hooks.after_preflight {
        h();
    }
    // Nothing after this point starts once the deadline has passed, however long the hook or the disk took.
    alive(cancel, deadline)?;
    hooks.mark("copy");
    let copy = make_copy(&pre, cancel, deadline)?;
    alive(cancel, deadline)?;
    hooks.mark("open");
    let mut conn = open_copy(&copy.db(), cancel, deadline).map_err(|e| map_sqlite(&e))?;
    if let Ok(mut g) = interrupt.lock() {
        *g = Some(conn.get_interrupt_handle());
    }
    alive(cancel, deadline)?;
    hooks.mark("query");
    let rows = match read_rows(&mut conn, sid, cwd) {
        Ok(r) => r,
        Err(SpendError::Deadline) => return Err(SpendError::Deadline),
        // A failed read after the source changed under the copy is a swap, not a schema fault.
        Err(e) => {
            drop(conn);
            return Err(if source_identity(&pre.canonical).as_ref() != Some(&pre.identity) { SpendError::StoreUntrusted } else { e });
        }
    };
    drop(conn);
    drop(copy);
    if let Some(h) = &hooks.before_recheck {
        h();
    }
    // A swap of the database or the `-wal` between the preflight and now discards the result (§10.6.2a e).
    if source_identity(&pre.canonical).as_ref() != Some(&pre.identity) {
        return Err(SpendError::StoreUntrusted);
    }
    alive(cancel, deadline)?;
    build_view(sid, rows, read_at_ms, cfg)
}


// ---------------------------------------------------------------------------------------------------------------------------------
// The verified open (§10.6.2a)
// ---------------------------------------------------------------------------------------------------------------------------------

/// `(dev, ino)` of the database and of the `-wal` when there is one.
type Identity = [Option<(u64, u64)>; 2];

fn sidecar(path: &Path, suffix: &str) -> std::path::PathBuf {
    let mut s = path.as_os_str().to_os_string();
    s.push(suffix);
    s.into()
}

/// The identity of the source files now: the database must be a regular file of ours, the `-wal` (when present) too. `None` when not.
#[cfg(unix)]
fn source_identity(db: &Path) -> Option<Identity> {
    use std::os::unix::fs::MetadataExt;
    let euid = unsafe { libc::geteuid() };
    let m = std::fs::symlink_metadata(db).ok()?;
    if !m.file_type().is_file() || m.uid() != euid {
        return None;
    }
    let wal = match std::fs::symlink_metadata(sidecar(db, "-wal")) {
        Ok(w) if w.file_type().is_file() && w.uid() == euid => Some((w.dev(), w.ino())),
        Ok(_) => return None,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return None,
    };
    Some([Some((m.dev(), m.ino())), wal])
}

#[cfg(not(unix))]
fn source_identity(_db: &Path) -> Option<Identity> {
    None
}

/// What the preflight established about the source: its canonical path and the identity of the files it saw.
struct Preflight {
    canonical: std::path::PathBuf,
    identity: Identity,
}

/// The source files and the open of the copy are the two places this module touches the host's store, and it never opens it with
/// SQLite: SQLite opens a WAL database's `-wal` read-write with create and can re-mode an empty one, even for a read-only open. So the
/// reader copies the database and its `-wal` (never the `-shm`) with plain reads into a private 0700 folder and opens the copy.
const MAX_DB_BYTES: u64 = 512 * 1024 * 1024;
const MAX_WAL_BYTES: u64 = 128 * 1024 * 1024;
const CHUNK: usize = 1024 * 1024;

#[cfg(unix)]
fn preflight(store: &Path) -> Result<Preflight, SpendError> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let euid = unsafe { libc::geteuid() };
    // a. The path comes from the daemon's host context; the final component is never a symlink.
    match std::fs::symlink_metadata(store) {
        Ok(m) if m.file_type().is_symlink() => return Err(SpendError::StoreUntrusted),
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(SpendError::StoreMissing),
        Err(_) => return Err(SpendError::Unreadable),
    }
    let canonical = std::fs::canonicalize(store).map_err(|_| SpendError::Unreadable)?;
    // b. The database itself: a regular file, ours, not group- or world-writable, in a directory that is ours.
    let f = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW).open(&canonical).map_err(|_| SpendError::Unreadable)?;
    let m = f.metadata().map_err(|_| SpendError::Unreadable)?;
    if !m.file_type().is_file() || m.uid() != euid || m.mode() & 0o022 != 0 {
        return Err(SpendError::StoreUntrusted);
    }
    let parent = canonical.parent().ok_or(SpendError::StoreUntrusted)?;
    if std::fs::metadata(parent).map_err(|_| SpendError::Unreadable)?.uid() != euid {
        return Err(SpendError::StoreUntrusted);
    }
    drop(f);
    // c. A `-wal` that is a symlink, or not ours, is untrusted. A missing one is fine (a checkpointed store has none). The `-shm` is
    // never read or touched.
    let identity = source_identity(&canonical).ok_or(SpendError::StoreUntrusted)?;
    Ok(Preflight { canonical, identity })
}

#[cfg(not(unix))]
fn preflight(_store: &Path) -> Result<Preflight, SpendError> {
    Err(SpendError::Unreadable)
}

/// A private folder (0700) that is removed, with what is in it, when dropped.
struct PrivateCopy {
    dir: std::path::PathBuf,
}

impl PrivateCopy {
    fn db(&self) -> std::path::PathBuf {
        self.dir.join("session-store.db")
    }
}

impl Drop for PrivateCopy {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// What a file looked like at one moment, taken from the open descriptor so a path swap cannot be mistaken for it.
#[derive(PartialEq, Eq, Clone, Copy)]
struct Seen {
    dev: u64,
    ino: u64,
    len: u64,
    mtime: (i64, i64),
}

#[cfg(unix)]
fn seen(f: &std::fs::File) -> Result<Seen, SpendError> {
    use std::os::unix::fs::MetadataExt;
    let m = f.metadata().map_err(|_| SpendError::Unreadable)?;
    if !m.file_type().is_file() {
        return Err(SpendError::StoreUntrusted);
    }
    Ok(Seen { dev: m.dev(), ino: m.ino(), len: m.len(), mtime: (m.mtime(), m.mtime_nsec()) })
}

/// Copy one source file with plain reads, bounded in size, cancellable, into a new 0600 file. `Ok(false)` when the file changed while
/// it was copied (size, mtime or identity), so the copy cannot be trusted as one moment.
#[cfg(unix)]
fn copy_file(src: &Path, dst: &Path, max: u64, must_exist: bool, cancel: &AtomicBool, deadline: Instant) -> Result<bool, SpendError> {
    use std::io::{Read, Write};
    use std::os::unix::fs::OpenOptionsExt;
    let mut inp = match std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW).open(src) {
        Ok(f) => f,
        // A file the preflight saw and that is gone or swapped for a link now was changed under us.
        Err(e) if must_exist && e.kind() == std::io::ErrorKind::NotFound => return Err(SpendError::StoreUntrusted),
        Err(_) if must_exist => return Err(SpendError::StoreUntrusted),
        Err(_) => return Err(SpendError::Unreadable),
    };
    let before = seen(&inp)?;
    if before.len > max {
        return Err(SpendError::Unreadable);
    }
    let mut out = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(dst).map_err(|_| SpendError::Unreadable)?;
    let mut buf = vec![0u8; CHUNK];
    let mut total: u64 = 0;
    loop {
        alive(cancel, deadline)?;
        let n = inp.read(&mut buf).map_err(|_| SpendError::Unreadable)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        if total > max {
            return Err(SpendError::Unreadable);
        }
        out.write_all(&buf[..n]).map_err(|_| SpendError::Unreadable)?;
    }
    out.flush().map_err(|_| SpendError::Unreadable)?;
    Ok(seen(&inp)? == before && total == before.len)
}

/// A private copy of the database and its `-wal`, tried twice: if either source changes while it is copied the first copy is thrown
/// away and one more is made; a second change is `unreadable`.
#[cfg(unix)]
fn make_copy(pre: &Preflight, cancel: &AtomicBool, deadline: Instant) -> Result<PrivateCopy, SpendError> {
    use std::os::unix::fs::DirBuilderExt;
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let base = std::fs::canonicalize(std::env::temp_dir()).map_err(|_| SpendError::Unreadable)?;
    let dir = base.join(format!("delphi-spend-{}-{nanos}-{}", std::process::id(), COUNTER.fetch_add(1, Ordering::SeqCst)));
    std::fs::DirBuilder::new().mode(0o700).create(&dir).map_err(|_| SpendError::Unreadable)?;
    let copy = PrivateCopy { dir };
    let had_wal = pre.identity[1].is_some();
    stable_after_one_retry(|| {
        let (db, wal) = (copy.db(), sidecar(&copy.db(), "-wal"));
        let _ = std::fs::remove_file(&db);
        let _ = std::fs::remove_file(&wal);
        let mut stable = copy_file(&pre.canonical, &db, MAX_DB_BYTES, true, cancel, deadline)?;
        if had_wal {
            stable &= copy_file(&sidecar(&pre.canonical, "-wal"), &wal, MAX_WAL_BYTES, true, cancel, deadline)?;
        }
        Ok(stable)
    })?;
    Ok(copy)
}

/// Run a copy attempt; if it reports that a source changed while it was copied, run it once more; a second change is `unreadable`.
fn stable_after_one_retry(mut attempt: impl FnMut() -> Result<bool, SpendError>) -> Result<(), SpendError> {
    for _ in 0..2 {
        if attempt()? {
            return Ok(());
        }
    }
    Err(SpendError::Unreadable)
}

#[cfg(not(unix))]
fn make_copy(_pre: &Preflight, _cancel: &AtomicBool, _deadline: Instant) -> Result<PrivateCopy, SpendError> {
    Err(SpendError::Unreadable)
}

/// The only SQLite open in this module that reads a host's data, and it opens the private copy, never the host's file. The deadline and
/// the cancel flag are honoured by the busy timeout and by a progress handler, so a running query ends at the absolute deadline.
#[cfg(unix)]
fn open_copy(db: &Path, cancel: &Arc<AtomicBool>, deadline: Instant) -> Result<rusqlite::Connection, rusqlite::Error> {
    use rusqlite::OpenFlags;
    // Read-write without create: SQLite recovers the copy's WAL index in the private folder. `query_only` forbids any write by us.
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    let mut conn = rusqlite::Connection::open_with_flags(db, flags)?;
    conn.busy_timeout(deadline.saturating_duration_since(Instant::now()))?;
    conn.pragma_update(None, "query_only", 1)?;
    let c = Arc::clone(cancel);
    let _ = conn.progress_handler(1000, Some(move || c.load(Ordering::SeqCst) || Instant::now() >= deadline));
    Ok(conn)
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

/// Once per process: does the copy-and-open path leave a WAL store's files exactly as they were (bytes, mode, mtime, no new file)? If
/// not, the reader is off.
pub fn no_create_enforced() -> bool {
    static RESULT: OnceLock<bool> = OnceLock::new();
    *RESULT.get_or_init(self_test)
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

/// Read the self-test table through the production path: preflight, private copy, open of the copy.
#[cfg(unix)]
fn selftest_count(db: &Path) -> Result<i64, &'static str> {
    let far = Instant::now() + Duration::from_secs(5);
    let cancel = Arc::new(AtomicBool::new(false));
    let pre = preflight(db).map_err(|_| "preflight refused")?;
    let copy = make_copy(&pre, &cancel, far).map_err(|_| "copy failed")?;
    let conn = open_copy(&copy.db(), &cancel, far).map_err(|_| "open of the copy failed")?;
    conn.query_row("SELECT count(*) FROM t", [], |r| r.get::<_, i64>(0)).map_err(|_| "query failed")
}

/// The self-test's cases, run on the production path against a store in `root`; the error names the stage that failed (a fixed label,
/// for the doctor line in part 3). In each case the rows are read and not one byte, mode bit or mtime of the source changes and no file
/// appears beside it: with a live writer (`-wal` and `-shm` present), with an empty `-wal` of mode 0600, and with neither sidecar.
#[cfg(unix)]
pub(crate) fn self_test_stages(root: &Path) -> Result<(), &'static str> {
    use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
    let src = root.join("src");
    std::fs::DirBuilder::new().mode(0o700).create(&src).map_err(|_| "setup: folder")?;
    let db = src.join("t.db");
    let writer = rusqlite::Connection::open(&db).map_err(|_| "setup: open")?;
    writer.pragma_update(None, "journal_mode", "WAL").map_err(|_| "setup: wal")?;
    writer.pragma_update(None, "wal_autocheckpoint", 0).map_err(|_| "setup: autocheckpoint")?;
    writer.execute_batch("CREATE TABLE t(x INTEGER); INSERT INTO t VALUES (1), (2);").map_err(|_| "setup: rows")?;
    let check = |label_read: &'static str, label_change: &'static str| -> Result<(), &'static str> {
        let before = snapshot(&src);
        if selftest_count(&db).map_err(|_| label_read)? != 2 {
            return Err(label_read);
        }
        if snapshot(&src) != before {
            return Err(label_change);
        }
        Ok(())
    };
    // Case 1: a live writer, `-wal` and `-shm` present.
    check("live writer: read failed", "live writer: source changed")?;
    // The writer closes: the last connection checkpoints and removes both sidecars.
    drop(writer);
    // Case 2: an empty `-wal` of mode 0600, which a SQLite open would re-mode.
    std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(sidecar(&db, "-wal")).map_err(|_| "setup: empty wal")?;
    check("empty wal: read failed", "empty wal: source changed")?;
    // Case 3: neither sidecar, which a SQLite open would create.
    std::fs::remove_file(sidecar(&db, "-wal")).map_err(|_| "setup: remove wal")?;
    let _ = std::fs::remove_file(sidecar(&db, "-shm"));
    check("no sidecar: read failed", "no sidecar: a file appeared or changed")?;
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
