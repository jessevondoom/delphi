//! The approval broker (`specs/005` §3.1 approval cards, `specs/009` §7.6, `specs/008` HITL tiers).
//!
//! * **Green** actions never ask. **Amber** actions ask unless a permission mode or an in-task
//!   "allow similar" covers them. **Red** actions always ask: no mode, no "allow similar".
//! * **Bound answers:** an answer carries the card id, the workspace the card was raised in and the blake3 of
//!   the exact payload the card showed (`specs/137` section 2 item 4, AC-20). A changed payload (target or
//!   argument) is a new approval, so a stale or forged answer can't approve something else; an answer for
//!   another workspace, or one that arrives after the card's expiry, is refused even if the timer has not run yet.
//! * **First answer wins** by `approval_id`; later answers learn who answered and how.
//! * **Timeout always denies,** whether or not any console is attached; the agent gets a structured
//!   denial and does not hang.
//! * `[s]` "allow for the session" (command tools only, never Red) covers `(tool, pattern)` until the daemon stops
//!   or the grants are revoked (`specs/061` §5).
//! * `[a]` "allow similar" covers only `(mission, task_id, tool, the normalized pattern shown on the card,
//!   worktree)` for the rest of that task, and never a Red action.
//! * **Per-task state is per (mission, task)** (`specs/138a` AC-17): task ids are numbered per mission, so
//!   two missions each have a `t_0001`. "Allow similar" grants, the degraded set and the open cards `end_task`
//!   denies are all keyed by the pair. A call that names no mission, or a blank task id, is refused, never
//!   guessed: [`Broker::need`] asks (no mode, grant or session grant applies), [`Broker::request`] denies the
//!   card at once without raising it, and [`Broker::end_task`] changes nothing.
//! * **An ended task stays ended:** [`Broker::end_task`] leaves a tombstone for `(mission, task)`, so a call the
//!   task still had in flight is never approved automatically and a card it raises is denied at once.
//!   [`Broker::reopen_task`] lifts it when the task is resumed; [`Broker::reopen_until_dropped`] lifts it for as long as
//!   its [`Reopened`] guard lives, and ends the task again when the guard drops, on every exit path (an error, a panic, or a
//!   future that is cancelled), so a reopened task can never be left open (`specs/138a` §14.8 item 16, fix F4).

use crate::tools::{ActionKind, Classified, ToolTier};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::oneshot;

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(600);

/// Why a card that names no mission, or a blank task id, is denied without being raised (`specs/138a` AC-17).
pub const NO_MISSION: &str = "the card names no mission or no task, so it cannot be tied to one task: refused";

/// Why a card raised for a task that has ended is denied without being raised (`specs/138a` AC-17).
pub const TASK_ENDED: &str = "the task ended";

/// Whether a call names its task well enough to key per-task state (`specs/138a` AC-17): a mission and a task id, neither blank.
fn scoped(mission: &str, task_id: &str) -> bool {
    !mission.trim().is_empty() && !task_id.trim().is_empty()
}

/// `/permissions` modes. None of them ever approves a Red action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Every Amber action asks.
    Default,
    /// Auto-approves Amber worktree file and branch edits only.
    AcceptEdits,
    /// Additionally runs unsandboxed `shell` lines classified Safe (`specs/061` §4) without a card.
    ShellAuto,
    /// Additionally auto-approves dependency installs pinned in a committed lockfile.
    MissionAuto,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Mode> {
        Some(match s {
            "default" => Mode::Default,
            "accept-edits" => Mode::AcceptEdits,
            "shell-auto" => Mode::ShellAuto,
            "mission-auto" => Mode::MissionAuto,
            _ => return None,
        })
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Mode::Default => "default",
            Mode::AcceptEdits => "accept-edits",
            Mode::ShellAuto => "shell-auto",
            Mode::MissionAuto => "mission-auto",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    Amber,
    Red,
}

impl Tier {
    pub fn as_str(&self) -> &'static str {
        match self {
            Tier::Amber => "amber",
            Tier::Red => "red",
        }
    }
}

/// `blake3` of the canonical JSON of the payload shown on the card. Canonical means sorted keys and no
/// whitespace, so the same payload hashes the same wherever and however it was built or reloaded. It lives in
/// `delphi_core::canonical` so the messenger envelope (`specs/001` §6E.2 item 2) binds its content by the same function.
pub use delphi_core::canonical::payload_blake3;

/// The id a card names its workspace by (`specs/137` AC-20): `ws_` and 16 hex of the blake3 of the workspace's
/// canonical path. Stable across daemon restarts; the path itself never goes into a card, so a relay message does not
/// carry it.
pub fn workspace_id(dir: &Path) -> String {
    let canon = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    format!("ws_{}", &blake3::hash(canon.to_string_lossy().as_bytes()).to_hex()[..16])
}

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub approval_id: String,
    /// The mission the task belongs to (`specs/138a` AC-17); a card without one is denied when raised.
    pub mission_id: String,
    pub task_id: String,
    pub span_id: String,
    /// Canonical role ID.
    pub role: String,
    pub tier: Tier,
    pub tool: String,
    pub pattern: String,
    pub worktree: Option<String>,
    pub summary: String,
    pub payload: Value,
    pub payload_blake3: String,
    pub timeout: Duration,
    /// The workspace the card belongs to ([`workspace_id`]); the broker sets it when the card is raised.
    pub workspace: String,
}

impl Request {
    /// Red cards and connector draft cards never take "allow similar" (spec 010-A2).
    pub fn similar_allowed(&self) -> bool {
        self.tier != Tier::Red && !(self.tool == "connector" && self.pattern.ends_with(" draft"))
    }

    /// `[s]` allow for the session: only the command tools, and only where `[a]` is also allowed.
    pub fn session_allowed(&self) -> bool {
        self.similar_allowed() && (self.tool == "shell" || self.tool == "run_command")
    }

