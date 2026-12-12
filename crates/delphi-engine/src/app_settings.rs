//! Settings shown in the desktop app, read-only (`specs/138b` §18.2 P8; spec 146 row 40, `/settings`).
//!
//! `app.settings_get {}` (`read`, no seat, no nonce) is the twin of the console's `settings.get` (chat `/settings`): each working role's
//! shipped tier, the operator's override and the tier in force; the pace; the mission's token use and the Council's token ceiling
//! (tokens, never money: §18.2 P8 item 3); and the **count** of setting proposals waiting for a yes. It returns no proposal's key, value,
//! reason, title or quote, to any key (§18.2 P8 item 1, §2.1 rule 3): a proposal's body can quote the operator and would be `private`'s
//! through its own read, which is not built; proposals are answered at a terminal (146-A3).
//!
//! It is a read (§2.1 rule 5): it replays the mission's log, reads the overrides file and the usage ledger, and starts and writes nothing.

use super::{err, EngineService};
use delphi_core::ledger::GroupBy;
use delphi_core::server::RpcOutcome;
use serde_json::{json, Value};

impl EngineService {
    /// `app.settings_get {}` (`read`): what `/settings` shows, for the app's mission, with proposals as a count. The app scope's alone.
    pub(super) async fn settings_for_app(&self) -> RpcOutcome {
        let m = self.app_existing_mission(&json!({})).await?;
        let events = m.replay().map_err(|e| err(-32000, e.to_string()))?;
        let o = crate::settings_store::load(&self.engine.ws.dir);
        let roles: Vec<Value> = self
            .engine
            .working_roles()
            .iter()
            .map(|r| {
                let shipped = self.engine.ws.load_manifest(r).map(|mf| mf.tier().to_string()).unwrap_or_else(|_| "workhorse".into());
                let over = o.role_tier.get(r).cloned();
                json!({"role": r, "shipped": shipped, "override": over, "effective": over.clone().unwrap_or(shipped)})
            })
            .collect();
        // A count, never a body: no key, value, reason, title or quote of any proposal leaves this function.
        let waiting = crate::settings_store::pending(&events).len();
        let pace = self.engine.pace.lock().unwrap().as_str().to_string();
        let rows = self.engine.ledger.lock().unwrap().totals(GroupBy::Mission, Some(&m.id)).map_err(|e| err(-32000, e.to_string()))?;
        let (mut input, mut output, mut cache_read, mut cache_write, mut thinking, mut calls) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
        for t in &rows {
            input += t.input_tokens;
            output += t.output_tokens;
            cache_read += t.cache_read_tokens;
            cache_write += t.cache_write_tokens;
            thinking += t.thinking_tokens;
            calls += t.calls;
        }
        let council_cap = Some(self.engine.settings.council_budget_tokens).filter(|n| *n > 0);
        Ok(json!({
            "mission_id": m.id,
            "roles": roles,
            "pace": pace,
            "tokens": {
                "used": input + output + cache_read + cache_write + thinking,
                "input": input, "output": output, "cache_read": cache_read, "cache_write": cache_write, "thinking": thinking, "calls": calls,
                "council_cap": council_cap,
            },
            "proposals": {"waiting": waiting},
        }))
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::testkit::{events_of, setup};
    use delphi_core::event::EventEnvelope;
    use delphi_core::proto::{code, Scope};
    use delphi_core::server::CallContext;
    use std::sync::Arc;

    pub(crate) const MARK_TEXT: &str = "MARK-p8-proposal-text";
    pub(crate) const MARK_QUOTE: &str = "MARK-p8-proposal-quote";
    pub(crate) const MARK_TITLE: &str = "MARK-p8-proposal-title";

    /// A proposal waiting for a yes, with a marker in each of its text, its quote and its title (and its key and reason).
    pub(crate) fn proposal(mission: &str, n: u32) -> EventEnvelope {
        EventEnvelope::new(
            mission,
            "setting.suggested",
            json!({"id": format!("sg_{n}"), "key": format!("role_tier.builder {MARK_TITLE}"), "value": MARK_TEXT, "reason": format!("you said \"{MARK_QUOTE}\""), "by": "model", "title": MARK_TITLE, "quote": MARK_QUOTE, "text": MARK_TEXT}),
        )
    }

    /// Everything a test can see change: the log's length, the overrides file, the model's calls.
    fn trace(f: &crate::testkit::Fx) -> (usize, Option<Vec<u8>>, usize) {
        (f.m.replay().unwrap().len(), std::fs::read(crate::settings_store::path(&f.engine.ws.dir)).ok(), f.model.requests().len())
    }

    /// `specs/138b` §18.2 P8 item 1 and §2.1 rule 5: the app reads each role's tiers, the pace, tokens and a count of proposals; no
    /// proposal's text, quote or title is in the reply; and the read starts nothing and writes nothing.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_p8_app_settings_get_reads_tiers_pace_tokens_and_a_count_and_writes_nothing() {
        let f = setup(vec![], 5.0, |_| {});
        let mut o = crate::settings_store::load(&f.engine.ws.dir);
        o.role_tier.insert("architect".into(), "frontier".into());
        crate::settings_store::save(&f.engine.ws.dir, &o).unwrap();
        f.m.append(proposal(&f.m.id, 1)).await.unwrap();
        f.m.append(proposal(&f.m.id, 2)).await.unwrap();
        let svc = Arc::new(EngineService::new(f.engine.clone(), "m1"));
        svc.adopt(f.m.clone());
        let ext = svc.extension();
        let before = trace(&f);
        let v = ext.call("app.settings_get", json!({}), CallContext { scope: Scope::App, client_id: 7 }).await.expect("handled").unwrap();
        assert_eq!(trace(&f), before, "a read writes nothing to the log or the overrides, and calls no model");
        assert_eq!(events_of(&f, "app.request").len(), 0, "a read leaves no request record");
        assert_eq!(v["proposals"], json!({"waiting": 2}));
        let architect = v["roles"].as_array().unwrap().iter().find(|r| r["role"] == "architect").expect("the architect is a working role").clone();
        assert_eq!((architect["override"].as_str(), architect["effective"].as_str()), (Some("frontier"), Some("frontier")));
        assert!(architect["shipped"].is_string());
        assert!(v["pace"].is_string() && v["tokens"]["used"].is_u64() && v["tokens"]["calls"].is_u64());
        let text = v.to_string();
        for mark in [MARK_TEXT, MARK_QUOTE, MARK_TITLE, "sg_1", "role_tier.builder"] {
            assert!(!text.contains(mark), "the reply carries {mark}: {text}");
        }
        assert!(!text.contains("usd") && !text.contains('$'), "tokens, never money: {text}");
        // The console's own read is not changed, and only the app scope is answered the app's.
        for scope in [Scope::Console, Scope::Narrator, Scope::Relay, Scope::Host] {
            let r = ext.call("app.settings_get", json!({}), CallContext { scope, client_id: 7 }).await.expect("handled");
            assert_eq!(r.unwrap_err().code, code::FORBIDDEN, "{scope:?}");
        }
        assert_eq!(trace(&f), before);
    }
}
