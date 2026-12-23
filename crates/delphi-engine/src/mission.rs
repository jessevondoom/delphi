//! A mission's durable state: its event log plus the in-memory views derived from it.
//!
//! Every state change is an event; the budget, the provenance index and the usage ledger are all
//! updated **from the persisted events** (never from the intent behind them), so a live run and a
//! replay after a crash arrive at the same state. Events are fsync'd before anything depends on them
//! and are redacted before they reach disk or a client.

use delphi_core::budget::Budget;
use delphi_core::event::EventEnvelope;
use delphi_core::hub::Hub;
use delphi_core::ledger::{Ledger, LedgerError};
use delphi_core::log::{replay, EventLog, LogError, LogOptions};
use delphi_core::provenance::Index;
use delphi_core::redact::Redactor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Debug)]
pub enum EngineError {
    Load(crate::workspace::LoadError),
    Log(LogError),
    Ledger(LedgerError),
    Invalid(String),
    Join(String),
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EngineError::Load(e) => write!(f, "{}", e),
            EngineError::Log(e) => write!(f, "{}", e),
            EngineError::Ledger(e) => write!(f, "{}", e),
            EngineError::Invalid(m) | EngineError::Join(m) => write!(f, "{}", m),
        }
    }
}

impl std::error::Error for EngineError {}

impl From<crate::workspace::LoadError> for EngineError {
    fn from(e: crate::workspace::LoadError) -> Self {
        EngineError::Load(e)
    }
}
impl From<LogError> for EngineError {
    fn from(e: LogError) -> Self {
        EngineError::Log(e)
    }
}
impl From<LedgerError> for EngineError {
    fn from(e: LedgerError) -> Self {
        EngineError::Ledger(e)
    }
}

/// Every resolved credential literal and secret header value, for redaction. Shared by all missions.
pub struct SecretRegistry {
    literals: Mutex<Vec<String>>,
    redactor: Mutex<Redactor>,
}

impl SecretRegistry {
    pub fn new() -> Arc<SecretRegistry> {
        Arc::new(SecretRegistry { literals: Mutex::new(Vec::new()), redactor: Mutex::new(Redactor::new()) })
    }

    pub fn register(&self, secret: &str) {
        if secret.is_empty() {
            return;
        }
        let mut lits = self.literals.lock().unwrap();
        if !lits.iter().any(|l| l == secret) {
            lits.push(secret.to_string());
            self.redactor.lock().unwrap().register_literal(secret);
            // The central error log masks the same runtime credentials (`specs/039`).
            delphi_core::elog::register_secret(secret);
        }
    }

    /// Mask secrets in free text (error messages, provider bodies).
    pub fn redact(&self, text: &str) -> String {
        self.redactor.lock().unwrap().redact_str(text).0
    }

    fn snapshot(&self) -> Vec<String> {
        self.literals.lock().unwrap().clone()
    }

    fn longest(&self) -> usize {
        self.literals.lock().unwrap().iter().map(|l| l.len()).max().unwrap_or(0)
    }
}

/// Redacts a live text stream chunk by chunk. A secret can arrive split across chunks, so the tail that
/// could still be the beginning of one is held back until more text (or `finish`) settles it.
pub struct LiveRedactor {
    secrets: Arc<SecretRegistry>,
    held: String,
}

impl LiveRedactor {
    /// Enough to hold back the start of a credential-shaped token even when no literal is registered.
    const MIN_HOLD: usize = 64;
    /// The longest block held back waiting for its END marker.
    const MAX_BLOCK: usize = 16 * 1024;

    pub fn new(secrets: Arc<SecretRegistry>) -> LiveRedactor {
        LiveRedactor { secrets, held: String::new() }
    }

    /// The part of `chunk` that is safe to show now.
    pub fn push(&mut self, chunk: &str) -> String {
        let all = self.secrets.redact(&format!("{}{}", self.held, chunk));
        let hold = self.secrets.longest().max(Self::MIN_HOLD) - 1;
        // A private-key block can run for kilobytes before its END line: hold everything from an open BEGIN.
        if let Some(begin) = all.rfind("-----BEGIN ") {
            if !all[begin..].contains("-----END ") && all.len() - begin <= Self::MAX_BLOCK {
                self.held = all[begin..].to_string();
                return all[..begin].to_string();
            }
        }
        let mut cut = all.len().saturating_sub(hold);
        while !all.is_char_boundary(cut) {
            cut -= 1;
        }
        self.held = all[cut..].to_string();
        all[..cut].to_string()
    }

    /// Whatever is still held, redacted; the stream has ended.
    pub fn finish(&mut self) -> String {
        let rest = self.secrets.redact(&self.held);
        self.held.clear();
        rest
    }
}

pub struct MissionState {
    pub id: String,
    pub dir: PathBuf,
    log: Arc<Mutex<EventLog>>,
    pub budget: Mutex<Budget>,
    pub index: Mutex<Index>,
    status: Mutex<crate::status::Status>,
    hub: Hub,
    ledger: Arc<Mutex<Ledger>>,
    secrets: Arc<SecretRegistry>,
    registered: Arc<AtomicU64>,
    /// Serializes reserve decisions so parallel spans can't jointly overshoot the cap.
    pub reserve_gate: tokio::sync::Mutex<()>,
    /// Micro-USD reserved or spent per role this mission, kept for `[routing.reserve]` slices (`specs/056`): a reservation counts until released.
    pub role_spend: Mutex<std::collections::BTreeMap<String, u64>>,
    /// Persist-then-apply is one step: concurrent appenders must not apply their events to the derived state out of `seq` order.
    append_gate: tokio::sync::Mutex<()>,
    next_task: AtomicU64,
    next_span: AtomicU64,
    next_res: AtomicU64,
    /// Content-bearing events of tasks whose output must stay in memory for now (Council Round 1).
    held: Mutex<std::collections::HashMap<String, Vec<EventEnvelope>>>,
    /// Staged-note capture state (`learn.rs`), rebuilt from the log on open.
    stager: Mutex<crate::learn::Stager>,
    /// The project-history tap (`specs/102` S3): absent until the daemon sets it, and dormant while `[history] enabled` is off.
    history: Mutex<Option<Arc<crate::history_record::Tap>>>,
    /// The provisional tier (`specs/116` §2): absent until the daemon sets it, and dormant while `[memory] provisional` is off.
    notes: Mutex<Option<Arc<crate::provisional_notes::Tap>>>,
    /// One episode harvest at a time per mission, so the per-mission quota holds (`specs/108` M4).
    harvest_gate: Arc<Mutex<()>>,
    /// The task, span and role whose tool is running (set under the index lock, which a tool holds), so a stamp made durable from
    /// inside the tool names them (`journal_stamp`).
    journal_who: Mutex<Option<(String, String, String)>>,
    /// Stamps a tool appended to the log from inside itself (`journal_stamp`), not yet applied to the ledger, status and budget.
    journaled: Mutex<Vec<EventEnvelope>>,
    /// Harvests started and not yet finished.
    harvest_pending: Arc<AtomicU64>,
}

