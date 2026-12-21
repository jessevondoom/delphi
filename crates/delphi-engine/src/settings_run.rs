//! Changing settings while Delphi runs (`specs/035` D-17..D-19): the tier a role starts on and the mission's budget ceiling. The operator
//! can ask for a change in their own words; the change is made and the reply says exactly what changed. A change anyone else proposes (the
//! orchestrator unasked, or Delphi noticing a pattern) waits as a suggestion for the operator to accept.

use crate::engine::{tool_result_error, Engine, SpanCtx};
use crate::mission::MissionState;
use crate::settings_store::{self, Setting};
use crate::tools::ToolResult;
use crate::mission::EngineError;
use delphi_core::event::EventEnvelope;
use delphi_core::provenance::Tier;
use serde_json::{json, Value};
use std::sync::Arc;

/// Held by every settings writer (`Engine::apply_setting`, `change_setting`, the console's `budget.set`) for the whole of its write, and by
/// `change_setting` from its classification to its commit (`specs/058` §24.19 rule 4(b)), so no write lands between a decision and the
/// change it decided.
pub(crate) static SETTINGS_WRITE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// How many times the orchestrator raises one role to one tier, in a mission, before Delphi suggests making it the role's default.
pub const RAISES_BEFORE_A_SUGGESTION: usize = 3;

/// What a change did, in the words the operator is told.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    pub key: String,
    pub old: String,
    pub new: String,
    pub text: String,
}

