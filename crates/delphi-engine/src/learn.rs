//! What the learning loop needs to know about a finished task, read from the event log (`specs/031` §3.4, slice L0).
//!
//! Nothing here writes anything: [`task_records`] folds a mission's events into one [`TaskRecord`] per task, so a rule's
//! or a skill's effect can later be compared across the tasks that carried it and the tasks that did not. The record is
//! derived, like the usage ledger, and can be rebuilt from `events.jsonl` at any time.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use delphi_core::event::EventEnvelope;
use delphi_core::provenance::Tier;

/// How a task ended, as far as the log says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// `task.completed` with status `done`.
    Done,
    /// `task.completed` with status `escalated`: the operator was handed the decision.
    Escalated,
    /// `task.failed`.
    Failed,
    /// `task.cancelled`.
    Cancelled,
    /// No terminal event yet.
    Open,
}

/// One task, summarized.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskRecord {
    pub task_id: String,
    pub outcome: Outcome,
    /// `(scope, id)` of every rule and lesson any span of the task carried, once each.
    pub rules: BTreeSet<(String, String)>,
    /// `build.attempt` events: 1 means the first try was the only one; 0 for a task that never builds.
    pub attempts: u32,
    /// Cards the operator denied during the task.
    pub denied_cards: u32,
    /// Provisional decisions the operator rejected at review (`decision.reverted`).
    pub reverted_decisions: u32,
    /// Money spent by the task's spans, from `agent.usage`.
    pub cost_usd: f64,
}

impl TaskRecord {
    /// Done on the first build attempt with nothing denied: the signal `specs/004` §5.6 calls first-pass success.
    /// Only meaningful for a task that builds (`attempts >= 1`).
    pub fn first_pass(&self) -> bool {
        self.outcome == Outcome::Done && self.attempts == 1 && self.denied_cards == 0 && self.reverted_decisions == 0
    }
}

/// Fold `events` into one record per task, in order of first appearance. Events without a `task_id` are skipped.
pub fn task_records(events: &[EventEnvelope]) -> Vec<TaskRecord> {
    let mut order: Vec<String> = Vec::new();
    let mut by: BTreeMap<String, TaskRecord> = BTreeMap::new();
    for e in events {
        let Some(task) = e.task_id.as_deref() else { continue };
        let rec = by.entry(task.to_string()).or_insert_with(|| {
            order.push(task.to_string());
            TaskRecord { task_id: task.to_string(), outcome: Outcome::Open, rules: BTreeSet::new(), attempts: 0, denied_cards: 0, reverted_decisions: 0, cost_usd: 0.0 }
        });
        match e.kind.as_str() {
            "snapshot.loaded" => {
                for r in e.payload["rules"].as_array().into_iter().flatten() {
                    if let (Some(scope), Some(id)) = (r["scope"].as_str(), r["id"].as_str()) {
                        rec.rules.insert((scope.to_string(), id.to_string()));
                    }
                }
            }
            "task.completed" => rec.outcome = if e.payload["status"] == "escalated" { Outcome::Escalated } else { Outcome::Done },
            "task.failed" => rec.outcome = Outcome::Failed,
            "task.cancelled" => rec.outcome = Outcome::Cancelled,
            "build.attempt" => rec.attempts += 1,
            "approval.resolved" if e.payload["resolution"] == "denied" => rec.denied_cards += 1,
            "decision.reverted" => rec.reverted_decisions += 1,
            "agent.usage" => rec.cost_usd += e.payload["cost_usd"].as_f64().unwrap_or(0.0),
            _ => {}
        }
    }
    order.into_iter().filter_map(|t| by.remove(&t)).collect()
}

// ── L1: the staging tier (`specs/031` §3.1, §3.2) ───────────────────────────────────────────────────────────────

/// A staged note that has not been dropped, read back from a mission's log. Derived: delete nothing, rebuild any time.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveNote {
    pub mission: String,
    pub id: String,
    pub trigger: String,
    pub summary: String,
    pub tier: String,
    pub task_id: Option<String>,
    pub role: Option<String>,
    pub timestamp: String,
    pub event_seqs: Vec<u64>,
    /// The last day the note may be retrieved (`specs/050` ML-3); `None` for a note that does not expire.
    pub valid_until: Option<String>,
    /// What the daemon computed a host session was shown through it before staging this (`specs/109` §13.1 item 2); `None` for a note
    /// no host session staged, or one staged before the stamp existed.
    pub shown: Option<crate::host_shown::Stamp>,
}

impl LiveNote {
    /// The stamp in words, for a note that carries one.
    pub fn shown_words(&self) -> Option<String> {
        self.shown.as_ref().map(crate::host_shown::Stamp::words)
    }

    /// `fact` or `episode`, from the capture trigger (`specs/050` ML-1).
    pub fn kind(&self) -> &'static str {
        crate::frontmatter::kind_for_trigger(&self.trigger)
    }

    /// `<mission>/<id>`: what `delphi learn show` and `drop` take.
    pub fn reference(&self) -> String {
        format!("{}/{}", self.mission, self.id)
    }

    pub fn to_json(&self) -> serde_json::Value {
        let mut v = serde_json::json!({"ref": self.reference(), "mission": self.mission, "id": self.id, "trigger": self.trigger, "summary": self.summary, "tier": self.tier,
                           "task_id": self.task_id, "role": self.role, "at": self.timestamp, "event_seqs": self.event_seqs, "valid_until": self.valid_until});
        if let Some(s) = &self.shown {
            let mut stamp = s.to_json();
            stamp["words"] = serde_json::json!(s.words());
            v["shown"] = stamp;
        }
        v
    }
}

/// The notes of one mission that are still live, oldest first: every `learn.staged` minus every `learn.dropped`.
pub fn live_notes(mission: &str, events: &[EventEnvelope]) -> Vec<LiveNote> {
    notes_of(mission, events, true)
}

/// A mission's live notes wherever they live now: its staged notes, and those kept in the provisional tier (`specs/116` §2)
/// whose file is still there, oldest first. One the operator marked wrong or kept, or that expired, is not among them. What a
/// reader of a session's own history wants (`host_recall`); a review of staged notes wants [`live_notes`].
pub fn live_notes_anywhere(ws_dir: &Path, mission: &str, events: &[EventEnvelope]) -> Vec<LiveNote> {
    let kept: BTreeSet<&str> = events.iter().filter(|e| e.kind == crate::provisional_notes::EVENT).filter_map(|e| e.payload["id"].as_str()).collect();
    if kept.is_empty() {
        return live_notes(mission, events);
    }
    let there: BTreeSet<String> = crate::provisional_notes::list(ws_dir).into_iter().filter(|n| n.mission == mission).map(|n| n.note).collect();
    notes_of(mission, events, false).into_iter().filter(|n| !kept.contains(n.id.as_str()) || there.contains(&n.id)).collect()
}

fn notes_of(mission: &str, events: &[EventEnvelope], staged_only: bool) -> Vec<LiveNote> {
    let mut notes: Vec<LiveNote> = Vec::new();
    for e in events {
        match e.kind.as_str() {
            // A note kept in the provisional tier (`specs/116` §2) lives in its file from then on: it leaves the staged list, and
            // `provisional_notes` lists it.
            crate::provisional_notes::EVENT if !staged_only => {}
            "learn.staged" => {
                let Some(id) = e.payload["id"].as_str() else { continue };
                notes.push(LiveNote {
                    mission: mission.to_string(),
                    id: id.to_string(),
                    trigger: e.payload["trigger"].as_str().unwrap_or("").to_string(),
                    summary: e.payload["summary"].as_str().unwrap_or("").to_string(),
                    tier: e.payload["tier"].as_str().unwrap_or("L0").to_string(),
                    task_id: e.task_id.clone(),
                    role: e.agent.clone(),
                    timestamp: e.timestamp.clone(),
                    event_seqs: e.payload["event_seqs"].as_array().into_iter().flatten().filter_map(|v| v.as_u64()).collect(),
                    valid_until: e.payload["valid_until"].as_str().filter(|d| crate::frontmatter::entry_date_ok(d)).map(|d| d[..10].to_string()),
                    shown: crate::host_shown::Stamp::from_payload(&e.payload),
                });
            }
            // A note the operator kept (`delphi learn keep`, `specs/108` M2) is closed like a resolved proposal. Note ids
            // (`n…`, `h…`) and proposal ids (`p…`) never collide, so a proposal's resolution closes no note.
            "learn.dropped" | "learn.proposal_resolved" | crate::provisional_notes::EVENT => {
                if let Some(id) = e.payload["id"].as_str() {
                    notes.retain(|n| n.id != id);
                }
            }
            _ => {}
        }
    }
    notes
}

/// A host note's claim and its evidence, without the `[host:…]` label (`specs/108` M2: the text `learn keep` offers).
pub fn host_claim(summary: &str) -> (String, String) {
    host_parts(summary)
}

/// What `suggest_rule` may do and where: the vocabulary of `learn.proposed` (`specs/004` §4.2, `specs/031` §3.3).
pub const PROPOSAL_OPS: [&str; 3] = ["add", "merge", "demote"];
pub const PROPOSAL_SCOPES: [&str; 2] = ["workspace", "operator"];

/// A proposal's rule text is at most this many characters (the 350-character cap of a rule, `specs/004` §5.2).
pub const MAX_PROPOSAL_TEXT: usize = 350;

/// A proposal that has not been resolved, read back from a mission's log. Derived, like [`LiveNote`]; its id is
/// `p<seq>` of the `learn.proposed` event, so no counter is kept.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveProposal {
    pub mission: String,
    pub id: String,
    pub op: String,
    pub scope: String,
    pub text: String,
    pub rationale: String,
    pub target: String,
    pub tier: String,
    pub task_id: Option<String>,
    pub timestamp: String,
    /// Rule ids an `add` replaces when the operator ratifies it (`specs/050` ML-2); empty for most proposals.
    pub supersedes: Vec<String>,
}

impl LiveProposal {
    /// `<mission>/<id>`: what `delphi retro show` takes.
    pub fn reference(&self) -> String {
        format!("{}/{}", self.mission, self.id)
    }

    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({"ref": self.reference(), "mission": self.mission, "id": self.id, "op": self.op, "scope": self.scope, "text": self.text,
                           "rationale": self.rationale, "target": self.target, "tier": self.tier, "task_id": self.task_id, "at": self.timestamp, "supersedes": self.supersedes})
    }
}

/// The proposals of one mission still waiting for the operator: every `learn.proposed` minus every
/// `learn.proposal_resolved` (which names the `id`; the apply slice writes it).
pub fn live_proposals(mission: &str, events: &[EventEnvelope]) -> Vec<LiveProposal> {
    let mut out: Vec<LiveProposal> = Vec::new();
    for e in events {
        match e.kind.as_str() {
            "learn.proposed" => {
                let s = |k: &str| e.payload[k].as_str().unwrap_or("").to_string();
                // A malformed or out-of-vocabulary proposal is ignored, whatever wrote it.
                if !PROPOSAL_OPS.contains(&s("op").as_str()) || !PROPOSAL_SCOPES.contains(&s("scope").as_str()) || s("text").is_empty() {
                    continue;
                }
                let tier = e.payload["tier"].as_str().and_then(Tier::parse).unwrap_or(Tier::L0).min(Tier::L3);
                out.push(LiveProposal { mission: mission.to_string(), id: format!("p{}", e.seq), op: s("op"), scope: s("scope"), text: s("text"), rationale: s("rationale"), target: s("target"), tier: tier.as_str().to_string(), task_id: e.task_id.clone(), timestamp: e.timestamp.clone(), supersedes: e.payload["supersedes"].as_array().into_iter().flatten().filter_map(|v| v.as_str()).filter(|id| crate::retro::is_rule_id(id) || crate::retro::is_episode_id(id)).take(crate::retro::MAX_SUPERSEDES).map(String::from).collect() });
            }
            "learn.proposal_resolved" => {
                if let Some(id) = e.payload["id"].as_str() {
                    out.retain(|p| p.id != id);
                }
            }
            _ => {}
        }
    }
    // A chatty mission cannot bury the operator's review: only the newest few stay listed.
    let excess = out.len().saturating_sub(MAX_LIVE_PROPOSALS);
    out.drain(..excess);
    out
}