/// Highest trailing number among `prefix`-ed ids seen in `events` (so ids never repeat after a restart).
fn max_suffix(events: &[EventEnvelope], pick: impl Fn(&EventEnvelope) -> Option<String>, prefix: &str) -> u64 {
    events.iter().filter_map(&pick).filter_map(|id| id.strip_prefix(prefix).and_then(|n| n.rsplit('_').next().map(String::from)).and_then(|n| n.parse::<u64>().ok())).max().unwrap_or(0)
}

/// Install the runtime secrets the log's redactor does not know yet. The watermark is read, and advanced, only here under the log
/// lock and only after the literals are installed, so an append that takes the lock next never sees a count ahead of the redactor
/// (a path that skipped registration would write a newly registered credential to disk unredacted).
fn install_secrets(l: &mut EventLog, secrets: &SecretRegistry, registered: &AtomicU64) {
    let literals = secrets.snapshot();
    let known = registered.load(Ordering::SeqCst) as usize;
    for lit in literals.iter().skip(known) {
        l.redactor_mut().register_literal(lit);
    }
    registered.store(literals.len() as u64, Ordering::SeqCst);
}

impl MissionState {
    pub fn secrets(&self) -> Arc<SecretRegistry> {
        self.secrets.clone()
    }

    /// Open (creating if new) the mission under `dir`, replaying its log into the derived state.
    pub fn open(dir: &Path, id: &str, hub: Hub, ledger: Arc<Mutex<Ledger>>, secrets: Arc<SecretRegistry>, budget_cap_usd: f64) -> Result<Arc<MissionState>, EngineError> {
        std::fs::create_dir_all(dir).map_err(|e| EngineError::Invalid(format!("{}: {}", dir.display(), e)))?;
        let events = replay(dir)?;
        let log = EventLog::open(dir, LogOptions::default())?;
        let mut budget = Budget::usd(budget_cap_usd);
        let mut index = Index::new();
        let mut status = crate::status::Status::new(id);
        for e in &events {
            budget.apply_event(e, &|_| None);
            index.apply_event(e);
            status.apply(e);
        }
        // `specs/145` 145-A2: a mission of a workspace keeps and reads the workspace's provenance record, so a mark outlives the
        // mission that made it. Attached after the replay: what this log already holds is in the record (or rebuilt into it).
        if let Some(ws) = delphi_core::provenance_record::Record::workspace_of_mission(dir) {
            index.attach(delphi_core::provenance_record::Record::for_workspace(&ws));
        }
        ledger.lock().unwrap().catch_up(dir)?;
        let m = Arc::new(MissionState {
            id: id.to_string(),
            dir: dir.to_path_buf(),
            next_task: AtomicU64::new(max_suffix(&events, |e| e.task_id.clone(), "t_")),
            next_span: AtomicU64::new(max_suffix(&events, |e| e.span_id.clone(), "sp_")),
            next_res: AtomicU64::new(max_suffix(&events, |e| e.payload["reservation_id"].as_str().map(String::from), "r_")),
            log: Arc::new(Mutex::new(log)),
            budget: Mutex::new(budget),
            index: Mutex::new(index),
            status: Mutex::new(status),
            hub,
            ledger,
            secrets,
            registered: Arc::new(AtomicU64::new(0)),
            reserve_gate: tokio::sync::Mutex::new(()),
            role_spend: Mutex::new(std::collections::BTreeMap::new()),
            append_gate: tokio::sync::Mutex::new(()),
            held: Mutex::new(std::collections::HashMap::new()),
            stager: Mutex::new(crate::learn::Stager::replay(crate::learn::LearningSettings::default(), &events)),
            history: Mutex::new(None),
            notes: Mutex::new(None),
            harvest_gate: Arc::new(Mutex::new(())),
            journal_who: Mutex::new(None),
            journaled: Mutex::new(Vec::new()),
            harvest_pending: Arc::new(AtomicU64::new(0)),
        });
        // `specs/116` §5 (review of #1322): a write's stamp is appended to this log, written and fsynced, before the write publishes.
        let weak = Arc::downgrade(&m);
        m.index.lock().unwrap().set_journal(delphi_core::provenance::Journal(Arc::new(move |payload| match weak.upgrade() {
            Some(m) => m.journal_stamp(payload.clone()),
            None => Err("the mission is closed".to_string()),
        })));
        Ok(m)
    }

    /// Name the task, span and role of the tool about to run (or `None` once it has), for the stamps it makes durable.
    pub fn set_journal_who(&self, who: Option<(String, String, String)>) {
        *self.journal_who.lock().unwrap() = who;
    }

    /// Append one `provenance.stamp` to the log (written and fsynced) from inside a running tool, which holds the index. It never
    /// takes the append gate: a commit holds the gate while it waits for the index, so waiting for the gate here, index in hand,
    /// would deadlock the two. The lock order is the commit's (gate, then index); this path takes neither. The stored event is
    /// parked in `journaled`, under the log lock so no later append can be applied before it, and the next commit applies it to the
    /// ledger, status and budget in `seq` order with its own events (`write_and_apply`).
    pub fn journal_stamp(&self, payload: serde_json::Value) -> Result<(), String> {
        let mut l = self.log.lock().unwrap();
        install_secrets(&mut l, &self.secrets, &self.registered);
        let mut e = EventEnvelope::new(&self.id, "provenance.stamp", payload);
        if let Some((task, span, role)) = self.journal_who.lock().unwrap().clone() {
            (e.task_id, e.span_id, e.agent) = (Some(task), Some(span), Some(role));
        }
        let stored = l.append_batch_stored(vec![e]).map_err(|e| e.to_string())?;
        self.journaled.lock().unwrap().extend(stored);
        Ok(())
    }

