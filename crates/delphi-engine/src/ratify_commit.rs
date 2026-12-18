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
    /// The decision, once one is taken (red-team #1297 P1-2, round 3 P1-A): `rollback` before the first restore, `forward` before the
    /// journal is removed on a change recovery completes. Published again with it, durably, before acting on it, so whoever finds the
    /// journal next (start-up recovery, `delphi doctor --fix`, the daemon's retry) takes the same decision ([`decide`]). Absent while the
    /// commit is in flight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intent: Option<String>,
}

/// [`Journal::intent`]: an undo was decided.
const ROLLBACK: &str = "rollback";
/// [`Journal::intent`]: completing the change was decided.
const FORWARD: &str = "forward";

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

/// The one writer's settlement store (red-team #1297 P2-1; §20.17.3 and §20.17.4, with #1298 round 2 item 5): mode 0600, daemon-only,
/// never served. It holds the outcomes not yet appended as events (the outbox), a minimal terminal receipt for each journal settled (kept
/// for the last [`RECEIPTS_KEPT`]), the binding of an app request left `running` to the journal it waits on, and the conflicts (a second,
/// different outcome offered for one journal). Written under the writer locks, through the one writer's filesystem, by the daemon and by
/// `delphi doctor --fix`.
pub use registry_lock::{BINDINGS, OUTCOMES};

/// Among the receipts eligible to be pruned ([`prune`]), at least this many newest are kept, and every one this young (#1298 round 3
/// item 5, OD-A9-14's working answer): whichever keeps more.
#[cfg(not(test))]
const RECEIPTS_KEPT: usize = 1000;
#[cfg(test)]
const RECEIPTS_KEPT: usize = 1;
#[cfg(not(test))]
const RECEIPTS_AGE: u64 = 30 * 24 * 3600;
#[cfg(test)]
const RECEIPTS_AGE: u64 = 0;

#[derive(Serialize, Deserialize, Clone)]
struct Stored {
    id: String,
    event: String,
    outcome: String,
    keys: Vec<String>,
    notice: String,
    /// A second outcome offered for a journal whose outcome was already stored or logged (§20.17.3 item 3): never appended; kept as a
    /// doctor problem ("two outcomes for one app change") until `delphi doctor --fix` clears it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    conflict: bool,
}

/// A journal's receipt (#1298 rounds 2 and 3). `decided`: the settlement chosen, stored before its cleanup; a decision, not a result: it
/// releases no fence, closes no audit row and publishes no outcome, and a journal still visible for the id supersedes it. `final`: stored
/// only once the cleanup is durable and the selected files verified under the writer locks; it alone is the terminal result.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub journal_id: String,
    pub event: String,
    pub outcome: String,
    pub keys: Vec<String>,
    /// `decided` or `final`.
    pub state: String,
    /// Each target and the blake3 it is to have once settled (`None`: absent); empty when the settlement keeps whatever is there.
    #[serde(default)]
    pub files: Vec<(String, Option<String>)>,
    /// The outcome's event is in a log (`journal_id` dedups across the workspace, not one mission).
    #[serde(default)]
    pub delivered: bool,
    /// When it was stored (unix seconds): only ever chooses among receipts eligible to be pruned.
    #[serde(default)]
    pub at: u64,
}

const DECIDED: &str = "decided";
const FINAL: &str = "final";

impl Receipt {
    pub fn is_final(&self) -> bool {
        self.state == FINAL
    }
}

fn now_unix() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Serialize, Deserialize, Default)]
struct Store {
    #[serde(default)]
    outbox: Vec<Stored>,
    #[serde(default)]
    receipts: Vec<Receipt>,
}

impl Store {
    /// The store on disk; empty when absent. `Err` when it cannot be read or parsed: nothing then writes over it (fail closed).
    fn load(ws: &Path) -> Result<Store, String> {
        let p = ws.join(OUTCOMES);
        if !present(&p) {
            return Ok(Store::default());
        }
        let bytes = read_capped(&p).map_err(|e| format!("reading {}: {e}", p.display()))?;
        serde_json::from_slice(&bytes).map_err(|e| format!("{} cannot be parsed: {e}", p.display()))
    }

    /// Written as the commit is (§20.17.3 item 2): through `fs`, a temporary file, fsync, rename, fsync `local/`.
    fn save(&self, fs: &dyn Fs, ws: &Path) -> Result<(), String> {
        let p = ws.join(OUTCOMES);
        if self.outbox.is_empty() && self.receipts.is_empty() {
            return durable::remove(fs, &p).map_err(|e| e.to_string());
        }
        let bytes = serde_json::to_vec_pretty(self).expect("the store serializes");
        durable::replace(fs, &p, &bytes, 0o600).map_err(|e| e.to_string())
    }

    fn receipt(&self, id: &str) -> Option<&Receipt> {
        self.receipts.iter().find(|r| r.journal_id == id)
    }
}

impl Outcome {
    fn stored(&self) -> Stored {
        Stored { id: self.id.clone(), event: self.event.into(), outcome: self.outcome.into(), keys: self.keys.clone(), notice: self.notice.clone(), conflict: false }
    }

    fn receipt(&self, state: &str, files: Vec<(String, Option<String>)>) -> Receipt {
        Receipt { journal_id: self.id.clone(), event: self.event.into(), outcome: self.outcome.into(), keys: self.keys.clone(), state: state.into(), files, delivered: false, at: now_unix() }
    }

    fn of_receipt(r: &Receipt) -> Option<Outcome> {
        let event = ["ratify.resolved", "ratify.recovered"].into_iter().find(|e| *e == r.event)?;
        let outcome = ["applied", "not_applied", "kept"].into_iter().find(|o| *o == r.outcome)?;
        Some(match (event, outcome) {
            ("ratify.recovered", _) => recovered(&r.journal_id, &r.keys),
            (_, o) => resolved(&r.journal_id, o, &r.keys),
        })
    }

    fn of_stored(s: Stored) -> Option<Outcome> {
        let event = ["ratify.resolved", "ratify.recovered"].into_iter().find(|e| *e == s.event)?;
        let outcome = ["applied", "not_applied", "kept"].into_iter().find(|o| *o == s.outcome)?;
        Some(Outcome { id: s.id, event, outcome, keys: s.keys, notice: s.notice })
    }

    /// The same journal: one journal has one terminal outcome (§20.17.3), whichever event first named it.
    pub fn same(&self, other: &Outcome) -> bool {
        self.id == other.id
    }

    /// The same terminal outcome: the same event and result. A second outcome for one journal that does not agree with the first is a
    /// conflict ([`note_conflict`]).
    pub fn agrees(&self, event: &str, outcome: &str) -> bool {
        self.event == event && self.outcome == outcome
    }
}

/// The outcomes the store holds to be appended; none when it is absent or cannot be read. A conflict is never among them.
pub fn stored_outcomes(ws: &Path) -> Vec<Outcome> {
    Store::load(ws).unwrap_or_default().outbox.into_iter().filter(|s| !s.conflict).filter_map(Outcome::of_stored).collect()
}

/// The conflicts the store holds: `(journal_id, the outcome dropped)`.
pub fn outcome_conflicts(ws: &Path) -> Vec<(String, String)> {
    Store::load(ws).unwrap_or_default().outbox.into_iter().filter(|s| s.conflict).map(|s| (s.id, format!("{} {}", s.event, s.outcome))).collect()
}

/// The receipt for journal `id`, if the store holds one (`decided` or `final`).
pub fn receipt(ws: &Path, id: &str) -> Option<Receipt> {
    Store::load(ws).ok()?.receipt(id).cloned()
}

/// Is journal `id`'s delivery durably accounted for: its final receipt says its event is in a log?
pub fn delivered(ws: &Path, id: &str) -> bool {
    receipt(ws, id).is_some_and(|r| r.is_final() && r.delivered)
}

/// The outcomes whose events are in the log: their outbox entries removed and their receipts marked delivered, in one store write
/// (durable accounting for delivery); a conflict and a binding stay. Then [`prune`]. The caller holds the writer locks.
pub fn forget_outcomes(fs: &dyn Fs, ws: &Path, done: &[Outcome], settle: &Settle) -> Result<(), String> {
    if !present(&ws.join(OUTCOMES)) {
        return Ok(());
    }
    let mut st = Store::load(ws)?;
    st.outbox.retain(|s| s.conflict || !done.iter().any(|d| d.id == s.id));
    for r in st.receipts.iter_mut().filter(|r| r.is_final() && done.iter().any(|d| d.id == r.journal_id)) {
        r.delivered = true;
    }
    // A binding that cannot be read keeps every receipt (fail closed).
    if let Ok(bound) = Bound::load(ws) {
        prune(&mut st, settle, now_unix(), &bound);
    }
    st.save(fs, ws)
}