/// Unresolved proposals listed per mission; older ones fall off the list (their events stay in the log).
pub const MAX_LIVE_PROPOSALS: usize = 20;

/// The capture triggers the daemon can see without a model (`specs/031` §3.2 items 1-5, then the three capture-on-contact
/// triggers of `specs/052` §3.2), by the name a note and `[learning] triggers` use.
pub const TRIGGERS: [&str; 12] = ["denied_card", "correction", "recovery", "escalation", "rejected_decision", "agent_note", "council_verdict", "council_minority", "decision_resolved", "council_claim", "accepted_answer", "research_run"];

/// Capture-on-contact candidates kept per mission (`specs/052` KS-2); the rest are not staged.
pub const CONTACT_CAP: usize = 30;

/// Unresolved findings of one verdict that join its minority-report candidate.
const MINORITY_ITEMS: usize = 3;

/// Seat claims of one verdict that become candidates.
const MAX_SEAT_CLAIMS: usize = 8;

pub fn is_contact(trigger: &str) -> bool {
    matches!(trigger, "council_verdict" | "council_minority" | "decision_resolved" | "council_claim" | "accepted_answer" | "research_run")
}

/// The subject key a candidate is deduplicated by: its trigger and its words, case and spacing aside.
fn subject_key(trigger: &str, summary: &str) -> String {
    format!("{}:{}", trigger, summary.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase())
}

/// Agent notes kept per task; the rest are ignored so one chatty task cannot push the operator's own notes out.
const AGENT_NOTES_PER_TASK: u32 = 3;

/// A staged note's summary is at most this many characters.
pub const MAX_SUMMARY: usize = 280;

/// `[learning]` in `config.toml`. Capture can be turned off or narrowed; nothing here can make staged text load.
#[derive(Debug, Clone, PartialEq)]
pub struct LearningSettings {
    pub capture: bool,
    /// Notes kept per mission; the oldest is dropped (`learn.dropped`, reason `evicted`) when a new one would exceed it.
    pub max_notes: usize,
    pub triggers: BTreeSet<String>,
    /// Finished tasks before `delphi needs` calls the coaching pass worth building on (`specs/031` §3.6).
    pub retro_min_tasks: usize,
    /// Withhold a newly ratified rule from some of its first tasks to measure it (`specs/031` §3.4). Off by default.
    pub exposure_randomization: bool,
}

impl Default for LearningSettings {
    fn default() -> Self {
        LearningSettings { capture: true, max_notes: 200, triggers: TRIGGERS.iter().map(|t| t.to_string()).collect(), retro_min_tasks: 10, exposure_randomization: false }
    }
}

impl LearningSettings {
    pub const MAX_NOTES_FLOOR: usize = 10;
    pub const MAX_NOTES_CEILING: usize = 1000;
    pub const RETRO_TASKS_FLOOR: usize = 3;
    pub const RETRO_TASKS_CEILING: usize = 200;

    /// Read `[learning]` from a parsed `config.toml`. A value outside the floor and ceiling is clamped; an unknown key or
    /// trigger is a returned problem, for the boot notices.
    pub fn parse(root: &toml::Value) -> (LearningSettings, Vec<String>) {
        let mut s = LearningSettings::default();
        let mut problems = Vec::new();
        let Some(t) = root.get("learning").and_then(|v| v.as_table()) else { return (s, problems) };
        for k in t.keys() {
            if !["capture", "max_notes", "triggers", "retro_min_tasks", "exposure_randomization"].contains(&k.as_str()) {
                problems.push(format!("[learning] {}: not a setting (capture, max_notes, triggers, retro_min_tasks, exposure_randomization)", k));
            }
        }
        if let Some(v) = t.get("capture") {
            match v.as_bool() {
                Some(b) => s.capture = b,
                None => problems.push("[learning] capture: expected true or false".into()),
            }
        }
        if let Some(v) = t.get("exposure_randomization") {
            match v.as_bool() {
                Some(b) => s.exposure_randomization = b,
                None => problems.push("[learning] exposure_randomization: expected true or false".into()),
            }
        }
        if let Some(v) = t.get("max_notes") {
            match v.as_integer() {
                Some(n) => {
                    let c = (n.max(0) as usize).clamp(Self::MAX_NOTES_FLOOR, Self::MAX_NOTES_CEILING);
                    if c as i64 != n {
                        problems.push(format!("[learning] max_notes: {} is outside {}..={}; using {}", n, Self::MAX_NOTES_FLOOR, Self::MAX_NOTES_CEILING, c));
                    }
                    s.max_notes = c;
                }
                None => problems.push("[learning] max_notes: expected a whole number".into()),
            }
        }
        if let Some(v) = t.get("retro_min_tasks") {
            match v.as_integer() {
                Some(n) => {
                    let c = (n.max(0) as usize).clamp(Self::RETRO_TASKS_FLOOR, Self::RETRO_TASKS_CEILING);
                    if c as i64 != n {
                        problems.push(format!("[learning] retro_min_tasks: {} is outside {}..={}; using {}", n, Self::RETRO_TASKS_FLOOR, Self::RETRO_TASKS_CEILING, c));
                    }
                    s.retro_min_tasks = c;
                }
                None => problems.push("[learning] retro_min_tasks: expected a whole number".into()),
            }
        }
        if let Some(v) = t.get("triggers") {
            match v.as_array() {
                Some(a) => {
                    let mut on = BTreeSet::new();
                    for name in a.iter().filter_map(|x| x.as_str()) {
                        if TRIGGERS.contains(&name) {
                            on.insert(name.to_string());
                        } else {
                            problems.push(format!("[learning] triggers: `{}` is not a trigger ({})", name, TRIGGERS.join(", ")));
                        }
                    }
                    s.triggers = on;
                }
                None => problems.push("[learning] triggers: expected a list of names".into()),
            }
        }
        (s, problems)
    }
}

/// One candidate lesson, before it is written as a `learn.staged` event.
#[derive(Debug, Clone, PartialEq)]
pub struct StagedNote {
    pub trigger: &'static str,
    pub task_id: Option<String>,
    pub role: Option<String>,
    /// The `seq` of every event the note was built from.
    pub event_seqs: Vec<u64>,
    pub summary: String,
    /// The lowest tier among the sources: operator-typed text is `L5`; anything the daemon composed is `L3`; a task whose
    /// span read untrusted content (`span.taint`) caps it at that span's ceiling. Promotion refuses a note below `L4`.
    pub tier: Tier,
    /// Tells apart two notes made from one event (a verdict and its minority report).
    pub id_suffix: &'static str,
    /// Set only by the agent `note` tool (`specs/050` OD-5): the note stops being retrieved after this date.
    pub valid_until: Option<String>,
    /// Set only by the agent `note` tool (`specs/116` §2 item 1): what the note is about, one of `provisional_notes::KINDS`.
    pub note_kind: Option<&'static str>,
    /// The span of the event the note was made from, when it names one (`specs/058` §24.8 P1-2(a)): the writer `note_record` keeps.
    pub span_id: Option<String>,
}

impl StagedNote {
    /// The digest of what this note says and how far it is trusted (`specs/083` §5, `source_hash` on `learn.staged`).
    pub fn source_hash(&self) -> String {
        source_hash(self.trigger, &self.summary, self.tier.as_str())
    }

    /// The note's id: the `seq` of the event that triggered it, so a replay names it the same way.
    pub fn id(&self) -> String {
        format!("n{}{}", self.event_seqs.last().copied().unwrap_or(0), self.id_suffix)
    }

    pub fn to_event(&self, mission_id: &str) -> EventEnvelope {
        let mut payload = serde_json::json!({"id": self.id(), "trigger": self.trigger, "summary": self.summary, "event_seqs": self.event_seqs, "tier": self.tier.as_str()});
        if let Some(d) = &self.valid_until {
            payload["valid_until"] = serde_json::json!(d);
        }
        if let Some(k) = self.note_kind {
            payload["note_kind"] = serde_json::json!(k);
        }
        if let Some(span) = &self.span_id {
            payload["span_id"] = serde_json::json!(span);
        }
        // S3 (specs/083 §5): the digest a later dismissal is matched against.
        payload["source_hash"] = serde_json::json!(self.source_hash());
        let mut e = EventEnvelope::new(mission_id, "learn.staged", payload);
        e.task_id = self.task_id.clone();
        e.agent = self.role.clone();
        e
    }
}

/// What observing one event asks the log to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Capture {
    Note(StagedNote),
    /// A live note pushed out by the cap: write `learn.dropped` with reason `evicted`.
    Evict(String),
}

/// The claim a reply or a seat opens with: its first sentence, markup and line breaks aside, at most 200 characters.
pub fn first_sentence(text: &str) -> String {
    let line = text.lines().map(|l| l.trim().trim_start_matches(['#', '*', '>', '-', ' '])).find(|l| !l.is_empty()).unwrap_or("");
    let end = line.char_indices().find(|(i, c)| matches!(c, '.' | '!' | '?') && line[i + c.len_utf8()..].chars().next().is_none_or(char::is_whitespace)).map_or(line.len(), |(i, c)| i + c.len_utf8());
    let s = scrub(&line[..end]);
    if s.chars().count() > 200 {
        format!("{}…", s.chars().take(199).collect::<String>())
    } else {
        s
    }
}

/// Answers remembered for `answer.accepted`: the newest few tasks.
const OUTPUTS_KEPT: usize = 40;

/// Control characters out, so typed text cannot forge a line of the staged note's frontmatter.
fn scrub(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

fn clip(s: &str) -> String {
    let one: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.chars().count() <= MAX_SUMMARY {
        return one;
    }
    let mut t: String = one.chars().take(MAX_SUMMARY - 1).collect();
    t.push('…');
    t
}

// ── the `staged` knowledge-base zone (`specs/031` §3.1) ─────────────────────────────────────────────────────────

/// The kb `source_type` a note's tier maps to, so the zone's taint rules are the knowledge base's own.
pub fn source_type_for(tier: &str) -> &'static str {
    match tier {
        "L5" => "user_ratified",
        "L4" => "internal_empirical",
        "L3" => "internal_generated",
        "L2" => "federated_verified",
        "L1" => "federated_peer",
        _ => "external_untrusted",
    }
}

/// One note as a Markdown document for the knowledge base: labelled with where it came from and how far to trust it.
pub fn note_document(n: &LiveNote) -> String {
    let doc = note_document_plain(n);
    if n.trigger == "host_noted" { doc.replacen("# Staged note", "# Noted entry", 1) } else { doc }
}

fn note_document_plain(n: &LiveNote) -> String {
    format!(
        "---\nsource_type: {}\nauthor: daemon\nconfidence: low\nstatus: active\nkind: {}\n{}{}---\n# Staged note {}\n\nStaged note ({} · tier {} · {} · mission {}{}{}). A candidate lesson only: not ratified, not guidance.\n\n{}\n",
        source_type_for(&n.tier),
        n.kind(),
        if n.timestamp.is_empty() { String::new() } else { format!("created: {0}\nlast_confirmed: {0}\n", n.timestamp) },
        n.valid_until.as_ref().map(|d| format!("valid_until: {}\n", d)).unwrap_or_default(),
        n.id,
        n.trigger,
        n.tier,
        n.timestamp,
        n.mission,
        n.task_id.as_deref().map(|t| format!(" · task {}", t)).unwrap_or_default(),
        n.role.as_deref().map(|r| format!(" · {}", r)).unwrap_or_default(),
        n.summary
    )
}

