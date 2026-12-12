//! After a daemon restart, from the desktop app (`specs/138b` §2.2 P6 item 1; row 8). Timers set from the app are out of this slice by
//! the operator's decision of 2026-12-11 ("drop timers entirely for now"); a console timer keeps the daemon's behaviour, unchanged.
//!
//! - **The restart banner's data** rides on `session.snapshot`'s `recovery` (a `read` the app already makes): the tasks a restart left
//!   (ids, roles, the planned action), whether the operator chose "Leave paused", and the daemon's hash over the mission and the tasks
//!   listed (`recovery_blake3`). Nothing in it acts.
//! - **`app.recovery_resume {payload_blake3, task_ids}`** (`control`, the seat, fenced at commit): resumes the named tasks as the
//!   console's `recovery.resume` does. Refused when the banner changed since it was drawn, for an id the banner did not list, and for
//!   nothing named: the app resumes nothing by default.
//! - **`app.recovery_pause {}`** (`control`, no seat): records that the operator left the work paused; it starts and stops nothing.
//! - **A timer's prompt is not a `read`:** `session.snapshot` leaves each pending timer's `note` out for every caller but the console
//!   ([`timer_for`]); a fix of its own, narrowing what `read` carried before this slice.

use super::{err, EngineService};
use delphi_core::proto::{code, RpcError, Scope};
use serde_json::{json, Value};

pub const BANNER_CHANGED: &str = "the restart banner changed since it was drawn: read it again";
pub const NOTHING_NAMED: &str = "name the tasks to resume: the app resumes what the banner drew, and nothing by default";
pub const NOT_IN_BANNER: &str = "that task is not waiting in the restart banner";
/// The most ids one resume names.
pub const RESUME_MAX: usize = 64;

/// A pending timer as `session.snapshot` sends it to `scope`: whole for the console; for anyone else without its prompt (`note`) or the
/// key that cancelled it.
pub fn timer_for(mut t: Value, scope: Scope) -> Value {
    if scope != Scope::Console {
        if let Some(o) = t.as_object_mut() {
            o.remove("note");
            o.remove("cancelled_by");
        }
    }
    t
}

/// The daemon's hash of the restart banner as it is drawn (`specs/138b` §2.1 rule 6): the mission and the tasks waiting (each id with
/// its role), in order.
pub fn banner_hash(mission: &str, tasks: &[(String, String)]) -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"delphi.138b.p6.restart-banner\0");
    h.update(mission.as_bytes());
    for (id, role) in tasks {
        h.update(format!("\0task\0{id}\0{role}").as_bytes());
    }
    h.finalize().to_hex().to_string()
}

impl EngineService {
    /// What `session.snapshot`'s `recovery` adds for the restart banner: "left paused", and the hash of the tasks listed.
    pub(crate) fn banner_extra(&self, mission: &str, tasks: &[(String, String)]) -> Value {
        let paused = self.app_asked.lock().unwrap().recovery_paused.contains(mission);
        json!({"paused": paused, "recovery_blake3": banner_hash(mission, tasks)})
    }

    /// `app.recovery_pause {}`: the operator leaves the work a restart left paused. Nothing starts or stops; the banner says so.
    pub(super) fn recovery_pause_for_app(&self) -> Value {
        let mission = self.app_mission();
        self.app_asked.lock().unwrap().recovery_paused.insert(mission.clone());
        json!({"paused": true, "mission_id": mission})
    }