/// Drop receipts only past the safety floor (#1298 round 3 item 5): final (cleanup durable), delivered, with no binding left and none that
/// can still arrive (no indeterminate reply of this daemon still to bind, [`Settle::binding_pending`]), no outbox entry and no phase for the
/// id. Among those, the newest [`RECEIPTS_KEPT`] and every one younger than [`RECEIPTS_AGE`] stay. Only the daemon prunes: another process
/// cannot know what the daemon may still bind.
// The test build's age floor is 0 (`<=` then means "this second"); clippy reads that as an extreme comparison.
#[allow(clippy::absurd_extreme_comparisons)]
fn prune(st: &mut Store, settle: &Settle, now: u64, bound: &[Bound]) {
    let held = settle.held().map(|(_, j)| j.id);
    let eligible = |r: &Receipt| {
        r.is_final()
            && r.delivered
            && !bound.iter().any(|b| b.journal_id == r.journal_id)
            && !st.outbox.iter().any(|o| o.id == r.journal_id)
            && held.as_deref() != Some(r.journal_id.as_str())
            && !settle.binding_pending(&r.journal_id)
    };
    let mut ages: Vec<(u64, String)> = st.receipts.iter().filter(|r| eligible(r)).map(|r| (r.at, r.journal_id.clone())).collect();
    ages.sort_by_key(|a| std::cmp::Reverse(a.0));
    let young = ages.iter().filter(|(at, _)| now.saturating_sub(*at) <= RECEIPTS_AGE).count();
    let keep = young.max(RECEIPTS_KEPT);
    let drop: Vec<String> = ages.into_iter().skip(keep).map(|(_, id)| id).collect();
    st.receipts.retain(|r| !drop.contains(&r.journal_id));
}

/// Resume what a `decided` receipt left (#1298 round 3 items 1-2): with no journal for its id on disk, the cleanup is made durable (an
/// fsync of `local/`), the files it selected verified, and only then is it made final with its outbox entry. A final receipt whose
/// delivery is not accounted for and has no outbox entry gets one again. A decided receipt whose journal is visible waits: the journal is
/// settled first and supersedes it. The caller holds the writer locks.
pub fn resume_receipts(fs: &dyn Fs, ws: &Path, settle: &Settle) {
    let Ok(st) = Store::load(ws) else { return };
    // A journal on disk that cannot be read may name any of these: nothing is settled from the store until it is (fail closed).
    let Ok(visible) = Journal::read(ws).map(|j| j.map(|(j, _)| j.id)) else { return };
    let held = settle.held().map(|(_, j)| j.id);
    for r in st.receipts {
        if visible.as_deref() == Some(r.journal_id.as_str()) || held.as_deref() == Some(r.journal_id.as_str()) {
            continue;
        }
        let Some(o) = Outcome::of_receipt(&r) else { continue };
        if !r.is_final() {
            if fs.fsync_dir(&local(ws)).is_err() || !verified(ws, &r.files) {
                continue;
            }
            settle.finish(fs, ws, o, r.files.clone());
        } else if !r.delivered && !stored_outcomes(ws).iter().any(|x| x.id == r.journal_id) {
            settle.store(fs, ws, o, FINAL, r.files.clone());
        }
    }
}

/// Every selected file has the blake3 it is to have (`None`: absent).
fn verified(ws: &Path, files: &[(String, Option<String>)]) -> bool {
    files.iter().all(|(p, want)| {
        let now = match std::fs::read(ws.join(p)) {
            Ok(b) => Some(b3(&b)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            Err(_) => return false,
        };
        now == *want
    })
}

/// The decided receipts the store holds that cannot yet be finalized: a problem for `delphi doctor` once no settler can finish them.
pub fn decided_receipts(ws: &Path) -> Vec<Receipt> {
    Store::load(ws).map(|st| st.receipts.into_iter().filter(|r| !r.is_final()).collect()).unwrap_or_default()
}

/// A second, different outcome offered for a journal whose outcome is already stored or logged (§20.17.3 item 3): dropped, and kept as a
/// doctor problem. The caller holds the writer locks.
pub fn note_conflict(fs: &dyn Fs, ws: &Path, o: &Outcome) {
    let Ok(mut st) = Store::load(ws) else { return };
    if st.outbox.iter().any(|s| s.conflict && s.id == o.id && s.event == o.event && s.outcome == o.outcome) {
        return;
    }
    st.outbox.push(Stored { conflict: true, ..o.stored() });
    if let Err(e) = st.save(fs, ws) {
        delphi_core::elog::error("ratify", "outcome_store_failed", &e, serde_json::json!({"journal_id": o.id, "conflict": true}));
    }
}

/// `delphi doctor --fix` clears what it reported in the store: the conflicts, and a decided receipt whose files changed after its
/// cleanup (no journal left for it), recorded as settled with the files as they are. The caller holds the writer locks.
pub fn clear_conflicts(fs: &dyn Fs, ws: &Path, settle: &Settle) -> Result<(), String> {
    if !present(&ws.join(COMMIT_JOURNAL)) {
        for r in decided_receipts(ws).into_iter().filter(|r| !verified(ws, &r.files)) {
            if let Some(o) = Outcome::of_receipt(&r) {
                settle.finish(fs, ws, o, Vec::new());
            }
        }
    }
    clear_foreign(fs, ws)?;
    let mut st = Store::load(ws)?;
    let n = st.outbox.len();
    st.outbox.retain(|s| !s.conflict);
    if st.outbox.len() == n {
        return Ok(());
    }
    st.save(fs, ws)
}

/// What an apply is bound to (#1298 round 4 item 1): its request's id, the mission its record is in, and that record (`state` aside).
#[derive(Clone, Debug)]
pub struct BindTo {
    pub request: String,
    pub mission: String,
    pub record: serde_json::Value,
}

const OPEN: &str = "open";
const CLOSED: &str = "closed";
const UNBOUND: &str = "unbound";

/// A bound apply's record in [`BINDINGS`] (§20.17.4, #1298 round 4 item 1): stored before its journal is published, under the same writer
/// lock acquisition, with each target's digests before and after (a target the change leaves as it is, too: neutral only while it still
/// matches). `state` is the transaction's durable decision: `open` (none acted on) → `forward` | `rollback` (irrevocable once stored) →
/// `closed` (its final receipt stored); or `unbound` (its reply was given, so no request waits on it). Only `closed` and `unbound` stop
/// blocking ([`registry_lock::commit_pending`]).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Bound {
    pub journal_id: String,
    pub state: String,
    pub request: String,
    pub mission: String,
    pub record: serde_json::Value,
    pub keys: Vec<String>,
    /// Each target: (path, blake3 before, blake3 after); `None` is absent.
    pub files: Vec<(String, Option<String>, Option<String>)>,
    /// The request's closing record is in its mission's log.
    #[serde(default)]
    pub audited: bool,
    /// A `not_applied` settlement of an `open` binding found these targets neither "before" nor neutral: changed by another writer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub foreign: Vec<String>,
}

impl Bound {
    fn load(ws: &Path) -> Result<Vec<Bound>, String> {
        let p = ws.join(BINDINGS);
        if !present(&p) {
            return Ok(Vec::new());
        }
        let bytes = read_capped(&p).map_err(|e| format!("reading {}: {e}", p.display()))?;
        serde_json::from_slice(&bytes).map_err(|e| format!("{} cannot be parsed: {e}", p.display()))
    }

    /// Written durably through `fs` (a temporary file, fsync, rename, fsync `local/`). A record nothing more is needed from is dropped:
    /// `unbound`, or `closed` with its request's record closed (and no foreign targets left to report).
    fn save(fs: &dyn Fs, ws: &Path, all: &[Bound]) -> Result<(), String> {
        let keep: Vec<&Bound> = all.iter().filter(|b| !(b.state == UNBOUND || (b.state == CLOSED && b.audited && b.foreign.is_empty()))).collect();
        let p = ws.join(BINDINGS);
        if keep.is_empty() {
            return durable::remove(fs, &p).map_err(|e| e.to_string());
        }
        durable::replace(fs, &p, &serde_json::to_vec_pretty(&keep).expect("bindings serialize"), 0o600).map_err(|e| e.to_string())
    }

    fn of(ws: &Path, id: &str) -> Option<Bound> {
        Bound::load(ws).ok()?.into_iter().find(|b| b.journal_id == id)
    }

    fn decided(&self) -> bool {
        self.state == FORWARD || self.state == ROLLBACK
    }

    fn terminal(&self) -> bool {
        self.state == CLOSED || self.state == UNBOUND
    }