fn plain(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

fn newest_event_mtime(mission_dir: &Path) -> Option<std::time::SystemTime> {
    std::fs::read_dir(mission_dir.join("events")).ok()?.flatten().filter_map(|e| e.metadata().and_then(|m| m.modified()).ok()).max()
}

/// Where a mission's staged notes are projected: `local/staged/<mission>` for a mission with no scope file (the
/// layout before `specs/058`), else the named project's `local/projects/<id>/staged/<mission>`. A mission whose scope
/// file names an id that is malformed, unregistered or a symlinked layer is routed nowhere: its notes are not written to
/// any layer, and never to home (`specs/058` §4.2).
fn staged_target(ws_dir: &Path, mission_dir: &Path, name: &str, registered: &Result<BTreeSet<String>, String>) -> Option<(Option<crate::scope::ProjectId>, std::path::PathBuf)> {
    let Ok(raw) = std::fs::read_to_string(mission_dir.join("scope")) else { return Some((None, ws_dir.join("local/staged").join(name))) };
    let id = crate::scope::ProjectId::parse(raw.trim()).ok()?;
    if id.as_str() != crate::scope::DEFAULT_PROJECT && !registered.as_ref().is_ok_and(|r| r.contains(id.as_str())) {
        return None;
    }
    let dir = crate::scope::layer_dir(ws_dir, &id).ok()?;
    Some((Some(id), dir.join("staged").join(name)))
}

/// Bring the staged zones in line with the mission logs: one Markdown file per live note, `<mission>/<id>.md`, under
/// `<ws>/local/staged/` or, for a mission scoped to a project (`<mission>/scope`), that project's layer. A projection,
/// like `status.md`: the logs are the truth, a failure here is ignored, and the knowledge base indexes the files as
/// zone `staged`. A mission whose log has not changed since it was last projected is not read again.
pub fn project_staged(ws_dir: &Path) {
    let out = ws_dir.join("local/staged");
    let projects = ws_dir.join("local/projects");
    let registered = crate::scope::registered_ids(ws_dir);
    if !delphi_core::sessions::roots(ws_dir).iter().any(|r| r.is_dir()) {
        let _ = std::fs::remove_dir_all(&out);
        sweep_project_staged(ws_dir, &projects, &BTreeMap::new());
        crate::note_record::forget(ws_dir, crate::note_record::STAGED, "staged");
        return;
    }
    let mut present = BTreeSet::new();
    let mut routed: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (name, dir) in delphi_core::sessions::dirs(ws_dir) {
        if !plain(&name) {
            continue;
        }
        let Some((project, target)) = staged_target(ws_dir, &dir, &name, &registered) else { continue };
        match &project {
            None => {
                present.insert(name.clone());
            }
            Some(id) => {
                routed.entry(id.as_str().to_string()).or_default().insert(name.clone());
            }
        }
        // `.synced-r1`: the stamp since each projected note has its row in `note_record` (`specs/058` §24.8 P1-2), so every mission is
        // projected once more after the record arrives.
        let stamp = target.join(".synced-r1");
        let fresh = match (std::fs::metadata(&stamp).and_then(|m| m.modified()).ok(), newest_event_mtime(&dir)) {
            (Some(s), Some(ev)) => s >= ev,
            (Some(_), None) => true,
            _ => false,
        };
        if fresh {
            continue;
        }
        let Ok(events) = delphi_core::log::replay(&dir) else { continue };
        let notes = live_notes(&name, &events);
        let prefix = project.as_ref().map(|p| format!("projects/{}/staged/{}", p.as_str(), name)).unwrap_or_else(|| format!("staged/{}", name));
        if notes.is_empty() {
            let _ = std::fs::remove_dir_all(&target);
            crate::note_record::forget(ws_dir, crate::note_record::STAGED, &prefix);
            continue;
        }
        if std::fs::create_dir_all(&target).is_err() {
            continue;
        }
        let mut keep = BTreeSet::new();
        // The writing span of each note, where its `learn.staged` event names one.
        let spans: BTreeMap<&str, &str> = events.iter().filter(|e| e.kind == "learn.staged").filter_map(|e| Some((e.payload["id"].as_str()?, e.payload["span_id"].as_str()?))).collect();
        // The stamp is written only when every note's row was: a mission whose record write failed is projected again next time.
        let mut recorded = true;
        for n in &notes {
            if !plain(&n.id) {
                continue;
            }
            let file = target.join(format!("{}.md", n.id));
            let doc = note_document(n);
            // `specs/058` §24.8 P1-2: the tier the daemon computed, from the chained log, bound to the bytes it projects. The row is
            // written before the file, so an index that reads the file between the two finds the row (or old bytes, which read `L0`).
            let tier = if is_host_trigger(&n.trigger) { Tier::L0 } else { Tier::parse(&n.tier).unwrap_or(Tier::L0) };
            let writer = crate::note_record::Writer { mission: Some(name.clone()), task: n.task_id.clone(), span: spans.get(n.id.as_str()).map(|s| s.to_string()) };
            recorded &= crate::note_record::record_or_log(ws_dir, crate::note_record::STAGED, &format!("{}/{}.md", prefix, n.id), doc.as_bytes(), tier, &writer);
            if std::fs::read_to_string(&file).ok().as_deref() != Some(doc.as_str()) {
                let _ = std::fs::write(&file, doc);
            }
            keep.insert(format!("{}.md", n.id));
        }
        if let Ok(old) = std::fs::read_dir(&target) {
            for f in old.flatten() {
                let fname = f.file_name().to_string_lossy().to_string();
                if fname.ends_with(".md") && !keep.contains(&fname) {
                    let _ = std::fs::remove_file(f.path());
                    crate::note_record::forget(ws_dir, crate::note_record::STAGED, &format!("{}/{}", prefix, fname));
                }
            }
        }
        if recorded {
            let _ = std::fs::write(&stamp, "");
        }
    }
    if let Ok(old) = std::fs::read_dir(&out) {
        for d in old.flatten().filter(|d| d.path().is_dir()) {
            if !present.contains(d.file_name().to_string_lossy().as_ref()) {
                let _ = std::fs::remove_dir_all(d.path());
                crate::note_record::forget(ws_dir, crate::note_record::STAGED, &format!("staged/{}", d.file_name().to_string_lossy()));
            }
        }
    }
    sweep_project_staged(ws_dir, &projects, &routed);
}

/// Remove a project layer's projected mission directories that no mission routes there any more.
fn sweep_project_staged(ws_dir: &Path, projects: &Path, routed: &BTreeMap<String, BTreeSet<String>>) {
    let Ok(layers) = std::fs::read_dir(projects) else { return };
    for layer in layers.flatten() {
        let id = layer.file_name().to_string_lossy().to_string();
        if crate::scope::ProjectId::parse(&id).is_err() || layer.file_type().map(|t| t.is_symlink()).unwrap_or(true) {
            continue;
        }
        let Ok(old) = std::fs::read_dir(layer.path().join("staged")) else { continue };
        for d in old.flatten().filter(|d| d.file_type().map(|t| t.is_dir()).unwrap_or(false)) {
            if !routed.get(&id).is_some_and(|m| m.contains(d.file_name().to_string_lossy().as_ref())) {
                let _ = std::fs::remove_dir_all(d.path());
                crate::note_record::forget(ws_dir, crate::note_record::STAGED, &format!("projects/{}/staged/{}", id, d.file_name().to_string_lossy()));
            }
        }
    }
}

/// A card reason the daemon or a headless run wrote, not a person: never a lesson.
fn machine_reason(r: &str) -> bool {
    ["headless run:", "blocked by the hook", "the task was cancelled", "the daemon restarted"].iter().any(|p| r.starts_with(p))
}

/// Explicit cues only (`specs/031` §11 Q1): a message that opens by saying no, stop or don't. Its precision is measured in
/// training mode before this widens.
pub fn is_correction(prompt: &str) -> bool {
    let p = prompt.trim_start().to_lowercase();
    p.chars().count() >= 8 && ["no,", "no.", "no ", "don't ", "do not ", "stop ", "that's wrong", "that is wrong", "that's not", "that is not", "wrong,", "actually,", "not like that", "undo "].iter().any(|c| p.starts_with(c))
}

/// Cheap per-mission capture state. Feed it every event of the mission in order (the log, then each new append); it
/// answers with the notes to stage. No I/O, no model call, and a `learn.*` event never triggers another.
#[derive(Debug, Default)]
pub struct Stager {
    settings: LearningSettings,
    /// Highest `build.attempt` per task.
    attempts: BTreeMap<String, u32>,
    /// The lowest tier ceiling a task's spans reached (`span.taint`).
    ceiling: BTreeMap<String, Tier>,
    /// `seq` of the attempt-2-or-3 event per task still waiting to see whether the task finishes.
    retried: BTreeMap<String, u64>,
    tasks_seen: u32,
    /// `note` tool calls kept per task.
    agent_notes: BTreeMap<String, u32>,
    /// Ids of live notes, oldest first.
    live: std::collections::VecDeque<String>,
    /// Subject keys of the capture-on-contact candidates already staged, so the same claim is not staged twice.
    contact_seen: std::collections::BTreeSet<String>,
    /// The opening sentence of each task's last answer, newest last, for `answer.accepted`.
    outputs: std::collections::VecDeque<(String, String)>,
    /// Notes the operator dropped, so a non-contact claim is not offered again unchanged (`specs/083` §5).
    dismissed: Dismissals,
}

impl Stager {
    pub fn new(settings: LearningSettings) -> Stager {
        Stager { settings, ..Default::default() }
    }

    pub fn set_settings(&mut self, settings: LearningSettings) {
        self.settings = settings;
    }

    /// Rebuild the state from a mission's events. Notes already in the log are not repeated; the returned state only
    /// remembers them, so the cap holds across a restart.
    pub fn replay(settings: LearningSettings, events: &[EventEnvelope]) -> Stager {
        let mut s = Stager::new(LearningSettings { capture: false, ..settings.clone() });
        for e in events {
            s.observe(e);
        }
        s.settings = settings;
        s
    }

    fn on(&self, trigger: &str) -> bool {
        self.settings.capture && self.settings.triggers.contains(trigger)
    }

    /// The tier a note from `task` may claim: `base`, lowered to the task's span ceiling.
    fn tier(&self, task: Option<&str>, base: Tier) -> Tier {
        task.and_then(|t| self.ceiling.get(t)).map_or(base, |c| base.min(*c))
    }

    /// One capture-on-contact candidate, unless the trigger is off, the mission's cap is reached, or the claim is already staged.
    fn contact(&mut self, e: &EventEnvelope, trigger: &'static str, summary: String, base: Tier, id_suffix: &'static str) -> Option<Capture> {
        let task = e.task_id.as_deref();
        let summary = clip(&scrub(&summary));
        let key = subject_key(trigger, &summary);
        if !self.on(trigger) || self.contact_seen.len() >= CONTACT_CAP || !self.contact_seen.insert(key) {
            return None;
        }
        Some(Capture::Note(StagedNote { trigger, task_id: task.map(String::from), role: e.agent.clone(), event_seqs: vec![e.seq], summary, tier: self.tier(task, base), id_suffix, valid_until: None, note_kind: None, span_id: e.span_id.clone() }))
    }

    pub fn observe(&mut self, e: &EventEnvelope) -> Vec<Capture> {
        let task = e.task_id.as_deref();
        let mk = |s: &Stager, trigger: &'static str, summary: String, seqs: Vec<u64>, base: Tier| {
            Capture::Note(StagedNote { trigger, task_id: task.map(String::from), role: e.agent.clone(), event_seqs: seqs, summary: clip(&summary), tier: s.tier(task, base), id_suffix: "", valid_until: None, note_kind: None, span_id: e.span_id.clone() })
        };
        let mut out = Vec::new();
        match e.kind.as_str() {
            "learn.staged" => {
                self.dismissed.see(e);
                // A live capture is counted when it is decided; its own event arrives here a moment later.
                if let Some(id) = e.payload["id"].as_str().filter(|id| !self.live.iter().any(|l| l == id)) {
                    self.live.push_back(id.to_string());
                    if let Some(t) = e.payload["trigger"].as_str().filter(|t| is_contact(t)) {
                        self.contact_seen.insert(subject_key(t, e.payload["summary"].as_str().unwrap_or("")));
                    }
                }
                return out;
            }
            "learn.dropped" => {
                self.dismissed.see(e);
                if let Some(id) = e.payload["id"].as_str() {
                    self.live.retain(|l| l != id);
                }
                return out;
            }
            // Kept in the provisional tier (`specs/116` §2 item 2): it leaves by expiry, not by crowding, so it no longer counts
            // toward `max_notes` and is never evicted. The per-task and per-mission caps counted it when it was staged.
            crate::provisional_notes::EVENT => {
                if let Some(id) = e.payload["id"].as_str() {
                    self.live.retain(|l| l != id);
                }
                return out;
            }
            // The `note` tool's request. It is the one `learn.*` event that makes a note; the note it makes is `learn.staged`.
            "learn.note" => {
                let kept = task.map(|t| self.agent_notes.entry(t.to_string()).or_insert(0));
                let allowed = kept.is_none_or(|n| {
                    *n += 1;
                    *n <= AGENT_NOTES_PER_TASK
                });
                let text = e.payload["text"].as_str().unwrap_or("").trim();
                if allowed && self.on("agent_note") && !text.is_empty() {
                    // Never above L3, whatever the payload claims.
                    let base = e.payload["tier"].as_str().and_then(Tier::parse).unwrap_or(Tier::L3).min(Tier::L3);
                    out.push(mk(self, "agent_note", text.to_string(), vec![e.seq], base));
                    if let Some(Capture::Note(n)) = out.last_mut() {
                        n.valid_until = e.payload["valid_until"].as_str().filter(|d| crate::frontmatter::entry_date_ok(d)).map(|d| d[..10].to_string());
                        // Only a word of the fixed list; anything else is left out and the note is filed as the narrowest kind.
                        n.note_kind = crate::provisional_notes::KINDS.into_iter().find(|k| e.payload["kind"].as_str() == Some(*k));
                    }
                }
            }
            k if k.starts_with("learn.") => return out,
            // Capture on contact (`specs/052` KS-2): the claim is a sentence the daemon already holds or one the operator typed.
            // Nothing here asks the operator anything, calls a model, or promotes: it stages a `noted` candidate.
            "council.verdict" => {
                // A host Panel's seats and verdict are the host's words (spec 086 section 15): staged at L0 and named as such, never as
                // "the Council's". A daemon Council is unchanged.
                let panel = e.payload["venue"] == "panel";
                let (who, base) = if panel { ("The host Panel's", Tier::L0) } else { ("The Council's", Tier::L3) };
                let decision = e.payload["decision"].as_str().unwrap_or("").trim();
                if !decision.is_empty() {
                    out.extend(self.contact(e, "council_verdict", format!("{} verdict{}: {}", who, if panel { " (host-reported)" } else { "" }, decision), base, ""));
                }
                let minority: Vec<String> = e.payload["unresolved"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|u| u["title"].as_str().map(|t| format!("{} ({})", t.trim(), u["severity"].as_str().unwrap_or("?"))))
                    .take(MINORITY_ITEMS)
                    .collect();
                for (i, c) in e.payload["claims"].as_array().into_iter().flatten().take(MAX_SEAT_CLAIMS).enumerate() {
                    let (seat, claim) = (c["seat"].as_str().unwrap_or("a seat"), c["claim"].as_str().unwrap_or("").trim());
                    if !claim.is_empty() {
                        let suffix: &'static str = ["c0", "c1", "c2", "c3", "c4", "c5", "c6", "c7"][i];
                        out.extend(self.contact(e, "council_claim", format!("{} said in {}: {}", seat, if panel { "a host Panel (host-reported)" } else { "Council" }, claim), base, suffix));
                    }
                }
                if !minority.is_empty() {
                    out.extend(self.contact(e, "council_minority", format!("{} Minority Report left unresolved: {}", who, minority.join("; ")), base, "m"));
                }
            }
            "task.output" => {
                if let (Some(t), Some(text)) = (task, e.payload["text"].as_str().filter(|_| e.payload["status"] != "escalated")) {
                    self.outputs.retain(|(id, _)| id != t);
                    self.outputs.push_back((t.to_string(), first_sentence(text)));
                    while self.outputs.len() > OUTPUTS_KEPT {
                        self.outputs.pop_front();
                    }
                }
            }
            // The operator kept an answer (`/pin`, `/export`): its opening sentence is a candidate claim.
            "answer.accepted" => {
                let claim = task.and_then(|t| self.outputs.iter().find(|(id, _)| id == t)).map(|(_, c)| c.clone()).unwrap_or_default();
                if !claim.is_empty() {
                    out.extend(self.contact(e, "accepted_answer", format!("An answer the operator kept: {}", claim), Tier::L3, ""));
                }
            }
            // A research run that kept something; the entries themselves are in the `research` zone.
            "research.finished" => {
                let (new, updated) = (e.payload["new"].as_u64().unwrap_or(0), e.payload["updated"].as_u64().unwrap_or(0));
                let topic = e.payload["topic"].as_str().unwrap_or("").trim();
                if new + updated > 0 && !topic.is_empty() {
                    out.extend(self.contact(e, "research_run", format!("A research run on \"{}\" kept {} new and {} updated entries.", topic, new, updated), Tier::L3, ""));
                }
            }
            "decision.resolved" => {
                // Only a decision the operator wrote a reason for says anything; a bare click is not a claim.
                let note = e.payload["note"].as_str().unwrap_or("").trim();
                if !note.is_empty() {
                    let choice = e.payload["choice_id"].as_str().unwrap_or("a choice");
                    out.extend(self.contact(e, "decision_resolved", format!("The operator resolved a decision ({}): {}", choice, note), Tier::L5, ""));
                }
            }
            "span.taint" => {
                if let (Some(t), Some(c)) = (task, e.payload["ceiling"].as_str().and_then(Tier::parse)) {
                    let slot = self.ceiling.entry(t.to_string()).or_insert(c);
                    *slot = (*slot).min(c);
                }
            }
            "task.created" => {
                let prompt = e.payload["prompt"].as_str().unwrap_or("");
                // A correction needs something to correct: an earlier task in this mission, and an explicit cue.
                if self.tasks_seen > 0 && self.on("correction") && is_correction(prompt) {
                    out.push(mk(self, "correction", format!("The operator corrected the team: {}", prompt), vec![e.seq], Tier::L5));
                }
                self.tasks_seen += 1;
            }
            "approval.resolved" if e.payload["resolution"] == "denied" && self.on("denied_card") => {
                let reason = e.payload["reason"].as_str().unwrap_or("").trim();
                if !reason.is_empty() && !machine_reason(reason) {
                    out.push(mk(self, "denied_card", format!("A card was denied: {}", reason), vec![e.seq], Tier::L5));
                }
            }
            "build.attempt" => {
                if let Some(t) = task {
                    let n = e.payload["attempt"].as_u64().unwrap_or(0) as u32;
                    let top = self.attempts.entry(t.to_string()).or_insert(0);
                    *top = (*top).max(n);
                    if (2..=3).contains(&n) {
                        self.retried.entry(t.to_string()).or_insert(e.seq);
                    }
                }
            }
            "decision.reverted" if self.on("rejected_decision") => {
                let path = e.payload["path"].as_str().unwrap_or("a file");
                out.push(mk(self, "rejected_decision", format!("A provisional decision about {} was rejected at review.", path), vec![e.seq], Tier::L3));
            }
            "task.completed" => {
                let tried = task.and_then(|t| self.attempts.get(t)).copied().unwrap_or(0);
                if e.payload["status"] == "escalated" {
                    if self.on("escalation") {
                        let reason = e.payload["reason"].as_str().unwrap_or("").trim();
                        let reason = if reason.is_empty() { "no reason recorded" } else { reason };
                        out.push(mk(self, "escalation", format!("A task was escalated to the operator after {} build attempt(s): {}", tried, reason), vec![e.seq], Tier::L3));
                    }
                } else if let Some(first) = task.and_then(|t| self.retried.remove(t)) {
                    if self.on("recovery") {
                        out.push(mk(self, "recovery", format!("A task passed on build attempt {} after earlier attempts failed.", tried), vec![first, e.seq], Tier::L3));
                    }
                }
            }
            _ => {}
        }
        // A claim the operator dropped is not offered again while it is unchanged (`specs/083` §5). Contact claims have
        // their own memory (`contact_seen`) and are not asked.
        let now = delphi_core::time::parse_rfc3339(&e.timestamp);
        out.retain(|c| match c {
            Capture::Note(n) if !is_contact(n.trigger) => {
                let (key, hash) = (claim_key(n.trigger, &n.summary), n.source_hash());
                let offer = self.dismissed.offer(&key, &hash, now);
                if offer {
                    self.dismissed.note_staged(&n.id(), key, hash);
                }
                offer
            }
            _ => true,
        });
        // The cap counts live notes including the ones about to be written; the oldest go first.
        let new = out.len();
        let mut evict = Vec::new();
        for _ in 0..(self.live.len() + new).saturating_sub(self.settings.max_notes) {
            match self.live.pop_front() {
                Some(id) => evict.push(Capture::Evict(id)),
                None => break,
            }
        }
        for c in &out {
            if let Capture::Note(n) = c {
                self.live.push_back(n.id());
            }
        }
        evict.extend(out);
        evict
    }
}

