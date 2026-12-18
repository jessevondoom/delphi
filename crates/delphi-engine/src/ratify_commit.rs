//! The app's one writer of `config.toml` and the ratified copy (`specs/138b` §20.5, slice A9-W0): a commit journal published durably
//! before any data is written, the data written file by file, and the journal's removal as the commit point. Everything that can go
//! wrong between those steps ends in "before" or "after" for the three files as a set, never a mix:
//!
//! - an error before the commit point restores each file from the journal, then removes the journal ([`rollback`]);
//! - a commit point whose directory fsync fails is retried, then undone from a record published again, or left **indeterminate**: the
//!   phase is held in [`Settle`], every app write is fenced, and [`settle_once`] (every 5 s) settles it from what is on disk;
//! - a journal found at start is settled by [`recover_at_start`] before any configuration is read;
//! - a journal that matches neither "before" nor "after" is kept for the operator (`delphi doctor --fix`, `RatifyJournal`: [`inspect`]
//!   and [`resolve`]), whose choice to keep the current files is itself recorded durably (`ratify.keep.json`).
//!
//! Every file operation goes through a [`delphi_core::durable::Fs`], so the tests record their order, fail any one of them and drop the
//! directory operations a power loss would lose. The caller holds the writer locks (the registry locks, then the ratify scope lock) for
//! every entry point here; [`with_writer_locks`] takes them in that order.

use delphi_core::durable::{self, Fs};
use delphi_core::registry_lock::{self, COMMIT_JOURNAL, KEEP_RECORD, RELINK_JOURNAL};
use serde::{Deserialize, Serialize};
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::ratify;

/// The files the one writer changes, relative to the workspace, in the order they are written.
pub const TARGETS: [&str; 3] = ["config.toml", ratify::CONFIG_COPY_REL, ratify::LOCK_REL];
const JOURNAL_TMP: &str = "local/ratify.commit.json.tmp";
const KEEP_TMP: &str = "local/ratify.keep.json.tmp";
/// A target larger than this is never journalled or compared: it is "other".
const MAX_TARGET: u64 = 4 << 20;
/// A journal or keep record larger than this is not parsed: it is kept, and app writes stay fenced.
const MAX_RECORD: u64 = 3 * MAX_TARGET * 2 + (64 << 10);
/// How many times in all the commit point's directory fsync is tried before the record is published again (§20.5 step 3.1).
const COMMIT_FSYNC_TRIES: usize = 3;

/// One file in the journal: its bytes before the change (hex; `None` when there was no file) and the BLAKE3 of its bytes after
/// (`None` when the change removes it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub path: String,
    pub before: Option<String>,
    pub after: Option<String>,
}

/// The undo record (§20.5 step 1). `keys` are the projected key paths a reply and a notice may name; nothing else of the change is in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Journal {
    pub version: u32,
    pub id: String,
    pub keys: Vec<String>,
    pub files: Vec<Entry>,
    /// `rollback` once an undo has been decided (red-team #1297 P1-2): the journal is published again with it, durably, before the first
    /// restore, so whoever finds it next (start-up recovery, `delphi doctor --fix`, the daemon's retry) rolls back, even when every
    /// target is still "after". Absent while the commit is going forward.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent: Option<String>,
}

/// The one [`Journal::intent`].
const ROLLBACK: &str = "rollback";

/// A target's identity as the operator confirmed it (`RatifyJournal`'s binding): `None` when there is no file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Identity {
    pub path: String,
    pub id: Option<(u64, u64, i128, u64, String)>,
}

/// `ratify.keep.json`: the operator kept the current files over this journal, bound to what was shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeepRecord {
    pub version: u32,
    /// The journal's id, which the `kept` outcome names (red-team #1297 P2-1). Absent in a record an earlier build wrote.
    #[serde(default)]
    pub id: String,
    pub journal_blake3: String,
    pub keys: Vec<String>,
    pub targets: Vec<Identity>,
}

/// The unsettled phases held in memory (§20.5, "the indeterminate state"). `keep_current_unsynced` is on disk (`ratify.keep.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// The data written and the journal unlinked; the unlink is not known to be durable.
    CommitUnsynced,
    /// The files restored and the journal unlinked; the unlink is not known to be durable.
    RollbackUnsynced,
    /// `ratify.keep.json` and the journal both unlinked; the last directory fsync has not returned.
    KeepCurrentFinalUnlink,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Phase::CommitUnsynced => "commit_unsynced",
            Phase::RollbackUnsynced => "rollback_unsynced",
            Phase::KeepCurrentFinalUnlink => "keep_current_final_unlink",
        }
    }
}

/// What settling emits: `ratify.resolved {outcome}` or `ratify.recovered`, with the projected key paths and the notice for the operator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The journal's id: an event names it as `journal_id`, so the outcome is appended once however often it is offered.
    pub id: String,
    pub event: &'static str,
    pub outcome: &'static str,
    pub keys: Vec<String>,
    pub notice: String,
}

/// Settled outcomes not yet appended as events (red-team #1297 P2-1): written when an outcome is settled, by the daemon or by
/// `delphi doctor --fix` in its own process, and pruned by the daemon once the event is in the log. A daemon that stops in between emits
/// them at its next start.
pub const OUTCOMES: &str = "local/ratify.outcomes.json";

#[derive(Serialize, Deserialize)]
struct Stored {
    id: String,
    event: String,
    outcome: String,
    keys: Vec<String>,
    notice: String,
}

impl Outcome {
    fn stored(&self) -> Stored {
        Stored { id: self.id.clone(), event: self.event.into(), outcome: self.outcome.into(), keys: self.keys.clone(), notice: self.notice.clone() }
    }

    fn of_stored(s: Stored) -> Option<Outcome> {
        let event = ["ratify.resolved", "ratify.recovered"].into_iter().find(|e| *e == s.event)?;
        let outcome = ["applied", "not_applied", "kept"].into_iter().find(|o| *o == s.outcome)?;
        Some(Outcome { id: s.id, event, outcome, keys: s.keys, notice: s.notice })
    }