    /// `app.recovery_resume {payload_blake3, task_ids}`: the tasks the banner drew, by id, bound by its hash.
    pub(super) async fn recovery_resume_for_app(&self, p: &Value) -> Result<(Value, Value), RpcError> {
        let bad = |m: &str| err(code::INVALID_PARAMS, m);
        let tasks: Vec<String> = match &p["task_ids"] {
            Value::Null => vec![],
            Value::Array(a) if a.len() <= RESUME_MAX => a.iter().map(|x| x.as_str().filter(|s| !s.is_empty() && s.len() <= 64).map(String::from).ok_or_else(|| bad("`task_ids` is a list of ids"))).collect::<Result<_, _>>()?,
            _ => return Err(bad(&format!("`task_ids` is a list of at most {RESUME_MAX} ids"))),
        };
        let hash = p["payload_blake3"].as_str().ok_or_else(|| bad("`payload_blake3` is the daemon's hash of the banner drawn"))?;
        let ids = json!({"task_ids": tasks});
        if tasks.is_empty() {
            return Err(bad(NOTHING_NAMED));
        }
        let m = self.app_mission_unheld().await?;
        let waiting = self.recovery_tasks(&m.id);
        if banner_hash(&m.id, &waiting) != hash {
            return Err(bad(BANNER_CHANGED));
        }
        if !tasks.iter().all(|t| waiting.iter().any(|(w, _)| w == t)) {
            return Err(bad(NOT_IN_BANNER));
        }
        let resumed = self.resume_recovered(&m, Some(tasks));
        self.app_asked.lock().unwrap().recovery_paused.remove(&m.id);
        Ok((ids, json!({"resumed": resumed, "mission_id": m.id})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Step;
    use crate::testkit::{events_of, setup, Fx};
    use delphi_core::server::{CallContext, RpcOutcome};
    use std::sync::Arc;
    use std::time::Duration;

    const KEY: &str = "app-0a1b2c";
    const MARK: &str = "MARK-p6-typed-prompt";

    #[test]
    fn the_banner_hash_covers_the_mission_and_each_task() {
        let t = vec![("t_0001".to_string(), "builder".to_string())];
        let a = banner_hash("m1", &t);
        assert_ne!(a, banner_hash("m1", &[]), "a task is covered");
        assert_ne!(a, banner_hash("m1", &[("t_0001".into(), "architect".into())]), "its role is covered");
        assert_ne!(a, banner_hash("m2", &t), "the mission is covered");
    }

    /// `specs/138b` §2.2 P6: a timer's prompt is the console's alone in `session.snapshot`.
    #[test]
    fn spec_138b_a_pending_timer_s_prompt_is_the_console_s_alone() {
        let t = json!({"id": "tm_0001", "target": "builder", "note": MARK, "state": "pending", "cancelled_by": null});
        assert!(timer_for(t.clone(), Scope::Console).to_string().contains(MARK));
        for scope in [Scope::App, Scope::Narrator, Scope::Host, Scope::Relay] {
            let v = timer_for(t.clone(), scope);
            assert!(!v.to_string().contains(MARK) && v["id"] == "tm_0001", "{scope:?}: {v}");
        }
    }

    fn key_holds(f: &Fx, grants: &[&str]) {
        let k = delphi_core::app_keys::AppKey { name: KEY.into(), public_key: "ab".repeat(32), paired_at: "2026-12-01T00:00:00.000Z".into(), last_used: "2026-12-01T00:00:00.000Z".into(), app_version: "0.7.0".into(), grants: grants.iter().map(|g| g.to_string()).collect(), update_auto: false };
        delphi_core::app_keys::KeyStore::at(&f.engine.ws.home).save(&[k]).unwrap();
    }

    async fn call(svc: &Arc<EngineService>, scope: Scope, method: &str, p: Value) -> RpcOutcome {
        svc.extension().call(method, p, CallContext { scope, client_id: 7 }).await.expect("handled")
    }

    async fn act(svc: &Arc<EngineService>, method: &str, p: Value) -> RpcOutcome {
        svc.app_act(KEY, method, p).await.expect("an act method")
    }

    /// `specs/138b` AC-10 and AC-2: after a daemon restart the app's banner lists the tasks left waiting (no timer, no prompt), with the
    /// daemon's hash; "Leave paused" is recorded and starts nothing; Resume, bound by the hash, resumes only the tasks named and drawn,
    /// and a changed banner, nothing named, an id it did not draw and a field it does not take are refused. A console timer's prompt
    /// is not in the app's snapshot.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_10_the_restart_banner_lists_the_tasks_and_resumes_only_what_it_drew() {
        let f = setup(vec![Step::tool("t1", "read_file", json!({"path": "@project/app/src/lib.rs"})), Step::Hang], 5.0, |_| {});
        let task = {
            let e = f.engine.clone();
            let m = f.m.clone();
            tokio::spawn(async move { e.run_task(&m, "architect", "What is in @project/app/src/lib.rs?").await })
        };
        let model = f.model.clone();
        for _ in 0..300 {
            if model.requests().len() == 2 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        task.abort();
        let _ = task.await;
        let f2 = f.restart(vec![Step::text("Resumed answer.")]);
        key_holds(&f2, &["read", "control"]);
        let svc = EngineService::new(f2.engine.clone(), "m1");
        let plan = f2.engine.recover_mission(&f2.m).await.unwrap().unwrap();
        svc.adopt(f2.m.clone());
        svc.recovery.lock().unwrap().insert("m1".into(), super::super::PlanState { plan: Arc::new(plan), resumed: Default::default() });
        // A console timer, set at a terminal: its prompt is the console's.
        call(&svc, Scope::Console, "timer.set", json!({"target": "orchestrator", "note": MARK, "in_secs": 600})).await.unwrap();
        let snap = call(&svc, Scope::App, "session.snapshot", json!({})).await.unwrap();
        let rec = &snap["recovery"];
        assert_eq!((rec["tasks"][0]["task_id"].as_str(), rec["tasks"][0]["role"].as_str(), rec["paused"].as_bool()), (Some("t_0001"), Some("architect"), Some(false)), "{rec}");
        assert!(rec.get("held_timers").is_none(), "no timer in the banner");
        assert_eq!(snap["timers"][0]["target"], "orchestrator");
        assert!(!snap.to_string().contains(MARK), "the app's snapshot carries no timer prompt: {snap}");
        assert!(call(&svc, Scope::Console, "session.snapshot", json!({})).await.unwrap().to_string().contains(MARK), "the console's is whole");
        let hash = rec["recovery_blake3"].as_str().unwrap().to_string();
        assert_eq!(hash, banner_hash("m1", &[("t_0001".into(), "architect".into())]));
        // Leave paused: recorded, nothing runs.
        act(&svc, "app.recovery_pause", json!({})).await.unwrap();
        assert_eq!(call(&svc, Scope::App, "session.snapshot", json!({})).await.unwrap()["recovery"]["paused"], true);
        assert!(events_of(&f2, "task.output").is_empty(), "nothing resumed on its own");
        // Refusals.
        assert_eq!(act(&svc, "app.recovery_resume", json!({"payload_blake3": hash})).await.unwrap_err().message, NOTHING_NAMED);
        assert_eq!(act(&svc, "app.recovery_resume", json!({"payload_blake3": "0".repeat(64), "task_ids": ["t_0001"]})).await.unwrap_err().message, BANNER_CHANGED);
        assert_eq!(act(&svc, "app.recovery_resume", json!({"payload_blake3": hash, "task_ids": ["t_0099"]})).await.unwrap_err().message, NOT_IN_BANNER);
        assert!(act(&svc, "app.recovery_resume", json!({"payload_blake3": hash, "task_ids": ["t_0001"], "timer_ids": ["tm_0001"]})).await.is_err(), "no timer field");
        assert!(act(&svc, "app.recovery_resume", json!({"payload_blake3": hash, "task_ids": ["t_0001"], "cwd": "/tmp"})).await.is_err(), "no other field");
        let r = act(&svc, "app.recovery_resume", json!({"payload_blake3": hash, "task_ids": ["t_0001"]})).await.unwrap();
        assert_eq!(r["resumed"], json!(["t_0001"]));
        let after = call(&svc, Scope::App, "session.snapshot", json!({})).await.unwrap();
        assert!(after["recovery"]["tasks"].as_array().unwrap().is_empty() && after["recovery"]["paused"] == false, "{}", after["recovery"]);
        assert_eq!(act(&svc, "app.recovery_resume", json!({"payload_blake3": hash, "task_ids": ["t_0001"]})).await.unwrap_err().message, BANNER_CHANGED, "not twice");
        // `app.request` names the tasks by id.
        let reqs = events_of(&f2, "app.request");
        assert!(reqs.iter().any(|r| r.payload["method"] == "app.recovery_resume"), "{reqs:?}");
        // Without `control` the acts are refused.
        key_holds(&f2, &["read"]);
        assert_eq!(act(&svc, "app.recovery_pause", json!({})).await.unwrap_err().code, code::FORBIDDEN);
    }
}