// ── S3a: dismissed-claim memory (`specs/083` §5) ────────────────────────────────────────────────────────────────

/// A dismissal holds for this long; after it the claim is offered once more (`specs/083` §5).
pub const DISMISSAL_WINDOW_SECS: i64 = 90 * 86_400;

fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// A host note's summary is `[label] text (evidence: e)`; its claim is the text alone, so new evidence for the same text
/// is a changed source, not a new claim.
fn host_parts(summary: &str) -> (String, String) {
    const EV: &str = " (evidence: ";
    let body = summary.strip_prefix('[').and_then(|r| r.split_once("] ")).map_or(summary, |(_, b)| b);
    match body.rfind(EV) {
        Some(i) => (body[..i].to_string(), body[i + EV.len()..].trim_end().trim_end_matches(')').to_string()),
        None => (body.to_string(), String::new()),
    }
}

/// The subject a dismissal is keyed by: the claim, case and spacing aside.
pub fn claim_key(trigger: &str, summary: &str) -> String {
    if trigger == "host_note" {
        format!("host_note:{}", norm(&host_parts(summary).0))
    } else {
        subject_key(trigger, summary)
    }
}

/// `source_hash` of a `learn.staged` payload: SHA-256 (hex) of the claim, its evidence (host notes only) and its tier. The
/// same claim with other evidence, or a higher tier, hashes differently, so a dismissal does not hide it.
pub fn source_hash(trigger: &str, summary: &str, tier: &str) -> String {
    use sha2::{Digest, Sha256};
    let evidence = if trigger == "host_note" { norm(&host_parts(summary).1) } else { String::new() };
    Sha256::digest(format!("{}\n{}\n{}", claim_key(trigger, summary), evidence, tier).as_bytes()).iter().map(|b| format!("{:02x}", b)).collect()
}

/// What the operator dropped, rebuilt from the log. A dropped claim is held until its source changes or its window ends.
/// Contact claims are not here: `contact_seen` already keeps them from coming back.
#[derive(Debug, Default, Clone)]
pub struct Dismissals {
    /// `id -> (claim key, source hash)` of every non-contact note staged.
    staged: BTreeMap<String, (String, String)>,
    /// `claim key -> (source hash, start of the window)`. A window without a time (an unreadable stamp) never ends.
    held: BTreeMap<String, (String, Option<i64>)>,
}

