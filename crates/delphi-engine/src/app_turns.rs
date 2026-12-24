//! The app's turns without the driver seat (`specs/138a` §13.2 items 2, 4 and 5, §13.3 items 1 and 3; slice D3).
//!
//! - **Order is the mission's own.** Each mission keeps an app turn sequence (`app_seq`, from 0) and the `turn_id`s it has committed, in
//!   [`TURNS_FILE`] in the mission's folder, so a restart keeps both. A submit commits under an exclusive per-mission lock (never the
//!   seat's shared read guard): a `turn_id` already committed returns the earlier answer and starts nothing; otherwise the turn commits
//!   only when `expected_seq` equals `app_seq`, which then rises by one; a mismatch is refused [`SEQ_MISMATCH`] with `current_seq`.
//! - **Who it goes to.** An explicit `target`; else one `@<name>` or `@<role>` mention ([`mentions`]); more than one distinct role
//!   mentioned, the `orchestrator`; none, reply inference (§13.3 item 2, slice D5, [`crate::route_infer`]): a short reply goes to the
//!   latest candidate's author (`how: inferred`), anything else to the `orchestrator` (`how: default`). Inference runs before the
//!   per-mission lock is taken, within its budget, so it never holds the lock.
//! - **Events.** `turn.accepted {mission, task_id, turn_id, seq, by}` and `turn.routed {mission, task_id, role, how}`, neither with any
//!   prompt text; the hub sends both to console and app clients only (`delphi_core::hub::CLIENT_ONLY_EVENTS`).
//! - The turn itself is the console's `task.submit` path ([`EngineService::task_submit_by`]), with its checks and `by: app:<key name>`:
//!   its own task, transcript and, for the builder, worktree.

use super::{err, EngineService};
use delphi_core::event::EventEnvelope;
use delphi_core::proto::{code, RpcError};
use delphi_core::server::RpcOutcome;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

/// The file in a mission's folder that holds its app turn sequence and the `turn_id`s it committed.
pub const TURNS_FILE: &str = "app_turns.json";
/// The refusal's `data.reason` when `expected_seq` is not the mission's `app_seq`.
pub const SEQ_MISMATCH: &str = "thread_seq_mismatch";
/// The role a turn goes to when it names none, or names more than one.
pub const DEFAULT_ROLE: &str = "orchestrator";

/// A mission's app turn record.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct TurnState {
    pub seq: u64,
    /// Each committed `turn_id` and the answer it was given, returned unchanged to a retry.
    pub committed: BTreeMap<String, Value>,
}

impl TurnState {
    /// The mission's record, or a fresh one when it has none yet. An unreadable record is an error, never a silent restart at 0.
    pub fn load(dir: &Path) -> Result<TurnState, String> {
        match std::fs::read(dir.join(TURNS_FILE)) {
            Ok(b) => serde_json::from_slice(&b).map_err(|e| format!("this mission's app turn record cannot be read: {e}")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(TurnState::default()),
            Err(e) => Err(format!("this mission's app turn record cannot be read: {e}")),
        }
    }

    /// Written to a temporary file and renamed, so a reader sees all of it or none.
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        let tmp = dir.join(format!("{TURNS_FILE}.tmp"));
        std::fs::write(&tmp, serde_json::to_vec(self).map_err(std::io::Error::other)?)?;
        std::fs::rename(&tmp, dir.join(TURNS_FILE))
    }
}