    /// Each target now against this binding: "before", "after", or "other". A target whose before and after are one digest X is
    /// neutral, and counts as both only while its live digest is X (#1298 round 4 item 4).
    fn states(&self, ws: &Path) -> Vec<(String, State)> {
        self.files
            .iter()
            .map(|(p, before, after)| {
                let now = match read_target(&ws.join(p)) {
                    Ok(b) => b.as_deref().map(b3),
                    Err(_) => return (p.clone(), State::Other),
                };
                let st = if now == *after {
                    State::After
                } else if now == *before {
                    State::Before
                } else {
                    State::Other
                };
                (p.clone(), st)
            })
            .collect()
    }

    /// Every target is `side` or neutral (before == after, and matching).
    fn all(&self, ws: &Path, side: State) -> bool {
        self.files.iter().zip(self.states(ws)).all(|((_, b, a), (_, st))| st == side || (b == a && st != State::Other))
    }

    /// The targets neither "before" nor a matching neutral.
    fn not_before(&self, ws: &Path) -> Vec<String> {
        self.files.iter().zip(self.states(ws)).filter(|((_, b, a), (_, st))| !(*st == State::Before || (b == a && *st != State::Other))).map(|(_, (p, _))| p).collect()
    }

    fn selected(&self, side: State) -> Vec<(String, Option<String>)> {
        self.files.iter().map(|(p, b, a)| (p.clone(), if side == State::After { a.clone() } else { b.clone() })).collect()
    }

    /// A neutral target that no longer matches: another writer's.
    fn neutral_changed(&self, ws: &Path) -> bool {
        self.files.iter().zip(self.states(ws)).any(|((_, b, a), (_, st))| b == a && st == State::Other)
    }
}

/// Store `b`, replacing the record for its journal. The caller holds the writer locks.
fn put_bound(fs: &dyn Fs, ws: &Path, b: Bound) -> Result<(), String> {
    let mut all = Bound::load(ws)?;
    all.retain(|x| x.journal_id != b.journal_id);
    all.push(b);
    Bound::save(fs, ws, &all)
}

/// Move journal `id`'s binding to `state`. The decision is irrevocable (#1298 round 4 item 1): `forward` and `rollback` replace only
/// `open`, and never each other; the same decision again is made durable (`local/` fsynced: one visible but not confirmed is confirmed).
/// No binding: `Ok` (an unbound commit). The caller holds the writer locks.
fn set_bound(fs: &dyn Fs, ws: &Path, id: &str, state: &str) -> Result<(), String> {
    let mut all = Bound::load(ws)?;
    let Some(b) = all.iter_mut().find(|b| b.journal_id == id) else { return Ok(()) };
    if b.state == state {
        return fs.fsync_dir(&local(ws)).map_err(|e| format!("making the binding durable: {e}"));
    }
    let allowed = match state {
        FORWARD | ROLLBACK => b.state == OPEN,
        CLOSED => !b.terminal(),
        _ => b.state != CLOSED,
    };
    if !allowed {
        return Err(format!("the change was already decided `{}`", b.state));
    }
    b.state = state.into();
    Bound::save(fs, ws, &all)
}

/// The bindings whose request's record can be closed, with their final receipt: `closed`, not yet audited.
pub fn closable(ws: &Path) -> Vec<(Bound, Receipt)> {
    let Ok(all) = Bound::load(ws) else { return Vec::new() };
    all.into_iter().filter(|b| b.state == CLOSED && !b.audited).filter_map(|b| receipt(ws, &b.journal_id).filter(Receipt::is_final).map(|r| (b, r))).collect()
}

/// The request's closing record is in its mission's log. The caller holds the writer locks.
pub fn audited(fs: &dyn Fs, ws: &Path, id: &str) -> Result<(), String> {
    let mut all = Bound::load(ws)?;
    let Some(b) = all.iter_mut().find(|b| b.journal_id == id) else { return Ok(()) };
    b.audited = true;
    Bound::save(fs, ws, &all)
}

/// Settle what a binding decided when no journal is left for it (#1298 round 4 item 1; §20.17.4 item 5). Never from file bytes alone:
/// - `open`: no decision was acted on, so `not_applied`; targets that are not "before" are reported (another writer), not settled;
/// - `forward`: `applied` only when every target verifies "after"; otherwise the operator's;
/// - `rollback`: `not_applied` only when every target verifies "before"; otherwise the operator's.
///
/// A receipt already stored decides instead: a final one closes the binding, a decided one is finished. `local/` is fsynced first, so the
/// journal's removal is durable before any result. The caller holds the writer locks.
pub fn reconcile_bound(fs: &dyn Fs, ws: &Path, settle: &Settle) {
    let Ok(all) = Bound::load(ws) else { return };
    // A journal on disk that cannot be read may name any of these: nothing is settled from the store until it is (fail closed).
    let Ok(visible) = Journal::read(ws).map(|j| j.map(|(j, _)| j.id)) else { return };
    let held = settle.held().map(|(_, j)| j.id);
    for b in all.into_iter().filter(|b| !b.terminal()) {
        if visible.as_deref() == Some(b.journal_id.as_str()) || held.as_deref() == Some(b.journal_id.as_str()) {
            continue;
        }
        settle_bound(fs, ws, settle, &b);
    }
}

/// [`reconcile_bound`] for one binding with no journal visible. `true` when it is closed.
fn settle_bound(fs: &dyn Fs, ws: &Path, settle: &Settle, b: &Bound) -> bool {
    if fs.fsync_dir(&local(ws)).is_err() {
        return false;
    }
    if let Some(r) = receipt(ws, &b.journal_id) {
        if !r.is_final() {
            if let Some(o) = Outcome::of_receipt(&r) {
                settle.finish(fs, ws, o, r.files.clone());
            }
        }
    } else {
        let (o, files, foreign) = match b.state.as_str() {
            OPEN => (resolved(&b.journal_id, "not_applied", &b.keys), Vec::new(), b.not_before(ws)),
            FORWARD if b.all(ws, State::After) => (resolved(&b.journal_id, "applied", &b.keys), b.selected(State::After), Vec::new()),
            ROLLBACK if b.all(ws, State::Before) => (resolved(&b.journal_id, "not_applied", &b.keys), b.selected(State::Before), Vec::new()),
            // The operator's (`RatifyJournal`): the binding stays, and with it the fence.
            _ => return false,
        };
        if !foreign.is_empty() {
            let mut all = Bound::load(ws).unwrap_or_default();
            if let Some(x) = all.iter_mut().find(|x| x.journal_id == b.journal_id) {
                x.foreign = foreign;
            }
            if Bound::save(fs, ws, &all).is_err() {
                return false;
            }
        }
        settle.finish(fs, ws, o, files);
    }
    final_for(ws, settle, &b.journal_id) && set_bound(fs, ws, &b.journal_id, CLOSED).is_ok()
}

/// A binding with no journal that only the operator can settle: decided, its targets not the side it decided.
fn operator_bound(ws: &Path) -> Option<Bound> {
    let visible = Journal::read(ws).ok().flatten().map(|(j, _)| j.id);
    Bound::load(ws).ok()?.into_iter().find(|b| {
        visible.as_deref() != Some(b.journal_id.as_str())
            && b.decided()
            && receipt(ws, &b.journal_id).is_none()
            && !b.all(ws, if b.state == FORWARD { State::After } else { State::Before })
    })
}

/// `delphi doctor --fix` clears what it reported: the targets another writer changed under an `open` binding.
pub fn clear_foreign(fs: &dyn Fs, ws: &Path) -> Result<(), String> {
    let mut all = Bound::load(ws)?;
    if !all.iter().any(|b| !b.foreign.is_empty()) {
        return Ok(());
    }
    for b in &mut all {
        b.foreign.clear();
    }
    Bound::save(fs, ws, &all)
}

/// The daemon's unsettled state: the phase with its undo record, and the outcomes not yet emitted. One per daemon (`Engine`).
#[derive(Default)]
pub struct Settle {
    inner: Mutex<Inner>,
    /// When the daemon's retry last ran (unix seconds), and whether one is running: one retry at a time, every 5 s.
    pub(crate) tried: std::sync::atomic::AtomicI64,
    pub(crate) running: std::sync::atomic::AtomicBool,
}

/// The files a settlement selected, by path, with each one's digest (`None`: absent).
type Selected = Vec<(String, Option<String>)>;