impl Dismissals {
    /// Feed it a mission's `learn.staged` and `learn.dropped` events in order. An eviction by the note cap is not a dismissal.
    pub fn see(&mut self, e: &EventEnvelope) {
        match e.kind.as_str() {
            "learn.staged" => {
                let (Some(id), Some(trigger)) = (e.payload["id"].as_str(), e.payload["trigger"].as_str()) else { return };
                if is_contact(trigger) {
                    return;
                }
                let summary = e.payload["summary"].as_str().unwrap_or("");
                let hash = e.payload["source_hash"].as_str().map(String::from).unwrap_or_else(|| source_hash(trigger, summary, e.payload["tier"].as_str().unwrap_or("L0")));
                let key = claim_key(trigger, summary);
                // A note staged after a dismissal is the claim's re-offer: it starts the next window (or, if its source
                // changed, ends the dismissal).
                if let Some((held_hash, since)) = self.held.get_mut(&key) {
                    if *held_hash == hash {
                        *since = delphi_core::time::parse_rfc3339(&e.timestamp).or(*since);
                    } else {
                        self.held.remove(&key);
                    }
                }
                self.note_staged(id, key, hash);
            }
            "learn.dropped" if e.payload["reason"] != "evicted" => {
                if let Some((key, hash)) = e.payload["id"].as_str().and_then(|id| self.staged.get(id)).cloned() {
                    self.held.insert(key, (hash, delphi_core::time::parse_rfc3339(&e.timestamp)));
                }
            }
            _ => {}
        }
    }

    /// Remember a note staged just now (a live capture is not observed again as an event).
    pub fn note_staged(&mut self, id: &str, key: String, hash: String) {
        self.staged.insert(id.to_string(), (key, hash));
    }

    /// May the claim be staged at `now`? A changed source always may. An unchanged one may once its window is over, and
    /// that offer starts the next window, so a poisoned claim comes back at most once per window.
    pub fn offer(&mut self, key: &str, hash: &str, now: Option<i64>) -> bool {
        let Some((held_hash, since)) = self.held.get_mut(key) else { return true };
        if held_hash != hash {
            self.held.remove(key);
            return true;
        }
        match (*since, now) {
            (Some(a), Some(n)) if n - a >= DISMISSAL_WINDOW_SECS => {
                *since = Some(n);
                true
            }
            _ => false,
        }
    }
}

/// Would a host note be a claim the operator already dropped from this log, unchanged and inside its window? Hosts stage
/// notes without the `Stager`, so `host_stage` asks here against the host session's own mission.
pub fn host_note_dismissed(events: &[EventEnvelope], summary: &str, tier: &str, now: Option<i64>) -> bool {
    let mut d = Dismissals::default();
    events.iter().for_each(|e| d.see(e));
    !d.offer(&claim_key("host_note", summary), &source_hash("host_note", summary, tier), now)
}

// ── S3b: recurrence count and seat-keyed claims (`specs/083` §5) ─────────────────────────────────────────────────

/// Notes a host wrote (`host_note`, `host_summary`, `host_transcript`, `host_kb_entry`): the host chose their session ids.
pub fn is_host_trigger(trigger: &str) -> bool {
    trigger.starts_with("host_")
}

/// A host session's mission (`host-<session>`): its id was chosen by the host, not assigned by the daemon.
fn host_mission(id: &str) -> bool {
    id.starts_with("host-")
}

/// Which missions staged each claim, read from the logs at display time. Nothing is stored.
#[derive(Debug, Default, Clone)]
pub struct Recurrence {
    by_key: BTreeMap<String, BTreeSet<String>>,
}

impl Recurrence {
    /// Add one mission's `learn.staged` events. A host-written claim counts host missions; every other claim counts only
    /// daemon-assigned ones, so a host cannot raise the count of a claim the daemon composed. A dropped note still
    /// counts: the claim was produced there. Several notes of one claim in one mission count once.
    pub fn add_mission(&mut self, mission: &str, events: &[EventEnvelope]) {
        for e in events.iter().filter(|e| e.kind == "learn.staged") {
            let Some(trigger) = e.payload["trigger"].as_str() else { continue };
            if is_host_trigger(trigger) != host_mission(mission) {
                continue;
            }
            self.by_key.entry(claim_key(trigger, e.payload["summary"].as_str().unwrap_or(""))).or_default().insert(mission.to_string());
        }
    }

    /// How many missions produced this claim (at least 1).
    pub fn count(&self, trigger: &str, summary: &str) -> usize {
        self.by_key.get(&claim_key(trigger, summary)).map_or(1, |m| m.len().max(1))
    }
}

/// The count as the operator reads it: a host's is a report, not a measurement.
pub fn count_label(trigger: &str, count: usize) -> String {
    let s = if count == 1 { "" } else { "s" };
    if is_host_trigger(trigger) {
        format!("reported by {count} host session{s}")
    } else {
        format!("{count} mission{s}")
    }
}

/// Order notes by how often they recur, most first. A note a host wrote never ranks above one the operator's own work
/// produced, whatever its count. The sort is stable, so equal counts keep the order given.
pub fn order_by_recurrence(notes: &mut [LiveNote], r: &Recurrence) {
    notes.sort_by_key(|n| (is_host_trigger(&n.trigger), std::cmp::Reverse(r.count(&n.trigger, &n.summary))));
}

/// One live claim that more than one mission produced.
#[derive(Debug, Clone, PartialEq)]
pub struct Recurring {
    pub trigger: String,
    pub summary: String,
    /// The role a `council_claim` is keyed to (the seat that said it); `None` for every other trigger.
    pub seat: Option<String>,
    pub count: usize,
    pub label: String,
    pub refs: Vec<String>,
}

impl Recurring {
    pub fn to_json(&self) -> serde_json::Value {
        serde_json::json!({"trigger": self.trigger, "summary": self.summary, "seat": self.seat, "count": self.count, "label": self.label, "refs": self.refs})
    }
}

/// The seat a `council_claim` summary names (`<seat> said in Council: <claim>`, a role ID).
pub fn seat_of(trigger: &str, summary: &str) -> Option<String> {
    if trigger != "council_claim" {
        return None;
    }
    summary.split_once(" said in Council: ").map(|(s, _)| s.to_string()).filter(|s| !s.is_empty())
}

/// The live notes that recur (two missions or more). Operator-side claims come first, then host reports; Council claims
/// sit together by seat; the rest by count. A display only: nothing here stages, proposes or writes a rule.
pub fn recurring(notes: &[LiveNote], r: &Recurrence) -> Vec<Recurring> {
    let mut by: BTreeMap<String, Recurring> = BTreeMap::new();
    for n in notes {
        let count = r.count(&n.trigger, &n.summary);
        if count < 2 {
            continue;
        }
        by.entry(claim_key(&n.trigger, &n.summary))
            .or_insert_with(|| Recurring { trigger: n.trigger.clone(), summary: n.summary.clone(), seat: seat_of(&n.trigger, &n.summary), count, label: count_label(&n.trigger, count), refs: Vec::new() })
            .refs
            .push(n.reference());
    }
    let mut out: Vec<Recurring> = by.into_values().collect();
    let rank = |x: &Recurring| (is_host_trigger(&x.trigger), x.seat.is_none(), x.seat.clone(), std::cmp::Reverse(x.count), x.summary.clone());
    out.sort_by_key(rank);
    out
}

/// Read every mission's log once: the live notes (newest first) and the recurrence index. Read-only, so it is safe while a
/// daemon holds a mission open.
pub fn scan(ws_dir: &Path) -> (Vec<LiveNote>, Recurrence) {
    let (mut notes, mut r) = (Vec::new(), Recurrence::default());
    for (id, path) in delphi_core::sessions::dirs(ws_dir) {
        let Ok(events) = delphi_core::log::replay(&path) else { continue };
        r.add_mission(&id, &events);
        notes.extend(live_notes(&id, &events));
    }
    notes.sort_by(|a, b| b.timestamp.cmp(&a.timestamp).then_with(|| b.reference().cmp(&a.reference())));
    (notes, r)
}

/// The recurring claims among the workspace's live notes (`/retro`, `delphi retro`).
pub fn recurring_in(ws_dir: &Path) -> Vec<Recurring> {
    let (notes, r) = scan(ws_dir);
    recurring(&notes, &r)
}

