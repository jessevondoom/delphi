//! After a daemon restart, from the desktop app (`specs/138b` §2.2 P6 item 1; row 8). Timers set from the app are out of this slice by
//! the operator's decision of 2026-12-11 ("drop timers entirely for now"); a console timer keeps the daemon's behaviour, unchanged.
//!
//! - **The restart banner's data** rides on `session.snapshot`'s `recovery` (a `read` the app already makes): the tasks a restart left
//!   (ids, roles, the planned action), whether the operator chose "Leave paused", and the daemon's hash over the mission and the tasks
//!   listed (`recovery_blake3`). Nothing in it acts.
//! - **`app.recovery_resume {payload_blake3, task_ids}`** (`control`, no seat since `specs/138a` §13.2 item 3): resumes the named tasks as the
//!   console's `recovery.resume` does. Refused when the banner changed since it was drawn, for an id the banner did not list, and for
//!   nothing named: the app resumes nothing by default.
//! - **`app.recovery_pause {}`** (`control`, no seat): records that the operator left the work paused; it starts and stops nothing.
//! - **A timer's prompt is not a `read`:** `session.snapshot` leaves each pending timer's `note` out for every caller but the console
//!   ([`timer_for`]); a fix of its own, narrowing what `read` carried before this slice.

use super::{err, EngineService, PlanState};
use delphi_core::proto::{code, RpcError, Scope};
use delphi_core::server::RpcOutcome;
use serde_json::{json, Value};

pub const BANNER_CHANGED: &str = "the restart banner changed since it was drawn: read it again";
pub const NOTHING_NAMED: &str = "name the tasks to resume: the app resumes what the banner drew, and nothing by default";
pub const NOT_IN_BANNER: &str = "that task is not waiting in the restart banner";
pub const ALL_DRAWN: &str = "the app resumes every task the banner drew, or none: name them all, as drawn";
pub const MISSION_CHANGED: &str = "the mission changed since the banner was drawn: read it again";
pub const IN_DOUBT: &str = "the resume did not finish cleanly and may have been recorded: nothing more is done from the app; see the daemon's log and use /resume at a terminal";
pub const NOT_RECORDED: &str = "the resume could not be recorded, so nothing was resumed: try again";
/// The most ids one resume names; a banner with more is resumed at a terminal (`/resume`).
pub const RESUME_MAX: usize = 64;

/// A task id as the daemon makes one (`t_` and digits, `mission.rs`, `engine.rs`); nothing else is accepted from the app.
pub fn task_id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.strip_prefix("t_").is_some_and(|d| (1..=12).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit())))
}

/// One task waiting in the banner: its id, its role and the planned action, all of which the hash covers and the app draws.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub id: String,
    pub role: String,
    pub action: String,
}

/// The rows of a plan not yet resumed, in the plan's order. Called with the recovery lock held, so the rows and anything built from them
/// (the hash, the selection) are one snapshot.
pub(super) fn waiting(st: &PlanState) -> Vec<Row> {
    st.plan.items.iter().filter(|i| !st.resumed.contains(&i.task_id)).map(|i| Row { id: i.task_id.clone(), role: i.role.clone(), action: i.action.clone() }).collect()
}

/// What a resume asks for: the console's choice (default all), or the app's banner, which must be resumed whole, as drawn.
pub enum Pick {
    Console(Option<Vec<String>>),
    Banner { hash: String, ids: Vec<String> },
}