fn normalize(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Is `quote` something the operator wrote in `prompt`? At least eight characters, so "yes" cannot vouch for anything.
pub fn quoted_from(prompt: &str, quote: &str) -> bool {
    let q = normalize(quote);
    q.chars().count() >= 8 && normalize(prompt).contains(&q)
}

impl Engine {
    /// The tier a role starts on in this workspace: the operator's override, else the shipped manifest's.
    pub fn role_default_tier(&self, role: &str) -> String {
        if let Some(t) = settings_store::load(&self.ws.dir).role_tier.get(role) {
            return t.clone();
        }
        self.ws.load_manifest(role).map(|m| m.tier().to_string()).unwrap_or_else(|_| "workhorse".into())
    }

    /// As [`Engine::role_default_tier`] for a manifest already in hand.
    pub(crate) fn default_tier_of(&self, role: &str, manifest: &crate::workspace::AgentManifest) -> String {
        settings_store::load(&self.ws.dir).role_tier.get(role).cloned().unwrap_or_else(|| manifest.tier().to_string())
    }

    /// Make one change and log it. `by` is `operator` (their command), `prompt` (asked for in their words, verified) or `suggestion` (they
    /// accepted one); `suggestion` names the suggestion that was accepted.
    pub async fn apply_setting(&self, m: &Arc<MissionState>, s: &Setting, by: &str, quote: Option<&str>, reason: &str, suggestion: Option<&str>) -> Result<Applied, String> {
        let _held = SETTINGS_WRITE.lock().await;
        self.apply_setting_at(m, s, by, quote, reason, suggestion, None).await
    }

    /// As [`Engine::apply_setting`], the change marked with the tier of the turn that made it (`specs/058` §24.19 rule 4A).
    #[allow(clippy::too_many_arguments)]
    async fn apply_setting_at(&self, m: &Arc<MissionState>, s: &Setting, by: &str, quote: Option<&str>, reason: &str, suggestion: Option<&str>, tier: Option<Tier>) -> Result<Applied, String> {
        let applied = match s {
            Setting::RoleTier { role, tier } => {
                let shipped = self.ws.load_manifest(role).map(|mf| mf.tier().to_string()).map_err(|e| format!("cannot read the `{}` manifest: {:?}", role, e))?;
                let mut o = settings_store::load(&self.ws.dir);
                let old = o.role_tier.get(role).cloned().unwrap_or_else(|| shipped.clone());
                match tier {
                    Some(t) => {
                        o.role_tier.insert(role.clone(), t.clone());
                    }
                    None => {
                        o.role_tier.remove(role);
                    }
                }
                settings_store::save(&self.ws.dir, &o).map_err(|e| format!("could not save the setting: {}", e))?;
                let new = tier.clone().unwrap_or_else(|| shipped.clone());
                let text = if old == new {
                    format!("{} already starts on {}; nothing changed.", role, new)
                } else if tier.is_none() {
                    format!("{} is back to its shipped default, {} (it started on {}). This applies to tasks that start from now on.", role, new, old)
                } else {
                    format!("{} now starts on {} (it started on {}; shipped: {}). This applies to tasks that start from now on. Undo: /settings reset {}.", role, new, old, shipped, role)
                };
                Applied { key: s.key(), old, new, text }
            }
            Setting::MissionBudget { usd } => {
                let old = m.budget.lock().unwrap().cap_micro() as f64 / 1e6;
                m.append(EventEnvelope::new(&m.id, "budget.cap", json!({"cap": delphi_core::budget::usd_to_micro(*usd), "usd": usd, "by": by}))).await.map_err(|e| e.to_string())?;
                Applied { key: s.key(), old: format!("{}", old), new: format!("{}", usd), text: format!("The mission's budget ceiling is now ${:.2} (it was ${:.2}).", usd, old) }
            }
            Setting::ReduceMotion { on } => {
                let mut o = settings_store::load(&self.ws.dir);
                let old = o.reduce_motion;
                o.reduce_motion = *on;
                settings_store::save(&self.ws.dir, &o).map_err(|e| format!("could not save the setting: {}", e))?;
                let word = |b: bool| if b { "on" } else { "off" }.to_string();
                let text = if old == *on {
                    format!("Reduce motion is already {}; nothing changed.", word(*on))
                } else if *on {
                    "Reduce motion is on: the badges, faces and spinners stand still. Undo: /reduce-motion off.".to_string()
                } else {
                    "Reduce motion is off: the animations are back (DELPHI_REDUCE_MOTION and NO_COLOR still stop them).".to_string()
                };
                Applied { key: s.key(), old: word(old), new: word(*on), text }
            }
            Setting::Pace { pace } => {
                let old = std::mem::replace(&mut *self.pace.lock().unwrap(), *pace);
                let text = match (old == *pace, pace) {
                    (true, _) => format!("The pace is already {}; nothing changed.", pace.as_str()),
                    (_, crate::route::Pace::Balanced) => "The pace is balanced again: work goes where it usually does. ".to_string(),
                    (_, crate::route::Pace::Sprint) => "Sprint: work goes to the providers that are running freely, and away from one that is being throttled. No role starts on a lower model. Undo: /pace balanced.".to_string(),
                    (_, crate::route::Pace::Frugal) => "Frugal: subscription and local providers are used first, so the metered ones are kept for when they are needed. No role starts on a lower model. Undo: /pace balanced.".to_string(),
                };
                Applied { key: s.key(), old: old.as_str().into(), new: pace.as_str().into(), text: text.trim().to_string() }
            }
        };
        let mut changed = json!({"key": applied.key, "old": applied.old, "new": applied.new, "by": by, "quote": quote, "reason": reason, "suggestion": suggestion, "text": applied.text});
        if let Some(t) = tier {
            changed["tier"] = json!(t.as_str());
        }
        let _ = m.append(EventEnvelope::new(&m.id, "setting.changed", changed)).await;
        Ok(applied)
    }

    /// Record a suggestion, unless the same one is already open.
    pub async fn suggest_setting(&self, m: &Arc<MissionState>, s: &Setting, reason: &str, by: &str) -> Option<String> {
        let events = m.replay().ok()?;
        if settings_store::pending(&events).iter().any(|p| p.key == s.key() && p.value == s.value_text()) {
            return None;
        }
        let id = settings_store::next_id(&events);
        let why = crate::observe::sanitize(reason).split_whitespace().collect::<Vec<_>>().join(" ").chars().take(300).collect::<String>();
        m.append(EventEnvelope::new(&m.id, "setting.suggested", json!({"id": id, "key": s.key(), "value": s.value_text(), "reason": why, "by": by}))).await.ok()?;
        Some(id)
    }

    /// The `change_setting` tool. Applied only when the operator really asked: this is the root task of a console message, nothing untrusted has
    /// been read in it, and `quote` is the operator's own words from that message. Anything else becomes a suggestion, and the reply says so.
    /// In the attended chat turn below the acting threshold, `specs/058` §24.19 rule 4(b): the whole change is classified first, and one that widens anything, or that
    /// Delphi cannot classify, is refused whole; a quoted change that widens nothing applies, marked with the turn's tier.
    pub(crate) async fn exec_settings(self: &Arc<Self>, sc: &SpanCtx, args: &Value) -> Result<ToolResult, EngineError> {
        let value = |v: &Value| v.as_str().map(String::from).or_else(|| v.as_f64().map(|n| n.to_string()));
        let mut raw: Vec<(String, Option<String>)> = Vec::new();
        if let Some(key) = args["key"].as_str() {
            raw.push((key.to_string(), value(&args["value"])));
        }
        for c in args["changes"].as_array().into_iter().flatten() {
            raw.push((c["key"].as_str().unwrap_or("").to_string(), value(&c["value"])));
        }
        // Rule 4(b) is the attended chat turn's (the scope of §24.19); every other span keeps `main`'s rule below.
        let tainted = sc.span.ceiling() < crate::session::ACTING_THRESHOLD && self.rule4_scope(sc);
        let refused = || tool_result_error(crate::planner_inputs::tainted_refusal("a setting that widens authority, or one Delphi cannot classify", sc.span.ceiling()));
        if raw.is_empty() || raw.iter().any(|(k, v)| k.is_empty() || v.is_none()) {
            return Ok(if tainted { refused() } else { tool_result_error(format!("change_setting needs `key` and `value`. Settable: {}", settings_store::SETTABLE)) });
        }
        let mut settings = Vec::new();
        for (k, v) in &raw {
            match settings_store::parse(k, &json!(v), &self.working_roles()) {
                Ok(s) => settings.push(s),
                Err(_) if tainted => return Ok(refused()),
                Err(e) => return Ok(tool_result_error(e)),
            }
        }
        // Held from the classification to the commit: every settings writer honours it.
        let held = SETTINGS_WRITE.lock().await;
        let decided = if tainted {
            match self.widens_nothing(&sc.m, &settings) {
                Some(rev) => Some(rev),
                None => return Ok(refused()),
            }
        } else {
            None
        };
        let quote = args["quote"].as_str().unwrap_or("").trim();
        let reason = args["reason"].as_str().unwrap_or("");
        let m = &sc.m;
        let events = m.replay().unwrap_or_default();
        let prompt = events.iter().find(|e| e.kind == "task.created" && e.task_id.as_deref() == Some(sc.task_id.as_str()) && e.payload["source"] == "operator").and_then(|e| e.payload["prompt"].as_str()).unwrap_or("");
        let quoted = sc.depth == 0 && !quote.is_empty() && quoted_from(prompt, quote);
        if quoted && (tainted || sc.span.ceiling() == Tier::L5) {
            // Compare-and-set: the revision the change was classified against must still be the one it is written to.
            if decided.as_ref().is_some_and(|rev| *rev != self.settings_revision(m)) {
                return Ok(refused());
            }
            let tier = tainted.then(|| sc.span.ceiling());
            let mut said = Vec::new();
            for s in &settings {
                match self.apply_setting_at(m, s, "prompt", Some(quote), reason, None, tier).await {
                    Ok(a) => said.push(a.text),
                    Err(e) => return Ok(tool_result_error(e)),
                }
            }
            drop(held);
            return Ok(ToolResult { content: format!("{} (Tell the operator exactly this.)", said.join(" ")), is_error: false });
        }
        drop(held);
        let why = if quote.is_empty() { "you did not quote the operator's words, so it is only a suggestion" } else if sc.depth != 0 { "only the operator's own task can change a setting; this one was dispatched" } else if sc.span.ceiling() != Tier::L5 && !tainted { "something untrusted has been read in this task, so a setting cannot be changed from it" } else { "the quote is not in the operator's message" };
        let by = if quote.is_empty() { "model" } else { "prompt" };
        let mut ids = Vec::new();
        for s in &settings {
            ids.push(self.suggest_setting(m, s, if reason.is_empty() { "the orchestrator proposed it" } else { reason }, by).await);
        }
        Ok(ToolResult {
            content: match ids.into_iter().flatten().collect::<Vec<_>>().as_slice() {
                [] => format!("Not applied: {}. The same suggestion is already waiting for the operator (`/settings`).", why),
                ids => format!("Not applied: {}. It is recorded as suggestion {} for the operator, who accepts it with `/settings accept {}`. Tell them it is waiting.", why, ids.join(", "), ids[0].trim_start_matches("sg_")),
            },
            is_error: false,
        })
    }

    /// The settings revision a change is classified against: the overrides on disk, the mission's budget cap and the pace, read together.
    fn settings_revision(&self, m: &MissionState) -> Revision {
        (settings_store::load(&self.ws.dir), m.budget.lock().unwrap().cap_micro(), *self.pace.lock().unwrap())
    }

    /// `specs/058` §24.19 rule 4(b): does the whole change widen nothing against one settings revision? Returns the revision it decided
    /// against, which the caller compares again at its commit. A revision that changed after the first classification is classified
    /// again; a second change refuses. Called with [`SETTINGS_WRITE`] held, so only a writer that skips it can move the revision.
    fn widens_nothing(&self, m: &MissionState, settings: &[Setting]) -> Option<Revision> {
        let mut rev = self.settings_revision(m);
        if !settings.iter().all(|s| self.widens(s, &rev) == Some(false)) {
            return None;
        }
        #[cfg(test)]
        if let Some(crate::planner_inputs::seam::Act::BetweenSetting(f)) = crate::planner_inputs::seam::take(&self.ws.dir) {
            f();
        }
        for _ in 0..2 {
            let now = self.settings_revision(m);
            if now == rev {
                return Some(rev);
            }
            if !settings.iter().all(|s| self.widens(s, &now) == Some(false)) {
                return None;
            }
            rev = now;
        }
        None
    }

    /// Whether one change widens what work may do or spend, against `rev`; `None` when the values cannot be compared. Raising the budget
    /// cap or a role's starting tier widens; display and pace widen nothing. Permissions, endpoints, access, hooks and the relay are not
    /// settable here at all (`settings_store::parse`).
    fn widens(&self, s: &Setting, rev: &Revision) -> Option<bool> {
        let rank = |t: &str| ["fast", "workhorse", "frontier"].iter().position(|x| *x == t);
        match s {
            Setting::RoleTier { role, tier } => {
                let shipped = self.ws.load_manifest(role).ok().map(|mf| mf.tier().to_string());
                let old = rev.0.role_tier.get(role).cloned().or_else(|| shipped.clone())?;
                let new = tier.clone().or(shipped)?;
                Some(rank(&new)? > rank(&old)?)
            }
            Setting::MissionBudget { usd } => Some(delphi_core::budget::usd_to_micro(*usd) > rev.1),
            Setting::ReduceMotion { .. } | Setting::Pace { .. } => Some(false),
        }
    }

    /// After the orchestrator raises a role above its default for a task: if it keeps doing that, suggest making it the default (Delphi
    /// learning from use). Once per role and tier: a dismissed suggestion is not made again.
    pub(crate) async fn note_raise(&self, m: &Arc<MissionState>, role: &str, tier: &str) {
        let Ok(events) = m.replay() else { return };
        let key = format!("role_tier.{}", role);
        if events.iter().any(|e| e.kind == "setting.suggested" && e.payload["key"] == key.as_str() && e.payload["value"] == tier) {
            return;
        }
        let raised = events.iter().filter(|e| e.kind == "dag.node.added" && e.payload["role"] == role && e.payload["tier"] == tier && e.payload["default_tier"] != tier).count() + 1;
        if raised >= RAISES_BEFORE_A_SUGGESTION {
            let setting = Setting::RoleTier { role: role.into(), tier: Some(tier.into()) };
            let _ = self.suggest_setting(m, &setting, &format!("the orchestrator has raised {} to {} for {} tasks in this mission", role, tier, raised), "usage").await;
        }
    }
}

/// A settings revision: the overrides on disk, the mission's budget cap (micro-dollars) and the pace.
type Revision = (settings_store::Overrides, u64, crate::route::Pace);

/// The tool the orchestrator is offered.
pub fn def() -> delphi_adapter::claude::ToolDef {
    delphi_adapter::claude::ToolDef {
        name: TOOL.into(),
        description: format!("Change one Delphi setting the operator asked you to change, and tell them exactly what changed. Put the operator's own words that ask for it in `quote`, copied exactly from their message; without a verifiable quote nothing is changed and the change waits as a suggestion for them to accept. Settable: {}. Do not use it to change anything the operator did not ask for.", settings_store::SETTABLE),
        input_schema: json!({"type": "object", "required": ["key", "value"], "properties": {
            "key": {"type": "string"}, "value": {"type": "string"},
            "quote": {"type": "string"}, "reason": {"type": "string"},
            "changes": {"type": "array", "description": "More keys to change in the same call, each {key, value}; applied together or not at all", "items": {"type": "object", "properties": {"key": {"type": "string"}, "value": {"type": "string"}}}}}}),
    }
}

pub const TOOL: &str = "change_setting";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_words_the_operator_wrote_vouch_for_a_change() {
        let prompt = "Please make the Architect start on   Opus from now on, and show me the cost.";
        assert!(quoted_from(prompt, "make the architect start on opus"));
        assert!(quoted_from(prompt, "MAKE THE ARCHITECT START ON OPUS FROM NOW ON"));
        assert!(!quoted_from(prompt, "make the architect start on gemini"));
        assert!(!quoted_from(prompt, "yes"), "too short to vouch for anything");
        assert!(!quoted_from(prompt, ""));
    }
}
