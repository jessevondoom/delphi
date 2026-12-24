//! Councils in the desktop app (`specs/138b` §19.6, slice V3): the front page across missions and the start sheet's estimate.
//!
//! - `app.councils_list {}` (`read`, no seat, no nonce): every Council of the workspace's missions, newest first, each with its mission,
//!   its question as `observe.state` already shows it under `read`, its state (`running`, `awaiting` your choice, `ruled`, `stopped`), its
//!   ruling in one line (the arbiter's decision, or the daemon's reason for escalating), how many objections were left unresolved, its
//!   seats and the first choice recorded for it and where. Held missions (`specs/058` §23.2) are left out. It replays logs and writes
//!   nothing.
//! - `app.council_estimate {seats?}` (`read`): what a Council on those seats (the console's default without them) would take in input
//!   tokens, as a range: each seat's carrier's measured typical input (`carrier_plan::estimate`, small samples, said with the figure) for
//!   its two rounds, and the workspace's Council token ceiling. No model is asked and nothing is started (§19.10 item 3).

use super::{err, EngineService};
use delphi_core::server::RpcOutcome;
use serde_json::{json, Value};

/// The most Councils `app.councils_list` returns, newest first.
pub const COUNCILS_MAX: usize = 100;
/// The most missions it reads, the most recently active first.
pub const MISSIONS_SCAN: usize = 60;
/// The rounds each seat answers in (a blind stance, then a critique); the estimate counts each seat's input once per round.
pub const ROUNDS: u64 = 2;

/// One Council's row: the parts of [`crate::observe::Council`] the front page draws, and its state in plain terms.
pub fn row(mission: &str, current: bool, c: &crate::observe::Council, stopped: bool) -> Value {
    let state = match c.phase.as_str() {
        "verdict" => "ruled",
        "escalated" if c.chosen.is_some() => "ruled",
        "escalated" => "awaiting",
        _ if stopped => "stopped",
        _ => "running",
    };
    let ruling = if !c.decision.is_empty() { Some(c.decision.clone()) } else { c.escalation.clone() };
    json!({
        "mission_id": mission, "current": current, "task_id": c.task_id, "proposition": c.proposition, "state": state, "phase": c.phase,
        "seats": c.seats.iter().map(|s| s.role.clone()).collect::<Vec<_>>(), "started_ms": c.started_ms, "ruling": ruling,
        "minority": c.unresolved.len(), "options": c.options.len(), "chosen": c.chosen,
    })
}

/// The Councils of one mission's events, folded as `observe.state` folds them, newest first.
pub fn councils_of(mission: &str, current: bool, events: &[delphi_core::event::EventEnvelope]) -> Vec<Value> {
    let mut st = crate::observe::ObserverState::default();
    let mut ended: Vec<String> = Vec::new();
    for e in events {
        if matches!(e.kind.as_str(), "task.failed" | "task.cancelled") {
            if let Some(t) = &e.task_id {
                ended.push(t.clone());
            }
            continue;
        }
        if e.kind.starts_with("council.") || e.kind == "task.output" {
            if let Ok(v) = serde_json::to_value(e) {
                st.apply(&v);
            }
        }
    }
    st.councils.iter().rev().map(|c| row(mission, current, c, ended.contains(&c.task_id))).collect()
}