    /// The same settlement: one journal's one event.
    pub fn same(&self, other: &Outcome) -> bool {
        self.id == other.id && self.event == other.event
    }
}

/// The outcomes [`OUTCOMES`] holds; none when it is absent or cannot be read.
pub fn stored_outcomes(ws: &Path) -> Vec<Outcome> {
    let Ok(bytes) = read_capped(&ws.join(OUTCOMES)) else { return Vec::new() };
    serde_json::from_slice::<Vec<Stored>>(&bytes).unwrap_or_default().into_iter().filter_map(Outcome::of_stored).collect()
}

fn store_outcomes(ws: &Path, all: &[Outcome]) -> Result<(), String> {
    let p = ws.join(OUTCOMES);
    if all.is_empty() {
        return durable::remove(&durable::Real, &p).map_err(|e| e.to_string());
    }
    let bytes = serde_json::to_vec_pretty(&all.iter().map(Outcome::stored).collect::<Vec<_>>()).expect("outcomes serialize");
    durable::replace(&durable::Real, &p, &bytes, 0o600).map_err(|e| e.to_string())
}

/// Forget the outcomes whose events are in the log. The caller holds the writer locks, as every writer of [`OUTCOMES`] does.
pub fn forget_outcomes(ws: &Path, done: &[Outcome]) -> Result<(), String> {
    let left: Vec<Outcome> = stored_outcomes(ws).into_iter().filter(|o| !done.iter().any(|d| d.same(o))).collect();
    if !present(&ws.join(OUTCOMES)) {
        return Ok(());
    }
    store_outcomes(ws, &left)
}

/// The daemon's unsettled state: the phase with its undo record, and the outcomes not yet emitted. One per daemon (`Engine`).
#[derive(Default)]
pub struct Settle {
    inner: Mutex<Inner>,
    /// When the daemon's retry last ran (unix seconds), and whether one is running: one retry at a time, every 5 s.
    pub(crate) tried: std::sync::atomic::AtomicI64,
    pub(crate) running: std::sync::atomic::AtomicBool,
}

#[derive(Default)]
struct Inner {
    phase: Option<(Phase, Journal)>,
    outcomes: Vec<Outcome>,
}

impl Settle {
    /// The phase held, if any.
    pub fn phase(&self) -> Option<Phase> {
        self.inner.lock().unwrap().phase.as_ref().map(|(p, _)| *p)
    }

    fn held(&self) -> Option<(Phase, Journal)> {
        self.inner.lock().unwrap().phase.clone()
    }

    fn raise(&self, fs: &dyn Fs, phase: Phase, j: &Journal) {
        self.inner.lock().unwrap().phase = Some((phase, j.clone()));
        fs.note(&format!("fence {}", phase.name()));
    }

    fn lift(&self) {
        self.inner.lock().unwrap().phase = None;
    }

    /// Put an outcome back that could not be emitted, so the next tick emits it.
    pub fn requeue(&self, o: Outcome) {
        self.push(o);
    }

    fn push(&self, o: Outcome) {
        self.inner.lock().unwrap().outcomes.push(o);
    }

    /// A settled outcome: written to [`OUTCOMES`] first (through the real filesystem: it is a notification, not part of the commit, so
    /// the fault shim's log does not include it), then held for this process's next tick. The caller holds the writer locks.
    fn emit(&self, ws: &Path, o: Outcome) {
        let mut all = stored_outcomes(ws);
        if !all.iter().any(|s| s.same(&o)) {
            all.push(o.clone());
            // Not stored: held in memory alone, so a daemon that stays up still emits it.
            let _ = store_outcomes(ws, &all);
        }
        self.push(o);
    }

    /// The outcomes settled since the last call, in order; each is returned once.
    pub fn take_outcomes(&self) -> Vec<Outcome> {
        std::mem::take(&mut self.inner.lock().unwrap().outcomes)
    }

    /// Is there anything for the 5 s retry to do: a phase held in memory, or a keep record on disk?
    pub fn wants_retry(&self, ws: &Path) -> bool {
        self.phase().is_some() || present(&ws.join(KEEP_RECORD))
    }
}

/// Why an app write must not start now (`ratify_busy`), naming what fences it: a relink in flight, the commit journal or the keep record
/// on disk, or a phase held in memory. An error reading a name counts as an entry there (fail closed).
pub fn busy(ws: &Path, settle: &Settle) -> Option<String> {
    if present(&ws.join(RELINK_JOURNAL)) {
        return Some(format!("a relink is in flight ({}); try again when it has finished", ws.join(RELINK_JOURNAL).display()));
    }
    // The phase first: it says the daemon is settling it on its own, which a journal on disk alone does not.
    if let Some(p) = settle.phase() {
        return Some(format!("an earlier app change to config.toml is settling ({}); Delphi settles it on its own, then try again", p.name()));
    }
    registry_lock::commit_pending(ws)
}

fn present(p: &Path) -> bool {
    !matches!(std::fs::symlink_metadata(p), Err(e) if e.kind() == io::ErrorKind::NotFound)
}

/// Take the writer locks in their order (`specs/154` §4.2): both registry locks, then the workspace's ratify scope lock. Neither is
/// checked against the commit journal: the one writer and its settlement are the code that acts while it is pending.
pub fn with_writer_locks<T>(home: &Path, ws: &Path, f: impl FnOnce() -> T) -> Result<T, String> {
    with_writer_locks_within(home, ws, registry_lock::LOCK_WAIT, f)
}