/// A `turn_id`: 16 random bytes the app makes per send, as 32 lowercase hex digits.
pub fn turn_id_form(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The interactive roles a mention names (`specs/138a` §13.3 item 1), in the order first mentioned, each once. `roles` pairs a role id
/// with the theme's display name for it. `@<name>` or `@<role>` (any case) is a mention when it stands at the start of the text or after
/// whitespace, is not inside inline or fenced code, and is not followed by `/`, `.`, `@` or a word character: so a path, an email address
/// or a package scope is not one.
pub fn mentions(text: &str, roles: &[(String, String)]) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    let (mut out, mut fenced, mut inline, mut i) = (Vec::new(), false, false, 0);
    while i < chars.len() {
        let c = chars[i];
        if c == '`' {
            let run = chars[i..].iter().take_while(|x| **x == '`').count();
            if run >= 3 {
                fenced = !fenced;
            } else if !fenced {
                inline = !inline;
            }
            i += run;
            continue;
        }
        if c == '\n' {
            // Inline code does not run past a line; a stray backtick does not hide the rest of the text.
            inline = false;
        }
        if c == '@' && !fenced && !inline && (i == 0 || chars[i - 1].is_whitespace()) {
            let end = chars[i + 1..].iter().position(|x| !word(*x)).map_or(chars.len(), |n| i + 1 + n);
            let next = chars.get(end).copied();
            if end > i + 1 && !matches!(next, Some('/' | '.' | '@')) {
                let name: String = chars[i + 1..end].iter().collect::<String>().to_lowercase();
                if let Some((role, _)) = roles.iter().find(|(r, d)| r.to_lowercase() == name || (!d.is_empty() && d.to_lowercase() == name)) {
                    if !out.contains(role) {
                        out.push(role.clone());
                    }
                }
            }
            i = end.max(i + 1);
            continue;
        }
        i += 1;
    }
    out
}

/// Who a turn with no explicit target goes to, and how (`turn.routed`'s `how`): one role mentioned, that role (`mention`); more than one,
/// the orchestrator (`mention`, the rule that chose it); none, the orchestrator (`default`), which the caller may replace with an
/// inferred reply ([`EngineService::infer_reply`]).
pub fn route(text: &str, roles: &[(String, String)]) -> (String, &'static str) {
    let named = mentions(text, roles);
    match named.len() {
        0 => (DEFAULT_ROLE.to_string(), "default"),
        1 => (named[0].clone(), "mention"),
        _ => (DEFAULT_ROLE.to_string(), "mention"),
    }
}

fn mismatch(current: u64) -> RpcError {
    RpcError { code: code::THREAD_SEQ_MISMATCH, message: format!("the thread moved on (it is at {current}): redraw it, then send again"), data: Some(json!({"reason": SEQ_MISMATCH, "current_seq": current})) }
}

impl EngineService {
    /// The exclusive lock of one mission's app turns.
    pub(super) fn turn_lock(&self, mission: &str) -> Arc<tokio::sync::Mutex<()>> {
        self.app_asked.lock().unwrap().turn_locks.entry(mission.to_string()).or_default().clone()
    }

    /// The interactive roles a mention may name, each with the theme's display name.
    fn mention_roles(&self) -> Vec<(String, String)> {
        let (ws, home) = (&self.engine.ws.dir, &self.engine.ws.home);
        self.engine.active_interactive().into_iter().map(|r| (r.clone(), crate::research_host::display_name(ws, home, &r))).collect()
    }

    /// Reply inference (`specs/138a` §13.3 item 2, D5): the role a turn with no target and no mention answers, or `None` for the
    /// orchestrator. It reads the current session of the mission's log off the async threads, with no lock held, and gives up after
    /// [`crate::route_infer::BUDGET`]. The candidates are the roles interactive and not quarantined now.
    async fn infer_reply(&self, m: &Arc<crate::mission::MissionState>, prompt: &str) -> Option<String> {
        let eligible = self.engine.active_interactive();
        let (m, text) = (m.clone(), prompt.to_string());
        let budget = crate::route_infer::budget_for(&m.dir);
        let job = tokio::task::spawn_blocking(move || {
            crate::route_infer::before_reading(&m.dir);
            let events = m.replay().ok()?;
            let (_, session) = crate::session::current(&events);
            crate::route_infer::infer(&text, &crate::route_infer::chat(session), &eligible)
        });
        tokio::time::timeout(budget, job).await.ok()?.ok()?
    }