    /// Install the project-history tap (`specs/102` S3). Without one, or with `[history] enabled` off, no record is written.
    pub fn set_history(&self, tap: crate::history_record::Tap) {
        *self.history.lock().unwrap() = Some(Arc::new(tap));
    }

    fn history_tap(&self) -> Option<Arc<crate::history_record::Tap>> {
        self.history.lock().unwrap().clone()
    }

    /// Install the provisional tier's tap (`specs/116` §2). Without one, or with `[memory] provisional` off, a note stages as it
    /// did before the tier and no file is written.
    pub fn set_provisional_notes(&self, tap: crate::provisional_notes::Tap) {
        *self.notes.lock().unwrap() = Some(Arc::new(tap));
    }

    fn notes_tap(&self) -> Option<Arc<crate::provisional_notes::Tap>> {
        self.notes.lock().unwrap().clone().filter(|t| t.on())
    }

    /// Keep the notes just staged in the provisional tier, and record each one kept (`learn.provisional`) under the same gate.
    /// The file write is off the async path; a failure keeps nothing and the note stays staged.
    async fn keep_provisional(&self, staged: Vec<EventEnvelope>) -> Result<(), EngineError> {
        // (The switch is a file read, so it is asked only when a note was staged.)
        if staged.is_empty() {
            return Ok(());
        }
        let Some(tap) = self.notes_tap() else { return Ok(()) };
        let dir = self.dir.clone();
        let kept = tokio::task::spawn_blocking(move || tap.keep_staged(&dir, &staged)).await.map_err(|e| EngineError::Join(e.to_string()))?;
        if kept.is_empty() {
            return Ok(());
        }
        let stored = self.write_and_apply(kept).await?;
        let mut stager = self.stager.lock().unwrap();
        for e in &stored {
            stager.observe(e);
        }
        Ok(())
    }

    /// Count the uses a finished task earned for the notes its spans retrieved (`specs/116` §2 item 6), off the task's path.
    /// The tap also records what spans that ended well were handed (`specs/116` §7 item 3), whether or not the tier is on.
    fn count_note_uses(&self, task: String) {
        let Some(tap) = self.notes.lock().unwrap().clone() else { return };
        let dir = self.dir.clone();
        let run = move || tap.task_ended(&dir, &task);
        match tokio::runtime::Handle::try_current() {
            Ok(h) => drop(h.spawn_blocking(run)),
            Err(_) => run(),
        }
    }

    /// The daemon saw an operator start a task with this prompt (`Engine::start_task`).
    pub fn history_note_prompt(&self, task_id: &str, text: &str) {
        if let Some(t) = self.history_tap() {
            t.note_operator_prompt(task_id, text);
        }
    }

    /// Artifacts a tool call wrote now have entries in the artifact prompt log (`Engine::log_artifact_prompts`).
    pub fn history_artifacts(&self, task_id: &str, refs: Vec<crate::history_record::ArtifactRef>) {
        if let Some(t) = self.history_tap() {
            t.on_artifacts(&self.id, task_id, refs);
        }
    }

    /// A `merged` row of the merge ledger, read by the daemon's own timer (`history_merge`): the merge trigger (`specs/102` §3.2).
    pub fn history_merge_row(&self, row: &serde_json::Value) {
        if let Some(t) = self.history_tap() {
            t.on_merge_row(&self.id, row);
        }
    }

    /// The exchange fields a host sent with `record_session_summary` (`specs/102` §3.3). Without a tap, or with history off, nothing
    /// is held or written.
    pub fn history_host_exchange(&self, p: &serde_json::Value, now_unix: i64) -> crate::history_record::HostReport {
        match self.history_tap() {
            Some(t) => t.on_host_exchange(&self.id, p, now_unix),
            None => crate::history_record::HostReport::Off,
        }
    }

    pub fn next_task_id(&self) -> String {
        format!("t_{:04}", self.next_task.fetch_add(1, Ordering::SeqCst) + 1)
    }

    pub fn next_span_id(&self, role: &str) -> String {
        format!("sp_{}_{}", role.replace('-', "_"), self.next_span.fetch_add(1, Ordering::SeqCst) + 1)
    }

    pub fn next_reservation_id(&self) -> String {
        format!("r_{}", self.next_res.fetch_add(1, Ordering::SeqCst) + 1)
    }

    /// Persist one event (fsync'd), apply it to the derived state, and publish it to attached clients.
    pub async fn append(self: &Arc<Self>, e: EventEnvelope) -> Result<EventEnvelope, EngineError> {
        let mut stored = self.append_batch(vec![e.clone()]).await?;
        Ok(if stored.is_empty() { e } else { stored.remove(0) }) // empty: held in memory
    }

    /// From now until [`MissionState::release_blocks`], what a task's agents say stays in daemon memory:
    /// its `agent.block.complete` and `agent.turn.complete` events are buffered, not written. Everything
    /// else (budget, usage, state) is written as usual.
    pub fn hold_blocks(&self, task_id: &str) {
        self.held.lock().unwrap().insert(task_id.to_string(), Vec::new());
    }

    /// Write what was held, in order, and stop holding. A no-op if nothing is held for the task.
    pub async fn release_blocks(self: &Arc<Self>, task_id: &str) -> Result<(), EngineError> {
        let buffered = self.held.lock().unwrap().remove(task_id);
        match buffered {
            Some(events) if !events.is_empty() => self.append_batch(events).await.map(|_| ()),
            _ => Ok(()),
        }
    }