/// [`with_writer_locks`], giving up after `wait` for all three locks together (red-team #1297 P2-2): one deadline, so a held scope lock
/// cannot add its own wait to the registry locks'.
pub fn with_writer_locks_within<T>(home: &Path, ws: &Path, wait: std::time::Duration, f: impl FnOnce() -> T) -> Result<T, String> {
    let deadline = std::time::Instant::now() + wait;
    let held = registry_lock::lock_registries_until(ws, wait, deadline)?;
    ratify::with_scope_lock_for_commit_until(&held, home, ws, deadline, f).map_err(|e| e.to_string())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

fn b3(b: &[u8]) -> String {
    blake3::hash(b).to_hex().to_string()
}

/// A target's bytes: `Ok(None)` when there is no file, `Err` when it cannot be compared (a link, not a regular file, too large, unreadable).
fn read_target(p: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::symlink_metadata(p) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", p.display())),
        Ok(m) if !m.file_type().is_file() => Err(format!("{} is not a regular file", p.display())),
        Ok(m) if m.len() > MAX_TARGET => Err(format!("{} is larger than {} bytes", p.display(), MAX_TARGET)),
        Ok(_) => std::fs::read(p).map(Some).map_err(|e| format!("{}: {e}", p.display())),
    }
}

fn read_capped(p: &Path) -> Result<Vec<u8>, String> {
    let m = std::fs::symlink_metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
    if !m.file_type().is_file() || m.len() > MAX_RECORD {
        return Err(format!("{} is not a regular file of at most {MAX_RECORD} bytes", p.display()));
    }
    std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))
}

impl Journal {
    fn parse(bytes: &[u8]) -> Result<Journal, String> {
        let j: Journal = serde_json::from_slice(bytes).map_err(|e| format!("the commit journal does not parse: {e}"))?;
        let mut seen = Vec::new();
        for e in &j.files {
            if !TARGETS.contains(&e.path.as_str()) || seen.contains(&e.path) {
                return Err(format!("the commit journal names `{}`, which is not one of the files the app writes", e.path.chars().take(80).collect::<String>()));
            }
            seen.push(e.path.clone());
            if e.before.as_deref().is_some_and(|h| unhex(h).is_none()) || e.after.as_deref().is_some_and(|h| h.len() != 64 || unhex(h).is_none()) {
                return Err("the commit journal holds a value that is not hex".into());
            }
        }
        if j.version != 1 || j.files.is_empty() || j.intent.as_deref().is_some_and(|i| i != ROLLBACK) {
            return Err("the commit journal is not one this release wrote".into());
        }
        Ok(j)
    }

    fn read(ws: &Path) -> Result<Option<(Journal, String)>, String> {
        let p = ws.join(COMMIT_JOURNAL);
        if !present(&p) {
            return Ok(None);
        }
        let bytes = read_capped(&p)?;
        Ok(Some((Journal::parse(&bytes)?, b3(&bytes))))
    }

    fn bytes(&self) -> Vec<u8> {
        serde_json::to_vec_pretty(self).expect("a journal serializes")
    }

    /// The journal with the rollback intent: what every publication after the first is (§20.5 steps 3.2 and the retry), and what an undo
    /// publishes before its first restore.
    fn marked(&self) -> Journal {
        Journal { intent: Some(ROLLBACK.into()), ..self.clone() }
    }

    fn rolling_back(&self) -> bool {
        self.intent.as_deref() == Some(ROLLBACK)
    }
}

impl Entry {
    fn before_bytes(&self) -> Option<Vec<u8>> {
        self.before.as_deref().and_then(unhex)
    }
    fn is_before(&self, now: &Option<Vec<u8>>) -> bool {
        *now == self.before_bytes()
    }
    fn is_after(&self, now: &Option<Vec<u8>>) -> bool {
        now.as_deref().map(b3) == self.after
    }
}

/// A target's state against the journal, as `RatifyJournal` shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Before,
    After,
    Other,
}

impl State {
    pub fn name(self) -> &'static str {
        match self {
            State::Before => "before",
            State::After => "after",
            State::Other => "other",
        }
    }
}

/// Each journalled file's state now: (is it "before", is it "after"). A file that cannot be read is neither.
fn states(ws: &Path, j: &Journal) -> Vec<(bool, bool)> {
    j.files
        .iter()
        .map(|e| match read_target(&ws.join(&e.path)) {
            Ok(now) => (e.is_before(&now), e.is_after(&now)),
            Err(_) => (false, false),
        })
        .collect()
}

fn all_after(ws: &Path, j: &Journal) -> bool {
    states(ws, j).iter().all(|s| s.1)
}

fn all_before(ws: &Path, j: &Journal) -> bool {
    states(ws, j).iter().all(|s| s.0)
}

fn local(ws: &Path) -> PathBuf {
    ws.join("local")
}

fn mode_of(p: &Path) -> io::Result<u32> {
    match std::fs::symlink_metadata(p) {
        Ok(m) if m.file_type().is_symlink() => Err(io::Error::other(format!("{} is a symbolic link", p.display()))),
        Ok(m) => Ok(m.mode() & 0o7777),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(0o644),
        Err(e) => Err(e),
    }
}

/// Write one target: `config.toml` through `registry_lock::write_config_in_commit`, the others by temporary file, fsync, rename and
/// directory fsync. `None` removes the file, then fsyncs its directory.
fn put(fs: &dyn Fs, ws: &Path, rel: &str, bytes: Option<&[u8]>) -> Result<(), String> {
    let p = ws.join(rel);
    match bytes {
        None => durable::remove(fs, &p).map_err(|e| format!("removing {}: {e}", p.display())),
        Some(b) if rel == "config.toml" => registry_lock::write_config_in_commit(fs, &p, std::str::from_utf8(b).map_err(|_| "config.toml is not UTF-8".to_string())?),
        Some(b) => {
            if let Some(dir) = p.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
            }
            durable::replace(fs, &p, b, mode_of(&p).map_err(|e| e.to_string())?).map_err(|e| format!("updating {}: {e}", p.display()))
        }
    }
}