#[derive(Default)]
struct Inner {
    phase: Option<(Phase, Journal)>,
    outcomes: Vec<Outcome>,
    /// Every outcome this process settled, one per journal (§20.17.3 item 3).
    settled: Vec<Outcome>,
    /// Settled outcomes whose store failed, with the files they selected: reported, and stored again ([`Settle::flush`]).
    unstored: Vec<(Outcome, Selected)>,
    /// Journals named by an indeterminate reply whose request's binding has not been stored yet.
    binding_pending: std::collections::HashSet<String>,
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
        let mut inner = self.inner.lock().unwrap();
        if !inner.outcomes.iter().any(|x| x.same(&o)) {
            inner.outcomes.push(o);
        }
    }

    /// Record the settlement chosen for a journal before its cleanup (#1298 round 3 item 1): a `decided` receipt with the files it
    /// selects. `Err` when it cannot be stored (a receipt visible after a failed store is not proof of durability): the caller does not
    /// clean up. A journal's final receipt already stored is a second decision: skipped (`Ok`). The caller holds the writer locks.
    fn decide_receipt(&self, fs: &dyn Fs, ws: &Path, o: &Outcome, files: Vec<(String, Option<String>)>) -> Result<(), String> {
        let mut st = Store::load(ws)?;
        match st.receipts.iter_mut().find(|r| r.journal_id == o.id) {
            Some(r) if r.is_final() => return Ok(()),
            // An earlier decision for this journal that its visible journal superseded.
            Some(r) => *r = o.receipt(DECIDED, files),
            None => st.receipts.push(o.receipt(DECIDED, files)),
        }
        st.save(fs, ws).inspect_err(|_| fs.note("receipt unstored"))
    }

    /// A settlement's result, once its cleanup is durable (§20.5, "Settled means verified and durable"): the files it selected verified,
    /// then the receipt made `final` and the outcome put in the outbox, in one store write, then queued for the event log. One per
    /// journal: a final receipt already stored skips a second result (a different one is a conflict, [`note_conflict`]), not a pending
    /// delivery, which is resumed. A store that fails is reported, not counted as stored: the outcome waits in memory and
    /// [`Settle::flush`] stores it again; a restart resumes it from the `decided` receipt ([`resume_receipts`]). The caller holds the
    /// writer locks.
    fn finish(&self, fs: &dyn Fs, ws: &Path, o: Outcome, files: Vec<(String, Option<String>)>) {
        let earlier = {
            let inner = self.inner.lock().unwrap();
            inner.settled.iter().find(|x| x.same(&o)).map(|x| (x.event.to_string(), x.outcome.to_string()))
        }
        .or_else(|| Store::load(ws).ok().and_then(|st| st.receipt(&o.id).filter(|r| r.is_final()).map(|r| (r.event.clone(), r.outcome.clone()))));
        if let Some((event, outcome)) = earlier {
            if !o.agrees(&event, &outcome) {
                note_conflict(fs, ws, &o);
            }
            return;
        }
        if !verified(ws, &files) {
            // Not the files this settlement selected: not a result. The decided receipt (if any) stays for `delphi doctor`.
            fs.note("receipt unverified");
            return;
        }
        self.inner.lock().unwrap().settled.push(o.clone());
        self.store(fs, ws, o, FINAL, files);
    }

    fn store(&self, fs: &dyn Fs, ws: &Path, o: Outcome, state: &str, files: Vec<(String, Option<String>)>) {
        let stored = Store::load(ws).and_then(|mut st| {
            match st.receipts.iter_mut().find(|r| r.journal_id == o.id) {
                Some(r) if r.is_final() => {}
                Some(r) => *r = o.receipt(state, files.clone()),
                None => st.receipts.push(o.receipt(state, files.clone())),
            }
            if !st.outbox.iter().any(|s| !s.conflict && s.id == o.id) {
                st.outbox.push(o.stored());
            }
            st.save(fs, ws)
        });
        if stored.is_ok() && state == FINAL {
            // The transaction's decision is closed once its final receipt is stored; a failure here is closed by the reconciliation.
            let _ = set_bound(fs, ws, &o.id, CLOSED);
        }
        let mut inner = self.inner.lock().unwrap();
        match stored {
            Ok(()) => {
                if !inner.outcomes.iter().any(|x| x.same(&o)) {
                    inner.outcomes.push(o);
                }
            }
            Err(e) => {
                fs.note("outcome unstored");
                delphi_core::elog::error("ratify", "outcome_store_failed", &e, serde_json::json!({"journal_id": o.id, "event": o.event}));
                if !inner.unstored.iter().any(|(x, _)| x.same(&o)) {
                    inner.unstored.push((o, files));
                }
            }
        }
    }

    /// Store again the outcomes whose store failed. The caller holds the writer locks.
    pub fn flush(&self, fs: &dyn Fs, ws: &Path) {
        let waiting = std::mem::take(&mut self.inner.lock().unwrap().unstored);
        for (o, files) in waiting {
            self.store(fs, ws, o, FINAL, files);
        }
    }

    /// The outcomes settled but not yet stored: a store that failed and has not been retried successfully.
    pub fn unstored(&self) -> Vec<Outcome> {
        self.inner.lock().unwrap().unstored.iter().map(|(o, _)| o.clone()).collect()
    }

    /// An indeterminate reply of this daemon names journal `id`: its request's `running` record is still to be written, so its receipt
    /// is not pruned and its closing record waits.
    pub fn await_binding(&self, id: &str) {
        self.inner.lock().unwrap().binding_pending.insert(id.to_string());
    }

    /// Journal `id`'s request's `running` record is written (or will never be).
    pub fn bound(&self, id: &str) {
        self.inner.lock().unwrap().binding_pending.remove(id);
    }

    /// Is journal `id`'s request's `running` record still to be written by this daemon?
    pub fn awaits_binding(&self, id: &str) -> bool {
        self.binding_pending(id)
    }

    fn binding_pending(&self, id: &str) -> bool {
        self.inner.lock().unwrap().binding_pending.contains(id)
    }


    /// The outcomes stored since the last call, in order; each is returned once.
    pub fn take_outcomes(&self) -> Vec<Outcome> {
        std::mem::take(&mut self.inner.lock().unwrap().outcomes)
    }

    /// Is there anything for the 5 s retry to do: a phase held in memory, a keep record on disk, or an outcome to store again?
    pub fn wants_retry(&self, ws: &Path) -> bool {
        self.phase().is_some() || present(&ws.join(KEEP_RECORD)) || !self.inner.lock().unwrap().unstored.is_empty() || registry_lock::commit_pending(ws).is_some()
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
        if j.version != 1 || j.files.is_empty() || j.intent.as_deref().is_some_and(|i| i != ROLLBACK && i != FORWARD) {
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
        self.with_intent(ROLLBACK)
    }

    fn with_intent(&self, intent: &str) -> Journal {
        Journal { intent: Some(intent.into()), ..self.clone() }
    }

    /// What a republication publishes: the decision already taken, else the rollback intent.
    fn republished(&self) -> Journal {
        if self.intent.is_some() {
            self.clone()
        } else {
            self.marked()
        }
    }
}

/// What a journal found on disk is settled to. One rule for every settler, under the writer locks (red-team #1297 round 3, P1-A and P1-D):
/// a recorded intent decides; with none, every target "after" goes forward and anything else rolls back; a target that matches neither
/// side (another writer's) is the operator's (`RatifyJournal`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decision {
    Forward,
    Rollback,
    Operator,
}

fn decide(ws: &Path, j: &Journal) -> Decision {
    let s = states(ws, j);
    let bound = Bound::of(ws, &j.id);
    // "Other" first, whatever the intent (#1298 round 3 item 3), a neutral target that no longer matches among them (round 4 item 4).
    if s.iter().any(|(b, a)| !b && !a) || bound.as_ref().is_some_and(|b| b.neutral_changed(ws)) {
        return Decision::Operator;
    }
    let after = s.iter().all(|(_, a)| *a);
    // The binding's decision is the durable one (it is stored first); a journal mark that disagrees with it is the operator's.
    let intent = match (bound.as_ref().filter(|b| b.decided()).map(|b| b.state.as_str()), j.intent.as_deref()) {
        (Some(b), Some(i)) if b != i => return Decision::Operator,
        (Some(b), _) => Some(b),
        (None, i) => i,
    };
    match intent {
        Some(ROLLBACK) => Decision::Rollback,
        Some(_) if after => Decision::Forward,
        Some(_) => Decision::Operator,
        None if after => Decision::Forward,
        None => Decision::Rollback,
    }
}

/// Whether the configuration files are a committed snapshot (§20.17.5 item 1), and if not, who settles them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Snapshot {
    /// No journal, no keep record, no phase held; or only a journal whose recorded intent every target already matches (its cleanup
    /// left).
    Committed,
    /// A state the one writer settles on its own (a phase, a keep record, a journal whose decision is not yet recorded or carried out):
    /// tried again.
    Settling(String),
    /// A state only the operator can settle (a target that is "other", a journal that cannot be read): `delphi doctor --fix`.
    Operator(String),
}