    /// Persist several events together (one fsync), then apply and publish them in order.
    pub async fn append_batch(self: &Arc<Self>, events: Vec<EventEnvelope>) -> Result<Vec<EventEnvelope>, EngineError> {
        // `specs/001` §6H.6 item 1: an event a host's write persists names its writer (`host_writer`).
        let mut events = events;
        events.iter_mut().for_each(crate::host_writer::stamp);
        let events = {
            let mut held = self.held.lock().unwrap();
            if held.is_empty() {
                events
            } else {
                let mut rest = Vec::with_capacity(events.len());
                for e in events {
                    match e.task_id.as_ref().and_then(|t| held.get_mut(t)) {
                        Some(buf) if e.kind == "agent.block.complete" || e.kind == "agent.turn.complete" => buf.push(e),
                        _ => rest.push(e),
                    }
                }
                rest
            }
        };
        if events.is_empty() {
            return Ok(Vec::new());
        }
        // Writing and applying an event must never be cut in half: `task.cancel` aborts a task at any await point, and
        // an abort between the file write and the ledger update leaves a gap in the sequence. The commit therefore
        // runs as its own task; if the caller is dropped, it still finishes.
        let me = self.clone();
        tokio::spawn(async move { me.commit(events).await }).await.map_err(|e| EngineError::Join(e.to_string()))?
    }

    async fn commit(&self, events: Vec<EventEnvelope>) -> Result<Vec<EventEnvelope>, EngineError> {
        let _gate = self.append_gate.lock().await;
        let stored = self.write_and_apply(events).await?;
        // Capture (`specs/031` §3.2): deterministic and cheap, no model call. The notes are events of their own, written
        // under the same gate so their `seq` follows the events they cite; they are not observed again as triggers.
        let learned: Vec<EventEnvelope> = {
            let mut stager = self.stager.lock().unwrap();
            stored.iter().flat_map(|e| stager.observe(e)).map(|c| self.capture_event(c)).collect()
        };
        let learned = if learned.is_empty() { learned } else { self.write_and_apply(learned).await? };
        // The provisional tier (`specs/116` §2): a note staged just now, by the capture above or by a host (`host_stage` appends its
        // own `learn.staged`), is also kept as a file when the tier takes its trigger.
        self.keep_provisional(stored.iter().chain(&learned).filter(|e| e.kind == "learn.staged").cloned().collect()).await?;
        // The project history (`specs/102` S3): a trigger the daemon observed concludes the operator's prompt. Dormant unless
        // `[history] enabled`; a failure to write a record never fails the mission (the tap reports it and moves on).
        if let Some(tap) = self.history_tap() {
            tap.on_events(&self.id, &stored);
        }
        // Every task end (done, escalated, failed, cancelled) passes through here, whoever recorded it.
        for e in &stored {
            if matches!(e.kind.as_str(), "task.completed" | "task.failed" | "task.cancelled") {
                if let Some(task) = e.task_id.clone() {
                    if e.kind == "task.completed" {
                        self.count_note_uses(task.clone());
                    }
                    self.harvest_episode(task);
                }
            }
        }
        Ok(stored)
    }

    /// Write the episode of a task that just ended (`specs/108` M4, `specs/065` §4.1), off the task's path: the harvest
    /// runs on a blocking thread the caller never waits for, and a failure is logged, never returned, so it can neither
    /// fail nor delay the task. The write is the daemon's own, into `traces/` of this mission, through the secret filter.
    fn harvest_episode(&self, task: String) {
        let (dir, id, secrets, gate, pending) = (self.dir.clone(), self.id.clone(), self.secrets.clone(), self.harvest_gate.clone(), self.harvest_pending.clone());
        pending.fetch_add(1, Ordering::SeqCst);
        let run = move || {
            struct Done(Arc<AtomicU64>);
            impl Drop for Done {
                fn drop(&mut self) {
                    self.0.fetch_sub(1, Ordering::SeqCst);
                }
            }
            let _done = Done(pending);
            let _one = gate.lock().unwrap_or_else(|p| p.into_inner());
            let result = replay(&dir).map_err(|e| e.to_string()).and_then(|events| crate::trace_miner::write_task_episode(&dir, &id, &task, &events, &delphi_core::time::now_rfc3339(), |s| secrets.redact(s)));
            if let Err(e) = result {
                delphi_core::elog::warn("engine", "episode_harvest", &e, serde_json::json!({"mission": id, "task": task}));
            }
        };
        match tokio::runtime::Handle::try_current() {
            Ok(h) => drop(h.spawn_blocking(run)),
            Err(_) => run(),
        }
    }

    /// Wait until every episode harvest started so far has finished (tests only). The harvest must finish, so the bound only
    /// turns a hang into a failure (`specs/125` §4): past it this panics, naming the harvests still running, instead of
    /// returning as if they had finished and leaving the caller to read a `traces/` folder that is not written yet.
    #[cfg(test)]
    pub(crate) fn harvest_settled(&self) {
        self.harvest_settled_within(std::time::Duration::from_secs(60));
    }