/// Publish `bytes` at `fin` durably (§20.5 step 1): `tmp` created exclusively, mode 0600, fsynced, renamed without replacing, then
/// `local/` fsynced. `Err((visible, why))`: `visible` when the rename happened, so the record is there but not known to be durable.
fn publish(fs: &dyn Fs, ws: &Path, tmp: &str, fin: &str, bytes: &[u8]) -> Result<(), (bool, String)> {
    let (tmp, fin) = (ws.join(tmp), ws.join(fin));
    let made = fs.create_new(&tmp, bytes, 0o600).and_then(|()| fs.fsync_file(&tmp)).and_then(|()| fs.rename_noreplace(&tmp, &fin));
    if let Err(e) = made {
        let _ = fs.unlink(&tmp);
        return Err((false, format!("publishing {}: {e}", fin.display())));
    }
    fs.fsync_dir(&local(ws)).map_err(|e| (true, format!("fsyncing {}: {e}", local(ws).display())))
}

/// Remove a leftover `ratify.commit.json.tmp` or `ratify.keep.json.tmp`, then fsync `local/` (§20.5: a rename that did not happen
/// published nothing).
fn clear_tmps(fs: &dyn Fs, ws: &Path) -> Result<(), String> {
    let mut removed = false;
    for t in [JOURNAL_TMP, KEEP_TMP] {
        let p = ws.join(t);
        if present(&p) {
            fs.unlink(&p).map_err(|e| format!("removing {}: {e}", p.display()))?;
            removed = true;
        }
    }
    if removed {
        fs.fsync_dir(&local(ws)).map_err(|e| format!("fsyncing {}: {e}", local(ws).display()))?;
    }
    Ok(())
}

/// How a rollback ended.
#[derive(Debug, PartialEq, Eq)]
pub enum Rolled {
    /// Every file "before" and fsynced, the journal removed, `local/` fsynced.
    Done,
    /// Every file "before" and fsynced, but the journal's removal is not known to be durable: the fence is raised (`rollback_unsynced`).
    Unsynced,
    /// A restore failed: the journal stays, and with it the fence.
    RestoreFailed(String),
    /// The rollback intent could not be made durable ([`mark_rollback`]): nothing was restored, and the journal stays visible.
    IntentFailed(String),
}

/// Publish the journal again over itself with the rollback intent, durably (red-team #1297 P1-2): a temporary file created exclusively,
/// fsynced, renamed over the journal, then `local/` fsynced. Skipped when the journal on disk already says it.
fn mark_rollback(fs: &dyn Fs, ws: &Path, j: &Journal) -> Result<(), String> {
    let bytes = j.marked().bytes();
    let (tmp, fin) = (ws.join(JOURNAL_TMP), ws.join(COMMIT_JOURNAL));
    if read_capped(&fin).is_ok_and(|now| now == bytes) {
        return Ok(());
    }
    if present(&tmp) {
        fs.unlink(&tmp).map_err(|e| format!("removing {}: {e}", tmp.display()))?;
    }
    if let Err(e) = fs.create_new(&tmp, &bytes, 0o600).and_then(|()| fs.fsync_file(&tmp)).and_then(|()| fs.rename(&tmp, &fin)) {
        let _ = fs.unlink(&tmp);
        return Err(format!("recording the rollback in {}: {e}", fin.display()));
    }
    fs.fsync_dir(&local(ws)).map_err(|e| format!("fsyncing {}: {e}", local(ws).display()))
}

/// Restore each file from `j` (last written first), then remove the journal and fsync `local/` (§20.5, "on any error before the commit
/// point"). Never a file before its restore, never the journal before every file. With `mark`, the rollback intent is made durable in
/// the journal first ([`mark_rollback`]); only an undo before any data was written (every target still "before") goes without it.
fn rollback(fs: &dyn Fs, ws: &Path, settle: &Settle, j: &Journal, mark: bool) -> Rolled {
    if mark {
        if let Err(why) = mark_rollback(fs, ws, j) {
            return Rolled::IntentFailed(why);
        }
    }
    for e in j.files.iter().rev() {
        if let Err(why) = put(fs, ws, &e.path, e.before_bytes().as_deref()) {
            return Rolled::RestoreFailed(why);
        }
    }
    let gone = !matches!(fs.unlink(&ws.join(COMMIT_JOURNAL)), Err(e) if e.kind() != io::ErrorKind::NotFound);
    if !gone || fs.fsync_dir(&local(ws)).is_err() {
        settle.raise(fs, Phase::RollbackUnsynced, j);
        return Rolled::Unsynced;
    }
    Rolled::Done
}

/// Why a commit did not reply `applied`. The `String`s are for the operator; none holds a value.
#[derive(Debug, PartialEq, Eq)]
pub enum Failed {
    /// Nothing was written (the journal was never visible, or it was removed with the files "before"): the original error.
    Before(String),
    /// The commit point's fsync failed and the change was undone from the record published again: "before" (`ratify_commit_failed`).
    CommitFailed(String),
    /// The change may or may not be in effect; the daemon settles it (`ratify_indeterminate`). Not a refusal.
    Indeterminate,
    /// A restore failed: the journal is kept and app writes are fenced (`ratify_rollback_failed`).
    RollbackFailed(String),
}