    /// The `approval.requested` event payload (and what a console renders).
    pub fn event_payload(&self) -> Value {
        json!({"approval_id": self.approval_id, "task_id": self.task_id, "span_id": self.span_id, "role": self.role, "tier": self.tier.as_str(),
               "tool": self.tool, "pattern": self.pattern, "summary": self.summary, "payload": self.payload, "payload_blake3": self.payload_blake3,
               "workspace": self.workspace, "timeout_secs": self.timeout.as_secs(), "similar_allowed": self.similar_allowed(), "session_allowed": self.session_allowed()})
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// `[y]` approve once.
    Allow,
    /// `[a]` allow similar for the rest of the task (Amber only).
    AllowSimilar,
    /// `[s]` allow similar for the rest of the session: until the daemon stops or the grants are revoked (Amber only).
    AllowSession,
    /// `[n]` reject and redirect.
    Deny { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    Approved { similar: bool },
    Denied { reason: String },
    TimedOut,
}

impl Resolution {
    pub fn is_approved(&self) -> bool {
        matches!(self, Resolution::Approved { .. })
    }

    /// The `approval.resolved` event payload.
    pub fn event_payload(&self, approval_id: &str, by: &str) -> Value {
        match self {
            Resolution::Approved { similar } => json!({"approval_id": approval_id, "resolution": "approved", "similar": similar, "by": by}),
            Resolution::Denied { reason } => json!({"approval_id": approval_id, "resolution": "denied", "reason": reason, "by": by}),
            Resolution::TimedOut => json!({"approval_id": approval_id, "resolution": "timed_out", "by": by}),
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ResolveError {
    /// Already resolved (or never existed): the first answer won.
    Gone { resolution: Option<Resolution>, by: Option<String> },
    /// The answer was for a different payload than the card shows.
    PayloadMismatch,
    /// `[a]` on a Red action.
    SimilarNotAllowedForRed,
    /// The answer names another workspace than the one the card was raised in (`specs/137` AC-20).
    WrongWorkspace,
    /// An edited objective with an answer other than `allow`, or on a card that is not a dispatch plan (`specs/058` §24.8 P0-2(c)).
    EditNotAllowed,
}

impl std::fmt::Display for ResolveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ResolveError::Gone { resolution: Some(r), by: Some(b) } => write!(f, "already answered by {}: {:?}", b, r),
            ResolveError::Gone { .. } => write!(f, "no such pending approval"),
            ResolveError::PayloadMismatch => write!(f, "the answer's payload_blake3 does not match the payload shown"),
            ResolveError::SimilarNotAllowedForRed => write!(f, "`allow similar` never covers a Red action or a connector draft"),
            ResolveError::WrongWorkspace => write!(f, "the answer is for another workspace than the card's"),
            ResolveError::EditNotAllowed => write!(f, "an edited objective is taken only with `allow` on a dispatch plan"),
        }
    }
}

impl std::error::Error for ResolveError {}

#[derive(Debug, PartialEq, Eq)]
pub enum Need {
    /// Run it; the string says why no approval was needed (for the narration).
    No(&'static str),
    Yes(Tier),
}

struct Pending {
    req: Request,
    tx: oneshot::Sender<Resolution>,
    /// When the card expires: an answer at or after it is refused as timed out, whether or not the timer has fired.
    deadline: tokio::time::Instant,
}

#[derive(Default)]
struct State {
    mode_idx: u8,
    pending: BTreeMap<String, Pending>,
    /// Recently resolved, so a late second answer can learn who won.
    resolved: HashMap<String, (Resolution, String)>,
    /// `[a]` grants: `(mission, task, tool, pattern, worktree)` (`specs/138a` AC-17).
    similar: HashSet<(String, String, String, String, Option<String>)>,
    /// `(tool, pattern)` grants that last until the daemon stops (`specs/061` §5).
    session: HashSet<(String, String)>,
    /// Tasks running on a weaker model than the one that ran out (`specs/035` D-13): the permission mode's automatic approvals are off for them.
    /// Keyed by `(mission, task)` (`specs/138a` AC-17).
    degraded: HashSet<(String, String)>,
    /// Tasks that ended, by `(mission, task)`: nothing is approved for them automatically and their new cards are denied at once
    /// (`specs/138a` AC-17). One pair per ended task; [`Broker::reopen_task`] removes one when the task is resumed.
    ended: HashSet<(String, String)>,
    /// Objectives the operator edited on a dispatch plan, by `(mission, task, payload hash)`: a hash alone would hand one task's edit
    /// to another task's identical plan, or let an edit that was never taken ride into a later card. Stored under the lock only by
    /// the answer that commits, and dropped when a card with the same key is raised (`specs/058` §24.8 P0-2(c)).
    edits: HashMap<(String, String, String), String>,
    next_id: u64,
}

pub struct Broker {
    state: Mutex<State>,
    prefix: String,
    /// The workspace this broker raises cards in ([`workspace_id`]).
    workspace: String,
}

/// Waits for the operator's answer (or the timeout).
pub struct Waiting {
    pub approval_id: String,
    rx: oneshot::Receiver<Resolution>,
}

impl Waiting {
    pub async fn wait(self) -> Resolution {
        // A dropped sender means the broker went away: deny.
        self.rx.await.unwrap_or(Resolution::Denied { reason: "the approval was abandoned".into() })
    }
}

fn mode_from(i: u8) -> Mode {
    match i {
        1 => Mode::AcceptEdits,
        2 => Mode::MissionAuto,
        3 => Mode::ShellAuto,
        _ => Mode::Default,
    }
}

impl Broker {
    /// A broker whose ids are unique across daemon restarts (`ap_<8 hex>_<n>`, `specs/136` 136-A1 F5), so an id in the log never
    /// refers to two different cards.
    /// Its cards belong to `workspace` (a [`workspace_id`]).
    pub fn new_unique(workspace: &str) -> Arc<Broker> {
        let tag = delphi_core::server::random_token().map(|t| t[..8].to_string()).unwrap_or_else(|_| "00000000".into());
        Arc::new(Broker { state: Mutex::new(State::default()), prefix: format!("ap_{}_", tag), workspace: workspace.to_string() })
    }

    /// A broker for unit tests: fixed id prefix, workspace `ws_test`.
    #[cfg(test)]
    pub fn new(id_prefix: &str) -> Arc<Broker> {
        Arc::new(Broker { state: Mutex::new(State::default()), prefix: id_prefix.to_string(), workspace: "ws_test".into() })
    }

    /// The workspace this broker's cards belong to.
    pub fn workspace(&self) -> &str {
        &self.workspace
    }

    pub fn mode(&self) -> Mode {
        mode_from(self.state.lock().unwrap().mode_idx)
    }

    pub fn set_mode(&self, m: Mode) {
        self.state.lock().unwrap().mode_idx = match m {
            Mode::Default => 0,
            Mode::AcceptEdits => 1,
            Mode::MissionAuto => 2,
            Mode::ShellAuto => 3,
        };
    }

    /// Does this classified action need the operator?
    /// `mission` and `task_id` name the task (`specs/138a` AC-17); with no mission nothing approves it but the operator.
    pub fn need(&self, mission: &str, task_id: &str, worktree: Option<&str>, c: &Classified) -> Need {
        if c.tier == ToolTier::Green {
            return Need::No("green");
        }
        // `need` sees only classified actions, which are Green or Amber (`ToolTier`); a Red card is raised by its caller with
        // `Tier::Red` and never passes through here, so nothing below can lower a Red action.
        if !scoped(mission, task_id) {
            // Refused, never guessed: no mode, grant or session grant is applied to a call that names no mission or no task.
            return Need::Yes(Tier::Amber);
        }
        let st = self.state.lock().unwrap();
        let mode = mode_from(st.mode_idx);
        let key = (mission.to_string(), task_id.to_string());
        if st.ended.contains(&key) {
            // A call the task still had in flight when it ended: no mode, grant or session grant applies.
            return Need::Yes(Tier::Amber);
        }
        // A task on a weaker model gets no automatic approval from the mode: each write asks. (Red is never automatic anyway.)
        let auto = !st.degraded.contains(&key) && matches!(
            (mode, c.kind),
            (Mode::AcceptEdits | Mode::ShellAuto | Mode::MissionAuto, ActionKind::WorktreeEdit)
                | (Mode::MissionAuto, ActionKind::PinnedDependencyInstall)
                | (Mode::ShellAuto | Mode::MissionAuto, ActionKind::SafeShell)
        );
        if auto {
            return Need::No("permission mode");
        }
        if st.similar.contains(&(key.0.clone(), key.1.clone(), c.tool.clone(), c.pattern.clone(), worktree.map(String::from))) {
            return Need::No("allowed similar earlier in this task");
        }
        if !st.degraded.contains(&key) && st.session.contains(&(c.tool.clone(), c.pattern.clone())) {
            return Need::No("allowed for this session");
        }
        Need::Yes(Tier::Amber)
    }

    /// Raise an approval and start its timeout. The returned [`Waiting`] resolves with the answer.
    pub fn request(self: &Arc<Self>, mut req: Request) -> Waiting {
        let (tx, rx) = oneshot::channel();
        {
            let mut st = self.state.lock().unwrap();
            if req.approval_id.is_empty() {
                st.next_id += 1;
                req.approval_id = format!("{}{:04}", self.prefix, st.next_id);
            }
            req.payload_blake3 = payload_blake3(&req.payload);
            req.workspace = self.workspace.clone();
            // `specs/138a` AC-17: a card that names no mission or no task, or one for a task that has ended, is never raised. It is
            // not kept in `resolved` either (nothing can answer it), so refused calls cannot grow the broker's state.
            let refused = if !scoped(&req.mission_id, &req.task_id) {
                Some(NO_MISSION)
            } else if st.ended.contains(&(req.mission_id.clone(), req.task_id.clone())) {
                Some(TASK_ENDED)
            } else {
                None
            };
            if let Some(why) = refused {
                let _ = tx.send(Resolution::Denied { reason: why.into() });
                return Waiting { approval_id: req.approval_id, rx };
            }
            // A new card starts with no edit: one left by an earlier card of the same key was never taken and is not this card's.
            st.edits.remove(&(req.mission_id.clone(), req.task_id.clone(), req.payload_blake3.clone()));
            let deadline = tokio::time::Instant::now() + req.timeout;
            st.pending.insert(req.approval_id.clone(), Pending { req: req.clone(), tx, deadline });
        }
        let (me, id, timeout) = (self.clone(), req.approval_id.clone(), req.timeout);
        tokio::spawn(async move {
            tokio::time::sleep(timeout).await;
            me.expire(&id);
        });
        Waiting { approval_id: req.approval_id, rx }
    }

    fn expire(&self, approval_id: &str) {
        let mut st = self.state.lock().unwrap();
        if let Some(p) = st.pending.remove(approval_id) {
            st.resolved.insert(approval_id.to_string(), (Resolution::TimedOut, "timeout".into()));
            let _ = p.tx.send(Resolution::TimedOut);
        }
    }

    /// Answer a card in this broker's own workspace (unit tests only; every answer from outside the engine goes
    /// through [`Broker::resolve_bound`]).
    #[cfg(test)]
    pub fn resolve(&self, approval_id: &str, payload_blake3: &str, answer: Answer, by: &str) -> Result<Resolution, ResolveError> {
        let ws = self.workspace.clone();
        self.resolve_bound(&ws, approval_id, payload_blake3, answer, by)
    }

    /// Answer a card (`specs/137` AC-20). The answer names the workspace, the card and the hash of the exact action it
    /// approves; it is refused when the card has expired or was already answered (`Gone`), belongs to another
    /// workspace, or shows another action than the one the answer approves. Under one lock, so of two concurrent
    /// answers exactly one commits. `by` identifies the answering console for the others to see.
    pub fn resolve_bound(&self, workspace: &str, approval_id: &str, payload_blake3: &str, answer: Answer, by: &str) -> Result<Resolution, ResolveError> {
        self.resolve_bound_edit(workspace, approval_id, payload_blake3, answer, by, None)
    }

    /// [`Broker::resolve_bound`] with an objective the operator edited on a dispatch plan (`specs/058` §24.8 P0-2(c)): taken only with
    /// `allow` on a `dispatch_agent` card, and stored in the same critical section as the answer, only if this answer commits, so a
    /// losing answer neither stores nor removes one. [`Broker::take_edit`] hands it to the turn that raised the plan.
    pub fn resolve_bound_edit(&self, workspace: &str, approval_id: &str, payload_blake3: &str, answer: Answer, by: &str, edit: Option<&str>) -> Result<Resolution, ResolveError> {
        let mut st = self.state.lock().unwrap();
        let Some(p) = st.pending.get(approval_id) else {
            let prior = st.resolved.get(approval_id).cloned();
            return Err(ResolveError::Gone { resolution: prior.as_ref().map(|(r, _)| r.clone()), by: prior.map(|(_, b)| b) });
        };
        if p.req.workspace != workspace {
            return Err(ResolveError::WrongWorkspace);
        }
        if tokio::time::Instant::now() >= p.deadline {
            // Expired: end it here as the timer would, so a late answer never wins a race against a slow timer.
            let p = st.pending.remove(approval_id).expect("checked above");
            st.resolved.insert(approval_id.to_string(), (Resolution::TimedOut, "timeout".into()));
            let _ = p.tx.send(Resolution::TimedOut);
            return Err(ResolveError::Gone { resolution: Some(Resolution::TimedOut), by: Some("timeout".into()) });
        }
        if p.req.payload_blake3 != payload_blake3 {
            return Err(ResolveError::PayloadMismatch);
        }
        if answer == Answer::AllowSimilar && !p.req.similar_allowed() || answer == Answer::AllowSession && !p.req.session_allowed() {
            return Err(ResolveError::SimilarNotAllowedForRed);
        }
        if edit.is_some() && (answer != Answer::Allow || p.req.tool != "dispatch_agent") {
            return Err(ResolveError::EditNotAllowed);
        }
        let p = st.pending.remove(approval_id).expect("checked above");
        if let Some(o) = edit {
            st.edits.insert((p.req.mission_id.clone(), p.req.task_id.clone(), p.req.payload_blake3.clone()), o.to_string());
        }
        let resolution = match answer {
            Answer::Allow => Resolution::Approved { similar: false },
            Answer::AllowSimilar => {
                // Only a card raised for a named task can be pending; checked again so a blank key is never stored.
                if scoped(&p.req.mission_id, &p.req.task_id) {
                    st.similar.insert((p.req.mission_id.clone(), p.req.task_id.clone(), p.req.tool.clone(), p.req.pattern.clone(), p.req.worktree.clone()));
                }
                Resolution::Approved { similar: true }
            }
            Answer::AllowSession => {
                st.session.insert((p.req.tool.clone(), p.req.pattern.clone()));
                Resolution::Approved { similar: true }
            }
            Answer::Deny { reason } => Resolution::Denied { reason },
        };
        st.resolved.insert(approval_id.to_string(), (resolution.clone(), by.to_string()));
        let _ = p.tx.send(resolution.clone());
        Ok(resolution)
    }

    /// A pending request by id.
    /// Who ended a card, as the broker recorded it (`console-<id>`, `relay:<channel>:<sender>`, `timeout`, `daemon`).
    pub fn resolved_by(&self, approval_id: &str) -> Option<String> {
        self.state.lock().unwrap().resolved.get(approval_id).map(|(_, by)| by.clone())
    }

    /// The objective the operator edited on the dispatch plan of this mission and task whose payload hash is `payload_blake3`, taken once.
    pub fn take_edit(&self, mission_id: &str, task_id: &str, payload_blake3: &str) -> Option<String> {
        self.state.lock().unwrap().edits.remove(&(mission_id.to_string(), task_id.to_string(), payload_blake3.to_string()))
    }

    pub fn get(&self, approval_id: &str) -> Option<Request> {
        self.state.lock().unwrap().pending.get(approval_id).map(|p| p.req.clone())
    }

    /// Cards awaiting an answer, oldest first (shown on attach).
    pub fn pending(&self) -> Vec<Request> {
        self.state.lock().unwrap().pending.values().map(|p| p.req.clone()).collect()
    }

    /// `/permissions` lists these: `(mission, task, tool, pattern)`.
    pub fn allow_similar(&self) -> Vec<(String, String, String, String)> {
        let mut v: Vec<_> = self.state.lock().unwrap().similar.iter().map(|(m, t, tool, pat, _)| (m.clone(), t.clone(), tool.clone(), pat.clone())).collect();
        v.sort();
        v
    }

    /// `/permissions` lists these: `(tool, pattern)` grants for the rest of the session.
    pub fn session_grants(&self) -> Vec<(String, String)> {
        let mut v: Vec<_> = self.state.lock().unwrap().session.iter().cloned().collect();
        v.sort();
        v
    }

    /// End every session grant; how many ended.
    pub fn revoke_session(&self) -> usize {
        let mut st = self.state.lock().unwrap();
        let n = st.session.len();
        st.session.clear();
        n
    }

    /// From now until the task ends, the permission mode no longer approves anything for mission `mission`'s task `task_id`
    /// by itself (`specs/035` D-13). A call with no mission marks nothing (and [`Broker::need`] already asks for such a call).
    pub fn mark_degraded(&self, mission: &str, task_id: &str) {
        if !scoped(mission, task_id) {
            return;
        }
        self.state.lock().unwrap().degraded.insert((mission.to_string(), task_id.to_string()));
    }

    /// Whether mission `mission`'s task `task_id` runs on a weaker model. With no mission: true (nothing is approved for it automatically).
    pub fn is_degraded(&self, mission: &str, task_id: &str) -> bool {
        !scoped(mission, task_id) || self.state.lock().unwrap().degraded.contains(&(mission.to_string(), task_id.to_string()))
    }

    /// Mission `mission`'s task `task_id` ended: its "allow similar" grants end with it, and its open cards are denied. Another
    /// mission's task of the same id is untouched (`specs/138a` AC-17). The task is left a tombstone, so a call it still had in
    /// flight is never approved automatically and a card it raises later is denied at once. A call with no mission or a blank
    /// task id is refused: it changes nothing and returns false.
    pub fn end_task(&self, mission: &str, task_id: &str) -> bool {
        if !scoped(mission, task_id) {
            return false;
        }
        end_locked(&mut self.state.lock().unwrap(), mission, task_id);
        true
    }

    /// A task that ended is resumed (`Engine::resume_task`): its tombstone goes, and it starts again with no grant and no degraded
    /// mark. A call with no mission or a blank task id changes nothing.
    pub fn reopen_task(&self, mission: &str, task_id: &str) {
        if scoped(mission, task_id) {
            self.state.lock().unwrap().ended.remove(&(mission.to_string(), task_id.to_string()));
        }
    }

    /// Reopen mission `mission`'s task `task_id` (as [`Broker::reopen_task`]) for as long as the returned guard lives, and end it
    /// again (as [`Broker::end_task`]) when the guard drops, whatever way the holder leaves: a return, an error, a panic or a
    /// cancelled future (`specs/138a` §14.8 item 16, fix F4). Its grants and degraded mark were cleared when it ended and stay so.
    pub fn reopen_until_dropped(self: &Arc<Self>, mission: &str, task_id: &str) -> Reopened {
        self.reopen_task(mission, task_id);
        Reopened { broker: self.clone(), mission: mission.to_string(), task_id: task_id.to_string() }
    }

    /// Whether mission `mission`'s task `task_id` has ended (and not been reopened).
    pub fn has_ended(&self, mission: &str, task_id: &str) -> bool {
        self.state.lock().unwrap().ended.contains(&(mission.to_string(), task_id.to_string()))
    }
}

/// [`Broker::end_task`] under the lock it already holds.
fn end_locked(st: &mut State, mission: &str, task_id: &str) {
    // The tombstone first, then the degraded mark goes: under this one lock the task is never without either.
    st.ended.insert((mission.to_string(), task_id.to_string()));
    st.similar.retain(|(m, t, _, _, _)| !(m == mission && t == task_id));
    st.degraded.remove(&(mission.to_string(), task_id.to_string()));
    let ids: Vec<String> = st.pending.iter().filter(|(_, p)| p.req.mission_id == mission && p.req.task_id == task_id).map(|(k, _)| k.clone()).collect();
    for id in ids {
        if let Some(p) = st.pending.remove(&id) {
            let r = Resolution::Denied { reason: TASK_ENDED.into() };
            st.resolved.insert(id, (r.clone(), "daemon".into()));
            let _ = p.tx.send(r);
        }
    }
}

/// A task reopened by [`Broker::reopen_until_dropped`]: dropping it ends the task again. Hold it across the whole step that
/// needs the task open; the single exit point is the drop, so no return, error, panic or cancellation can skip it.
#[must_use = "dropping the guard ends the task again at once"]
pub struct Reopened {
    broker: Arc<Broker>,
    mission: String,
    task_id: String,
}

impl Drop for Reopened {
    fn drop(&mut self) {
        if !scoped(&self.mission, &self.task_id) {
            return;
        }
        // This drop may run while a panic unwinds: a lock that panic poisoned is still taken (a second panic here would abort the
        // daemon, and leaving the task open is what this guard exists to prevent).
        end_locked(&mut self.broker.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner), &self.mission, &self.task_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::classify;

    fn spec_write(content: &str) -> Classified {
        classify("write_file", &json!({"path": "specs/009-x.md", "content": content})).unwrap()
    }

    fn req(c: &Classified, task: &str, timeout: Duration) -> Request {
        Request { approval_id: String::new(), mission_id: "m1".into(), task_id: task.into(), span_id: "sp1".into(), role: "architect".into(), tier: Tier::Amber, tool: c.tool.clone(), pattern: c.pattern.clone(), worktree: None, summary: c.summary.clone(), payload: c.payload.clone(), payload_blake3: String::new(), timeout, workspace: String::new() }
    }

    fn red(task: &str) -> Request {
        Request { approval_id: String::new(), mission_id: "m1".into(), task_id: task.into(), span_id: "sp1".into(), role: "messenger".into(), tier: Tier::Red, tool: "gh_pr_create".into(), pattern: "gh_pr_create".into(), worktree: None, summary: "open a PR".into(), payload: json!({"title": "x"}), payload_blake3: String::new(), timeout: Duration::from_secs(60), workspace: String::new() }
    }

    #[test]
    fn green_never_asks_and_amber_asks_in_every_mode_that_does_not_cover_it() {
        let b = Broker::new("ap_");
        let note = classify("write_file", &json!({"path": "missions/m/n.md", "content": "x"})).unwrap();
        assert_eq!(b.need("m1", "t1", None, &note), Need::No("green"));
        let spec = spec_write("x");
        for m in [Mode::Default, Mode::AcceptEdits, Mode::MissionAuto] {
            b.set_mode(m);
            assert_eq!(b.need("m1", "t1", None, &spec), Need::Yes(Tier::Amber), "a draft spec outside the worktree asks in {:?}", m);
        }
        // Worktree edits and pinned installs (Step 3) follow the modes.
        let mut edit = spec.clone();
        edit.kind = ActionKind::WorktreeEdit;
        let mut install = spec.clone();
        install.kind = ActionKind::PinnedDependencyInstall;
        b.set_mode(Mode::Default);
        assert_eq!((b.need("m1", "t", None, &edit), b.need("m1", "t", None, &install)), (Need::Yes(Tier::Amber), Need::Yes(Tier::Amber)));
        b.set_mode(Mode::AcceptEdits);
        assert_eq!((b.need("m1", "t", None, &edit), b.need("m1", "t", None, &install)), (Need::No("permission mode"), Need::Yes(Tier::Amber)));
        b.set_mode(Mode::MissionAuto);
        assert_eq!((b.need("m1", "t", None, &edit), b.need("m1", "t", None, &install)), (Need::No("permission mode"), Need::No("permission mode")));
        // specs/035 D-13: a task on a weaker model is approved by nothing but the operator, in every mode, until it ends.
        b.mark_degraded("m1", "t");
        assert!(b.is_degraded("m1", "t") && !b.is_degraded("m1", "other"));
        assert_eq!((b.need("m1", "t", None, &edit), b.need("m1", "t", None, &install)), (Need::Yes(Tier::Amber), Need::Yes(Tier::Amber)));
        assert_eq!(b.need("m1", "other", None, &edit), Need::No("permission mode"), "another task is unaffected");
        b.end_task("m1", "t");
        assert!(!b.is_degraded("m1", "t"), "the end of the task ends the mark");
        assert_eq!(b.need("m1", "t", None, &edit), Need::Yes(Tier::Amber), "an ended task is approved by nothing automatic (specs/138a AC-17)");
        b.reopen_task("m1", "t");
        assert_eq!(b.need("m1", "t", None, &edit), Need::No("permission mode"), "a resumed task starts again under the mode");
        assert_eq!(Mode::parse("mission-auto"), Some(Mode::MissionAuto));
        assert_eq!(Mode::parse("optimistic"), None, "optimistic is chosen per build, never a permission mode (specs/015 §7)");
        assert_eq!(Mode::parse("yolo"), None);
    }

    #[tokio::test]
    async fn an_approval_resolves_once_and_the_event_payloads_carry_the_binding() {
        let b = Broker::new("ap_");
        let c = spec_write("hello");
        let w = b.request(req(&c, "t1", Duration::from_secs(60)));
        let pending = b.pending();
        assert_eq!(pending.len(), 1);
        let e = pending[0].event_payload();
        assert_eq!((e["tier"].as_str(), e["tool"].as_str()), (Some("amber"), Some("write_file")));
        assert_eq!(e["payload_blake3"], payload_blake3(&c.payload));
        let r = b.resolve(&w.approval_id, &payload_blake3(&c.payload), Answer::Allow, "console-1").unwrap();
        assert_eq!(r, Resolution::Approved { similar: false });
        assert_eq!(w.wait().await, r);
        assert!(b.pending().is_empty());
    }

    // specs/005 §6 test 18: bound answers
    #[tokio::test]
    async fn an_answer_for_a_different_payload_is_rejected_and_the_card_stays_open() {
        let b = Broker::new("ap_");
        let shown = spec_write("the diff the operator saw");
        let w = b.request(req(&shown, "t1", Duration::from_secs(60)));
        let swapped = payload_blake3(&spec_write("something else entirely").payload);
        assert_eq!(b.resolve(&w.approval_id, &swapped, Answer::Allow, "c1"), Err(ResolveError::PayloadMismatch));
        assert_eq!(b.pending().len(), 1, "still waiting for a correct answer");
        assert!(b.resolve(&w.approval_id, &payload_blake3(&shown.payload), Answer::Deny { reason: "no".into() }, "c1").is_ok());
        assert_eq!(w.wait().await, Resolution::Denied { reason: "no".into() });
    }

    // specs/005 §6 test 4: first answer wins
    #[tokio::test]
    async fn two_consoles_answering_at_once_apply_exactly_one_answer() {
        let b = Broker::new("ap_");
        let c = spec_write("x");
        let hash = payload_blake3(&c.payload);
        for _ in 0..50 {
            let w = b.request(req(&c, "t1", Duration::from_secs(60)));
            let (id, h1, h2) = (w.approval_id.clone(), hash.clone(), hash.clone());
            let (b1, b2, id1, id2) = (b.clone(), b.clone(), id.clone(), id.clone());
            let a = tokio::spawn(async move { b1.resolve(&id1, &h1, Answer::Allow, "console-A") });
            let n = tokio::spawn(async move { b2.resolve(&id2, &h2, Answer::Deny { reason: "n".into() }, "console-B") });
            let (ra, rn) = (a.await.unwrap(), n.await.unwrap());
            assert!(ra.is_ok() ^ rn.is_ok(), "exactly one answer applies: {:?} / {:?}", ra, rn);
            let winner = w.wait().await;
            let loser = if ra.is_ok() { rn } else { ra };
            match loser {
                Err(ResolveError::Gone { resolution: Some(r), by: Some(who) }) => {
                    assert_eq!(r, winner);
                    assert!(who == "console-A" || who == "console-B");
                }
                other => panic!("the loser should learn who won: {:?}", other),
            }
        }
    }

    // specs/137 AC-20: a console answer carries the card id, the workspace and the hash of the exact action.
    #[tokio::test]
    async fn spec_137_ac_20_a_card_carries_its_workspace_and_an_answer_for_another_workspace_is_refused() {
        let b = Broker::new_unique("ws_aaaaaaaaaaaaaaaa");
        let c = spec_write("x");
        let hash = payload_blake3(&c.payload);
        let w = b.request(req(&c, "t1", Duration::from_secs(60)));
        assert_eq!(b.get(&w.approval_id).unwrap().event_payload()["workspace"], "ws_aaaaaaaaaaaaaaaa", "the card names its workspace");
        for other in ["ws_bbbbbbbbbbbbbbbb", ""] {
            assert_eq!(b.resolve_bound(other, &w.approval_id, &hash, Answer::Allow, "console-1"), Err(ResolveError::WrongWorkspace));
        }
        assert_eq!(b.pending().len(), 1, "a refused answer leaves the card waiting");
        assert_eq!(b.resolve_bound("ws_aaaaaaaaaaaaaaaa", &w.approval_id, &hash, Answer::Allow, "console-1"), Ok(Resolution::Approved { similar: false }));
        assert_eq!(w.wait().await, Resolution::Approved { similar: false });
    }

    #[test]
    fn spec_137_ac_20_the_workspace_id_is_stable_short_and_carries_no_path() {
        let d = tempfile::tempdir().unwrap();
        let (a, b) = (d.path().join("one"), d.path().join("two"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        assert_eq!(workspace_id(&a), workspace_id(&a.join("../one")), "the same directory however it is spelled");
        assert_ne!(workspace_id(&a), workspace_id(&b));
        assert!(workspace_id(&a).starts_with("ws_") && workspace_id(&a).len() == 19 && !workspace_id(&a).contains("one"));
    }

    #[tokio::test]
    async fn spec_137_ac_20_an_answer_after_the_cards_expiry_is_refused_even_before_the_timer_runs() {
        let b = Broker::new("ap_");
        let c = spec_write("x");
        // A zero timeout: the deadline has passed by the time any answer arrives, and the timer task has not run yet
        // (this single-threaded test has not yielded).
        let w = b.request(req(&c, "t1", Duration::ZERO));
        let late = b.resolve(&w.approval_id, &payload_blake3(&c.payload), Answer::Allow, "console-1");
        assert_eq!(late, Err(ResolveError::Gone { resolution: Some(Resolution::TimedOut), by: Some("timeout".into()) }));
        assert_eq!(w.wait().await, Resolution::TimedOut, "the expired card is denied, never approved");
        assert!(b.pending().is_empty());
    }

    #[tokio::test]
    async fn spec_137_ac_20_an_answer_for_a_changed_target_or_argument_is_refused() {
        let b = Broker::new("ap_");
        let shown = classify("write_file", &json!({"path": "specs/009-x.md", "content": "a"})).unwrap();
        let w = b.request(req(&shown, "t1", Duration::from_secs(60)));
        let other_target = classify("write_file", &json!({"path": "specs/010-y.md", "content": "a"})).unwrap();
        let other_argument = classify("write_file", &json!({"path": "specs/009-x.md", "content": "b"})).unwrap();
        for changed in [other_target, other_argument] {
            assert_eq!(b.resolve(&w.approval_id, &payload_blake3(&changed.payload), Answer::Allow, "console-1"), Err(ResolveError::PayloadMismatch));
        }
        assert_eq!(b.pending().len(), 1);
        assert!(b.resolve(&w.approval_id, &payload_blake3(&shown.payload), Answer::Allow, "console-1").is_ok());
    }

    #[tokio::test]
    async fn spec_137_ac_20_a_replayed_or_duplicate_answer_is_refused_and_learns_who_answered() {
        let b = Broker::new("ap_");
        let c = spec_write("x");
        let hash = payload_blake3(&c.payload);
        let w = b.request(req(&c, "t1", Duration::from_secs(60)));
        assert!(b.resolve(&w.approval_id, &hash, Answer::Deny { reason: "no".into() }, "console-1").is_ok());
        for again in [Answer::Allow, Answer::Deny { reason: "no".into() }] {
            assert_eq!(b.resolve(&w.approval_id, &hash, again, "console-2"), Err(ResolveError::Gone { resolution: Some(Resolution::Denied { reason: "no".into() }), by: Some("console-1".into()) }));
        }
        assert_eq!(w.wait().await, Resolution::Denied { reason: "no".into() });
    }

    /// `specs/136` 136-A1 F5: card ids are unique across daemon starts, so an answer meant for a card of an earlier daemon is not
    /// found at a later one, even when the later one has a card of the same number.
    #[tokio::test]
    async fn specs_136_f5_a_card_id_from_before_a_restart_is_not_found() {
        let c = spec_write("x");
        let hash = payload_blake3(&c.payload);
        let before = Broker::new_unique("ws_test");
        let old = before.request(req(&c, "t1", Duration::from_secs(60))).approval_id;
        let after = Broker::new_unique("ws_test");
        let new = after.request(req(&c, "t1", Duration::from_secs(60))).approval_id;
        assert!(old.len() == "ap_".len() + 8 + 1 + 4 && old.ends_with("_0001") && new.ends_with("_0001"), "{old} {new}");
        assert_ne!(old, new);
        assert!(matches!(after.resolve_bound("ws_test", &old, &hash, Answer::Allow, "console-1"), Err(ResolveError::Gone { resolution: None, .. })));
        assert_eq!(after.pending().len(), 1, "the later card is untouched");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn spec_137_ac_20_of_many_concurrent_answers_exactly_one_commits() {
        let b = Broker::new_unique("ws_test");
        let c = spec_write("x");
        let hash = payload_blake3(&c.payload);
        for _ in 0..20 {
            let w = b.request(req(&c, "t1", Duration::from_secs(60)));
            let barrier = Arc::new(std::sync::Barrier::new(8));
            let handles: Vec<_> = (0..8)
                .map(|i| {
                    let (b, id, h, barrier) = (b.clone(), w.approval_id.clone(), hash.clone(), barrier.clone());
                    std::thread::spawn(move || {
                        barrier.wait();
                        let a = if i % 2 == 0 { Answer::Allow } else { Answer::Deny { reason: "n".into() } };
                        b.resolve_bound("ws_test", &id, &h, a, &format!("console-{}", i))
                    })
                })
                .collect();
            let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
            let won: Vec<_> = results.iter().filter_map(|r| r.as_ref().ok()).collect();
            assert_eq!(won.len(), 1, "exactly one answer commits: {:?}", results);
            assert_eq!(&w.wait().await, won[0]);
        }
    }

    // specs/005 §6 test 4 (orphan half) and §3.1
    #[tokio::test]
    async fn an_unanswered_approval_denies_at_the_timeout_with_no_console_attached() {
        let b = Broker::new("ap_");
        let c = spec_write("x");
        let w = b.request(req(&c, "t1", Duration::from_millis(60)));
        let t0 = std::time::Instant::now();
        assert_eq!(w.wait().await, Resolution::TimedOut);
        assert!(t0.elapsed() < Duration::from_secs(2));
        assert!(b.pending().is_empty());
        let late = b.resolve("ap_0001", &payload_blake3(&c.payload), Answer::Allow, "c1");
        assert_eq!(late, Err(ResolveError::Gone { resolution: Some(Resolution::TimedOut), by: Some("timeout".into()) }), "a late approval cannot resurrect a timed-out request");
    }

    #[tokio::test]
    async fn allow_similar_is_narrow_task_scoped_and_listed() {
        let b = Broker::new("ap_");
        let first = spec_write("a");
        let w = b.request(req(&first, "t1", Duration::from_secs(60)));
        assert_eq!(b.resolve(&w.approval_id, &payload_blake3(&first.payload), Answer::AllowSimilar, "c").unwrap(), Resolution::Approved { similar: true });
        // Same tool and pattern, different content, same task: covered.
        assert_eq!(b.need("m1", "t1", None, &spec_write("b")), Need::No("allowed similar earlier in this task"));
        // A different task, a different directory, or a different tool: asks.
        assert_eq!(b.need("m1", "t2", None, &spec_write("b")), Need::Yes(Tier::Amber));
        let other_dir = classify("write_file", &json!({"path": "context/domains/x.toml", "content": "b"})).unwrap();
        assert_eq!(b.need("m1", "t1", None, &other_dir), Need::Yes(Tier::Amber));
        assert_eq!(b.allow_similar(), vec![("m1".to_string(), "t1".to_string(), "write_file".to_string(), "write_file specs/*".to_string())]);
        b.end_task("m1", "t1");
        assert_eq!(b.need("m1", "t1", None, &spec_write("b")), Need::Yes(Tier::Amber), "the grant ends with the task");
        assert!(b.allow_similar().is_empty());
    }

    #[tokio::test]
    async fn allow_similar_never_covers_a_red_action() {
        let b = Broker::new("ap_");
        let w = b.request(red("t1"));
        let hash = b.pending()[0].payload_blake3.clone();
        assert_eq!(b.resolve(&w.approval_id, &hash, Answer::AllowSimilar, "c"), Err(ResolveError::SimilarNotAllowedForRed));
        assert!(b.resolve(&w.approval_id, &hash, Answer::Allow, "c").is_ok());
        assert!(b.allow_similar().is_empty());
    }

    #[tokio::test]
    async fn ending_a_task_denies_its_open_cards() {
        let b = Broker::new("ap_");
        let c = spec_write("x");
        let w1 = b.request(req(&c, "t1", Duration::from_secs(60)));
        let w2 = b.request(req(&c, "t2", Duration::from_secs(60)));
        b.end_task("m1", "t1");
        assert_eq!(w1.wait().await, Resolution::Denied { reason: "the task ended".into() });
        assert_eq!(b.pending().len(), 1);
        drop(w2);
    }

    #[test]
    fn the_binding_hash_ignores_key_order_and_whitespace_but_not_content() {
        let a: Value = serde_json::from_str(r#"{"b": [1, {"y": 2, "x": 1}], "a": "s"}"#).unwrap();
        let b: Value = serde_json::from_str("{\"a\":\"s\",\"b\":[1,{\"x\":1,\"y\":2}]}").unwrap();
        assert_eq!(payload_blake3(&a), payload_blake3(&b));
        let c: Value = serde_json::from_str(r#"{"a": "s", "b": [1, {"x": 1, "y": 3}]}"#).unwrap();
        assert_ne!(payload_blake3(&a), payload_blake3(&c));
        assert_ne!(payload_blake3(&json!([1, 2])), payload_blake3(&json!([2, 1])), "array order is content");
    }

    #[test]
    fn resolution_events_say_who_decided_and_why() {
        let e = Resolution::Denied { reason: "too risky".into() }.event_payload("ap_1", "console-A");
        assert_eq!((e["resolution"].as_str(), e["reason"].as_str(), e["by"].as_str()), (Some("denied"), Some("too risky"), Some("console-A")));
        assert_eq!(Resolution::TimedOut.event_payload("ap_1", "timeout")["resolution"], "timed_out");
    }

    /// A card in mission `m` (`req` raises its cards in `m1`).
    fn req_in(m: &str, c: &Classified, task: &str) -> Request {
        Request { mission_id: m.into(), ..req(c, task, Duration::from_secs(60)) }
    }

    /// specs/138a AC-17: task ids are numbered per mission, so an "allow similar" grant for mission A's `t_0001` never answers mission
    /// B's `t_0001`, and the card mission B raises stays open for the operator.
    #[tokio::test]
    async fn spec_138a_ac_17_allow_similar_in_one_mission_never_answers_another_missions_task() {
        let b = Broker::new("ap_");
        let first = spec_write("a");
        let w = b.request(req_in("ma", &first, "t_0001"));
        assert_eq!(b.resolve(&w.approval_id, &payload_blake3(&first.payload), Answer::AllowSimilar, "c").unwrap(), Resolution::Approved { similar: true });
        assert_eq!(b.need("ma", "t_0001", None, &spec_write("b")), Need::No("allowed similar earlier in this task"), "the grant covers its own task");
        assert_eq!(b.need("mb", "t_0001", None, &spec_write("b")), Need::Yes(Tier::Amber), "another mission's task of the same id asks");
        let other = b.request(req_in("mb", &spec_write("b"), "t_0001"));
        assert_eq!(b.get(&other.approval_id).map(|r| r.mission_id), Some("mb".to_string()), "mission B's card is raised and open");
        assert_eq!(b.allow_similar(), vec![("ma".to_string(), "t_0001".to_string(), "write_file".to_string(), "write_file specs/*".to_string())], "the listing names the mission");
        // Ending B's task leaves A's grant; ending A's ends it.
        assert!(b.end_task("mb", "t_0001"));
        assert_eq!(b.need("ma", "t_0001", None, &spec_write("c")), Need::No("allowed similar earlier in this task"));
        assert!(b.end_task("ma", "t_0001"));
        assert!(b.allow_similar().is_empty());
    }

    /// specs/138a AC-17: the degraded set is per (mission, task): mission A's `t_0001` on a weaker model leaves mission B's `t_0001` under
    /// the permission mode, and ending B's task does not lift A's mark.
    #[test]
    fn spec_138a_ac_17_the_degraded_set_does_not_cross_missions() {
        let b = Broker::new("ap_");
        let mut edit = spec_write("x");
        edit.kind = ActionKind::WorktreeEdit;
        b.set_mode(Mode::AcceptEdits);
        b.mark_degraded("ma", "t_0001");
        assert!(b.is_degraded("ma", "t_0001") && !b.is_degraded("mb", "t_0001"));
        assert_eq!(b.need("ma", "t_0001", None, &edit), Need::Yes(Tier::Amber), "the degraded task asks");
        assert_eq!(b.need("mb", "t_0001", None, &edit), Need::No("permission mode"), "the other mission's task of the same id does not");
        assert!(b.end_task("mb", "t_0001"));
        assert!(b.is_degraded("ma", "t_0001"), "ending B's task leaves A's mark");
        assert!(b.end_task("ma", "t_0001"));
        assert!(!b.is_degraded("ma", "t_0001"));
    }

    /// specs/138a AC-17: `end_task` for mission A's `t_0001` denies A's open cards only; mission B's `t_0001` cards stay open.
    #[tokio::test]
    async fn spec_138a_ac_17_ending_one_missions_task_leaves_the_other_missions_cards_open() {
        let b = Broker::new("ap_");
        let c = spec_write("x");
        let a = b.request(req_in("ma", &c, "t_0001"));
        let bb = b.request(req_in("mb", &c, "t_0001"));
        let b_id = bb.approval_id.clone();
        assert!(b.end_task("ma", "t_0001"));
        assert_eq!(a.wait().await, Resolution::Denied { reason: "the task ended".into() });
        assert_eq!(b.pending().iter().map(|r| r.approval_id.clone()).collect::<Vec<_>>(), vec![b_id.clone()], "B's card is still open");
        assert_eq!(b.resolve(&b_id, &payload_blake3(&c.payload), Answer::Allow, "c").unwrap(), Resolution::Approved { similar: false });
        assert_eq!(bb.wait().await, Resolution::Approved { similar: false });
    }

    /// specs/138a AC-17: a call that names no mission is refused, never guessed. `need` asks (no mode, grant or session grant applies),
    /// `request` denies the card without raising it, `end_task` changes nothing, and nothing is marked degraded.
    #[tokio::test]
    async fn spec_138a_ac_17_a_call_without_a_mission_is_refused() {
        let b = Broker::new("ap_");
        let first = spec_write("a");
        let w = b.request(req_in("ma", &first, "t_0001"));
        b.resolve(&w.approval_id, &payload_blake3(&first.payload), Answer::AllowSimilar, "c").unwrap();
        let mut edit = spec_write("x");
        edit.kind = ActionKind::WorktreeEdit;
        b.set_mode(Mode::MissionAuto);
        assert_eq!(b.need("", "t_0001", None, &spec_write("b")), Need::Yes(Tier::Amber), "a grant for the id in some mission is not applied");
        assert_eq!(b.need("", "t_0001", None, &edit), Need::Yes(Tier::Amber), "nor the permission mode");
        assert_eq!(b.need("", "t_0001", None, &classify("write_file", &json!({"path": "missions/m/n.md", "content": "x"})).unwrap()), Need::No("green"), "green still never asks");
        let open = b.request(req_in("ma", &spec_write("c"), "t_0002"));
        let none = b.request(req_in("", &spec_write("c"), "t_0002"));
        let none_id = none.approval_id.clone();
        assert_eq!(none.wait().await, Resolution::Denied { reason: NO_MISSION.into() });
        assert!(b.get(&none_id).is_none(), "the card was never raised");
        assert_eq!(b.resolved_by(&none_id), None, "and nothing is kept of it");
        assert!(!b.end_task("", "t_0002"), "end_task without a mission is refused");
        assert!(b.get(&open.approval_id).is_some(), "and leaves every card open");
        assert_eq!(b.allow_similar().len(), 1, "and every grant");
        b.mark_degraded("", "t_0001");
        assert!(!b.is_degraded("ma", "t_0001") && b.is_degraded("", "t_0001"), "nothing is marked; a missionless task counts as degraded");
        // A session grant is not applied to a missionless call either.
        let mut shell = spec_write("s");
        shell.tool = "shell".into();
        shell.pattern = "shell ls".into();
        let s = b.request(req_in("ma", &shell, "t_0003"));
        assert_eq!(b.resolve(&s.approval_id, &payload_blake3(&shell.payload), Answer::AllowSession, "c").unwrap(), Resolution::Approved { similar: true });
        assert_eq!(b.need("mz", "t_0009", None, &shell), Need::No("allowed for this session"), "the session grant covers a named task");
        assert_eq!(b.need("", "t_0009", None, &shell), Need::Yes(Tier::Amber), "but not a call that names no mission");
        // A refused card is not kept: the broker's state does not grow with refused calls.
        let before = b.state.lock().unwrap().resolved.len();
        for _ in 0..50 {
            let _ = b.request(req_in("", &spec_write("c"), "t_0002"));
        }
        assert_eq!(b.state.lock().unwrap().resolved.len(), before, "refused calls leave no record behind");
    }

    /// specs/138a AC-17: a blank or whitespace-only task id is refused exactly as a missing mission is, and no grant is stored under it.
    /// spec 058 §24.8 P0-2(c): an edit belongs to the card it was made on. It is not handed to another task's identical plan, and one
    /// that was never taken does not ride into a later card of the same key.
    #[tokio::test]
    async fn spec_058_p0_2c_an_edit_is_keyed_by_mission_task_and_hash_and_does_not_outlive_its_card() {
        let b = Arc::new(Broker::new("ap_"));
        let plan = |task: &str| Request { tool: "dispatch_agent".into(), pattern: "dispatch_agent".into(), payload: json!({"tool": "dispatch_agent", "plan": "sp_d0", "objective": "o"}), ..red(task) };
        let w1 = b.request(plan("t1"));
        let w2 = b.request(plan("t2"));
        let (c1, c2) = (b.get(&w1.approval_id).unwrap(), b.get(&w2.approval_id).unwrap());
        assert_eq!(c1.payload_blake3, c2.payload_blake3, "the same plan text hashes alike");
        b.resolve_bound_edit(&c1.workspace, &c1.approval_id, &c1.payload_blake3, Answer::Allow, "console-1", Some("edited")).unwrap();
        assert_eq!(b.take_edit("m1", "t2", &c1.payload_blake3), None, "another task's identical plan never receives it");
        assert_eq!(b.take_edit("m2", "t1", &c1.payload_blake3), None, "nor another mission's");
        // An edit left untaken is dropped when the same key is raised again.
        let w3 = b.request(plan("t3"));
        let c3 = b.get(&w3.approval_id).unwrap();
        b.resolve_bound_edit(&c3.workspace, &c3.approval_id, &c3.payload_blake3, Answer::Allow, "console-1", Some("stale")).unwrap();
        let w4 = b.request(plan("t3"));
        let c4 = b.get(&w4.approval_id).unwrap();
        assert_eq!(b.take_edit("m1", "t3", &c4.payload_blake3), None, "a stale edit is not the new card's");
        assert_eq!(b.take_edit("m1", "t1", &c1.payload_blake3), Some("edited".into()));
        assert_eq!(b.take_edit("m1", "t1", &c1.payload_blake3), None, "taken once");
    }

    #[tokio::test]
    async fn spec_138a_ac_17_a_blank_task_id_is_refused_like_a_missing_mission() {
        let b = Broker::new("ap_");
        let mut edit = spec_write("x");
        edit.kind = ActionKind::WorktreeEdit;
        b.set_mode(Mode::MissionAuto);
        for blank in ["", " ", "\t "] {
            assert_eq!(b.need("ma", blank, None, &edit), Need::Yes(Tier::Amber), "no mode applies to task {blank:?}");
            let w = b.request(req_in("ma", &spec_write("c"), blank));
            assert_eq!(w.wait().await, Resolution::Denied { reason: NO_MISSION.into() }, "task {blank:?}");
            assert!(!b.end_task("ma", blank));
            b.mark_degraded("ma", blank);
            assert!(b.is_degraded("ma", blank));
        }
        assert!(b.pending().is_empty() && b.allow_similar().is_empty() && b.state.lock().unwrap().degraded.is_empty());
        assert_eq!(b.need("ma", "t_0001", None, &edit), Need::No("permission mode"), "a named task is unaffected");
    }

    /// specs/138a AC-17: after `end_task`, a call the task still had in flight is never approved automatically (mode, grant or session
    /// grant), and a card it raises is denied at once; another mission's task of that id is unaffected; resuming lifts the tombstone.
    #[tokio::test]
    async fn spec_138a_ac_17_an_ended_task_gets_no_automatic_approval_and_its_new_cards_are_denied() {
        let b = Broker::new("ap_");
        let first = spec_write("a");
        let w = b.request(req_in("ma", &first, "t_0001"));
        b.resolve(&w.approval_id, &payload_blake3(&first.payload), Answer::AllowSimilar, "c").unwrap();
        let mut edit = spec_write("x");
        edit.kind = ActionKind::WorktreeEdit;
        b.set_mode(Mode::AcceptEdits);
        b.mark_degraded("ma", "t_0001");
        assert!(b.end_task("ma", "t_0001"));
        assert!(b.has_ended("ma", "t_0001") && !b.has_ended("mb", "t_0001"));
        assert_eq!(b.need("ma", "t_0001", None, &edit), Need::Yes(Tier::Amber), "no mode for an ended task");
        assert_eq!(b.need("ma", "t_0001", None, &spec_write("b")), Need::Yes(Tier::Amber), "no grant for an ended task");
        let late = b.request(req_in("ma", &spec_write("b"), "t_0001"));
        let late_id = late.approval_id.clone();
        assert_eq!(late.wait().await, Resolution::Denied { reason: TASK_ENDED.into() });
        assert!(b.get(&late_id).is_none(), "the card was never raised");
        assert_eq!(b.need("mb", "t_0001", None, &edit), Need::No("permission mode"), "the other mission's task of that id is unaffected");
        b.reopen_task("ma", "t_0001");
        assert_eq!(b.need("ma", "t_0001", None, &edit), Need::No("permission mode"), "resumed, it starts again under the mode");
        assert!(b.allow_similar().is_empty(), "with no grant from before it ended");
    }

    /// specs/138a AC-17 (§14.8 item 16, fix F4): a task reopened through `reopen_until_dropped` is ended again however its holder
    /// leaves: a plain return, a panic, or a future that is cancelled while one of its cards waits. Each time the task has ended, `need`
    /// gives it no automatic approval, a new card (Red included) is denied `TASK_ENDED`, and the grant and degraded mark it had stay cleared.
    #[tokio::test]
    async fn spec_138a_ac_17_a_reopened_task_is_ended_again_on_every_exit_path() {
        let b = Broker::new("ap_");
        b.set_mode(Mode::AcceptEdits);
        let mut edit = spec_write("x");
        edit.kind = ActionKind::WorktreeEdit;
        let ended = |b: &Arc<Broker>, why: &str| {
            assert!(b.has_ended("ma", "t_0001"), "{why}: the task is ended again");
            assert_eq!(b.need("ma", "t_0001", None, &edit), Need::Yes(Tier::Amber), "{why}: no automatic approval");
            assert!(!b.is_degraded("ma", "t_0001") && b.allow_similar().is_empty(), "{why}: no degraded mark and no grant comes back");
        };
        let denied = |b: &Arc<Broker>| {
            let late = b.request(Request { mission_id: "ma".into(), ..red("t_0001") });
            let id = late.approval_id.clone();
            (late, id)
        };
        // A grant and a degraded mark before it ended; ending clears both.
        let first = spec_write("a");
        let w = b.request(req_in("ma", &first, "t_0001"));
        b.resolve(&w.approval_id, &payload_blake3(&first.payload), Answer::AllowSimilar, "c").unwrap();
        b.mark_degraded("ma", "t_0001");
        assert!(b.end_task("ma", "t_0001"));

        // 1. A plain return.
        {
            let _open = b.reopen_until_dropped("ma", "t_0001");
            assert!(!b.has_ended("ma", "t_0001"));
            assert_eq!(b.need("ma", "t_0001", None, &edit), Need::No("permission mode"), "open, the mode applies again");
        }
        ended(&b, "after a return");

        // 2. A panic while the task is open.
        let b2 = b.clone();
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let _open = b2.reopen_until_dropped("ma", "t_0001");
            panic!("the merge step failed");
        }));
        assert!(panicked.is_err());
        ended(&b, "after a panic");

        // 3. A future cancelled while a card it raised waits: the card is denied and the task ends again.
        let (b3, raised) = (b.clone(), Arc::new(tokio::sync::Notify::new()));
        let r2 = raised.clone();
        let h = tokio::spawn(async move {
            let _open = b3.reopen_until_dropped("ma", "t_0001");
            let w = b3.request(Request { mission_id: "ma".into(), ..red("t_0001") });
            r2.notify_one();
            w.wait().await
        });
        raised.notified().await;
        let card = b.pending().into_iter().next().expect("the open task raised its card");
        assert_eq!(card.tier, Tier::Red);
        h.abort();
        assert!(h.await.unwrap_err().is_cancelled());
        ended(&b, "after a cancellation");
        assert!(b.pending().is_empty(), "the waiting card went with the task");
        assert_eq!(b.get(&card.approval_id), None);

        let (late, id) = denied(&b);
        assert_eq!(late.wait().await, Resolution::Denied { reason: TASK_ENDED.into() }, "a new card, Red included, is denied");
        assert!(b.get(&id).is_none(), "and never raised");
        // A blank task id changes nothing, open or dropped.
        drop(b.reopen_until_dropped("ma", " "));
        assert!(!b.has_ended("ma", " "));
    }

    /// specs/138a AC-17: a Red card stays Red whatever the mission says. `need` never sees a Red action (classified actions are Green
    /// or Amber), and a Red card with no mission is denied, never lowered to Amber or raised as one.
    #[tokio::test]
    async fn spec_138a_ac_17_a_red_card_without_a_mission_stays_red_and_is_denied() {
        let b = Broker::new("ap_");
        let w = b.request(Request { mission_id: String::new(), ..red("t_0001") });
        assert_eq!(w.wait().await, Resolution::Denied { reason: NO_MISSION.into() });
        assert!(b.pending().is_empty(), "nothing was raised, at any tier");
        let ok = b.request(red("t_0001"));
        assert_eq!(b.get(&ok.approval_id).map(|r| r.tier), Some(Tier::Red), "with a mission it is raised Red");
    }
}