    /// The mission an app act names (`mission`, `specs/138b` §21.2 item 1), a turn's first of all: a mission of this workspace, never a new one (the daemon makes missions), never a host
    /// session's and never a held one.
    ///
    /// An act that starts work goes through [`EngineService::work_mission`], which also checks the mission's project. This one alone is for
    /// the acts that stop or pause work, which a project on hold must never refuse.
    pub(super) async fn named_mission(&self, id: &Value) -> Result<Arc<crate::mission::MissionState>, RpcError> {
        let (id, _) = self.named_mission_dir(id)?;
        self.mission(Some(&id)).await
    }

    /// The checks of [`Self::named_mission`]: the mission's id and folder, nothing opened.
    pub(super) fn named_mission_dir(&self, id: &Value) -> Result<(String, std::path::PathBuf), RpcError> {
        let Some(id) = id.as_str().filter(|i| super::valid_mission_id(i)) else {
            return Err(err(code::INVALID_PARAMS, "`mission` is a mission's id: lowercase letters, digits and `-`"));
        };
        let dir = delphi_core::sessions::dir(&self.engine.ws.dir, id);
        if id.starts_with("host-") || (!dir.is_dir() && id != self.default_mission) {
            return Err(err(code::NOT_FOUND, "no open mission of this workspace has that id"));
        }
        if let Some(line) = crate::scope::held_call(&self.engine.ws.dir, &dir, Path::new("")) {
            return Err(err(code::FORBIDDEN, line));
        }
        Ok((id.to_string(), dir))
    }

    /// `app.task_submit {mission, project_id?, prompt, expected_seq, turn_id, target?}` (`control`, no seat): the ids it names, for the record, and the
    /// answer. The caller has read the key's grants and checked the parameter names.
    pub(crate) async fn app_turn_submit(&self, p: &Value, by: &str) -> (Value, RpcOutcome) {
        let ids = super::app_requests::named_project_id(p, json!({"mission_id": p["mission"].as_str().map(|m| m.chars().take(64).collect::<String>()), "turn_id": p["turn_id"].as_str().filter(|t| turn_id_form(t))}));
        (ids, self.turn_submit_checked(p, by).await)
    }