/// Each target and its bytes after (`None`: removed), in [`TARGETS`] order.
pub type Changes = Vec<(&'static str, Option<Vec<u8>>)>;

/// The three targets' "after" for an app apply that sets `config.toml` to `text`, and the pin it ratifies: the ratified copy and
/// `ratified.lock` as [`ratify::plan_config_access`] names them, a file that stays as it is carried at its current bytes, so every apply
/// journals and writes the same three files in the same order. The caller holds the writer locks.
pub fn setting_changes(home: &Path, ws: &Path, text: &str) -> Result<(Changes, String), ratify::RatifyError> {
    let (copy, lock, pin) = ratify::plan_config_access(home, ws, text)?;
    let keep = |rel: &str, x: Option<Vec<u8>>| x.or_else(|| std::fs::read(ws.join(rel)).ok());
    Ok((vec![(TARGETS[0], Some(text.as_bytes().to_vec())), (TARGETS[1], keep(TARGETS[1], copy)), (TARGETS[2], keep(TARGETS[2], lock))], pin))
}

/// The undo for a failure before the commit point, mapped to the reply: the original error when the files are "before" (fenced or not).
/// `wrote`: a data write was attempted, so a target may be "after" and the rollback intent is recorded first. When it cannot be, nothing
/// is restored, the journal stays visible and the daemon's retry rolls back (`rollback_unsynced`): the reply is indeterminate.
fn undo(fs: &dyn Fs, ws: &Path, settle: &Settle, j: &Journal, why: String, wrote: bool) -> Failed {
    match rollback(fs, ws, settle, j, wrote) {
        Rolled::Done | Rolled::Unsynced => Failed::Before(why),
        Rolled::RestoreFailed(r) => Failed::RollbackFailed(format!("{why}; restoring failed too ({r})")),
        Rolled::IntentFailed(_) => {
            settle.raise(fs, Phase::RollbackUnsynced, j);
            Failed::Indeterminate
        }
    }
}

/// Commit `changes` (each target's bytes after, in [`TARGETS`] order) as one unit (§20.5). The caller holds the writer locks, checked
/// [`busy`] and the binding base under them, and computed every "after" from what it read under them. `keys` are the projected key paths.
pub fn commit(fs: &dyn Fs, ws: &Path, settle: &Settle, keys: &[String], changes: &[(&str, Option<Vec<u8>>)]) -> Result<(), Failed> {
    clear_tmps(fs, ws).map_err(Failed::Before)?;
    let mut files = Vec::new();
    for (rel, after) in changes {
        // An "after" recovery could not read back would be "other" forever: refused before anything is written, as a "before" is.
        if after.as_ref().is_some_and(|b| b.len() as u64 > MAX_TARGET) {
            return Err(Failed::Before(format!("{rel} would be larger than {MAX_TARGET} bytes")));
        }
        if !TARGETS.contains(rel) {
            return Err(Failed::Before(format!("`{rel}` is not one of the files the app writes")));
        }
        let before = read_target(&ws.join(rel)).map_err(Failed::Before)?;
        if before == *after {
            continue;
        }
        files.push(Entry { path: rel.to_string(), before: before.as_deref().map(hex), after: after.as_deref().map(b3) });
    }
    if files.is_empty() {
        fs.note("reply applied");
        return Ok(());
    }
    let id = b3(format!("{:?}{}{:?}", std::time::SystemTime::now(), std::process::id(), keys).as_bytes())[..16].to_string();
    let j = Journal { version: 1, id, keys: keys.to_vec(), files, intent: None };
    // 1. The journal, durably, before any data.
    match publish(fs, ws, JOURNAL_TMP, COMMIT_JOURNAL, &j.bytes()) {
        Ok(()) => {}
        Err((false, why)) => {
            fs.note("reply refused");
            return Err(Failed::Before(why));
        }
        Err((true, why)) => {
            let out = undo(fs, ws, settle, &j, why, false);
            fs.note("reply refused");
            return Err(out);
        }
    }
    // 2. The data, file by file.
    for (rel, after) in changes {
        if !j.files.iter().any(|e| e.path == *rel) {
            continue;
        }
        if let Err(why) = put(fs, ws, rel, after.as_deref()) {
            let out = undo(fs, ws, settle, &j, why, true);
            fs.note(if out == Failed::Indeterminate { "reply indeterminate" } else { "reply refused" });
            return Err(out);
        }
    }
    // 3. The commit point: the journal removed, and `local/` fsynced.
    if let Err(e) = fs.unlink(&ws.join(COMMIT_JOURNAL)) {
        let out = undo(fs, ws, settle, &j, format!("removing the commit journal: {e}"), true);
        fs.note(if out == Failed::Indeterminate { "reply indeterminate" } else { "reply refused" });
        return Err(out);
    }
    for _ in 0..COMMIT_FSYNC_TRIES {
        if fs.fsync_dir(&local(ws)).is_ok() && !present(&ws.join(COMMIT_JOURNAL)) && all_after(ws, &j) {
            fs.note("reply applied");
            return Ok(());
        }
    }
    // 3.2. The record again, with the rollback intent, before any restore; then the rollback.
    match publish(fs, ws, JOURNAL_TMP, COMMIT_JOURNAL, &j.marked().bytes()) {
        Ok(()) => {
            let out = match rollback(fs, ws, settle, &j, true) {
                Rolled::Done | Rolled::Unsynced => Failed::CommitFailed("the change could not be made durable, so it was undone".into()),
                Rolled::RestoreFailed(r) => Failed::RollbackFailed(format!("the change could not be made durable, and undoing it failed ({r})")),
                Rolled::IntentFailed(_) => {
                    settle.raise(fs, Phase::RollbackUnsynced, &j);
                    fs.note("reply indeterminate");
                    return Err(Failed::Indeterminate);
                }
            };
            fs.note("reply refused");
            Err(out)
        }
        // 3.3. Indeterminate: the fence first, then the reply. A record whose rename happened is visible; the retry handles both.
        Err(_) => {
            settle.raise(fs, Phase::CommitUnsynced, &j);
            fs.note("reply indeterminate");
            Err(Failed::Indeterminate)
        }
    }
}

fn keys_text(keys: &[String]) -> String {
    if keys.is_empty() {
        "config.toml".into()
    } else {
        keys.join(", ")
    }
}

fn resolved(id: &str, outcome: &'static str, keys: &[String]) -> Outcome {
    let k = keys_text(keys);
    let notice = match outcome {
        "applied" => format!("the change to {k} is in effect"),
        "not_applied" => format!("the change to {k} was not applied"),
        _ => format!("the files were kept as they are; the interrupted change to {k} was discarded"),
    };
    Outcome { id: id.to_string(), event: "ratify.resolved", outcome, keys: keys.to_vec(), notice }
}

fn recovered(id: &str, keys: &[String]) -> Outcome {
    Outcome { id: id.to_string(), event: "ratify.recovered", outcome: "not_applied", keys: keys.to_vec(), notice: format!("the change to {} was interrupted and not applied", keys_text(keys)) }
}

/// The 5 s retry (§20.5, "the retry"). The caller holds the writer locks. It reads the state first, then acts; it emits each outcome once
/// ([`Settle::take_outcomes`]) and lifts the fence only when the outcome is verified and durable.
pub fn settle_once(fs: &dyn Fs, ws: &Path, settle: &Settle) {
    if present(&ws.join(KEEP_RECORD)) {
        keep_retry(fs, ws, settle);
        return;
    }
    let Some((phase, j)) = settle.held() else { return };
    let jpath = ws.join(COMMIT_JOURNAL);
    match phase {
        Phase::KeepCurrentFinalUnlink => {
            if fs.fsync_dir(&local(ws)).is_ok() {
                settle.lift();
                settle.emit(ws, resolved(&j.id, "kept", &j.keys));
            }
        }
        Phase::CommitUnsynced | Phase::RollbackUnsynced if present(&jpath) => {
            // A journal is visible: make it durable, then roll back. Never `applied` while a journal is visible. A target another
            // writer changed meanwhile (one that did not see the fence held in memory) is never overwritten: the case is `RatifyJournal`'s.
            if fs.fsync_file(&jpath).and_then(|()| fs.fsync_dir(&local(ws))).is_err() {
                return;
            }
            if states(ws, &j).iter().any(|(b, a)| !b && !a) {
                settle.lift();
                return;
            }
            match rollback(fs, ws, settle, &j, true) {
                Rolled::Done if all_before(ws, &j) && !present(&jpath) => {
                    settle.lift();
                    settle.emit(ws, resolved(&j.id, "not_applied", &j.keys));
                }
                // Not yet durable, or the intent not yet recorded: the phase stays, and the next attempt tries again.
                Rolled::Done | Rolled::Unsynced | Rolled::IntentFailed(_) => {}
                // The journal stays: start-up recovery or `RatifyJournal` settles it. The fence on disk holds.
                Rolled::RestoreFailed(_) => settle.lift(),
            }
        }
        Phase::CommitUnsynced | Phase::RollbackUnsynced => {
            let s = states(ws, &j);
            let want_after = phase == Phase::CommitUnsynced;
            // Settled by another process meanwhile (start-up recovery in `delphi doctor --fix`, red-team #1297 P1-3): no journal, no keep
            // record, every target on the side it chose, the opposite of this phase's. That process emitted the outcome (stored in
            // `local/ratify.outcomes.json`); this one lifts its fence, and publishes nothing again.
            if !s.is_empty() && s.iter().all(|(b, a)| if want_after { *b && !*a } else { *a && !*b }) {
                settle.lift();
                return;
            }
            let matches = s.iter().all(|(b, a)| if want_after { *a } else { *b });
            if s.iter().any(|(b, a)| !b && !a) || !matches {
                // "Other" (a later writer), or a mix: nothing is restored. The record is published again so the case is
                // `RatifyJournal`'s (start-up recovery's "matches neither" path, or a rollback on the next attempt for a mix).
                if publish(fs, ws, JOURNAL_TMP, COMMIT_JOURNAL, &j.marked().bytes()).is_ok() && s.iter().any(|(b, a)| !b && !a) {
                    settle.lift();
                }
                return;
            }
            if fs.fsync_dir(&local(ws)).is_err() {
                if want_after {
                    let _ = publish(fs, ws, JOURNAL_TMP, COMMIT_JOURNAL, &j.marked().bytes());
                }
                return;
            }
            let settled = !present(&jpath) && if want_after { all_after(ws, &j) } else { all_before(ws, &j) };
            if settled {
                settle.lift();
                settle.emit(ws, resolved(&j.id, if want_after { "applied" } else { "not_applied" }, &j.keys));
            }
        }
    }
}

/// The `keep_current_unsynced` retry (§20.5): it never restores a file.
fn keep_retry(fs: &dyn Fs, ws: &Path, settle: &Settle) {
    let Ok(bytes) = read_capped(&ws.join(KEEP_RECORD)) else { return };
    let Ok(rec) = serde_json::from_slice::<KeepRecord>(&bytes) else { return };
    let jpath = ws.join(COMMIT_JOURNAL);
    if present(&jpath) {
        // Only after a power loss brought it back: removed when the binding holds, else `RatifyJournal` asks again.
        let Ok(jb) = read_capped(&jpath) else { return };
        let names: Vec<String> = rec.targets.iter().map(|t| t.path.clone()).collect();
        if b3(&jb) != rec.journal_blake3 || identities(ws, &names) != rec.targets {
            return;
        }
        // The choice durable before the journal goes (red-team #1297 P1-4): a record whose publication was never confirmed is made so
        // first, so the journal is never removed on a choice a power loss could still take back.
        let keep = ws.join(KEEP_RECORD);
        if fs.fsync_file(&keep).and_then(|()| fs.fsync_dir(&local(ws))).is_err() {
            return;
        }
        if fs.unlink(&jpath).is_err() {
            return;
        }
    }
    if fs.fsync_dir(&local(ws)).is_err() {
        return;
    }
    match fs.unlink(&ws.join(KEEP_RECORD)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return,
        _ => {}
    }
    let id = if rec.id.is_empty() { rec.journal_blake3[..rec.journal_blake3.len().min(16)].to_string() } else { rec.id.clone() };
    let j = Journal { version: 1, id: id.clone(), keys: rec.keys.clone(), files: Vec::new(), intent: None };
    if fs.fsync_dir(&local(ws)).is_err() {
        settle.raise(fs, Phase::KeepCurrentFinalUnlink, &j);
        return;
    }
    settle.lift();
    settle.emit(ws, resolved(&id, "kept", &rec.keys));
}

/// Start-up recovery (§20.5, "at start"), under the writer locks and before any configuration is read. `Err` only when a leftover
/// temporary file cannot be removed; a journal that cannot be settled here is kept, and with it the fence and the doctor problem.
pub fn recover_at_start(fs: &dyn Fs, ws: &Path, settle: &Settle) -> Result<(), String> {
    clear_tmps(fs, ws)?;
    // A data write's temporary file a killed writer left (`durable::replace`'s `.<name>-<pid>-<n>.tmp`): published nothing.
    for rel in TARGETS {
        let p = ws.join(rel);
        let (Some(dir), Some(name)) = (p.parent(), p.file_name().map(|n| n.to_string_lossy().into_owned())) else { continue };
        let left: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|q| q.file_name().is_some_and(|f| f.to_string_lossy().starts_with(&format!(".{name}-")) && f.to_string_lossy().ends_with(".tmp"))).collect();
        for q in &left {
            fs.unlink(q).map_err(|e| format!("removing {}: {e}", q.display()))?;
        }
        if !left.is_empty() {
            fs.fsync_dir(dir).map_err(|e| format!("fsyncing {}: {e}", dir.display()))?;
        }
    }
    if present(&ws.join(KEEP_RECORD)) {
        keep_retry(fs, ws, settle);
    }
    let Ok(Some((j, _))) = Journal::read(ws) else { return Ok(()) };
    if present(&ws.join(KEEP_RECORD)) {
        // The keep record's binding failed: `RatifyJournal` asks again; nothing here acts on the journal.
        return Ok(());
    }
    let s = states(ws, &j);
    // A journal with the rollback intent is rolled back even when every target is "after" (red-team #1297 P1-2): an undo had begun, and
    // its reply did not say applied.
    if s.iter().all(|(_, a)| *a) && !j.rolling_back() {
        match fs.unlink(&ws.join(COMMIT_JOURNAL)).and_then(|()| fs.fsync_dir(&local(ws))) {
            Ok(()) => settle.emit(ws, resolved(&j.id, "applied", &j.keys)),
            Err(_) => settle.raise(fs, Phase::CommitUnsynced, &j),
        }
    } else if s.iter().all(|(b, a)| *b || *a) {
        match rollback(fs, ws, settle, &j, true) {
            Rolled::Done => settle.emit(ws, recovered(&j.id, &j.keys)),
            // Restored: the notice now; `rollback_unsynced` makes the removal durable and resolves `not_applied` later.
            Rolled::Unsynced => settle.emit(ws, recovered(&j.id, &j.keys)),
            Rolled::RestoreFailed(_) => {}
            // Nothing restored and the journal still visible: the retry (this daemon's, or the remedy's) rolls back.
            Rolled::IntentFailed(_) => settle.raise(fs, Phase::RollbackUnsynced, &j),
        }
    }
    // Any file matching neither: kept for `RatifyJournal`.
    Ok(())
}