impl EngineService {
    /// `app.councils_list {mission_id?}` (`read`): every Council across the workspace's missions that are not held, newest first; `current`
    /// marks those of the mission named (the app's when none is).
    pub(super) async fn councils_for_app(&self, p: &Value) -> RpcOutcome {
        let current = self.app_existing_mission(p).await?;
        let (ws, app) = (self.engine.ws.dir.clone(), current.id.clone());
        let rows = tokio::task::spawn_blocking(move || {
            let mut dirs: Vec<(String, Option<std::time::SystemTime>, std::path::PathBuf)> = delphi_core::sessions::dirs(&ws)
                .into_iter()
                .filter(|(id, _)| super::valid_mission_id(id))
                .filter(|(_, dir)| !std::fs::read_to_string(dir.join("scope")).map(|s| s.trim().starts_with(crate::scope::HELD_STAMP)).unwrap_or(false))
                .map(|(id, dir)| (id, super::app_work::last_activity(&dir), dir))
                .collect();
            dirs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| b.0.cmp(&a.0)));
            dirs.truncate(MISSIONS_SCAN);
            let mut rows: Vec<Value> = Vec::new();
            for (id, _, dir) in dirs {
                let Ok(events) = delphi_core::log::replay(&dir) else { continue };
                rows.extend(councils_of(&id, id == app, &events));
            }
            rows.sort_by(|a, b| b["started_ms"].as_u64().cmp(&a["started_ms"].as_u64()));
            rows.truncate(COUNCILS_MAX);
            rows
        })
        .await
        .map_err(|e| err(-32000, e.to_string()))?;
        Ok(json!({"mission_id": current.id, "councils": rows}))
    }

    /// `app.council_estimate {seats?}` (`read`): the input-token range a Council on these seats would take, and the ceiling.
    pub(super) async fn council_estimate_for_app(&self, p: &Value) -> RpcOutcome {
        let seats = self.seats_for_app(&p["seats"])?;
        let roles: Vec<String> = if seats.is_empty() { crate::council::DEFAULT_SEATS.iter().map(|s| s.to_string()).collect() } else { seats };
        let per: Vec<Value> = self
            .engine
            .council_seat_carriers(&roles)
            .into_iter()
            .map(|(role, family, kind)| {
                let (lo, hi) = crate::carrier_plan::estimate(kind);
                json!({"role": role, "family": family, "carrier": kind, "low": lo * ROUNDS, "high": hi * ROUNDS})
            })
            .collect();
        let low: u64 = per.iter().filter_map(|s| s["low"].as_u64()).sum();
        let high: u64 = per.iter().filter_map(|s| s["high"].as_u64()).sum();
        let cap = Some(self.engine.settings.council_budget_tokens).filter(|n| *n > 0);
        Ok(json!({"low": low, "high": high, "rounds": ROUNDS, "seats": per, "cap": cap, "source": crate::carrier_plan::ESTIMATE_SOURCE}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{events_of, setup};
    use delphi_core::event::EventEnvelope;
    use delphi_core::proto::{code, Scope};
    use delphi_core::server::CallContext;
    use std::sync::Arc;

    fn ev(m: &str, kind: &str, task: &str, p: Value) -> EventEnvelope {
        let mut e = EventEnvelope::new(m, kind, p);
        e.task_id = Some(task.into());
        e
    }

    /// A Council's events: started, then optionally a verdict (escalated or not) and a follow.
    fn council(m: &str, task: &str, q: &str, verdict: Option<bool>) -> Vec<EventEnvelope> {
        let mut out = vec![ev(m, "council.started", task, json!({"proposition": q, "seats": [{"role": "architect", "family": "claude"}, {"role": "red-team", "family": "gemini"}, {"role": "strategist", "family": "openai"}], "homogeneous": false}))];
        if let Some(esc) = verdict {
            out.push(ev(m, "council.verdict", task, json!({"n": 1, "path": format!("missions/{m}/councils/{task}.md"), "decision": if esc { Value::Null } else { json!("Ship the table.") }, "escalated": if esc { json!("the Round 2 recommendations conflict") } else { Value::Null }, "options": [{"label": "PROCEED", "seats": ["architect"]}, {"label": "BLOCK", "seats": ["red-team"]}], "unresolved": [{"severity": "P1", "seat": "red-team", "title": "idempotency"}], "steps": [{"option": "PROCEED", "role": "builder", "objective": "Build the table."}, {"option": "BLOCK", "role": "architect", "objective": "Write the spec again."}]})));
        }
        out
    }

    /// `specs/138b` §19.6 item 1 (V3): the front page's rows fold each Council's state, its ruling in one line, and where it was chosen.
    #[test]
    fn spec_138b_v3_a_council_row_says_running_awaiting_ruled_or_stopped_and_where_it_was_chosen() {
        let mut events = council("m", "t_1", "Queue or cron?", None);
        events.extend(council("m", "t_2", "Table or file?", Some(true)));
        events.extend(council("m", "t_3", "Ship it?", Some(false)));
        events.extend(council("m", "t_4", "Stopped?", None));
        events.push(ev("m", "task.failed", "t_4", json!({"error": "x"})));
        let rows = councils_of("m", true, &events);
        let by = |t: &str| rows.iter().find(|r| r["task_id"] == t).unwrap().clone();
        assert_eq!(rows[0]["task_id"], "t_4", "newest first");
        assert_eq!(by("t_1")["state"], "running");
        assert_eq!(by("t_2")["state"], "awaiting");
        assert_eq!(by("t_2")["ruling"], "the Round 2 recommendations conflict");
        assert_eq!(by("t_2")["minority"], 1);
        assert_eq!(by("t_3")["state"], "ruled");
        assert_eq!(by("t_3")["ruling"], "Ship the table.");
        assert_eq!(by("t_4")["state"], "stopped");
        assert!(by("t_2")["chosen"].is_null());
        // A choice in the console, then another in the app: the first is the one shown.
        events.push(EventEnvelope::new("m", "council.followed", json!({"path": "missions/m/councils/t_2.md", "option": "BLOCK", "steps": 1, "by": "console"})));
        events.push(EventEnvelope::new("m", "council.followed", json!({"path": "missions/m/councils/t_2.md", "option": "PROCEED", "steps": 1, "by": "app:laptop"})));
        let rows = councils_of("m", true, &events);
        let t2 = rows.iter().find(|r| r["task_id"] == "t_2").unwrap();
        assert_eq!(t2["state"], "ruled");
        assert_eq!(t2["chosen"]["by"], "console");
        assert_eq!(t2["chosen"]["option"], "BLOCK");
        // A host's relayed choice of a host Council.
        let mut host = council("host-abc", "t_9", "Panel?", Some(true));
        host.push(ev("host-abc", "council.host_choice", "t_9", json!({"option": "PROCEED", "source": "host-reported"})));
        let r = councils_of("host-abc", false, &host);
        assert_eq!(r[0]["chosen"]["by"], "host");
        assert_eq!(r[0]["current"], false);
    }

    async fn call(svc: &Arc<EngineService>, method: &str, p: Value, scope: Scope) -> RpcOutcome {
        svc.extension().call(method, p, CallContext { scope, client_id: 7 }).await.expect("handled")
    }

    /// `specs/138b` §19.6 item 1 and §19.10 item 3: the list reads every mission's Councils, newest first, leaves a held mission out,
    /// is the app scope's alone, and writes nothing.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_v3_councils_list_reads_across_missions_skips_held_ones_and_writes_nothing() {
        let f = setup(vec![], 50.0, |_| {});
        let svc = Arc::new(EngineService::new(f.engine.clone(), &f.m.id));
        svc.adopt(f.m.clone());
        for e in council(&f.m.id, "t_1", "Here?", Some(false)) {
            f.m.append(e).await.unwrap();
        }
        let other = delphi_core::sessions::dir(&f.engine.ws.dir, "m-other");
        let held = delphi_core::sessions::dir(&f.engine.ws.dir, "m-held");
        for (dir, id, q) in [(&other, "m-other", "There?"), (&held, "m-held", "MARK-held-question")] {
            std::fs::create_dir_all(dir).unwrap();
            let mut log = delphi_core::log::EventLog::open(dir, delphi_core::log::LogOptions::default()).unwrap();
            for e in council(id, "t_1", q, None) {
                log.append(e).unwrap();
            }
        }
        std::fs::write(held.join("scope"), format!("{}/somewhere", crate::scope::HELD_STAMP)).unwrap();
        let before = f.m.replay().unwrap().len();
        let v = call(&svc, "app.councils_list", json!({}), Scope::App).await.unwrap();
        let qs: Vec<&str> = v["councils"].as_array().unwrap().iter().map(|r| r["proposition"].as_str().unwrap()).collect();
        assert!(qs.contains(&"Here?") && qs.contains(&"There?"), "{qs:?}");
        assert!(!v.to_string().contains("MARK-held-question"), "a held mission is not read");
        assert_eq!(f.m.replay().unwrap().len(), before, "a read writes nothing");
        assert!(events_of(&f, "app.request").is_empty());
        for scope in [Scope::Console, Scope::Narrator, Scope::Relay] {
            assert_eq!(call(&svc, "app.councils_list", json!({}), scope).await.unwrap_err().code, code::FORBIDDEN, "{scope:?}");
        }
    }

    /// `specs/138b` §19.6 item 2 (B-A8-2): the estimate is a range summed over the seats' carriers for two rounds, with its source, for
    /// the default seats or the ones named; seats that are not 3 to 5 distinct available roles are refused; nothing is started.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_v3_council_estimate_sums_the_seats_carriers_and_starts_nothing() {
        let f = setup(vec![], 50.0, |_| {});
        let svc = Arc::new(EngineService::new(f.engine.clone(), &f.m.id));
        svc.adopt(f.m.clone());
        let before = f.m.replay().unwrap().len();
        let v = call(&svc, "app.council_estimate", json!({}), Scope::App).await.unwrap();
        assert_eq!(v["seats"].as_array().unwrap().len(), 3);
        let (lo, hi) = (v["low"].as_u64().unwrap(), v["high"].as_u64().unwrap());
        assert!(lo > 0 && hi >= lo, "{v}");
        assert_eq!(v["source"], crate::carrier_plan::ESTIMATE_SOURCE);
        let sum: u64 = v["seats"].as_array().unwrap().iter().map(|s| s["low"].as_u64().unwrap()).sum();
        assert_eq!(sum, lo);
        for bad in [json!(["architect"]), json!(["architect", "architect", "strategist"]), json!(["orchestrator", "architect", "strategist"]), json!(["Architect!", "a", "b"]), json!("architect")] {
            assert_eq!(call(&svc, "app.council_estimate", json!({"seats": bad}), Scope::App).await.unwrap_err().code, code::INVALID_PARAMS, "{bad}");
        }
        assert_eq!(f.m.replay().unwrap().len(), before, "nothing is written");
        assert!(f.model.requests().is_empty(), "no model is asked");
        assert_eq!(call(&svc, "app.council_estimate", json!({}), Scope::Console).await.unwrap_err().code, code::FORBIDDEN);
    }
}