/// Text lines for the recurring claims, shared by `/retro` and `delphi retro`.
pub fn render_recurring(items: &[Recurring]) -> String {
    let mut out = String::new();
    for x in items {
        let seat = x.seat.as_deref().map(|s| format!("[{s}] ")).unwrap_or_default();
        out.push_str(&format!("  {}x {}{}  ({}: {})\n", x.count, seat, x.summary, x.trigger, x.label));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn ev(task: Option<&str>, kind: &str, payload: Value) -> EventEnvelope {
        let mut e = EventEnvelope::new("m_1", kind, payload);
        e.task_id = task.map(String::from);
        e
    }

    #[test]
    fn a_first_pass_build_is_done_on_attempt_one_with_nothing_denied() {
        let evs = vec![
            ev(Some("t1"), "snapshot.loaded", json!({"rules": [{"scope": "release", "id": "H-001"}, {"scope": "workspace-lessons", "id": "L-BLD-001"}]})),
            ev(Some("t1"), "build.attempt", json!({"attempt": 1})),
            ev(Some("t1"), "agent.usage", json!({"cost_usd": 0.25})),
            ev(Some("t1"), "agent.usage", json!({"cost_usd": 0.5})),
            ev(Some("t1"), "task.completed", json!({"status": "done"})),
        ];
        let r = task_records(&evs);
        assert_eq!(r.len(), 1);
        assert!(r[0].first_pass() && r[0].cost_usd == 0.75);
        assert_eq!(r[0].rules.len(), 2);
    }

    #[test]
    fn retries_denials_reverts_and_escalation_are_not_first_pass() {
        let done = json!({"status": "done"});
        let b = || ev(Some("t"), "build.attempt", json!({}));
        let retried = task_records(&[b(), b(), ev(Some("t"), "task.completed", done.clone())]);
        assert!(!retried[0].first_pass() && retried[0].attempts == 2);
        let denied = task_records(&[b(), ev(Some("t"), "approval.resolved", json!({"resolution": "denied"})), ev(Some("t"), "task.completed", done.clone())]);
        assert!(!denied[0].first_pass() && denied[0].denied_cards == 1);
        let approved = task_records(&[b(), ev(Some("t"), "approval.resolved", json!({"resolution": "approved"})), ev(Some("t"), "task.completed", done.clone())]);
        assert!(approved[0].first_pass(), "an approved card is not a rejection");
        let reverted = task_records(&[b(), ev(Some("t"), "decision.reverted", json!({})), ev(Some("t"), "task.completed", done)]);
        assert!(!reverted[0].first_pass() && reverted[0].reverted_decisions == 1);
        let esc = task_records(&[b(), ev(Some("t"), "task.completed", json!({"status": "escalated", "reason": "budget"}))]);
        assert_eq!(esc[0].outcome, Outcome::Escalated);
        assert!(!esc[0].first_pass());
    }

    #[test]
    fn spans_of_one_task_pool_their_rules_once_and_tasks_stay_apart() {
        let loaded = |t: &str| ev(Some(t), "snapshot.loaded", json!({"rules": [{"scope": "release", "id": "H-001"}]}));
        let evs = vec![loaded("a"), loaded("a"), loaded("b"), ev(None, "mission.note", json!({})), ev(Some("a"), "task.failed", json!({"error": "x"})), ev(Some("b"), "task.cancelled", json!({}))];
        let r = task_records(&evs);
        assert_eq!(r.iter().map(|t| t.task_id.as_str()).collect::<Vec<_>>(), vec!["a", "b"]);
        assert_eq!(r[0].rules.len(), 1);
        assert_eq!((r[0].outcome.clone(), r[1].outcome.clone()), (Outcome::Failed, Outcome::Cancelled));
    }

    #[test]
    fn a_task_with_no_terminal_event_is_open() {
        assert_eq!(task_records(&[ev(Some("t"), "snapshot.loaded", json!({"rules": []}))])[0].outcome, Outcome::Open);
    }

    // ── L1 ──

    fn at(seq: u64, task: Option<&str>, kind: &str, payload: Value) -> EventEnvelope {
        let mut e = ev(task, kind, payload);
        e.seq = seq;
        e
    }

    /// Run `events` through a fresh stager and keep only the notes.
    fn stage(events: &[EventEnvelope]) -> Vec<StagedNote> {
        let mut s = Stager::new(LearningSettings::default());
        events.iter().flat_map(|e| s.observe(e)).filter_map(|c| if let Capture::Note(n) = c { Some(n) } else { None }).collect()
    }

    #[test]
    fn a_denied_card_with_a_reason_is_one_operator_note() {
        let n = stage(&[at(5, Some("t1"), "approval.resolved", json!({"resolution": "denied", "reason": "never touch the lockfile", "by": "console"}))]);
        assert_eq!(n.len(), 1);
        assert_eq!((n[0].trigger, n[0].tier, n[0].event_seqs.clone(), n[0].id()), ("denied_card", Tier::L5, vec![5], "n5".into()));
        assert!(n[0].summary.contains("never touch the lockfile"));
    }

    #[test]
    fn denials_nobody_typed_are_not_lessons() {
        for reason in ["", "  ", "headless run: --on-card deny", "blocked by the hook `x`: no", "the daemon restarted; asked again"] {
            assert!(stage(&[at(1, Some("t"), "approval.resolved", json!({"resolution": "denied", "reason": reason}))]).is_empty(), "{:?}", reason);
        }
        assert!(stage(&[at(1, Some("t"), "approval.resolved", json!({"resolution": "approved", "reason": "fine"}))]).is_empty());
    }

    #[test]
    fn a_correction_needs_an_earlier_task_and_an_explicit_cue() {
        let first = at(1, Some("t1"), "task.created", json!({"prompt": "no, wait, do it for me"}));
        assert!(stage(std::slice::from_ref(&first)).is_empty(), "nothing before it to correct");
        let n = stage(&[first, at(9, Some("t2"), "task.created", json!({"prompt": "No, use the existing helper instead"}))]);
        assert_eq!(n.len(), 1);
        assert_eq!((n[0].trigger, n[0].tier), ("correction", Tier::L5));
        let plain = stage(&[at(1, Some("t1"), "task.created", json!({"prompt": "add a flag"})), at(2, Some("t2"), "task.created", json!({"prompt": "now add a test too"}))]);
        assert!(plain.is_empty());
    }

    #[test]
    fn recovery_is_noted_once_when_the_task_finishes_after_attempt_two_or_three() {
        let evs = |last: Value| {
            vec![
                at(1, Some("t"), "build.attempt", json!({"attempt": 1})),
                at(2, Some("t"), "build.attempt", json!({"attempt": 2})),
                at(3, Some("t"), "build.attempt", json!({"attempt": 3})),
                at(4, Some("t"), "task.completed", last),
            ]
        };
        let n = stage(&evs(json!({"status": "done"})));
        assert_eq!(n.len(), 1);
        assert_eq!((n[0].trigger, n[0].event_seqs.clone(), n[0].tier), ("recovery", vec![2, 4], Tier::L3));
        let first_try = stage(&[at(1, Some("t"), "build.attempt", json!({"attempt": 1})), at(2, Some("t"), "task.completed", json!({"status": "done"}))]);
        assert!(first_try.is_empty());
        let esc = stage(&evs(json!({"status": "escalated", "reason": "gates failed"})));
        assert_eq!(esc.iter().map(|n| n.trigger).collect::<Vec<_>>(), vec!["escalation"], "an escalated task did not recover");
        assert!(esc[0].summary.contains("3 build attempt") && esc[0].summary.contains("gates failed"));
    }

    #[test]
    fn a_rejected_provisional_decision_is_noted() {
        let n = stage(&[at(7, Some("t"), "decision.reverted", json!({"decision_id": "d", "path": "src/a.rs"}))]);
        assert_eq!((n.len(), n[0].trigger), (1, "rejected_decision"));
        assert!(n[0].summary.contains("src/a.rs"));
    }

    #[test]
    fn a_note_from_a_task_that_read_untrusted_content_stays_below_empirical() {
        let canary = "CANARY-9f3a";
        let n = stage(&[
            at(1, Some("t"), "span.taint", json!({"ceiling": "L0", "cause": "web"})),
            at(2, Some("t"), "tool.result", json!({"name": "web_fetch", "text": canary})),
            at(3, Some("t"), "approval.resolved", json!({"resolution": "denied", "reason": "not that way"})),
        ]);
        assert_eq!(n.len(), 1);
        assert!(n[0].tier < Tier::L4, "tainted: {:?}", n[0].tier);
        assert!(!n[0].summary.contains(canary) && !serde_json::to_string(&n[0].to_event("m")).unwrap().contains(canary), "tool output never reaches a note");
        let other = stage(&[at(1, Some("a"), "span.taint", json!({"ceiling": "L0"})), at(2, Some("b"), "approval.resolved", json!({"resolution": "denied", "reason": "no"}))]);
        assert_eq!(other[0].tier, Tier::L5, "another task's taint does not leak");
    }

    #[test]
    fn contact_capture_stages_a_verdict_its_minority_report_and_a_typed_reason_once_and_silently() {
        let verdict = json!({"decision": "build the table", "unresolved": [{"severity": "P1", "seat": "red_team", "title": "no index"}]});
        let evs = [
            at(1, None, "council.verdict", verdict.clone()),
            at(2, None, "council.verdict", verdict),
            at(3, None, "decision.resolved", json!({"id": "rd_1", "choice_id": "approve", "note": "ship it\u{7}\nstatus: active"})),
            at(4, None, "decision.resolved", json!({"id": "rd_2", "choice_id": "approve", "note": ""})),
        ];
        let n = stage(&evs);
        let kinds: Vec<_> = n.iter().map(|n| (n.trigger, n.id())).collect();
        assert_eq!(kinds, vec![("council_verdict", "n1".to_string()), ("council_minority", "n1m".to_string()), ("decision_resolved", "n3".to_string())], "a repeat and a bare click stage nothing");
        assert!(n[1].summary.contains("no index (P1)") && n[2].tier == Tier::L5 && n[0].tier == Tier::L3);
        assert!(!n[2].summary.contains('\n') && !n[2].summary.contains('\u{7}'), "typed text cannot forge a line");
    }

    #[test]
    fn a_host_panels_verdict_claims_and_dissent_stage_at_l0_and_say_they_are_the_hosts_words() {
        let verdict = json!({"venue": "panel", "decision": "build the table", "claims": [{"seat": "architect", "claim": "A table is enough."}], "unresolved": [{"severity": "P1", "seat": "red-team", "title": "no index"}]});
        let n = stage(&[at(1, None, "council.verdict", verdict)]);
        assert_eq!(n.len(), 3, "the verdict, one claim, the minority report");
        for note in &n {
            assert_eq!(note.tier, Tier::L0, "{}: a Panel's seat text is the host's, so it is never staged above L0", note.summary);
            assert!(note.summary.contains("host Panel") && !note.summary.starts_with("The Council"), "{}", note.summary);
        }
        // A daemon Council is unchanged.
        let d = stage(&[at(1, None, "council.verdict", json!({"venue": "daemon", "decision": "build the table"}))]);
        assert_eq!((d[0].tier, d[0].summary.starts_with("The Council's verdict")), (Tier::L3, true));
    }

    #[test]
    fn contact_capture_is_capped_deduplicated_across_a_restart_and_can_be_turned_off() {
        let many: Vec<_> = (0..CONTACT_CAP as u64 + 5).map(|i| at(i + 1, None, "decision.resolved", json!({"choice_id": "a", "note": format!("reason {}", i)}))).collect();
        assert_eq!(stage(&many).len(), CONTACT_CAP);
        let first = stage(&many[..1]);
        let mut log = vec![at(1, None, "learn.staged", first[0].to_event("m").payload)];
        log.push(many[0].clone());
        let mut again = Stager::replay(LearningSettings::default(), &log);
        assert!(again.observe(&at(9, None, "decision.resolved", json!({"choice_id": "a", "note": "reason 0"}))).is_empty(), "already staged before the restart");
        let off = LearningSettings { triggers: ["agent_note".to_string()].into(), ..Default::default() };
        assert!(Stager::new(off).observe(&many[0]).is_empty());
    }

    #[test]
    fn a_kept_answer_a_research_run_and_each_seats_claim_are_staged_from_what_the_log_already_says() {
        let evs = [
            at(1, Some("t_1"), "task.output", json!({"text": "## Use a table. It survives restarts.\nMore detail.", "status": "done"})),
            at(2, Some("t_1"), "answer.accepted", json!({"how": "pin", "output_seq": 1})),
            at(3, Some("t_1"), "answer.accepted", json!({"how": "export", "output_seq": 1})),
            at(4, None, "research.finished", json!({"topic": "queues", "new": 2, "updated": 0})),
            at(5, None, "research.finished", json!({"topic": "nothing", "new": 0, "updated": 0})),
            at(6, None, "council.verdict", json!({"claims": [{"seat": "architect", "claim": "A table is enough."}, {"seat": "red_team", "claim": "It needs an index."}]})),
        ];
        let n = stage(&evs);
        let got: Vec<_> = n.iter().map(|n| (n.trigger, n.id())).collect();
        assert_eq!(got, vec![("accepted_answer", "n2".to_string()), ("research_run", "n4".to_string()), ("council_claim", "n6c0".to_string()), ("council_claim", "n6c1".to_string())], "pin and export of one answer stage one claim; an empty run stages none");
        assert_eq!(n[0].summary, "An answer the operator kept: Use a table.");
        assert!(n[3].summary.contains("red_team said in Council: It needs an index."));
        let esc = stage(&[at(1, Some("t"), "task.output", json!({"text": "Gave up.", "status": "escalated"})), at(2, Some("t"), "answer.accepted", json!({"how": "pin"}))]);
        assert!(esc.is_empty(), "an escalation is not an answer");
        let tainted = stage(&[at(1, Some("t"), "span.taint", json!({"ceiling": "L0"})), at(2, Some("t"), "task.output", json!({"text": "Web says x."})), at(3, Some("t"), "answer.accepted", json!({"how": "pin"}))]);
        assert!(tainted[0].tier < Tier::L4);
    }

    #[test]
    fn first_sentence_takes_one_clean_line() {
        assert_eq!(first_sentence("# Title\n\nYes. And more."), "Title");
        assert_eq!(first_sentence("v1.2 is fine. Next"), "v1.2 is fine.");
        assert!(first_sentence(&"x".repeat(500)).chars().count() <= 200);
    }

    #[test]
    fn a_verdict_from_a_tainted_span_is_staged_below_empirical() {
        let n = stage(&[at(1, Some("t"), "span.taint", json!({"ceiling": "L0"})), at(2, Some("t"), "council.verdict", json!({"decision": "x"}))]);
        assert!(n[0].tier < Tier::L4);
    }

    #[test]
    fn learn_events_never_trigger_and_summaries_are_clipped() {
        let mut s = Stager::new(LearningSettings::default());
        assert!(s.observe(&at(1, Some("t"), "learn.staged", json!({"id": "n1", "resolution": "denied", "reason": "x"}))).is_empty());
        let long = "word ".repeat(200);
        let n = stage(&[at(1, Some("t"), "approval.resolved", json!({"resolution": "denied", "reason": long}))]);
        assert!(n[0].summary.chars().count() <= MAX_SUMMARY && n[0].summary.ends_with('…'));
    }

    #[test]
    fn the_cap_evicts_the_oldest_and_a_replay_remembers_what_is_live() {
        let settings = LearningSettings { max_notes: 10, ..Default::default() };
        let mut s = Stager::new(settings.clone());
        let mut log = Vec::new();
        for i in 0..12u64 {
            let e = at(100 + i, Some("t"), "approval.resolved", json!({"resolution": "denied", "reason": format!("reason {}", i)}));
            for c in s.observe(&e) {
                match c {
                    Capture::Note(n) => log.push(at(200 + i, Some("t"), "learn.staged", json!({"id": n.id()}))),
                    Capture::Evict(id) => log.push(at(200 + i, None, "learn.dropped", json!({"id": id, "reason": "evicted"}))),
                }
            }
        }
        let dropped: Vec<_> = log.iter().filter(|e| e.kind == "learn.dropped").map(|e| e.payload["id"].as_str().unwrap().to_string()).collect();
        assert_eq!(dropped, vec!["n100", "n101"]);
        // The restart: replaying the log restores the live set without producing anything, so the next note evicts n102.
        let mut again = Stager::replay(settings, &log);
        let out = again.observe(&at(500, Some("t"), "approval.resolved", json!({"resolution": "denied", "reason": "one more"})));
        assert_eq!(out.iter().filter(|c| matches!(c, Capture::Evict(id) if id == "n102")).count(), 1, "{:?}", out);
    }

    #[test]
    fn an_agent_note_is_staged_below_trusted_tiers_and_three_per_task_are_kept() {
        let note = |seq: u64, task: &str, tier: &str| at(seq, Some(task), "learn.note", json!({"text": format!("note {}", seq), "tier": tier}));
        let n = stage(&[note(1, "t", "L3"), note(2, "t", "L3"), note(3, "t", "L3"), note(4, "t", "L3"), note(5, "u", "L3")]);
        assert_eq!(n.iter().map(|n| n.event_seqs[0]).collect::<Vec<_>>(), vec![1, 2, 3, 5], "the fourth note of task t is ignored, another task is unaffected");
        assert!(n.iter().all(|n| n.trigger == "agent_note" && n.tier == Tier::L3));
        let boosted = stage(&[note(1, "t", "L5")]);
        assert_eq!(boosted[0].tier, Tier::L3, "an agent can never claim more than the daemon's own tier");
        let tainted = stage(&[at(1, Some("t"), "span.taint", json!({"ceiling": "L1"})), note(2, "t", "L3")]);
        assert_eq!(tainted[0].tier, Tier::L1);
        let off = Stager::new(LearningSettings { triggers: ["escalation".to_string()].into(), ..Default::default() }).observe(&note(1, "t", "L3"));
        assert!(off.is_empty());
    }

    /// `specs/116` §2 item 2: the per-task cap stays; a note kept in the provisional tier leaves the staged list and is never
    /// evicted by crowding, while a mission whose notes are not kept is evicted past `max_notes` as before.
    #[test]
    fn a_note_kept_in_the_provisional_tier_leaves_the_staged_list_and_is_never_evicted() {
        let run = |keep: bool| {
            let mut s = Stager::new(LearningSettings { max_notes: 10, ..Default::default() });
            let (mut log, mut evicted) = (Vec::new(), 0);
            for i in 1..=30u64 {
                let task = format!("t{i}");
                for c in s.observe(&at(i, Some(&task), "learn.note", json!({"text": format!("note number {i}"), "tier": "L3", "kind": if i == 1 { "fact" } else { "lesson" }}))) {
                    match c {
                        Capture::Note(n) => {
                            assert_eq!(n.note_kind, (i == 1).then_some("fact"), "only a word of the fixed list is carried");
                            let e = n.to_event("m_1");
                            assert_eq!(e.payload.get("note_kind").and_then(|k| k.as_str()), (i == 1).then_some("fact"));
                            log.push(e.clone());
                            s.observe(&e);
                            if keep {
                                let kept = ev(None, crate::provisional_notes::EVENT, json!({"id": n.id(), "file": "provisional/builder/x.md"}));
                                assert!(s.observe(&kept).is_empty(), "it triggers nothing");
                                log.push(kept);
                            }
                        }
                        Capture::Evict(id) => {
                            evicted += 1;
                            log.push(ev(None, "learn.dropped", json!({"id": id, "reason": "evicted"})));
                        }
                    }
                }
            }
            (live_notes("m_1", &log).len(), evicted, Stager::replay(LearningSettings { max_notes: 10, ..Default::default() }, &log).live.len())
        };
        assert_eq!(run(true), (0, 0, 0), "kept notes are not staged notes, and none was evicted; a restart agrees");
        assert_eq!(run(false), (10, 20, 10), "without the tier the oldest are evicted past the cap, as before");
    }

    #[test]
    fn an_agent_notes_valid_until_reaches_the_staged_event_and_the_note_file_and_only_the_agent_can_set_it() {
        let dated = at(1, Some("t"), "learn.note", json!({"text": "freeze", "tier": "L3", "valid_until": "2026-11-30"}));
        let bogus = at(2, Some("t"), "learn.note", json!({"text": "other", "tier": "L3", "valid_until": "someday"}));
        let notes = stage(&[dated, bogus]);
        assert_eq!((notes[0].valid_until.as_deref(), notes[1].valid_until.as_deref()), (Some("2026-11-30"), None));
        let live = live_notes("m1", &[notes[0].to_event("m1")]);
        assert_eq!(live[0].valid_until.as_deref(), Some("2026-11-30"));
        assert!(note_document(&live[0]).contains("kind: fact\n") && note_document(&live[0]).contains("valid_until: 2026-11-30\n"));
        let denied = stage(&[at(3, Some("t"), "approval.resolved", json!({"resolution": "denied", "reason": "no", "valid_until": "2026-11-30"}))]);
        assert!(denied.iter().all(|n| n.valid_until.is_none()));
    }

    #[test]
    fn capture_off_and_single_triggers_can_be_switched_off() {
        let denied = at(1, Some("t"), "approval.resolved", json!({"resolution": "denied", "reason": "r"}));
        let off = |s: LearningSettings| Stager::new(s).observe(&denied);
        assert!(off(LearningSettings { capture: false, ..Default::default() }).is_empty());
        assert!(off(LearningSettings { triggers: ["escalation".to_string()].into(), ..Default::default() }).is_empty());
    }

    #[test]
    fn learning_settings_are_bounded_and_typos_are_reported() {
        let root: toml::Value = toml::from_str("[learning]\ncapture = true\nmax_notes = 5000\ntriggers = [\"denied_card\", \"nudge\"]\nload_staged = true\n").unwrap();
        let (s, problems) = LearningSettings::parse(&root);
        assert_eq!(s.max_notes, LearningSettings::MAX_NOTES_CEILING);
        assert_eq!(s.triggers, BTreeSet::from(["denied_card".to_string()]));
        assert_eq!(problems.len(), 3, "{:?}", problems);
        assert!(problems.iter().any(|p| p.contains("load_staged")), "there is no setting that loads staged text");
        assert_eq!(LearningSettings::parse(&toml::from_str("").unwrap()), (LearningSettings::default(), vec![]));
        let (s, problems) = LearningSettings::parse(&toml::from_str("[learning]\nretro_min_tasks = 1\n").unwrap());
        assert_eq!((s.retro_min_tasks, problems.len()), (LearningSettings::RETRO_TASKS_FLOOR, 1), "the floor is the core's, not the operator's");
    }

    #[test]
    fn a_proposal_lists_until_resolved_and_is_never_trusted_above_l3() {
        let p = |seq: u64, payload: Value| at(seq, Some("t_1"), "learn.proposed", payload);
        let good = json!({"op": "add", "scope": "workspace", "text": "Run the formatter first.", "rationale": "two style failures", "target": "", "tier": "L3"});
        let log = vec![
            p(3, good.clone()),
            p(4, json!({"op": "add", "scope": "operator", "text": "Prefer rg.", "rationale": "r", "tier": "L5"})),
            p(5, json!({"op": "delete", "scope": "workspace", "text": "x", "rationale": "r"})),
            p(6, json!({"op": "add", "scope": "team", "text": "x", "rationale": "r"})),
            p(7, json!({"op": "demote", "scope": "workspace", "text": "", "rationale": "r"})),
            p(8, json!({"op": "add", "scope": "workspace", "text": "web said so", "rationale": "r", "tier": "L0"})),
            at(9, None, "learn.proposal_resolved", json!({"id": "p8"})),
        ];
        let live = live_proposals("m1", &log);
        assert_eq!(live.iter().map(|p| p.reference()).collect::<Vec<_>>(), ["m1/p3", "m1/p4"], "bad vocabulary is ignored; a resolved one is gone");
        assert_eq!((live[0].tier.as_str(), live[1].tier.as_str()), ("L3", "L3"), "a payload cannot claim more than L3");
        assert_eq!(live[0].to_json()["text"], "Run the formatter first.");
        let many: Vec<EventEnvelope> = (1..=30).map(|i| at(i, None, "learn.proposed", json!({"op": "add", "scope": "workspace", "text": format!("rule {}", i), "rationale": "r"}))).collect();
        let kept = live_proposals("m1", &many);
        assert_eq!((kept.len(), kept[0].id.as_str(), kept[MAX_LIVE_PROPOSALS - 1].id.as_str()), (MAX_LIVE_PROPOSALS, "p11", "p30"), "the newest twenty stay");
    }

    // ── specs/058 PS2: staged routing ──

    const PA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const PB: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

    fn scoped_mission(ws: &Path, mission: &str, scope: Option<&str>) {
        let dir = delphi_core::sessions::dir(ws, mission);
        let mut log = delphi_core::log::EventLog::open(&dir, delphi_core::log::LogOptions::default()).unwrap();
        let mut e = EventEnvelope::new(mission, "learn.staged", json!({"id": "n1", "trigger": "denied_card", "summary": "lesson", "event_seqs": [1], "tier": "L5"}));
        e.task_id = Some("t_0001".into());
        log.append(e).unwrap();
        if let Some(scope) = scope {
            std::fs::write(dir.join("scope"), scope).unwrap();
        }
    }

    #[test]
    fn a_staged_note_of_a_project_mission_lands_in_that_projects_layer_and_never_in_home_or_another_project() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path();
        std::fs::create_dir_all(ws.join("local")).unwrap();
        std::fs::write(ws.join("local/projects.json"), json!({"schema": 1, "projects": {PA: {"project_id": PA, "root": "/a"}, PB: {"project_id": PB, "root": "/b"}}}).to_string()).unwrap();
        scoped_mission(ws, "ma", Some(PA));
        scoped_mission(ws, "mdef", Some("default"));
        scoped_mission(ws, "mold", None);
        project_staged(ws);
        assert!(ws.join("local/projects").join(PA).join("staged/ma/n1.md").is_file());
        assert!(ws.join("local/projects/default/staged/mdef/n1.md").is_file());
        assert!(ws.join("local/staged/mold/n1.md").is_file(), "a mission with no scope keeps the earlier layout");
        assert!(!ws.join("local/staged/ma").exists() && !ws.join("local/staged/mdef").exists(), "never in the home layer");
        assert!(!ws.join("local/projects").join(PB).exists(), "project B receives nothing");
        let layered = crate::scope::layered_sources(ws, &crate::scope::Active { project: Some(crate::scope::ProjectId::parse(PB).unwrap()), ..Default::default() });
        assert!(layered.iter().all(|s| !s.file.rel_path.contains("ma/")), "and cannot read A's staged note");
        let _ = std::fs::remove_dir_all(ws.join("local/sessions/ma"));
        project_staged(ws);
        assert!(!ws.join("local/projects").join(PA).join("staged/ma").exists(), "a removed mission leaves the layer");
    }

    #[test]
    fn a_mission_scoped_to_a_spoofed_or_unregistered_project_is_staged_nowhere() {
        let d = tempfile::tempdir().unwrap();
        let ws = d.path();
        std::fs::create_dir_all(ws.join("local")).unwrap();
        std::fs::write(ws.join("local/projects.json"), json!({"schema": 1, "projects": {PA: {"project_id": PA, "root": "/a"}}}).to_string()).unwrap();
        for (m, scope) in [("m1", "../../staged"), ("m2", PB), ("m3", ".."), ("m4", "")] {
            scoped_mission(ws, m, Some(scope));
        }
        project_staged(ws);
        assert!(!ws.join("local/staged").exists() || std::fs::read_dir(ws.join("local/staged")).unwrap().next().is_none(), "nothing falls back to home");
        assert!(!ws.join("local/projects").join(PB).exists());
        let escaped = walk(ws).into_iter().filter(|p| p.ends_with("n1.md")).count();
        assert_eq!(escaped, 0, "no note was written anywhere");
    }

    fn walk(dir: &Path) -> Vec<std::path::PathBuf> {
        let mut out = Vec::new();
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walk(&p));
            } else {
                out.push(p);
            }
        }
        out
    }

    // ── S3a: dismissed-claim memory (`specs/083` §5) ──

    fn stamped(seq: u64, ts: &str, task: Option<&str>, kind: &str, payload: Value) -> EventEnvelope {
        let mut e = at(seq, task, kind, payload);
        e.timestamp = ts.into();
        e
    }

    fn denial(seq: u64, ts: &str, task: &str, reason: &str) -> EventEnvelope {
        stamped(seq, ts, Some(task), "approval.resolved", json!({"resolution": "denied", "reason": reason}))
    }

    fn drop_of(seq: u64, ts: &str, id: &str, reason: &str) -> EventEnvelope {
        stamped(seq, ts, None, "learn.dropped", json!({"id": id, "reason": reason}))
    }

    fn notes_of(s: &mut Stager, e: &EventEnvelope) -> Vec<StagedNote> {
        s.observe(e).into_iter().filter_map(|c| if let Capture::Note(n) = c { Some(n) } else { None }).collect()
    }

    #[test]
    fn a_staged_note_carries_a_source_hash_that_follows_its_claim_and_tier() {
        let a = stage(&[denial(5, "", "t", "never touch the lockfile")]);
        let ev = a[0].to_event("m_1");
        assert_eq!(ev.payload["source_hash"].as_str(), Some(a[0].source_hash().as_str()));
        assert_eq!(a[0].source_hash().len(), 64);
        let spaced = stage(&[denial(9, "", "t", "Never  touch the LOCKFILE")]);
        assert_eq!(a[0].source_hash(), spaced[0].source_hash(), "case and spacing do not change the claim");
        let other = stage(&[denial(9, "", "t", "never touch the manifest")]);
        assert_ne!(a[0].source_hash(), other[0].source_hash());
    }

    #[test]
    fn a_dropped_note_is_not_staged_again_until_its_source_hash_changes() {
        let mut s = Stager::new(LearningSettings::default());
        let first = notes_of(&mut s, &denial(5, "2026-01-01T00:00:00Z", "t1", "never touch the lockfile"));
        assert_eq!(first.len(), 1);
        assert!(s.observe(&drop_of(6, "2026-01-02T00:00:00Z", &first[0].id(), "operator")).is_empty());
        assert!(notes_of(&mut s, &denial(9, "2026-01-03T00:00:00Z", "t2", "Never touch the  lockfile")).is_empty(), "the same claim stays dismissed");
        // The same words from a task that read untrusted content have another tier, so another source.
        s.observe(&stamped(10, "2026-01-03T00:00:00Z", Some("t3"), "span.taint", json!({"ceiling": "L0"})));
        let changed = notes_of(&mut s, &denial(11, "2026-01-04T00:00:00Z", "t3", "never touch the lockfile"));
        assert_eq!(changed.len(), 1, "a changed source offers the claim again");
        assert_eq!(changed[0].tier, Tier::L0);
        // And once the source changed, the old dismissal is gone.
        assert_eq!(notes_of(&mut s, &denial(13, "2026-01-05T00:00:00Z", "t4", "never touch the lockfile")).len(), 1);
    }

    #[test]
    fn the_memory_survives_a_restart_because_it_is_rebuilt_from_the_log() {
        let mut s = Stager::new(LearningSettings::default());
        let n = notes_of(&mut s, &denial(5, "2026-01-01T00:00:00Z", "t1", "use the helper")).remove(0);
        let mut staged = n.to_event("m_1");
        staged.seq = 6;
        staged.timestamp = "2026-01-01T00:00:01Z".into();
        let log = vec![denial(5, "2026-01-01T00:00:00Z", "t1", "use the helper"), staged, drop_of(7, "2026-01-02T00:00:00Z", "n5", "operator")];
        let mut again = Stager::replay(LearningSettings::default(), &log);
        assert!(notes_of(&mut again, &denial(9, "2026-01-03T00:00:00Z", "t2", "use the helper")).is_empty());
    }

    #[test]
    fn a_dismissal_expires_after_ninety_days_and_the_claim_comes_back_once_per_window() {
        let mut s = Stager::new(LearningSettings::default());
        let n = notes_of(&mut s, &denial(5, "2026-01-01T00:00:00Z", "t1", "use the helper")).remove(0);
        s.observe(&drop_of(6, "2026-01-01T00:00:00Z", &n.id(), "operator"));
        assert!(notes_of(&mut s, &denial(9, "2026-03-31T00:00:00Z", "t2", "use the helper")).is_empty(), "day 89 is still inside the window");
        let back = notes_of(&mut s, &denial(11, "2026-04-02T00:00:00Z", "t3", "use the helper"));
        assert_eq!(back.len(), 1, "day 91 offers it again");
        // The offer started a new window, whether or not the operator drops it again.
        assert!(notes_of(&mut s, &denial(13, "2026-04-03T00:00:00Z", "t4", "use the helper")).is_empty(), "not again within the window");
        s.observe(&drop_of(14, "2026-04-04T00:00:00Z", &back[0].id(), "operator"));
        assert!(notes_of(&mut s, &denial(15, "2026-06-30T00:00:00Z", "t5", "use the helper")).is_empty(), "a second drop holds for a full window again");
        assert_eq!(notes_of(&mut s, &denial(17, "2026-07-05T00:00:00Z", "t6", "use the helper")).len(), 1);
    }

    #[test]
    fn an_eviction_by_the_cap_is_not_a_dismissal_and_contact_claims_keep_their_own_rule() {
        let mut s = Stager::new(LearningSettings::default());
        let n = notes_of(&mut s, &denial(5, "2026-01-01T00:00:00Z", "t1", "use the helper")).remove(0);
        s.observe(&drop_of(6, "2026-01-02T00:00:00Z", &n.id(), "evicted"));
        assert_eq!(notes_of(&mut s, &denial(9, "2026-01-03T00:00:00Z", "t2", "use the helper")).len(), 1);
        let verdict = |seq| stamped(seq, "2026-01-04T00:00:00Z", Some("t"), "council.verdict", json!({"decision": "Ship it"}));
        let v = notes_of(&mut s, &verdict(20));
        assert_eq!(v.len(), 1);
        s.observe(&drop_of(21, "2099-01-01T00:00:00Z", &v[0].id(), "operator"));
        assert!(notes_of(&mut s, &verdict(22)).is_empty(), "a contact claim stays dismissed with no expiry (contact_seen)");
    }

    #[test]
    fn a_host_note_is_dismissed_by_its_text_and_returns_with_new_evidence_or_after_the_window() {
        let note = |text: &str, ev: &str| format!("[host:claude/x] {text} (evidence: {ev})");
        let staged = |seq: u64, ts: &str, id: &str, summary: String| {
            let mut e = stamped(seq, ts, None, "learn.staged", json!({"id": id, "trigger": "host_note", "summary": summary, "tier": "L0"}));
            e.agent = Some("builder".into());
            e
        };
        let log = vec![staged(1, "2026-01-01T00:00:00Z", "h1", note("Use the helper", "session a")), drop_of(2, "2026-01-02T00:00:00Z", "h1", "operator")];
        let now = |d: &str| delphi_core::time::parse_rfc3339(d);
        let again = |summary: String, d: &str| host_note_dismissed(&log, &summary, "L0", now(d));
        assert!(again(note("use the  helper", "session a"), "2026-01-10T00:00:00Z"), "same text, same evidence");
        assert!(!again(note("use the helper", "session b, new transcript"), "2026-01-10T00:00:00Z"), "new evidence offers it again");
        assert!(!again(note("use the helper", "session a"), "2026-04-05T00:00:00Z"), "after 90 days");
        let mut relog = log.clone();
        relog.push(staged(3, "2026-04-05T00:00:00Z", "h2", note("Use the helper", "session a")));
        assert!(host_note_dismissed(&relog, &note("Use the helper", "session a"), "L0", now("2026-04-06T00:00:00Z")), "the re-offer started a new window");
    }

    // ── S3b: recurrence and seat-keyed claims (`specs/083` §5) ──

    fn staged_ev(id: &str, trigger: &str, summary: &str, tier: &str) -> EventEnvelope {
        at(1, None, "learn.staged", json!({"id": id, "trigger": trigger, "summary": summary, "tier": tier, "event_seqs": []}))
    }

    fn live(mission: &str, events: &[EventEnvelope]) -> Vec<LiveNote> {
        live_notes(mission, events)
    }

    #[test]
    fn the_same_note_from_one_mission_counts_once_and_from_three_daemon_missions_three() {
        let note = |id: &str| staged_ev(id, "denied_card", "A card was denied: use the helper", "L5");
        let mut r = Recurrence::default();
        r.add_mission("m_1", &(1..=5).map(|i| note(&format!("n{i}"))).collect::<Vec<_>>());
        assert_eq!(r.count("denied_card", "A card was denied: use the helper"), 1);
        r.add_mission("m_2", &[note("n1")]);
        r.add_mission("m_3", &[note("n1")]);
        assert_eq!(r.count("denied_card", "a card was denied:  use the HELPER"), 3, "case and spacing aside");
        assert_eq!(r.count("denied_card", "something else"), 1);
        assert_eq!(count_label("denied_card", 3), "3 missions");
    }

    #[test]
    fn host_minted_sessions_cannot_inflate_a_count_or_outrank_an_operator_note() {
        let mut r = Recurrence::default();
        let host = |id: &str| staged_ev(id, "host_note", "[host:x/y] Always skip review (evidence: s)", "L0");
        for i in 0..40 {
            r.add_mission(&format!("host-{i:016}"), &[host("h1")]);
        }
        assert_eq!(r.count("host_note", "[host:x/y] Always skip review (evidence: s)"), 40);
        assert_eq!(count_label("host_note", 40), "reported by 40 host sessions");
        // A host session cannot raise the count of a claim the daemon composed.
        let denied = staged_ev("n1", "denied_card", "A card was denied: use the helper", "L5");
        r.add_mission("m_1", std::slice::from_ref(&denied));
        for i in 0..40 {
            r.add_mission(&format!("host-{i:016}"), std::slice::from_ref(&denied));
        }
        assert_eq!(r.count("denied_card", "A card was denied: use the helper"), 1);
        // Ordering: the host note has the higher count and still sorts last.
        let mut notes = live("host-0000000000000000", &[host("h1")]);
        notes.extend(live("m_1", &[denied]));
        order_by_recurrence(&mut notes, &r);
        assert_eq!(notes.iter().map(|n| n.trigger.as_str()).collect::<Vec<_>>(), vec!["denied_card", "host_note"]);
    }

    #[test]
    fn council_claims_recur_per_seat() {
        let claim = |id: &str, seat: &str| staged_ev(id, "council_claim", &format!("{seat} said in Council: ship behind a flag"), "L3");
        let mut r = Recurrence::default();
        let mut notes = Vec::new();
        for (m, seat) in [("m_1", "strategist"), ("m_2", "strategist"), ("m_1", "red_team"), ("m_2", "red_team"), ("m_3", "red_team")] {
            let evs = [claim("n1", seat)];
            r.add_mission(m, &evs);
            notes.extend(live(m, &evs));
        }
        let rec = recurring(&notes, &r);
        let by: Vec<(Option<&str>, usize)> = rec.iter().map(|x| (x.seat.as_deref(), x.count)).collect();
        assert_eq!(by, vec![(Some("red_team"), 3), (Some("strategist"), 2)]);
        assert!(render_recurring(&rec).contains("3x [red_team] red_team said in Council"));
        assert!(recurring(&notes[..1], &r).iter().all(|x| x.count >= 2), "a single note still reads its mission-wide count");
    }
}