fn identities(ws: &Path, paths: &[String]) -> Vec<Identity> {
    paths
        .iter()
        .map(|rel| {
            let p = ws.join(rel);
            let id = match (std::fs::symlink_metadata(&p), read_target(&p)) {
                (Ok(m), Ok(Some(b))) => Some((m.dev(), m.ino(), i128::from(m.ctime()) * 1_000_000_000 + i128::from(m.ctime_nsec()), m.size(), b3(&b))),
                (Ok(m), _) => Some((m.dev(), m.ino(), i128::from(m.ctime()) * 1_000_000_000 + i128::from(m.ctime_nsec()), m.size(), String::new())),
                (Err(_), _) => None,
            };
            Identity { path: rel.clone(), id }
        })
        .collect()
}

/// What `RatifyJournal` shows: each target's state, and the digest the operator's choice is bound to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub keys: Vec<String>,
    pub targets: Vec<(String, State)>,
    pub digest: String,
    journal_blake3: String,
    ids: Vec<Identity>,
}

/// The kept journal as `delphi doctor` lists it, or `None` when there is none. `Err` when it cannot be read or parsed: it is kept, and
/// only a person can move it aside.
pub fn inspect(ws: &Path) -> Result<Option<Shown>, String> {
    let Some((j, jb3)) = Journal::read(ws)? else { return Ok(None) };
    let names: Vec<String> = j.files.iter().map(|e| e.path.clone()).collect();
    let ids = identities(ws, &names);
    let targets: Vec<(String, State)> = j
        .files
        .iter()
        .zip(states(ws, &j))
        .map(|(e, (b, a))| (e.path.clone(), if a { State::After } else if b { State::Before } else { State::Other }))
        .collect();
    let mut h = blake3::Hasher::new();
    h.update(jb3.as_bytes());
    for (i, (p, s)) in ids.iter().zip(&targets) {
        h.update(serde_json::to_string(i).unwrap_or_default().as_bytes());
        h.update(p.as_bytes());
        h.update(s.name().as_bytes());
    }
    Ok(Some(Shown { keys: j.keys, targets, digest: h.finalize().to_hex().to_string(), journal_blake3: jb3, ids }))
}