    async fn turn_submit_checked(&self, p: &Value, by: &str) -> RpcOutcome {
        let (Some(prompt), Some(expected), Some(turn_id)) = (p["prompt"].as_str(), p["expected_seq"].as_u64(), p["turn_id"].as_str()) else {
            return Err(err(code::INVALID_PARAMS, "`app.task_submit` takes a `mission`, a `prompt`, an `expected_seq` (a whole number) and a `turn_id`, and may take a `target` role"));
        };
        if !turn_id_form(turn_id) {
            return Err(err(code::INVALID_PARAMS, "`turn_id` is 16 random bytes as 32 lowercase hex digits"));
        }
        let target = match &p["target"] {
            Value::Null => None,
            Value::String(t) => Some(t.clone()),
            _ => return Err(err(code::INVALID_PARAMS, "`target` is a role's name")),
        };
        let m = self.work_mission(p).await?;
        // Who it goes to is settled before the lock: inference reads the log and may take its budget, and must hold no lock (AC-19).
        let (role, how) = match target {
            Some(t) => (t, "mention"),
            None => match route(prompt, &self.mention_roles()) {
                (_, "default") => match self.infer_reply(&m, prompt).await {
                    Some(r) => (r, "inferred"),
                    None => (DEFAULT_ROLE.to_string(), "default"),
                },
                named => named,
            },
        };
        let lock = self.turn_lock(&m.id);
        let _held = lock.lock().await;
        let mut state = TurnState::load(&m.dir).map_err(|e| err(-32000, e))?;
        if let Some(earlier) = state.committed.get(turn_id) {
            return Ok(earlier.clone());
        }
        if expected != state.seq {
            return Err(mismatch(state.seq));
        }
        // Choosing the role and waiting for the turn before took time: the project is admitted again as the task starts (`specs/138b` §21.2).
        self.work_place(p)?;
        let started = self.task_submit_by(&json!({"target": role, "prompt": prompt, "mission_id": m.id}), Some(by)).await?;
        let task_id = started["task_id"].as_str().unwrap_or("").to_string();
        state.seq += 1;
        let mut answer = started;
        answer["turn_id"] = json!(turn_id);
        answer["seq"] = json!(state.seq);
        state.committed.insert(turn_id.to_string(), answer.clone());
        if let Err(e) = state.save(&m.dir) {
            // The task has started; the record is the order's, so its loss is said loudly. The next submit reads the old record and is
            // refused as a mismatch rather than starting a second turn at the same place.
            delphi_core::elog::error("app", "app_turns_save", &format!("the app turn record of {} was not saved: {e}", m.id), json!({"mission": m.id}));
        }
        let mut accepted = EventEnvelope::new(&m.id, "turn.accepted", json!({"mission": m.id, "task_id": task_id, "turn_id": turn_id, "seq": state.seq, "by": by}));
        accepted.task_id = Some(task_id.clone());
        let _ = m.append(accepted).await;
        let mut routed = EventEnvelope::new(&m.id, "turn.routed", json!({"mission": m.id, "task_id": task_id, "role": role, "how": how}));
        routed.task_id = Some(task_id);
        let _ = m.append(routed).await;
        Ok(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roles() -> Vec<(String, String)> {
        [("orchestrator", "Athena"), ("builder", "Hephaestus"), ("architect", "Daedalus"), ("scout", "Hermes")].iter().map(|(r, d)| (r.to_string(), d.to_string())).collect()
    }

    /// `specs/138a` AC-18: the orchestrator's display name in lower and title case and `@orchestrator` route to the orchestrator; an email
    /// address, a path, inline code and a package scope are not mentions; two distinct mentions route to the orchestrator.
    #[test]
    fn spec_138a_ac_18_mentions() {
        let r = roles();
        for text in ["@athena what next?", "@Athena, what next?", "@orchestrator please", "hi @ATHENA"] {
            assert_eq!(route(text, &r), ("orchestrator".to_string(), "mention"), "{text}");
        }
        assert_eq!(route("@hephaestus fix it", &r), ("builder".to_string(), "mention"));
        assert_eq!(route("@Builder: fix it\nthanks", &r), ("builder".to_string(), "mention"));
        for text in ["mail ops@builder.dev today", "see @project/delphi/specs/x.md", "run `@builder` here", "the @architect/cli package", "```\n@builder\n```", "@builder.", "@builder@x", "@builderx", "@nobody here", "email@Athena"] {
            assert_eq!(route(text, &r), ("orchestrator".to_string(), "default"), "{text}");
        }
        assert_eq!(route("@builder and @architect, both of you", &r), ("orchestrator".to_string(), "mention"), "two distinct roles");
        assert_eq!(route("@builder @Hephaestus again", &r), ("builder".to_string(), "mention"), "one role twice is one role");
        assert_eq!(mentions("a stray ` backtick\n@scout look", &r), ["scout"], "inline code ends at the line");
        assert_eq!(mentions("```rust\nlet x = 1;\n```\n@scout look", &r), ["scout"], "after the fence closes");
    }

    #[test]
    fn turn_ids_and_the_record_round_trip() {
        assert!(turn_id_form(&"0a".repeat(16)) && !turn_id_form(&"0A".repeat(16)) && !turn_id_form("abc") && !turn_id_form(&"g".repeat(32)));
        let t = tempfile::tempdir().unwrap();
        assert_eq!(TurnState::load(t.path()).unwrap(), TurnState::default());
        let mut s = TurnState { seq: 3, ..Default::default() };
        s.committed.insert("a".repeat(32), json!({"task_id": "t_0003"}));
        s.save(t.path()).unwrap();
        assert_eq!(TurnState::load(t.path()).unwrap(), s);
        std::fs::write(t.path().join(TURNS_FILE), "{not json").unwrap();
        assert!(TurnState::load(t.path()).is_err(), "an unreadable record is never read as a fresh one");
    }
}