/// What [`Snapshot`] the files on disk are, with `settle`'s phase. The caller holds the writer locks.
pub fn snapshot(ws: &Path, settle: &Settle) -> Snapshot {
    let j = match Journal::read(ws) {
        Ok(j) => j,
        Err(e) => return Snapshot::Operator(format!("an app change to config.toml did not finish, and its journal cannot be read ({e})")),
    };
    let keep = present(&ws.join(KEEP_RECORD));
    let Some((j, _)) = j else {
        return match (settle.phase(), keep) {
            // A decided receipt is a decision whose cleanup is not yet known durable (#1298 round 3 item 1).
            (None, false) => match decided_receipts(ws).first() {
                None if Store::load(ws).is_err() || Bound::load(ws).is_err() => Snapshot::Operator("the record of app changes cannot be read; `delphi doctor` reports it".into()),
                None => match (operator_bound(ws), Bound::load(ws).unwrap_or_default().into_iter().find(|b| !b.terminal())) {
                    (Some(b), _) => Snapshot::Operator(format!("an app change to {} was decided {} but its files are not its \"{}\"; `delphi doctor --fix` keeps them as they are", keys_text(&b.keys), b.state, if b.state == FORWARD { "after" } else { "before" })),
                    (None, Some(b)) => Snapshot::Settling(format!("an app change to {} is being settled", keys_text(&b.keys))),
                    (None, None) => Snapshot::Committed,
                },
                Some(r) if verified(ws, &r.files) => Snapshot::Settling(format!("an app change to {} is being finished", keys_text(&r.keys))),
                Some(r) => Snapshot::Operator(format!("an app change to {} was settled, but its files changed before that was recorded; `delphi doctor` reports it", keys_text(&r.keys))),
            },
            (Some(p), _) => Snapshot::Settling(format!("an app change to config.toml is settling ({})", p.name())),
            (None, true) => Snapshot::Settling("a `delphi doctor --fix` choice over an app change is being finished".into()),
        };
    };
    let s = states(ws, &j);
    let named = || j.files.iter().zip(&s).map(|(e, (b, a))| format!("{}: {}", e.path, if *a { "after" } else if *b { "before" } else { "other" })).collect::<Vec<_>>().join(", ");
    if decide(ws, &j) == Decision::Operator {
        return Snapshot::Operator(format!("an app change to {} did not finish and was kept for you to settle ({})", keys_text(&j.keys), named()));
    }
    if j.intent.as_deref() == Some(FORWARD) && !s.iter().all(|(_, a)| *a) {
        return Snapshot::Operator(format!("an app change to {} was decided forward but its files are not its \"after\" ({}); `delphi doctor --fix` keeps them and discards it", keys_text(&j.keys), named()));
    }
    // One activation rule for start, reload and handover (#1298 round 3 item 4): a journal blocks until its cleanup is durable, even one
    // whose files already match its decision.
    Snapshot::Settling(format!("an app change to {} is settling ({})", keys_text(&j.keys), named()))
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

/// Each target with the blake3 it has once rolled back (`None`: absent).
fn before_files(j: &Journal) -> Vec<(String, Option<String>)> {
    j.files.iter().map(|e| (e.path.clone(), e.before_bytes().map(|b| b3(&b)))).collect()
}

/// Each target with the blake3 it has once applied.
fn after_files(j: &Journal) -> Vec<(String, Option<String>)> {
    j.files.iter().map(|e| (e.path.clone(), e.after.clone())).collect()
}

/// The outcome journal `id` settles to: the one its receipt already records, if any (an existing receipt skips a second decision, #1298
/// round 3 item 2), else `default`.
fn chosen(ws: &Path, id: &str, default: Outcome) -> Outcome {
    receipt(ws, id).and_then(|r| Outcome::of_receipt(&r)).unwrap_or(default)
}

fn all_after(ws: &Path, j: &Journal) -> bool {
    states(ws, j).iter().all(|s| s.1)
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

/// Publish the journal again over itself with `intent`, durably (red-team #1297 P1-2): a temporary file created exclusively, fsynced,
/// renamed over the journal, then `local/` fsynced. When the journal on disk already says it (an earlier attempt's, perhaps visible but
/// not durable), it is made durable instead, the file and `local/` fsynced, before anything acts on it (round 3, P1-C).
fn mark(fs: &dyn Fs, ws: &Path, j: &Journal, intent: &str) -> Result<(), String> {
    // A bound apply's decision is stored in its binding first, then in the journal, under the same lock acquisition (#1298 round 4
    // item 1). Irrevocable: a binding that decided otherwise refuses this one.
    set_bound(fs, ws, &j.id, intent)?;
    let bytes = j.with_intent(intent).bytes();
    let (tmp, fin) = (ws.join(JOURNAL_TMP), ws.join(COMMIT_JOURNAL));
    if read_capped(&fin).is_ok_and(|now| now == bytes) {
        return fs.fsync_file(&fin).and_then(|()| fs.fsync_dir(&local(ws))).map_err(|e| format!("making the recorded decision in {} durable: {e}", fin.display()));
    }
    if present(&tmp) {
        fs.unlink(&tmp).map_err(|e| format!("removing {}: {e}", tmp.display()))?;
    }
    if let Err(e) = fs.create_new(&tmp, &bytes, 0o600).and_then(|()| fs.fsync_file(&tmp)).and_then(|()| fs.rename(&tmp, &fin)) {
        let _ = fs.unlink(&tmp);
        return Err(format!("recording the decision in {}: {e}", fin.display()));
    }
    fs.fsync_dir(&local(ws)).map_err(|e| format!("fsyncing {}: {e}", local(ws).display()))
}

/// Restore each file from `j` (last written first), then remove the journal and fsync `local/` (§20.5, "on any error before the commit
/// point"). Never a file before its restore, never the journal before every file. With `marked`, the rollback intent is made durable in
/// the journal first ([`mark`]); only an undo before any data was written (every target still "before") goes without it.
///
/// `decided`: the outcome this settlement publishes. Its `decided` receipt is stored once every file is restored and before the journal's
/// removal (#1298 round 3 item 1); when it cannot be, the journal stays visible with the rollback intent (`rollback_unsynced`). The caller
/// finishes it ([`Settle::finish`]) only on [`Rolled::Done`].
fn rollback(fs: &dyn Fs, ws: &Path, settle: &Settle, j: &Journal, marked: bool, decided: Option<&Outcome>) -> Rolled {
    if marked {
        if let Err(why) = mark(fs, ws, j, ROLLBACK) {
            return Rolled::IntentFailed(why);
        }
    }
    for e in j.files.iter().rev() {
        if let Err(why) = put(fs, ws, &e.path, e.before_bytes().as_deref()) {
            return Rolled::RestoreFailed(why);
        }
    }
    if let Some(o) = decided {
        if settle.decide_receipt(fs, ws, o, before_files(j)).is_err() {
            settle.raise(fs, Phase::RollbackUnsynced, &j.marked());
            return Rolled::Unsynced;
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
    /// The change may or may not be in effect; the daemon settles it (`ratify_indeterminate`). Not a refusal. With the journal's id, which
    /// the reply carries (§20.17.4 item 2) and the terminal event names.
    Indeterminate(String),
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
    match rollback(fs, ws, settle, j, wrote, None) {
        Rolled::Done | Rolled::Unsynced => Failed::Before(why),
        Rolled::RestoreFailed(r) => Failed::RollbackFailed(format!("{why}; restoring failed too ({r})")),
        Rolled::IntentFailed(_) => {
            settle.raise(fs, Phase::RollbackUnsynced, j);
            Failed::Indeterminate(j.id.clone())
        }
    }
}

/// Commit `changes` (each target's bytes after, in [`TARGETS`] order) as one unit (§20.5). The caller holds the writer locks, checked
/// [`busy`] and the binding base under them, and computed every "after" from what it read under them. `keys` are the projected key paths.
pub fn commit(fs: &dyn Fs, ws: &Path, settle: &Settle, keys: &[String], changes: &[(&str, Option<Vec<u8>>)], bind: Option<&BindTo>) -> Result<(), Failed> {
    let id = std::cell::RefCell::new(None::<String>);
    let out = commit_inner(fs, ws, settle, keys, changes, bind, &id);
    // A reply given now (anything but indeterminate) leaves no request waiting: the binding is released (`unbound`). When that cannot be
    // stored it stays and blocks, and its reconciliation settles it from its decision (§20.17.4 item 5).
    if let (Some(jid), false) = (id.into_inner(), matches!(out, Err(Failed::Indeterminate(_)))) {
        let _ = set_bound(fs, ws, &jid, UNBOUND);
    }
    out
}

fn commit_inner(fs: &dyn Fs, ws: &Path, settle: &Settle, keys: &[String], changes: &[(&str, Option<Vec<u8>>)], bind: Option<&BindTo>, bound_id: &std::cell::RefCell<Option<String>>) -> Result<(), Failed> {
    clear_tmps(fs, ws).map_err(Failed::Before)?;
    let mut files = Vec::new();
    let mut targets = Vec::new();
    for (rel, after) in changes {
        // An "after" recovery could not read back would be "other" forever: refused before anything is written, as a "before" is.
        if after.as_ref().is_some_and(|b| b.len() as u64 > MAX_TARGET) {
            return Err(Failed::Before(format!("{rel} would be larger than {MAX_TARGET} bytes")));
        }
        if !TARGETS.contains(rel) {
            return Err(Failed::Before(format!("`{rel}` is not one of the files the app writes")));
        }
        let before = read_target(&ws.join(rel)).map_err(Failed::Before)?;
        targets.push((rel.to_string(), before.as_deref().map(b3), after.as_deref().map(b3)));
        if before == *after {
            continue;
        }
        files.push(Entry { path: rel.to_string(), before: before.as_deref().map(hex), after: after.as_deref().map(b3) });
    }
    if files.is_empty() {
        fs.note("reply applied");
        return Ok(());
    }
    // 128 bits from the operating system's random source (§20.17.3 item 1): never derived from a value of the change.
    let id = match crate::bridge::random_hex(16) {
        Ok(id) => id,
        Err(e) => {
            fs.note("reply refused");
            return Err(Failed::Before(format!("cannot make the change's id: {e}")));
        }
    };
    let j = Journal { version: 1, id, keys: keys.to_vec(), files, intent: None };
    // 0. A bound apply's binding, durably, before its journal and under the same lock acquisition (#1298 round 4 item 1): `open`.
    if let Some(b) = bind {
        let mut record = b.record.clone();
        record["ids"]["journal_id"] = serde_json::json!(j.id);
        let rec = Bound { journal_id: j.id.clone(), state: OPEN.into(), request: b.request.clone(), mission: b.mission.clone(), record, keys: keys.to_vec(), files: targets, audited: false, foreign: Vec::new() };
        if let Err(why) = put_bound(fs, ws, rec) {
            fs.note("reply refused");
            // Visible but not durable, perhaps: `open` settles as `not_applied` from no journal, which is what this is.
            *bound_id.borrow_mut() = Some(j.id.clone());
            return Err(Failed::Before(format!("binding the change: {why}")));
        }
        *bound_id.borrow_mut() = Some(j.id.clone());
    }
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
            fs.note(if matches!(out, Failed::Indeterminate(_)) { "reply indeterminate" } else { "reply refused" });
            return Err(out);
        }
    }
    // 3. The commit point. A bound apply records `forward` first, binding then journal (#1298 round 4 item 1); from then on it is
    // irrevocable, and a failure of the unlink or of its fsync retries the forward cleanup only: for a bound apply this overrides §20.5's
    // rollback after a failed first-unlink fsync (E4).
    if bind.is_some() {
        if let Err(why) = mark(fs, ws, &j, FORWARD) {
            if Bound::of(ws, &j.id).is_some_and(|b| b.state == FORWARD) {
                settle.raise(fs, Phase::CommitUnsynced, &j.with_intent(FORWARD));
                fs.note("reply indeterminate");
                return Err(Failed::Indeterminate(j.id.clone()));
            }
            let out = undo(fs, ws, settle, &j, why, true);
            fs.note(if matches!(out, Failed::Indeterminate(_)) { "reply indeterminate" } else { "reply refused" });
            return Err(out);
        }
        let jf = j.with_intent(FORWARD);
        if fs.unlink(&ws.join(COMMIT_JOURNAL)).is_ok() {
            for _ in 0..COMMIT_FSYNC_TRIES {
                if fs.fsync_dir(&local(ws)).is_ok() && !present(&ws.join(COMMIT_JOURNAL)) && all_after(ws, &j) {
                    fs.note("reply applied");
                    return Ok(());
                }
            }
        }
        settle.raise(fs, Phase::CommitUnsynced, &jf);
        fs.note("reply indeterminate");
        return Err(Failed::Indeterminate(j.id.clone()));
    }
    // 3. The commit point: the journal removed, and `local/` fsynced.
    if let Err(e) = fs.unlink(&ws.join(COMMIT_JOURNAL)) {
        let out = undo(fs, ws, settle, &j, format!("removing the commit journal: {e}"), true);
        fs.note(if matches!(out, Failed::Indeterminate(_)) { "reply indeterminate" } else { "reply refused" });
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
            let out = match rollback(fs, ws, settle, &j, true, None) {
                Rolled::Done | Rolled::Unsynced => Failed::CommitFailed("the change could not be made durable, so it was undone".into()),
                Rolled::RestoreFailed(r) => Failed::RollbackFailed(format!("the change could not be made durable, and undoing it failed ({r})")),
                Rolled::IntentFailed(_) => {
                    settle.raise(fs, Phase::RollbackUnsynced, &j);
                    fs.note("reply indeterminate");
                    return Err(Failed::Indeterminate(j.id.clone()));
                }
            };
            fs.note("reply refused");
            Err(out)
        }
        // 3.3. Indeterminate: the fence first, then the reply. A record whose rename happened is visible; the retry handles both.
        Err(_) => {
            settle.raise(fs, Phase::CommitUnsynced, &j);
            fs.note("reply indeterminate");
            Err(Failed::Indeterminate(j.id.clone()))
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

/// Complete a change whose files are each "after" (§20.17.1 item 5): the forward decision made durable in the journal first ([`mark`]),
/// then the journal removed and `local/` fsynced, then `ratify.resolved {applied}`. Any failure raises `commit_unsynced` with the journal
/// as it now stands (carrying `forward` once that is recorded): the retry finds the decision on disk, and never reverses it. `true` when
/// settled.
fn finish_forward(fs: &dyn Fs, ws: &Path, settle: &Settle, j: &Journal) -> bool {
    if mark(fs, ws, j, FORWARD).is_err() {
        settle.raise(fs, Phase::CommitUnsynced, j);
        return false;
    }
    let jf = j.with_intent(FORWARD);
    // The decision, before the cleanup (#1298 round 3 item 1); a decision is not a result.
    let o = chosen(ws, &j.id, resolved(&j.id, "applied", &j.keys));
    if settle.decide_receipt(fs, ws, &o, after_files(j)).is_err() {
        settle.raise(fs, Phase::CommitUnsynced, &jf);
        return false;
    }
    if fs.unlink(&ws.join(COMMIT_JOURNAL)).and_then(|()| fs.fsync_dir(&local(ws))).is_err() {
        settle.raise(fs, Phase::CommitUnsynced, &jf);
        return false;
    }
    // The result, once the cleanup is durable: the receipt final, the outcome stored. Only then is the fence lifted.
    settle.finish(fs, ws, o, after_files(j));
    if final_for(ws, settle, &j.id) {
        settle.lift();
        return true;
    }
    settle.raise(fs, Phase::CommitUnsynced, &jf);
    false
}

/// Is journal `id`'s receipt final: its cleanup durable and its result stored? A final receipt visible after a store that failed (its
/// rename done, its fsync not) is not: the outcome is still `settle`'s to store, and nothing is closed or lifted on it (#1298 round 3
/// item 1, round 4 item 3).
fn final_for(ws: &Path, settle: &Settle, id: &str) -> bool {
    !settle.inner.lock().unwrap().unstored.iter().any(|(o, _)| o.id == id) && receipt(ws, id).is_some_and(|r| r.is_final())
}

/// The direction a live retry settles a visible journal to (#1298 round 2 item 2, round 3 item 3): a target matching neither side first,
/// whatever the intent (the operator's); then a durable intent on disk; then this process's own pending rollback; then the table.
fn retry_decision(ws: &Path, phase: Phase, disk: &Journal) -> Decision {
    match decide(ws, disk) {
        Decision::Operator => Decision::Operator,
        d if disk.intent.is_some() => d,
        _ if phase == Phase::RollbackUnsynced => Decision::Rollback,
        d => d,
    }
}

/// The 5 s retry (§20.5, "the retry"). The caller holds the writer locks. It reads the state first, then acts; it emits each outcome once
/// ([`Settle::take_outcomes`]) and lifts the fence only when the outcome is verified and durable.
pub fn settle_once(fs: &dyn Fs, ws: &Path, settle: &Settle) {
    settle.flush(fs, ws);
    if present(&ws.join(KEEP_RECORD)) {
        keep_retry(fs, ws, settle);
        return;
    }
    let Some((phase, j)) = settle.held() else {
        resume_receipts(fs, ws, settle);
        reconcile_bound(fs, ws, settle);
        return;
    };
    let jpath = ws.join(COMMIT_JOURNAL);
    match phase {
        Phase::KeepCurrentFinalUnlink => {
            if fs.fsync_dir(&local(ws)).is_ok() {
                let o = chosen(ws, &j.id, resolved(&j.id, "kept", &j.keys));
                settle.finish(fs, ws, o, Vec::new());
                if final_for(ws, settle, &j.id) {
                    settle.lift();
                }
            }
        }
        Phase::CommitUnsynced | Phase::RollbackUnsynced if present(&jpath) => {
            // A visible journal is not a durable one (round 3, P1-C; #1298 round 2 item 1): it is made durable before anything acts on it,
            // and when that fails nothing is done. Then it is settled from the journal on disk ([`retry_decision`]): a decision recorded
            // there is kept, never reversed; a target another writer changed is never overwritten.
            if fs.fsync_file(&jpath).and_then(|()| fs.fsync_dir(&local(ws))).is_err() {
                return;
            }
            let disk = match Journal::read(ws) {
                Ok(Some((d, _))) => d,
                // Gone meanwhile: the next attempt sees no journal. Unreadable: the fence on disk holds (`RatifyJournal`).
                Ok(None) => return,
                Err(_) => return settle.lift(),
            };
            match retry_decision(ws, phase, &disk) {
                Decision::Operator => settle.lift(),
                Decision::Forward => {
                    finish_forward(fs, ws, settle, &disk);
                }
                Decision::Rollback => {
                    let o = chosen(ws, &disk.id, resolved(&disk.id, "not_applied", &disk.keys));
                    match rollback(fs, ws, settle, &disk, true, Some(&o)) {
                        Rolled::Done => {
                            settle.finish(fs, ws, o, before_files(&disk));
                            if final_for(ws, settle, &disk.id) {
                                settle.lift();
                            } else {
                                settle.raise(fs, Phase::RollbackUnsynced, &disk.marked());
                            }
                        }
                        // Not yet durable, or the intent not yet recorded: the phase stays, and the next attempt tries again.
                        Rolled::Unsynced => {}
                        Rolled::IntentFailed(_) => settle.raise(fs, Phase::RollbackUnsynced, &j),
                        // The journal stays: start-up recovery or `RatifyJournal` settles it. The fence on disk holds.
                        Rolled::RestoreFailed(_) => settle.lift(),
                    }
                }
            }
        }
        Phase::CommitUnsynced | Phase::RollbackUnsynced => {
            // No journal. A bound apply settles from its binding's decision, never from file bytes (#1298 round 4 item 1). A decided
            // binding whose targets are not its side is the operator's: the binding fences on disk, so this process's phase is lifted.
            if let Some(b) = Bound::of(ws, &j.id).filter(|b| !b.terminal() || final_for(ws, settle, &b.journal_id)) {
                if b.terminal() || settle_bound(fs, ws, settle, &b) || operator_bound(ws).is_some_and(|o| o.journal_id == j.id) {
                    settle.lift();
                }
                return;
            }
            // An unbound commit: a receipt for this journal is the only proof it was settled (#1298 round 2 item 2): a decided one is
            // finished here once its cleanup is durable and its files verified; a final one lifts the fence. Matching bytes alone
            // release nothing.
            if let Some(r) = receipt(ws, &j.id) {
                if !r.is_final() && fs.fsync_dir(&local(ws)).is_ok() {
                    if let Some(o) = Outcome::of_receipt(&r) {
                        settle.finish(fs, ws, o, r.files.clone());
                    }
                }
                if final_for(ws, settle, &j.id) {
                    settle.lift();
                }
                return;
            }
            let s = states(ws, &j);
            let want_after = phase == Phase::CommitUnsynced && j.intent.as_deref() != Some(ROLLBACK);
            let matches = !s.is_empty() && s.iter().all(|(b, a)| if want_after { *a } else { *b });
            if !matches {
                // "Other", a mix, or the opposite side with no receipt (a settlement this process cannot prove): nothing is restored or
                // discarded. A visible "other" or mix is published again for `RatifyJournal`; the opposite side keeps the fence until a
                // restart's recovery (OD-A9-13).
                if (s.iter().any(|(b, a)| !b && !a) || !s.iter().all(|(b, a)| if want_after { *b } else { *a }))
                    && publish(fs, ws, JOURNAL_TMP, COMMIT_JOURNAL, &j.republished().bytes()).is_ok()
                    && s.iter().any(|(b, a)| !b && !a)
                {
                    settle.lift();
                }
                return;
            }
            if fs.fsync_dir(&local(ws)).is_err() {
                // Published again with the decision taken: `forward` once recorded, else `rollback` (§20.17.1 items 4 and 5).
                if want_after {
                    let _ = publish(fs, ws, JOURNAL_TMP, COMMIT_JOURNAL, &j.republished().bytes());
                }
                return;
            }
            if present(&jpath) {
                return;
            }
            let (o, files) = if want_after { (resolved(&j.id, "applied", &j.keys), after_files(&j)) } else { (resolved(&j.id, "not_applied", &j.keys), before_files(&j)) };
            settle.finish(fs, ws, o, files);
            if final_for(ws, settle, &j.id) {
                settle.lift();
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
        let id = if rec.id.is_empty() { rec.journal_blake3[..rec.journal_blake3.len().min(16)].to_string() } else { rec.id.clone() };
        if settle.decide_receipt(fs, ws, &resolved(&id, "kept", &rec.keys), Vec::new()).is_err() {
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
    settle.finish(fs, ws, chosen(ws, &id, resolved(&id, "kept", &rec.keys)), Vec::new());
    if final_for(ws, settle, &id) {
        settle.lift();
    } else {
        settle.raise(fs, Phase::KeepCurrentFinalUnlink, &j);
    }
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
    settle.flush(fs, ws);
    if present(&ws.join(KEEP_RECORD)) {
        keep_retry(fs, ws, settle);
    }
    let Ok(Some((j, _))) = Journal::read(ws) else {
        // No journal: a decided receipt an earlier process left (killed after its cleanup, before its result) is finished, and a final
        // one whose delivery is not accounted for is queued again (#1298 round 3 item 2).
        resume_receipts(fs, ws, settle);
        reconcile_bound(fs, ws, settle);
        return Ok(());
    };
    if present(&ws.join(KEEP_RECORD)) {
        // The keep record's binding failed: `RatifyJournal` asks again; nothing here acts on the journal.
        return Ok(());
    }
    // The journal as found, made durable before anything acts on it (round 3, P1-C): a decision an earlier process recorded but could not
    // make durable is not lost to a power loss after this one acted on it. When that fails nothing is decided here ([`uncommitted`]).
    let jpath = ws.join(COMMIT_JOURNAL);
    if fs.fsync_file(&jpath).and_then(|()| fs.fsync_dir(&local(ws))).is_err() {
        return Ok(());
    }
    // The one rule ([`decide`]): a recorded intent is kept (a rollback even when every target is "after", red-team #1297 P1-2); with
    // none, all "after" goes forward with the decision recorded first (round 3, P1-A), so a retry never reverses it.
    match decide(ws, &j) {
        Decision::Forward => {
            finish_forward(fs, ws, settle, &j);
        }
        Decision::Rollback => {
            let o = chosen(ws, &j.id, recovered(&j.id, &j.keys));
            match rollback(fs, ws, settle, &j, true, Some(&o)) {
                Rolled::Done => {
                    settle.finish(fs, ws, o, before_files(&j));
                    if !final_for(ws, settle, &j.id) {
                        settle.raise(fs, Phase::RollbackUnsynced, &j.marked());
                    }
                }
                // Restored, the decision stored, the removal not durable: `rollback_unsynced` finishes it, with this outcome (one per
                // journal, §20.17.3 item 3), only once it is durable.
                Rolled::Unsynced => {}
                Rolled::RestoreFailed(_) => {}
                // Nothing restored and the journal still visible: the retry (this daemon's, or the remedy's) settles it.
                Rolled::IntentFailed(_) => settle.raise(fs, Phase::RollbackUnsynced, &j),
            }
        }
        // Any file matching neither: kept for `RatifyJournal`.
        Decision::Operator => {}
    }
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
    /// A binding with no journal: only keeping the files is offered.
    pub bound_only: bool,
    /// Decided forward (a `forward` journal or binding): never restored; only keeping the files is offered.
    pub forward: bool,
}

/// The kept journal as `delphi doctor` lists it, or `None` when there is none. `Err` when it cannot be read or parsed: it is kept, and
/// only a person can move it aside.
pub fn inspect(ws: &Path) -> Result<Option<Shown>, String> {
    let Some((j, jb3)) = Journal::read(ws)? else { return Ok(inspect_bound(ws)) };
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
    let forward = j.intent.as_deref() == Some(FORWARD) || Bound::of(ws, &j.id).is_some_and(|b| b.state == FORWARD);
    Ok(Some(Shown { keys: j.keys, targets, digest: h.finalize().to_hex().to_string(), journal_blake3: jb3, ids, bound_only: false, forward }))
}

/// A decided binding with no journal whose targets are not its side (#1298 round 4 item 1): shown as a journal is, bound to its record and
/// its targets' identities. Only keeping the files as they are is offered: there is no record of the bytes to restore.
fn inspect_bound(ws: &Path) -> Option<Shown> {
    let b = operator_bound(ws)?;
    let names: Vec<String> = b.files.iter().map(|(p, _, _)| p.clone()).collect();
    let ids = identities(ws, &names);
    let targets = b.states(ws);
    let rb3 = b3(&serde_json::to_vec(&b).unwrap_or_default());
    let mut h = blake3::Hasher::new();
    h.update(rb3.as_bytes());
    for (i, (p, st)) in ids.iter().zip(&targets) {
        h.update(serde_json::to_string(i).unwrap_or_default().as_bytes());
        h.update(p.as_bytes());
        h.update(st.name().as_bytes());
    }
    Some(Shown { keys: b.keys, targets, digest: h.finalize().to_hex().to_string(), journal_blake3: rb3, ids, bound_only: true, forward: b.state == FORWARD })
}

/// Keep the files as they are for an operator-only binding with no journal: verified under the writer locks against what was shown, the
/// final `kept` receipt stored, the binding closed (#1298 round 4 item 3).
fn keep_bound(fs: &dyn Fs, ws: &Path, settle: &Settle, now: &Shown) -> Result<Resolved, String> {
    let b = operator_bound(ws).ok_or("the change is settled already")?;
    if fs.fsync_dir(&local(ws)).is_err() {
        return Ok(Resolved::NotDurable);
    }
    let names: Vec<String> = b.files.iter().map(|(p, _, _)| p.clone()).collect();
    if identities(ws, &names) != now.ids {
        return Ok(Resolved::Changed(inspect(ws)?.unwrap_or_else(|| now.clone())));
    }
    settle.finish(fs, ws, resolved(&b.journal_id, "kept", &b.keys), Vec::new());
    if final_for(ws, settle, &b.journal_id) {
        Ok(Resolved::Kept)
    } else {
        Ok(Resolved::KeptFinishing)
    }
}

/// Should `delphi doctor --fix` leave this journal to a running daemon (§20.17.2 item 2)? Only a journal without an intent whose targets
/// are each "after": the one a daemon may hold as an unsettled phase this process cannot see. Every other journal is settled by the table
/// of §20.17.1 whoever settles it. The caller holds the writer locks, and decides with the same read.
pub fn defer_to_daemon(ws: &Path) -> bool {
    match Journal::read(ws) {
        Ok(Some((j, _))) => j.intent.is_none() && all_after(ws, &j),
        _ => false,
    }
}

/// The doctor problem, when there is one: a commit journal or a keep record on disk, or a journal that cannot be read.
pub fn doctor_problem(ws: &Path) -> Option<(String, String)> {
    if let Some((id, dropped)) = outcome_conflicts(ws).into_iter().next() {
        return Some((OUTCOMES.into(), format!("two outcomes for one app change ({id}): the first stands and `{dropped}` was dropped; `delphi doctor --fix` clears this")));
    }
    if let Err(e) = Store::load(ws) {
        return Some((OUTCOMES.into(), format!("the record of settled app changes cannot be read ({e}); app changes are not reported until it is moved aside by hand")));
    }
    match Bound::load(ws) {
        Err(e) => return Some((BINDINGS.into(), format!("the record binding app changes to their requests cannot be read ({e}); app writes are refused until it is moved aside by hand"))),
        Ok(all) => {
            if let Some(b) = all.iter().find(|b| !b.foreign.is_empty()) {
                return Some((BINDINGS.into(), format!("an app change to {} ({}) was not applied, and {} changed meanwhile by another writer; check them, then `delphi doctor --fix` clears this", keys_text(&b.keys), b.journal_id, b.foreign.join(", "))));
            }
        }
    }
    if let Some(b) = operator_bound(ws) {
        return Some((BINDINGS.into(), format!("an app change to {} was decided {} but its files are not its \"{}\" ({}); app writes are refused until `delphi doctor --fix` keeps the files as they are", keys_text(&b.keys), b.state, if b.state == FORWARD { "after" } else { "before" }, b.states(ws).iter().map(|(p, st)| format!("{p}: {}", st.name())).collect::<Vec<_>>().join(", "))));
    }
    if !present(&ws.join(COMMIT_JOURNAL)) {
        if let Some(r) = decided_receipts(ws).into_iter().find(|r| !verified(ws, &r.files)) {
            return Some((OUTCOMES.into(), format!("an app change to {} ({}) was settled, but its files changed before that was recorded; `delphi doctor --fix` records it as settled with the files as they are", keys_text(&r.keys), r.journal_id)));
        }
    }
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
    if now.bound_only {
        return match choice {
            Choice::Restore => Err("there is no record of the bytes to restore; keep the files as they are, or leave it; nothing was changed".into()),
            Choice::Keep => keep_bound(fs, ws, settle, &now),
        };
    }
    let (j, _) = Journal::read(ws)?.ok_or("the commit journal went away")?;
    // A choice supersedes only a decision that is not final (#1298 round 4 item 3): a final receipt stands.
    if final_for(ws, settle, &j.id) {
        return Err("this change is settled already; Delphi is removing its journal; nothing was changed".into());
    }
    // A journal whose `forward` decision is durable is never restored, and never reported applied unless its files are each "after"
    // (#1298 round 2 item 4): one whose files are not is the operator's, who can only keep the files as they are and discard it.
    let forward = now.forward;
    if forward && choice == Choice::Restore {
        return Err("this change was decided forward: it is never restored; keep the files as they are and discard the journal, or leave it; nothing was changed".into());
    }
    // Keeping is for files that match neither side (§20.5), or a forward journal that does not match "after". A journal whose files are
    // each "before" or "after" otherwise is recovery's to settle: keeping it would bless a half-written change.
    let forward_mismatch = forward && !now.targets.iter().all(|(_, s)| *s == State::After);
    if choice == Choice::Keep && !forward_mismatch && !now.targets.iter().any(|(_, s)| *s == State::Other) {
        return Err("every file is its \"before\" or its \"after\": recovery settles this journal, not a choice; nothing was changed".into());
    }
    // A keep record whose binding no longer held is the earlier choice: it is withdrawn, durably, before this one acts.
    let keep = ws.join(KEEP_RECORD);
    if present(&keep) {
        fs.unlink(&keep).and_then(|()| fs.fsync_dir(&local(ws))).map_err(|e| format!("withdrawing the earlier choice ({}): {e}; nothing else was changed", keep.display()))?;
    }
    match choice {
        Choice::Restore => {
            // The operator's restore is this journal's outcome: `not_applied`, decided before the cleanup and final after it.
            let o = chosen(ws, &j.id, resolved(&j.id, "not_applied", &j.keys));
            Ok(match rollback(fs, ws, settle, &j, true, Some(&o)) {
                Rolled::Done => {
                    settle.finish(fs, ws, o, before_files(&j));
                    if final_for(ws, settle, &j.id) {
                        Resolved::Restored
                    } else {
                        settle.raise(fs, Phase::RollbackUnsynced, &j.marked());
                        Resolved::RestoredUnsynced
                    }
                }
                Rolled::Unsynced => Resolved::RestoredUnsynced,
                Rolled::RestoreFailed(e) | Rolled::IntentFailed(e) => Resolved::RestoreFailed(e),
            })
        }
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
            // 2. The decision (#1298 round 3 item 1), then the journal's removal. From here a failure leaves the keep record, which the
            // daemon finishes.
            if settle.decide_receipt(fs, ws, &resolved(&j.id, "kept", &now.keys), Vec::new()).is_err() {
                return Ok(Resolved::KeptFinishing);
            }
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
            // The kept files verified under the writer locks before the result (#1298 round 4 item 3): as they were shown.
            let names: Vec<String> = now.ids.iter().map(|i| i.path.clone()).collect();
            if identities(ws, &names) != now.ids {
                settle.raise(fs, Phase::KeepCurrentFinalUnlink, &Journal { version: 1, id: j.id.clone(), keys: now.keys, files: Vec::new(), intent: None });
                return Ok(Resolved::KeptFinishing);
            }
            settle.finish(fs, ws, resolved(&j.id, "kept", &now.keys), Vec::new());
            if !final_for(ws, settle, &j.id) {
                settle.raise(fs, Phase::KeepCurrentFinalUnlink, &Journal { version: 1, id: j.id.clone(), keys: j.keys.clone(), files: Vec::new(), intent: None });
                return Ok(Resolved::KeptFinishing);
            }
            Ok(Resolved::Kept)
        }
    }
}

#[cfg(test)]
pub(crate) mod shim;

#[cfg(test)]
mod tests;