/// Should `delphi doctor --fix` leave this journal to a running daemon (red-team #1297 P1-3)? Only a journal without the rollback intent
/// whose targets are each "after" is decided differently by the two: start-up recovery calls it applied, while a daemon holding it as an
/// unsettled phase rolls it back (its undo could not record the intent). With a daemon running, the daemon decides. Every other journal
/// is decided the same way by both.
pub fn defer_to_daemon(ws: &Path) -> bool {
    match Journal::read(ws) {
        Ok(Some((j, _))) => !j.rolling_back() && all_after(ws, &j),
        _ => false,
    }
}

/// The doctor problem, when there is one: a commit journal or a keep record on disk, or a journal that cannot be read.
pub fn doctor_problem(ws: &Path) -> Option<(String, String)> {
    if present(&ws.join(KEEP_RECORD)) && !present(&ws.join(COMMIT_JOURNAL)) {
        return Some((KEEP_RECORD.into(), "an app change to config.toml was kept as it is by `delphi doctor --fix`; Delphi is finishing it, and app writes are refused until it has".into()));
    }
    match inspect(ws) {
        Ok(None) => None,
        Ok(Some(s)) if !s.targets.iter().any(|(_, st)| *st == State::Other) => Some((COMMIT_JOURNAL.into(), format!("an app change to {} did not finish; Delphi settles it at its next start, or `delphi doctor --fix` settles it now; app writes are refused until then", keys_text(&s.keys)))),
        Ok(Some(s)) => Some((COMMIT_JOURNAL.into(), format!("an app change to {} did not finish and was kept for you to settle ({}); app writes are refused until `delphi doctor --fix` settles it", keys_text(&s.keys), s.targets.iter().map(|(p, st)| format!("{p}: {}", st.name())).collect::<Vec<_>>().join(", ")))),
        Err(e) => Some((COMMIT_JOURNAL.into(), format!("an app change to config.toml did not finish, and its journal cannot be read ({e}); app writes are refused until it is moved aside by hand"))),
    }
}