    #[cfg(test)]
    fn harvest_settled_within(&self, bound: std::time::Duration) {
        let start = std::time::Instant::now();
        loop {
            let pending = self.harvest_pending.load(Ordering::SeqCst);
            if pending == 0 {
                return;
            }
            assert!(start.elapsed() < bound, "{pending} episode harvest(s) of {} still running after {bound:?}", self.dir.display());
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn capture_event(&self, c: crate::learn::Capture) -> EventEnvelope {
        match c {
            crate::learn::Capture::Note(n) => n.to_event(&self.id),
            crate::learn::Capture::Evict(id) => EventEnvelope::new(&self.id, "learn.dropped", serde_json::json!({"id": id, "reason": "evicted"})),
        }
    }

    /// Replace the capture settings (`[learning]`); the notes already in the log stay.
    pub fn set_learning(&self, settings: crate::learn::LearningSettings) {
        self.stager.lock().unwrap().set_settings(settings);
    }

    async fn write_and_apply(&self, events: Vec<EventEnvelope>) -> Result<Vec<EventEnvelope>, EngineError> {
        let log = self.log.clone();
        let (secrets, registered) = (self.secrets.clone(), self.registered.clone());
        let stored = tokio::task::spawn_blocking(move || -> Result<Vec<EventEnvelope>, LogError> {
            let mut l = log.lock().unwrap();
            install_secrets(&mut l, &secrets, &registered);
            l.append_batch_stored(events)
        })
        .await
        .map_err(|e| EngineError::Join(e.to_string()))??;
        let mut rewrite = false;
        // Stamps a tool journaled from inside itself come first in `seq` order: the ledger takes events strictly in order.
        let mut all = std::mem::take(&mut *self.journaled.lock().unwrap());
        all.extend(stored.iter().cloned());
        all.sort_by_key(|e| e.seq);
        for e in &all {
            self.budget.lock().unwrap().apply_event(e, &|_| None);
            self.index.lock().unwrap().apply_event(e);
            self.status.lock().unwrap().apply(e);
            rewrite |= crate::status::affects_status(&e.kind);
            self.ledger.lock().unwrap().apply(e)?;
            self.hub.publish_event(&serde_json::to_value(e).expect("events serialize"));
        }
        if rewrite {
            self.write_status();
        }
        Ok(stored)
    }

    /// Regenerate `status.md`. A projection: failure to write it never fails the mission.
    pub fn write_status(&self) {
        let (cap, spent, reserved) = {
            let b = self.budget.lock().unwrap();
            (b.cap_micro() as f64 / 1e6, b.spent() as f64 / 1e6, b.reserved() as f64 / 1e6)
        };
        let text = self.status.lock().unwrap().render(cap, spent, reserved);
        let _ = crate::status::write_projection(&self.dir.join("status.md"), &text);
    }

    /// The ids of all events, as persisted: used by recovery and tests.
    pub fn replay(&self) -> Result<Vec<EventEnvelope>, EngineError> {
        Ok(replay(&self.dir)?)
    }

    pub fn hub(&self) -> &Hub {
        &self.hub
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn open(dir: &Path) -> (Arc<MissionState>, Arc<Mutex<Ledger>>, Arc<SecretRegistry>) {
        let ledger = Arc::new(Mutex::new(Ledger::open_in_memory().unwrap()));
        let secrets = SecretRegistry::new();
        // A reopen right after a drop can find the lock still held: another test's fork/exec briefly inherits the descriptor
        // (the same race `delphi-core`'s log tests retry through). Wait it out instead of failing.
        let mut tries = 0;
        let state = loop {
            match MissionState::open(dir, "m1", Hub::new(), ledger.clone(), secrets.clone(), 5.0) {
                Err(EngineError::Log(delphi_core::log::LogError::Locked(_))) if tries < 300 => {
                    tries += 1;
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                other => break other.unwrap(),
            }
        };
        (state, ledger, secrets)
    }

    fn denied(task: &str, reason: &str) -> EventEnvelope {
        let mut e = EventEnvelope::new("m1", "approval.resolved", json!({"approval_id": "a1", "resolution": "denied", "reason": reason, "by": "console"}));
        e.task_id = Some(task.into());
        e
    }

    /// A span's tool error then the task's end, as the engine records them.
    fn worked_after_failing(task: &str, end: &str) -> Vec<EventEnvelope> {
        let at = |kind: &str, payload: serde_json::Value, span: bool| {
            let mut e = EventEnvelope::new("m1", kind, payload);
            e.task_id = Some(task.into());
            if span {
                (e.span_id, e.agent) = (Some("sp_builder_1".into()), Some("builder".into()));
            }
            e
        };
        vec![
            at("span.taint", json!({"ceiling": "L3", "cause": "read_file"}), true),
            at("tool.result", json!({"name": "run_command", "is_error": true, "content": "error: lock held"}), true),
            at("tool.result", json!({"name": "run_command", "is_error": false, "content": "ok"}), true),
            at(end, json!({"status": "done", "reason": "", "error": "x"}), false),
        ]
    }

    /// The mission folder of a harvest test: one level down in the test's own temporary folder. A resolved episode looks
    /// for the episodes it supersedes in every sibling of its mission folder (`trace_miner::superseded_by`); with the mission
    /// at the top of a `tempdir()` the siblings are the whole shared temporary directory, tens of thousands of folders and
    /// other tests' episodes, which made the harvest slow and could mark another test's episode superseded (`specs/125` R8).
    fn mission_dir(t: &tempfile::TempDir) -> PathBuf {
        let dir = t.path().join("m1");
        std::fs::create_dir(&dir).unwrap();
        dir
    }

    #[tokio::test]
    async fn a_task_that_ends_leaves_its_episode_and_a_staging_task_leaves_none() {
        for end in ["task.completed", "task.failed", "task.cancelled"] {
            let t = tempfile::tempdir().unwrap();
            let dir = mission_dir(&t);
            let (m, _, _) = open(&dir);
            for e in worked_after_failing("t_0001", end) {
                m.append(e).await.unwrap();
            }
            m.harvest_settled();
            let traces: Vec<String> = std::fs::read_dir(dir.join("traces")).map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default();
            if end == "task.completed" {
                assert_eq!(traces, vec!["builder-t_0001.md".to_string()], "{end}");
                let text = std::fs::read_to_string(dir.join("traces/builder-t_0001.md")).unwrap();
                let (fm, _) = crate::workspace::split_frontmatter(&text);
                let fm = fm.unwrap();
                assert_eq!((fm["kind"].as_str(), fm["source_type"].as_str(), fm["outcome"].as_str(), fm["task_id"].as_str(), fm["mission"].as_str()), (Some("episode"), Some("internal_generated"), Some("resolved_after_failure"), Some("t_0001"), Some("m1")));
            } else {
                // A failed or cancelled task is harvested too; this one's error was retried, so it is an unresolved failure.
                assert_eq!(traces.len(), 1, "{end}: {traces:?}");
            }
        }
        // A host staging task: events with no span. Nothing is written.
        let t = tempfile::tempdir().unwrap();
        let dir = mission_dir(&t);
        let (m, _, _) = open(&dir);
        let mut staged = EventEnvelope::new("m1", "learn.staged", json!({"id": "n1", "trigger": "host_note", "tier": "L0"}));
        staged.task_id = Some("t_0002".into());
        m.append(staged).await.unwrap();
        let mut done = EventEnvelope::new("m1", "task.completed", json!({"status": "done", "reason": ""}));
        done.task_id = Some("t_0002".into());
        m.append(done).await.unwrap();
        m.harvest_settled();
        assert!(!dir.join("traces").exists());
    }

    #[tokio::test]
    async fn a_harvest_that_cannot_write_never_fails_the_task() {
        let t = tempfile::tempdir().unwrap();
        let dir = mission_dir(&t);
        let (m, _, _) = open(&dir);
        std::fs::write(dir.join("traces"), "not a directory").unwrap();
        for e in worked_after_failing("t_0001", "task.completed") {
            m.append(e).await.expect("the task's events are recorded whatever the harvest does");
        }
        m.harvest_settled();
        assert_eq!(std::fs::read_to_string(dir.join("traces")).unwrap(), "not a directory");
        assert!(m.replay().unwrap().iter().any(|e| e.kind == "task.completed"));
    }

    /// `specs/125` R8: a harvest still running when the wait ends is a failure that names it, never a silent return that
    /// leaves the test reading an empty `traces/` folder.
    #[tokio::test]
    async fn waiting_for_a_harvest_that_has_not_finished_fails_and_says_so() {
        let t = tempfile::tempdir().unwrap();
        let dir = mission_dir(&t);
        let (m, _, _) = open(&dir);
        for e in worked_after_failing("t_0001", "task.completed") {
            m.append(e).await.unwrap();
        }
        m.harvest_settled();
        std::fs::remove_dir_all(dir.join("traces")).unwrap();
        // The same task harvested again while the mission's harvest gate is held: it starts and cannot finish.
        let held = m.harvest_gate.clone();
        let one = held.lock().unwrap();
        m.harvest_episode("t_0001".into());
        let waited = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| m.harvest_settled_within(std::time::Duration::from_millis(50))));
        let message = waited.expect_err("the harvest is held at its gate, so the wait must fail");
        let message = message.downcast_ref::<String>().cloned().unwrap_or_default();
        assert!(message.contains("1 episode harvest(s)") && message.contains("still running"), "{message}");
        drop(one);
        m.harvest_settled();
        assert!(dir.join("traces/builder-t_0001.md").is_file(), "the held harvest finishes once its gate opens");
    }

    #[tokio::test]
    async fn a_denied_card_is_staged_next_to_it_and_survives_a_restart_once() {
        let t = tempfile::tempdir().unwrap();
        let (m, _, _) = open(t.path());
        let stored = m.append(denied("t_0001", "use the existing helper")).await.unwrap();
        let log = m.replay().unwrap();
        let notes: Vec<&EventEnvelope> = log.iter().filter(|e| e.kind == "learn.staged").collect();
        assert_eq!(notes.len(), 1, "{:?}", log.iter().map(|e| e.kind.as_str()).collect::<Vec<_>>());
        assert_eq!(notes[0].seq, stored.seq + 1, "the note follows the event it cites");
        assert_eq!((notes[0].payload["id"].clone(), notes[0].payload["tier"].clone(), notes[0].payload["event_seqs"].clone()), (json!(format!("n{}", stored.seq)), json!("L5"), json!([stored.seq])));
        assert_eq!(notes[0].task_id.as_deref(), Some("t_0001"));
        drop(m);
        // Reopening replays the log: the state is rebuilt, nothing is staged twice.
        let (again, _, _) = open(t.path());
        again.append(EventEnvelope::new("m1", "task.note", json!({}))).await.unwrap();
        assert_eq!(again.replay().unwrap().iter().filter(|e| e.kind == "learn.staged").count(), 1);
    }

    #[tokio::test]
    async fn capture_off_stages_nothing_and_a_cap_drops_the_oldest() {
        let t = tempfile::tempdir().unwrap();
        let (m, _, _) = open(t.path());
        m.set_learning(crate::learn::LearningSettings { capture: false, ..Default::default() });
        m.append(denied("t", "x")).await.unwrap();
        assert!(m.replay().unwrap().iter().all(|e| !e.kind.starts_with("learn.")));
        m.set_learning(crate::learn::LearningSettings { max_notes: 10, ..Default::default() });
        for i in 0..11 {
            m.append(denied("t", &format!("reason {}", i))).await.unwrap();
        }
        let log = m.replay().unwrap();
        let dropped: Vec<&EventEnvelope> = log.iter().filter(|e| e.kind == "learn.dropped").collect();
        assert_eq!(dropped.len(), 1);
        assert_eq!(dropped[0].payload["reason"], "evicted");
        let staged_first = log.iter().find(|e| e.kind == "learn.staged").unwrap();
        assert_eq!(dropped[0].payload["id"], staged_first.payload["id"], "the oldest note is the one dropped");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn aborting_tasks_at_any_point_never_leaves_a_gap_in_the_event_sequence() {
        let t = tempfile::tempdir().unwrap();
        let (m, _ledger, _) = open(t.path());
        let mut handles = Vec::new();
        for i in 0..60u64 {
            let m2 = m.clone();
            let h = tokio::spawn(async move {
                for k in 0..20 {
                    let _ = m2.append(EventEnvelope::new("m1", "task.note", json!({"i": i, "k": k}))).await;
                }
            });
            handles.push(h);
        }
        // Abort them at staggered moments, while the rest keep writing.
        for (n, h) in handles.iter().enumerate() {
            tokio::time::sleep(std::time::Duration::from_micros(150 * (n as u64 % 7))).await;
            if n % 2 == 0 {
                h.abort();
            }
        }
        for h in handles {
            let _ = h.await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await; // detached commits finish
        m.append(EventEnvelope::new("m1", "task.note", json!({"after": true}))).await.expect("the mission still accepts events after the aborts");
        let seqs: Vec<u64> = m.replay().unwrap().iter().map(|e| e.seq).collect();
        assert!(seqs.windows(2).all(|w| w[1] == w[0] + 1), "contiguous sequence numbers");
        assert!(seqs.len() > 100);
    }

    #[tokio::test]
    async fn events_update_the_derived_views_and_survive_a_reopen() {
        let t = tempfile::tempdir().unwrap();
        let (m, ledger, _) = open(t.path());
        m.append(EventEnvelope::new("m1", "budget.reserve", json!({"reservation_id": "r_1", "amount": 400_000}))).await.unwrap();
        assert_eq!(m.budget.lock().unwrap().reserved(), 400_000);
        let mut u = EventEnvelope::new(
            "m1",
            "agent.usage",
            json!({"provider": "anthropic", "input_tokens": 10, "output_tokens": 5, "cost_usd": 0.25, "reserved_usd": 0.4, "usage_source": "reported", "cost_model": "metered", "outcome": "ok", "reservation_id": "r_1"}),
        );
        (u.agent, u.span_id, u.task_id, u.endpoint_id, u.access_path, u.model_tier, u.model_id, u.attempt) = (Some("architect".into()), Some("sp_architect_1".into()), Some("t_0007".into()), Some("direct".into()), Some("api".into()), Some("frontier".into()), Some("m".into()), Some(1));
        m.append(u).await.unwrap();
        let (spent, reserved) = {
            let b = m.budget.lock().unwrap();
            (b.spent(), b.reserved())
        };
        assert_eq!((spent, reserved), (250_000, 0));
        assert!((ledger.lock().unwrap().mission_cost_usd("m1").unwrap() - 0.25).abs() < 1e-9);
        drop(m);
        // Reopen: the budget and the ledger come back from the log alone, and ids do not repeat.
        let (m2, ledger2, _) = open(t.path());
        assert_eq!(m2.budget.lock().unwrap().spent(), 250_000);
        assert!((ledger2.lock().unwrap().mission_cost_usd("m1").unwrap() - 0.25).abs() < 1e-9);
        assert_eq!(m2.next_task_id(), "t_0008");
        assert_eq!(m2.next_span_id("architect"), "sp_architect_2");
        assert_eq!(m2.next_reservation_id(), "r_2");
    }

    #[tokio::test]
    async fn published_events_are_the_redacted_ones_and_secrets_registered_later_apply_immediately() {
        let t = tempfile::tempdir().unwrap();
        let (m, _, secrets) = open(t.path());
        let q = delphi_core::hub::ClientQueue::new(64);
        let id = m.hub().attach(delphi_core::proto::Scope::Console, q.clone());
        m.hub().subscribe(id);
        secrets.register("runtime-secret-token-0123456789");
        let stored = m.append(EventEnvelope::new("m1", "mission.note", json!({"text": "the token is runtime-secret-token-0123456789"}))).await.unwrap();
        assert!(!stored.payload["text"].as_str().unwrap().contains("runtime-secret"));
        let sent = q.pop().await.unwrap();
        assert!(!sent.params.to_string().contains("runtime-secret"), "{}", sent.params);
        let raw = std::fs::read_to_string(t.path().join("events/000001.jsonl")).unwrap();
        assert!(!raw.contains("runtime-secret"));
        assert_eq!(secrets.redact("again runtime-secret-token-0123456789"), "again [REDACTED]");
    }

    #[tokio::test]
    async fn a_batch_is_applied_in_order_and_a_second_writer_is_refused() {
        let t = tempfile::tempdir().unwrap();
        let (m, _, _) = open(t.path());
        let s = m.append_batch(vec![EventEnvelope::new("m1", "mission.note", json!({"n": 1})), EventEnvelope::new("m1", "mission.note", json!({"n": 2}))]).await.unwrap();
        assert_eq!(s.iter().map(|e| e.seq).collect::<Vec<_>>(), vec![1, 2]);
        let second = MissionState::open(t.path(), "m1", Hub::new(), Arc::new(Mutex::new(Ledger::open_in_memory().unwrap())), SecretRegistry::new(), 5.0);
        assert!(matches!(second, Err(EngineError::Log(LogError::Locked(_)))));
    }

    /// `specs/116` §5 (review of #1322): a stamp made durably is in the log at once (no flush), the log stays in order for the next
    /// append, and a mission reopened from that log reads the mark.
    #[tokio::test]
    async fn spec_116_a_durable_stamp_is_in_the_log_before_anything_else_is_appended() {
        use delphi_core::provenance::{OriginRules, Tier, Zone};
        let t = tempfile::tempdir().unwrap();
        let dir = t.path().join("local/sessions/m1");
        let rules = OriginRules::with_defaults();
        let (m, _, _) = open(&dir);
        let tier = m.index.lock().unwrap().stamp_durable(Zone::Local, "missions/m1/notes.md", "h1", Tier::L0).unwrap();
        assert_eq!(tier, Tier::L0);
        let kinds: Vec<_> = m.replay().unwrap().into_iter().map(|e| e.kind).collect();
        assert_eq!(kinds.iter().filter(|k| *k == "provenance.stamp").count(), 1, "{kinds:?}");
        m.append(EventEnvelope::new("m1", "provenance.stamp", Index::stamp_payload(Zone::Local, "missions/m1/other.md", "h2", Tier::L3))).await.unwrap();
        drop(m);
        let (m2, _, _) = open(&dir);
        assert_eq!(m2.index.lock().unwrap().tier_of(Zone::Local, "missions/m1/notes.md", "h1", &rules, true), Tier::L0, "rebuilt from the log");
    }

    /// `specs/116` §5 (review of #1322): a tool journals a stamp holding the index while a commit holds the append gate and waits for
    /// the index; the two must not wait on each other. 25 of each race on two threads: all finish well inside the old 5 s refusal,
    /// every event is in the log in order, and the next commit still applies cleanly.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn spec_116_a_stamp_journaled_under_the_index_does_not_deadlock_with_a_commit() {
        use delphi_core::provenance::{Tier, Zone};
        let t = tempfile::tempdir().unwrap();
        let (m, _, _) = open(&t.path().join("local/sessions/m1"));
        let started = std::time::Instant::now();
        let writer = {
            let m = m.clone();
            std::thread::spawn(move || {
                for i in 0..25 {
                    let mut idx = m.index.lock().unwrap();
                    idx.stamp_durable(Zone::Local, &format!("missions/m1/n{i}.md"), &format!("h{i}"), Tier::L0).expect("the stamp is journaled, never refused");
                }
            })
        };
        for i in 0..25 {
            m.append(EventEnvelope::new("m1", "mission.note", json!({"n": i}))).await.unwrap();
        }
        writer.join().unwrap();
        assert!(started.elapsed() < std::time::Duration::from_secs(4), "took {:?}", started.elapsed());
        m.append(EventEnvelope::new("m1", "mission.note", json!({"n": "last"}))).await.unwrap();
        let seqs: Vec<u64> = m.replay().unwrap().iter().map(|e| e.seq).collect();
        assert_eq!(seqs, (1..=51).collect::<Vec<u64>>());
    }

    /// `specs/116` §5 (review of #1322): a secret registered after the log opened is installed under the log lock by whichever append
    /// takes it first, so a stamp journaled concurrently with a commit never writes it to disk unredacted, in either order.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn spec_116_a_secret_registered_while_a_stamp_is_journaled_is_redacted_on_disk() {
        use delphi_core::provenance::{Tier, Zone};
        let t = tempfile::tempdir().unwrap();
        let (m, _, secrets) = open(&t.path().join("local/sessions/m1"));
        let mut all = Vec::new();
        for i in 0..30 {
            let secret = format!("runtime-secret-token-{i:04}-abcdefghij");
            secrets.register(&secret);
            all.push(secret.clone());
            let barrier = Arc::new(std::sync::Barrier::new(2));
            let writer = {
                let (m, barrier, secret) = (m.clone(), barrier.clone(), secret.clone());
                std::thread::spawn(move || {
                    barrier.wait();
                    m.index.lock().unwrap().stamp_durable(Zone::Local, &format!("missions/m1/{secret}.md"), "h", Tier::L0).unwrap();
                })
            };
            barrier.wait();
            m.append(EventEnvelope::new("m1", "mission.note", json!({"text": format!("holds {secret}")}))).await.unwrap();
            writer.join().unwrap();
        }
        m.append(EventEnvelope::new("m1", "mission.note", json!({"text": "last"}))).await.unwrap();
        let mut raw = String::new();
        for f in std::fs::read_dir(m.dir.join("events")).unwrap() {
            raw.push_str(&std::fs::read_to_string(f.unwrap().path()).unwrap());
        }
        assert!(raw.contains("provenance.stamp"));
        for secret in all {
            assert!(!raw.contains(&secret), "{secret} reached the log unredacted");
        }
    }

    /// `specs/145` 145-A2: a mission of a workspace stamps into the workspace's record, and the next mission's index reads the mark;
    /// a ratification appended in a later mission clears it; and a record deleted behind the daemon comes back from the logs.
    #[tokio::test]
    async fn spec_145_ac_a2_a_mark_made_in_one_mission_is_read_by_the_next() {
        use delphi_core::provenance::{OriginRules, Tier, Zone};
        let t = tempfile::tempdir().unwrap();
        let ws = t.path();
        let rules = OriginRules::with_defaults();
        let read = |m: &MissionState| m.index.lock().unwrap().tier_of(Zone::Local, "missions/m1/notes.md", "h1", &rules, true);
        let (m1, _, _) = open(&ws.join("local/missions/m1"));
        let tier = m1.index.lock().unwrap().stamp(Zone::Local, "missions/m1/notes.md", "h1", Tier::L0);
        m1.append(EventEnvelope::new("m1", "provenance.stamp", Index::stamp_payload(Zone::Local, "missions/m1/notes.md", "h1", tier))).await.unwrap();
        drop(m1);
        let (m2, _, _) = open(&ws.join("local/sessions/m2"));
        assert_eq!(read(&m2), Tier::L0, "the next mission reads the mark, not the path's default L3");
        assert_eq!(m2.index.lock().unwrap().tier_of(Zone::Local, "missions/m1/notes.md", "h2", &rules, true), Tier::L3, "other content reads at the default");
        drop(m2);

        // Deleted behind the daemon: the next open rebuilds the record from the mission logs.
        std::fs::remove_file(ws.join(delphi_core::provenance_record::RECORD_FILE)).unwrap();
        let (m3, _, _) = open(&ws.join("local/sessions/m3"));
        assert_eq!(read(&m3), Tier::L0, "rebuilt from m1's log");
        // The operator ratifies that exact content (a live stamp above L1): the mark is cleared for every later mission.
        m3.append(EventEnvelope::new("m3", "provenance.stamp", Index::stamp_payload(Zone::Local, "missions/m1/notes.md", "h1", Tier::L5))).await.unwrap();
        drop(m3);
        let (m4, _, _) = open(&ws.join("local/sessions/m4"));
        assert_eq!(read(&m4), Tier::L3);
        // A mission outside a workspace keeps no record, as before.
        let other = tempfile::tempdir().unwrap();
        let (m5, _, _) = open(other.path());
        assert_eq!(m5.index.lock().unwrap().stamp(Zone::Local, "missions/m1/notes.md", "h1", Tier::L3), Tier::L3);
    }
}

#[cfg(test)]
mod live_redactor_tests {
    use super::*;

    #[test]
    fn a_private_key_block_is_held_until_it_ends_then_masked() {
        let mut r = LiveRedactor::new(SecretRegistry::new());
        let mut shown = r.push("Here: -----BEGIN RSA PRIVATE KEY-----\n");
        for _ in 0..40 {
            shown.push_str(&r.push("MIIEowIBAAKCAQEAxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx\n"));
        }
        shown.push_str(&r.push("-----END RSA PRIVATE KEY----- done."));
        shown.push_str(&r.finish());
        assert!(!shown.contains("MIIEow") && shown.starts_with("Here: ") && shown.ends_with("done."), "{}", shown);
    }

    #[test]
    fn a_secret_split_across_chunks_never_reaches_the_stream() {
        let secrets = SecretRegistry::new();
        secrets.register("runtime-secret-token-0123456789");
        let mut r = LiveRedactor::new(secrets);
        let mut shown = String::new();
        for chunk in ["The key is runtime-sec", "ret-token-01", "23456789 and then some more text to push it out of the window.", " Done."] {
            shown.push_str(&r.push(chunk));
        }
        shown.push_str(&r.finish());
        assert!(!shown.contains("runtime-sec") && !shown.contains("0123456789"), "{}", shown);
        assert!(shown.starts_with("The key is ") && shown.ends_with("Done."), "{}", shown);
    }
}