/// The ids `pick` resumes from `st` (`None`: no plan), or the refusal. Called under the recovery lock (P0-1): the hash is recomputed
/// from the same rows the selection is checked against, and nothing is marked until it passes.
pub(super) fn pick(mission: &str, st: Option<&PlanState>, pick: &Pick) -> Result<Vec<String>, &'static str> {
    let rows = st.map(waiting).unwrap_or_default();
    match pick {
        Pick::Console(wanted) => Ok(rows.into_iter().map(|r| r.id).filter(|t| wanted.as_ref().map(|w| w.contains(t)).unwrap_or(true)).collect()),
        Pick::Banner { hash, ids } => {
            if banner_hash(mission, &rows) != *hash {
                return Err(BANNER_CHANGED);
            }
            if !ids.iter().all(|t| rows.iter().any(|r| &r.id == t)) {
                return Err(NOT_IN_BANNER);
            }
            let mut a: Vec<&str> = ids.iter().map(String::as_str).collect();
            let mut b: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
            a.sort();
            a.dedup();
            b.sort();
            if a != b || ids.len() != rows.len() {
                return Err(ALL_DRAWN);
            }
            Ok(rows.into_iter().map(|r| r.id).collect())
        }
    }
}

/// In tests, a resume by this name fails to be recorded (`EngineService::record_resumed`).
#[cfg(test)]
pub(super) const FAIL_RECORD_BY: &str = "app:fail-record-test";
/// In tests, a resume by this name panics after its record and before its start (`EngineService::resume_recovered`).
#[cfg(test)]
pub(super) const PANIC_AFTER_RECORD_BY: &str = "app:panic-after-record-test";

/// Whether `recovery.resumed` was appended.
pub(super) enum Recorded {
    Yes,
    No,
    InDoubt,
}

/// A pending timer as `session.snapshot` sends it to `scope`: whole for the console; for anyone else without its prompt (`note`) or the
/// key that cancelled it. (The app is sent no timers at all.)
pub fn timer_for(mut t: Value, scope: Scope) -> Value {
    if scope != Scope::Console {
        if let Some(o) = t.as_object_mut() {
            o.remove("note");
            o.remove("cancelled_by");
        }
    }
    t
}

/// A running task as `session.snapshot` sends it to `scope`: the app is sent no prompt (a woken task's prompt quotes a timer's note).
pub fn running_for(mut t: Value, scope: Scope) -> Value {
    if scope == Scope::App {
        if let Some(o) = t.as_object_mut() {
            o.remove("prompt");
        }
    }
    t
}

/// An event as an `observe.*` read sends it to `scope`, before it is folded: for the app, a timer's prompt is left out, as on the event
/// stream ([`delphi_core::hub::app_event_view`]); for anyone else the event is as written.
pub fn event_for(e: Value, scope: Scope) -> Value {
    if scope != Scope::App {
        return e;
    }
    delphi_core::hub::app_event_view(&e).unwrap_or(e)
}

/// The daemon's hash of the restart banner as it is drawn (`specs/138b` §2.1 rule 6): the mission and the tasks waiting (each id with
/// its role and planned action), in order.
pub fn banner_hash(mission: &str, rows: &[Row]) -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"delphi.138b.p6.restart-banner.v2\0");
    h.update(&(mission.len() as u64).to_le_bytes());
    h.update(mission.as_bytes());
    // Each part with its length first, so no part's text can pass for another's.
    for r in rows {
        for part in [r.id.as_str(), r.role.as_str(), r.action.as_str()] {
            h.update(&(part.len() as u64).to_le_bytes());
            h.update(part.as_bytes());
        }
    }
    h.finalize().to_hex().to_string()
}

impl EngineService {
    /// What `session.snapshot`'s `recovery` adds for the restart banner: "left paused", and the hash of `rows`, the very rows listed.
    pub(crate) fn banner_extra(&self, mission: &str, rows: &[Row]) -> Value {
        let paused = self.app_asked.lock().unwrap().recovery_paused.contains(mission);
        json!({"paused": paused, "recovery_blake3": banner_hash(mission, rows)})
    }