/// The operator's choice in `RatifyJournal`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Keep the current files and discard the journal (the default).
    Keep,
    /// Restore "before" from the journal.
    Restore,
}

/// What [`resolve`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved {
    /// The journal was gone: nothing was done.
    AlreadySettled,
    /// What was shown no longer holds: nothing was done; these are the new states, to ask again.
    Changed(Shown),
    /// Kept; the journal and the keep record are removed durably.
    Kept,
    /// Kept; the removal is not yet durable, and Delphi finishes it ("kept; Delphi is finishing it").
    KeptFinishing,
    /// The keep record could not be made durable: the journal stays, nothing changed ("not yet durable; nothing was changed").
    NotDurable,
    /// The keep record could not be made durable, and withdrawing it could not be either (red-team #1297 P1-4): the journal stays, but
    /// the record may still be on disk, and Delphi may yet finish the choice ("may still take effect").
    KeepMayFinish,
    /// Every file is "before", and the journal removed durably.
    Restored,
    /// Every file is "before", but the journal's removal is not yet durable (`rollback_unsynced`).
    RestoredUnsynced,
    /// A restore failed: the journal stays.
    RestoreFailed(String),
}

/// Act on the operator's choice (`RatifyJournal`, OD-A9-12), bound to `digest` from [`inspect`]. The caller holds the writer locks.
pub fn resolve(fs: &dyn Fs, ws: &Path, settle: &Settle, digest: &str, choice: Choice) -> Result<Resolved, String> {
    let Some(now) = inspect(ws)? else { return Ok(Resolved::AlreadySettled) };
    if now.digest != digest {
        return Ok(Resolved::Changed(now));
    }
    // Keeping is for files that match neither side (§20.5). A journal whose files are each "before" or "after" is recovery's to settle:
    // keeping it would bless a half-written change.
    if choice == Choice::Keep && !now.targets.iter().any(|(_, s)| *s == State::Other) {
        return Err("every file is its \"before\" or its \"after\": recovery settles this journal, not a choice; nothing was changed".into());
    }
    let (j, _) = Journal::read(ws)?.ok_or("the commit journal went away")?;
    // A keep record whose binding no longer held is the earlier choice: it is withdrawn, durably, before this one acts.
    let keep = ws.join(KEEP_RECORD);
    if present(&keep) {
        fs.unlink(&keep).and_then(|()| fs.fsync_dir(&local(ws))).map_err(|e| format!("withdrawing the earlier choice ({}): {e}; nothing else was changed", keep.display()))?;
    }
    match choice {
        Choice::Restore => Ok(match rollback(fs, ws, settle, &j, true) {
            Rolled::Done => Resolved::Restored,
            Rolled::Unsynced => Resolved::RestoredUnsynced,
            Rolled::RestoreFailed(e) | Rolled::IntentFailed(e) => Resolved::RestoreFailed(e),
        }),
        Choice::Keep => {
            clear_tmps(fs, ws)?;
            let rec = KeepRecord { version: 1, id: j.id.clone(), journal_blake3: now.journal_blake3.clone(), keys: now.keys.clone(), targets: now.ids.clone() };
            // 1. The choice, durably; on any failure nothing else is done.
            if let Err((visible, _)) = publish(fs, ws, KEEP_TMP, KEEP_RECORD, &serde_json::to_vec_pretty(&rec).expect("a keep record serializes")) {
                // A record that is visible but not durable is withdrawn again, durably, so nothing acts on a choice that was not recorded.
                // A withdrawal that is not known to be durable is not "nothing changed" (red-team #1297 P1-4): the daemon may still act
                // on the record.
                if visible && fs.unlink(&keep).and_then(|()| fs.fsync_dir(&local(ws))).is_err() {
                    return Ok(Resolved::KeepMayFinish);
                }
                return Ok(Resolved::NotDurable);
            }
            // 2. The journal's removal. From here a failure leaves the keep record, which the daemon finishes.
            if fs.unlink(&ws.join(COMMIT_JOURNAL)).and_then(|()| fs.fsync_dir(&local(ws))).is_err() {
                return Ok(Resolved::KeptFinishing);
            }
            // 3. The keep record's removal.
            if fs.unlink(&ws.join(KEEP_RECORD)).is_err() {
                return Ok(Resolved::KeptFinishing);
            }
            if fs.fsync_dir(&local(ws)).is_err() {
                settle.raise(fs, Phase::KeepCurrentFinalUnlink, &Journal { version: 1, id: j.id.clone(), keys: now.keys, files: Vec::new(), intent: None });
                return Ok(Resolved::KeptFinishing);
            }
            settle.emit(ws, resolved(&j.id, "kept", &now.keys));
            Ok(Resolved::Kept)
        }
    }
}

#[cfg(test)]
pub(crate) mod shim;

#[cfg(test)]
mod tests;