    /// `app.recovery_pause {mission_id}`: the operator leaves the work a restart left paused, for the mission the banner was drawn for
    /// whatever mission the daemon has open since (`specs/138b` §21.2 item 1; refused when that one is gone). Nothing starts or stops;
    /// the banner says so.
    pub(super) async fn recovery_pause_for_app(&self, p: &Value) -> (Value, RpcOutcome) {
        let asked = p["mission_id"].as_str().filter(|m| m.len() <= 64 && m.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'));
        let ids = json!({"mission_id": asked});
        let mission = match self.named_mission(&json!(asked)).await {
            Ok(m) => m.id.clone(),
            Err(e) if e.code == code::FORBIDDEN => return (ids, Err(e)),
            Err(_) => return (ids, Err(err(code::INVALID_PARAMS, MISSION_CHANGED))),
        };
        self.app_asked.lock().unwrap().recovery_paused.insert(mission.clone());
        (ids, Ok(json!({"paused": true, "mission_id": mission})))
    }

    /// `app.recovery_resume {payload_blake3, task_ids}`: every task the banner drew, by id, bound by its hash; checked and marked in one
    /// critical section ([`EngineService::resume_recovered`]). The record holds the ids of the daemon's form only.
    pub(super) async fn recovery_resume_for_app(self: &std::sync::Arc<Self>, p: &Value, by: &str) -> (Value, RpcOutcome) {
        let bad = |m: &str| err(code::INVALID_PARAMS, m);
        let raw: &[Value] = p["task_ids"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let valid: Vec<String> = raw.iter().filter_map(task_id).take(RESUME_MAX).map(String::from).collect();
        let ids = super::app_requests::named_ids(p, json!({"task_ids": valid}));
        let out = async {
            match &p["task_ids"] {
                Value::Array(a) if a.len() > RESUME_MAX => return Err(bad(&format!("`task_ids` is a list of at most {RESUME_MAX} ids: resume more at a terminal with /resume"))),
                Value::Array(a) if a.len() != valid.len() => return Err(bad("`task_ids` is a list of task ids (`t_` and digits)")),
                Value::Array(_) | Value::Null => {}
                _ => return Err(bad("`task_ids` is a list of task ids")),
            }
            let hash = p["payload_blake3"].as_str().ok_or_else(|| bad("`payload_blake3` is the daemon's hash of the banner drawn"))?;
            if valid.is_empty() {
                return Err(bad(NOTHING_NAMED));
            }
            let m = self.act_mission(p).await?;
            let resumed = self.resume_recovered(&m, Pick::Banner { hash: hash.to_string(), ids: valid.clone() }, Some(by)).await.map_err(|e| if e == NOT_RECORDED || e == IN_DOUBT { err(code::NOT_FOUND, e) } else { bad(e) })?;
            self.app_asked.lock().unwrap().recovery_paused.remove(&m.id);
            Ok::<Value, RpcError>(json!({"resumed": resumed, "mission_id": m.id}))
        }
        .await;
        (ids, out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{RecoveryItem, RecoveryPlan};
    use crate::model::Step;
    use crate::testkit::{events_of, setup, Fx};
    use delphi_core::server::CallContext;
    use std::future::Future;
    use std::sync::Arc;
    use std::time::Duration;

    const KEY: &str = "app-0a1b2c";
    const MARK: &str = "MARK-p6-typed-prompt";

    fn row(id: &str, role: &str, action: &str) -> Row {
        Row { id: id.into(), role: role.into(), action: action.into() }
    }

    fn plan(rows: &[Row]) -> PlanState {
        let items = rows.iter().map(|r| RecoveryItem { task_id: r.id.clone(), role: r.role.clone(), span_id: format!("s_{}", r.id), action: r.action.clone() }).collect();
        PlanState { plan: Arc::new(RecoveryPlan { rec: Arc::new(crate::recovery::Recovered::default()), items, charged_usd: 0.0, expired_approvals: vec![] }), resumed: Default::default() }
    }

    /// Red-team read of #1129, P0-1: the hash covers the mission and each task's id, role and planned action, and no part can pass for
    /// another.
    #[test]
    fn spec_138b_ac_24_the_banner_hash_covers_the_mission_and_each_task_s_id_role_and_action() {
        let t = [row("t_0001", "builder", "retries its turn")];
        let a = banner_hash("m1", &t);
        assert_ne!(a, banner_hash("m1", &[]), "a task is covered");
        assert_ne!(a, banner_hash("m1", &[row("t_0001", "architect", "retries its turn")]), "its role is covered");
        assert_ne!(a, banner_hash("m1", &[row("t_0001", "builder", "starts again")]), "its action is covered");
        assert_ne!(a, banner_hash("m2", &t), "the mission is covered");
        assert_ne!(banner_hash("m1", &[row("t_1", "ab", "c")]), banner_hash("m1", &[row("t_1", "a", "bc")]), "parts are length-framed");
    }

    #[test]
    fn task_ids_are_of_the_daemon_s_form_only() {
        assert_eq!(task_id(&json!("t_0042")), Some("t_0042"));
        for bad in [json!("t_"), json!("t_00x2"), json!("../t_1"), json!("t_1 "), json!(42), json!("t_1234567890123"), json!("T_1")] {
            assert_eq!(task_id(&bad), None, "{bad}");
        }
    }

    /// Red-team read of #1129, P0-1 and P1 (e): the selection is checked against the rows the hash is recomputed from; a stale hash, a
    /// subset and an id the banner does not hold are refused, and the console's choice is as before.
    #[test]
    fn spec_138b_ac_24_a_resume_is_the_whole_banner_drawn_or_nothing() {
        let st = plan(&[row("t_0001", "builder", "a"), row("t_0002", "scout", "b")]);
        let h = banner_hash("m1", &waiting(&st));
        let all = vec!["t_0001".to_string(), "t_0002".to_string()];
        assert_eq!(pick("m1", Some(&st), &Pick::Banner { hash: h.clone(), ids: all.clone() }), Ok(all.clone()));
        assert_eq!(pick("m1", Some(&st), &Pick::Banner { hash: "0".repeat(64), ids: all.clone() }), Err(BANNER_CHANGED));
        assert_eq!(pick("m1", Some(&st), &Pick::Banner { hash: h.clone(), ids: vec!["t_0001".into()] }), Err(ALL_DRAWN));
        assert_eq!(pick("m1", Some(&st), &Pick::Banner { hash: h.clone(), ids: vec!["t_0001".into(), "t_0001".into()] }), Err(ALL_DRAWN));
        assert_eq!(pick("m1", Some(&st), &Pick::Banner { hash: h.clone(), ids: vec!["t_0001".into(), "t_0009".into()] }), Err(NOT_IN_BANNER));
        assert_eq!(pick("m1", None, &Pick::Banner { hash: h, ids: all.clone() }), Err(BANNER_CHANGED));
        assert_eq!(pick("m1", Some(&st), &Pick::Console(Some(vec!["t_0002".into()]))), Ok(vec!["t_0002".to_string()]));
        assert_eq!(pick("m1", Some(&st), &Pick::Console(None)), Ok(all));
    }

    /// Red-team read of #1129, P1 (d): the app is sent no timers and no running prompt; the console's are whole; another `read` caller
    /// gets the timers without their prompts.
    #[test]
    fn spec_138b_a_timer_s_prompt_is_the_console_s_alone() {
        let t = json!({"id": "tm_0001", "target": "builder", "note": MARK, "state": "pending", "cancelled_by": null});
        assert!(timer_for(t.clone(), Scope::Console).to_string().contains(MARK));
        for scope in [Scope::App, Scope::Narrator, Scope::Host, Scope::Relay] {
            let v = timer_for(t.clone(), scope);
            assert!(!v.to_string().contains(MARK) && v["id"] == "tm_0001", "{scope:?}: {v}");
        }
        let r = json!({"task_id": "t_0001", "target": "builder", "prompt": MARK});
        assert!(!running_for(r.clone(), Scope::App).to_string().contains(MARK) && running_for(r, Scope::Console).to_string().contains(MARK));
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

    /// `specs/138b` AC-10, AC-2 and the red-team read of #1129 (P0-1, P1 b-e): after a daemon restart the app's banner lists the tasks left
    /// waiting with their planned action (no timer, no prompt), with the daemon's hash of exactly those rows; "Leave paused" is bound to
    /// the mission drawn; Resume, bound by the hash, resumes the whole banner or nothing, records `by`, and refusals record only ids of
    /// the daemon's form. A console timer's prompt, pending or fired, is not in the app's snapshot.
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
        let f2 = f.restart(vec![Step::text("Resumed answer."), Step::text("Woken.")]);
        key_holds(&f2, &["read", "control"]);
        let svc = EngineService::new(f2.engine.clone(), "m1");
        let plan = f2.engine.recover_mission(&f2.m).await.unwrap().unwrap();
        svc.adopt(f2.m.clone());
        svc.recovery.lock().unwrap().insert("m1".into(), PlanState { plan: Arc::new(plan), resumed: Default::default() });
        // A console timer, set at a terminal, and one that fires: their prompts are the console's.
        call(&svc, Scope::Console, "timer.set", json!({"target": "orchestrator", "note": MARK, "in_secs": 600})).await.unwrap();
        call(&svc, Scope::Console, "timer.set", json!({"target": "orchestrator", "note": format!("{MARK} fired"), "in_secs": 1})).await.unwrap();
        f2.advance(2);
        svc.timer_tick().await;
        assert_eq!(events_of(&f2, "timer.fired").len(), 1);
        for _ in 0..300 {
            if events_of(&f2, "task.created").iter().any(|e| e.payload["source"] == "timer") {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        let woken = events_of(&f2, "task.created").into_iter().find(|e| e.payload["source"] == "timer").expect("the timer woke a task");
        assert!(woken.payload["prompt"].as_str().unwrap().contains(MARK), "the fired timer's note is in the woken task's prompt");
        // Red-team read of #1129, P1 (d): a FIRED timer's note does not reach the app through `observe.*` either (the event stream is
        // `delphi_core::hub::app_event_view`'s, tested in the hub); the console's reads are whole.
        for method in ["observe.state", "observe.snapshot"] {
            let app = call(&svc, Scope::App, method, json!({})).await.unwrap().to_string();
            assert!(!app.contains(MARK), "{method}: no timer prompt for the app");
            assert!(call(&svc, Scope::Console, method, json!({})).await.unwrap().to_string().contains(MARK), "{method}: the console's is whole");
        }
        let snap = call(&svc, Scope::App, "session.snapshot", json!({})).await.unwrap();
        let rec = &snap["recovery"];
        let action = rec["tasks"][0]["action"].as_str().unwrap().to_string();
        assert_eq!((rec["tasks"][0]["task_id"].as_str(), rec["tasks"][0]["role"].as_str(), rec["paused"].as_bool()), (Some("t_0001"), Some("architect"), Some(false)), "{rec}");
        assert!(!action.is_empty() && rec.get("held_timers").is_none(), "{rec}");
        assert!(snap.get("timers").is_none(), "the app is sent no timers: {snap}");
        assert!(!snap.to_string().contains(MARK), "no timer prompt, pending or fired, in the app's snapshot: {snap}");
        let console = call(&svc, Scope::Console, "session.snapshot", json!({})).await.unwrap();
        assert!(console.to_string().contains(MARK), "the console's is whole");
        let hash = rec["recovery_blake3"].as_str().unwrap().to_string();
        assert_eq!(hash, banner_hash("m1", &[row("t_0001", "architect", &action)]));
        // Leave paused: bound to the mission drawn; recorded; nothing runs.
        assert_eq!(act(&svc, "app.recovery_pause", json!({"mission_id": "m-other"})).await.unwrap_err().message, MISSION_CHANGED);
        assert!(act(&svc, "app.recovery_pause", json!({})).await.is_err(), "the mission is named");
        act(&svc, "app.recovery_pause", json!({"mission_id": "m1"})).await.unwrap();
        assert_eq!(call(&svc, Scope::App, "session.snapshot", json!({})).await.unwrap()["recovery"]["paused"], true);
        // Refusals, each recording only ids of the daemon's form.
        assert_eq!(act(&svc, "app.recovery_resume", json!({"payload_blake3": hash})).await.unwrap_err().message, NOTHING_NAMED);
        assert_eq!(act(&svc, "app.recovery_resume", json!({"payload_blake3": "0".repeat(64), "task_ids": ["t_0001"]})).await.unwrap_err().message, BANNER_CHANGED);
        assert_eq!(act(&svc, "app.recovery_resume", json!({"payload_blake3": hash, "task_ids": ["t_0099"]})).await.unwrap_err().message, NOT_IN_BANNER);
        assert!(act(&svc, "app.recovery_resume", json!({"payload_blake3": hash, "task_ids": ["t_0001", "$(id)"]})).await.is_err(), "an id not of its form");
        assert!(act(&svc, "app.recovery_resume", json!({"payload_blake3": hash, "task_ids": vec!["t_0001"; RESUME_MAX + 1]})).await.is_err(), "too many");
        assert!(act(&svc, "app.recovery_resume", json!({"payload_blake3": hash, "task_ids": ["t_0001"], "cwd": "/tmp"})).await.is_err(), "no other field");
        let reqs = events_of(&f2, "app.request");
        assert!(!reqs.iter().any(|r| r.payload.to_string().contains("$(id)")), "raw input is never recorded: {reqs:?}");
        assert!(reqs.iter().any(|r| r.payload["method"] == "app.recovery_resume" && r.payload.to_string().contains("t_0099")), "a refused id of the daemon's form is recorded");
        assert!(events_of(&f2, "recovery.resumed").is_empty(), "nothing resumed by a refusal");
        let r = act(&svc, "app.recovery_resume", json!({"payload_blake3": hash, "task_ids": ["t_0001"]})).await.unwrap();
        assert_eq!(r["resumed"], json!(["t_0001"]));
        let resumed = events_of(&f2, "recovery.resumed");
        assert_eq!((resumed.len(), resumed[0].payload["by"].as_str(), resumed[0].payload["task_ids"].clone()), (1, Some("app:app-0a1b2c"), json!(["t_0001"])));
        let after = call(&svc, Scope::App, "session.snapshot", json!({})).await.unwrap();
        assert!(after["recovery"]["tasks"].as_array().unwrap().is_empty() && after["recovery"]["paused"] == false, "{}", after["recovery"]);
        assert_eq!(act(&svc, "app.recovery_resume", json!({"payload_blake3": hash, "task_ids": ["t_0001"]})).await.unwrap_err().message, BANNER_CHANGED, "not twice");
        // Without `control` the acts are refused.
        key_holds(&f2, &["read"]);
        assert_eq!(act(&svc, "app.recovery_pause", json!({"mission_id": "m1"})).await.unwrap_err().code, code::FORBIDDEN);
    }

    fn one_task(f: &Fx) -> (Arc<EngineService>, String) {
        let svc = EngineService::new(f.engine.clone(), &f.m.id);
        svc.adopt(f.m.clone());
        let rows = [row("t_0001", "builder", "a")];
        svc.recovery.lock().unwrap().insert(f.m.id.clone(), plan(&rows));
        (svc, banner_hash(&f.m.id, &rows))
    }

    fn marked(svc: &EngineService, m: &str) -> bool {
        svc.recovery.lock().unwrap().get(m).unwrap().resumed.contains("t_0001")
    }

    fn started(svc: &EngineService) -> bool {
        svc.aborts.lock().unwrap().keys().any(|(_, t)| t == "t_0001")
    }

    /// Red-team re-reads of #1129, P1 (1) and (2): while the record is pending the ids ARE reserved; a caller dropped then does not cut
    /// the record from the start: the record commits and the task starts all the same (no audit entry without a launch).
    #[tokio::test(flavor = "multi_thread")]
    async fn a_resume_whose_caller_is_dropped_at_the_record_still_records_and_starts() {
        let f = setup(vec![], 5.0, |_| {});
        let (svc, hash) = one_task(&f);
        {
            let mut fut = Box::pin(svc.resume_recovered(&f.m, Pick::Banner { hash: hash.clone(), ids: vec!["t_0001".into()] }, Some("app:k")));
            let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
            assert!(fut.as_mut().poll(&mut cx).is_pending(), "the record is under way");
            assert!(marked(&svc, &f.m.id), "reserved while the record is pending");
        }
        for _ in 0..300 {
            if !events_of(&f, "recovery.resumed").is_empty() && started(&svc) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert_eq!(events_of(&f, "recovery.resumed").len(), 1, "recorded");
        assert!(started(&svc) && marked(&svc, &f.m.id), "and started: the drop did not cut the two apart");
        assert_eq!(svc.resume_recovered(&f.m, Pick::Banner { hash, ids: vec!["t_0001".into()] }, Some("app:k")).await, Err(BANNER_CHANGED), "not twice");
    }

    /// Red-team re-read of #1129, P1 (2): a record that fails (deterministically, in tests, by [`FAIL_RECORD_BY`]) is a refusal: nothing
    /// is left reserved or started, and a retry that records succeeds.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_resume_whose_record_fails_is_refused_with_nothing_started_and_a_retry_succeeds() {
        let f = setup(vec![], 5.0, |_| {});
        let (svc, hash) = one_task(&f);
        let pick = || Pick::Banner { hash: hash.clone(), ids: vec!["t_0001".into()] };
        assert_eq!(svc.resume_recovered(&f.m, pick(), Some(FAIL_RECORD_BY)).await, Err(NOT_RECORDED));
        assert!(!marked(&svc, &f.m.id) && !started(&svc) && events_of(&f, "recovery.resumed").is_empty(), "refused: nothing reserved, recorded or started");
        assert_eq!(svc.resume_recovered(&f.m, pick(), Some("app:k")).await, Ok(vec!["t_0001".to_string()]));
        assert!(marked(&svc, &f.m.id) && started(&svc) && events_of(&f, "recovery.resumed").len() == 1);
    }

    /// Red-team read of d6d12645, P2: a step that fails after its record (here a panic between the record and the start) is answered
    /// `IN_DOUBT`, never `NOT_RECORDED`; the ids stay reserved, so the committed batch is not offered again for a blind retry.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_resume_that_fails_after_its_record_is_in_doubt_and_not_offered_again() {
        let f = setup(vec![], 5.0, |_| {});
        let (svc, hash) = one_task(&f);
        let pick = || Pick::Banner { hash: hash.clone(), ids: vec!["t_0001".into()] };
        assert_eq!(svc.resume_recovered(&f.m, pick(), Some(PANIC_AFTER_RECORD_BY)).await, Err(IN_DOUBT));
        assert_eq!(events_of(&f, "recovery.resumed").len(), 1, "it was recorded");
        assert!(marked(&svc, &f.m.id) && !started(&svc), "kept reserved, not started");
        assert_eq!(svc.resume_recovered(&f.m, pick(), Some("app:k")).await, Err(BANNER_CHANGED), "no blind retry from the app");
    }

    /// Red-team re-read of #1129, P1 (1): the app's acts run spawned apart from the RPC that asked, so the RPC's caller going away does
    /// not cancel one halfway. (No seat fence goes with them since `specs/138a` §13.2 item 3.)
    #[test]
    fn the_app_s_acts_run_apart_from_the_rpc() {
        let server = include_str!("../../delphi-core/src/server.rs");
        let body = server.split("async fn app_act(&self, req: Request").nth(1).and_then(|s| s.split("\n    }\n").next()).unwrap();
        assert!(body.contains("let work = tokio::spawn(async move { ext.app_act(&key, &method, params).await });"), "{body}");
    }

    /// Red-team read of #1129, P0-1, and re-read P1 (4), the daemon's half: a nonce and hash that matched when issued but went stale
    /// after issuance (here the console resumed one of the banner's tasks) are refused whole by the daemon: no task is marked or started
    /// by the app's act, and there is no empty success.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_24_a_banner_changed_after_the_draw_resumes_nothing() {
        let f = setup(vec![], 5.0, |_| {});
        key_holds(&f, &["read", "control"]);
        let svc = EngineService::new(f.engine.clone(), &f.m.id);
        svc.adopt(f.m.clone());
        let rows = [row("t_0001", "builder", "a"), row("t_0002", "scout", "b")];
        svc.recovery.lock().unwrap().insert(f.m.id.clone(), plan(&rows));
        let hash = call(&svc, Scope::App, "session.snapshot", json!({})).await.unwrap()["recovery"]["recovery_blake3"].as_str().unwrap().to_string();
        assert_eq!(hash, banner_hash(&f.m.id, &rows));
        call(&svc, Scope::Console, "recovery.resume", json!({"tasks": ["t_0002"]})).await.unwrap();
        let before = svc.recovery.lock().unwrap().get(&f.m.id).unwrap().resumed.clone();
        assert_eq!(act(&svc, "app.recovery_resume", json!({"payload_blake3": hash, "task_ids": ["t_0001", "t_0002"]})).await.unwrap_err().message, BANNER_CHANGED);
        assert_eq!(svc.recovery.lock().unwrap().get(&f.m.id).unwrap().resumed, before, "nothing marked");
        assert!(events_of(&f, "recovery.resumed").is_empty());
        assert!(!svc.running.lock().unwrap().keys().any(|(_, t)| t == "t_0001"), "nothing started for the app");
        // Drawn again: the one task left, resumed whole.
        let hash = call(&svc, Scope::App, "session.snapshot", json!({})).await.unwrap()["recovery"]["recovery_blake3"].as_str().unwrap().to_string();
        assert_eq!(act(&svc, "app.recovery_resume", json!({"payload_blake3": hash, "task_ids": ["t_0001"]})).await.unwrap()["resumed"], json!(["t_0001"]));
    }

    /// `specs/138b` §21.2 item 1, AC-A10-2: a banner drawn in one mission is resumed and left paused there, also when the daemon's app
    /// mission changed before the answer was sent.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_a10_2_a_restart_banner_is_answered_in_the_mission_it_was_drawn_in() {
        let f = setup(vec![Step::Hang], 5.0, |_| {});
        let task = {
            let (e, m) = (f.engine.clone(), f.m.clone());
            tokio::spawn(async move { e.run_task(&m, "architect", "Wait.").await })
        };
        for _ in 0..300 {
            if f.model.requests().len() == 1 {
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
        svc.recovery.lock().unwrap().insert("m1".into(), PlanState { plan: Arc::new(plan), resumed: Default::default() });
        std::fs::create_dir_all(delphi_core::sessions::dir(&f2.engine.ws.dir, "m-other").join("events")).unwrap();
        let hash = call(&svc, Scope::App, "session.snapshot", json!({"mission_id": "m1"})).await.unwrap()["recovery"]["recovery_blake3"].clone();
        svc.set_app_mission(Some("m-other".into()));

        let paused = act(&svc, "app.recovery_pause", json!({"mission_id": "m1"})).await.unwrap();
        assert_eq!(paused["mission_id"], "m1");
        assert_eq!(call(&svc, Scope::App, "session.snapshot", json!({"mission_id": "m1"})).await.unwrap()["recovery"]["paused"], true);
        for bad in [json!({"mission_id": "m-nowhere"}), json!({"mission_id": "../m"}), json!({})] {
            assert!(act(&svc, "app.recovery_pause", bad.clone()).await.is_err(), "{bad}");
        }
        assert!(act(&svc, "app.recovery_resume", json!({"payload_blake3": hash, "task_ids": ["t_0001"], "mission": "m-other"})).await.is_err(), "another mission has no such banner");
        let r = act(&svc, "app.recovery_resume", json!({"payload_blake3": hash, "task_ids": ["t_0001"], "mission": "m1"})).await.unwrap();
        assert_eq!((r["mission_id"].as_str(), &r["resumed"]), (Some("m1"), &json!(["t_0001"])), "{r}");
    }
}
