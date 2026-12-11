//! After a daemon restart, and timers, from the desktop app (`specs/138b` §2.2 P6; rows 8, 9).
//!
//! - **The restart banner's data** rides on `session.snapshot`'s `recovery` (a `read` the app already makes): the tasks a restart left
//!   (ids, roles, the planned action), the timers the app set that a restart holds (ids, roles, times; no prompt), whether the operator
//!   chose "Leave paused", and the daemon's hash over the tasks and timers drawn (`recovery_blake3`). Nothing in it acts.
//! - **`app.recovery_resume {payload_blake3, task_ids?, timer_ids?}`** (`control`, the seat, fenced at commit): resumes the named tasks
//!   as the console's `recovery.resume` does, and binds the named held timers to the seat as it stands now, so they run again. Refused
//!   when the banner changed since it was drawn, for an id the banner did not list, and for nothing named.
//! - **`app.recovery_pause {}`** (`control`, no seat): records that the operator left the work paused; it starts and stops nothing.
//! - **Timers.** `timer.list` (`read`) strips each timer's prompt for every caller but the console; `app.timer_get {id}` (`private`)
//!   returns it. `app.timer_set {target, note, in_secs, every_secs?}` (`control`, the seat) stamps the timer with this daemon's id and the
//!   seat's generation ([`crate::timers::SeatStamp`]); `app.timer_cancel {id}` (`control`, no seat) cancels any pending timer, as the
//!   operator may at a terminal.
//! - **The fence when a timer fires** ([`EngineService::timer_seat`]): an app timer runs only while its daemon and its generation stand.
//!   When another holder claimed the seat since, it is not run, and `timer.failed` records why; after a restart it never fires on its own
//!   and waits in the banner (AC-2).

use super::{err, EngineService};
use crate::timers::{self, SeatNow, SeatStamp, Timer, TimerState};
use delphi_core::proto::{code, RpcError, Scope};
use delphi_core::server::{RpcOutcome, SeatWatch};
use serde_json::{json, Value};

pub const BANNER_CHANGED: &str = "the restart banner changed since it was drawn: read it again";
pub const NOTHING_NAMED: &str = "name the tasks or timers to resume: the app resumes what the banner drew, and nothing by default";
pub const NOT_IN_BANNER: &str = "that task or timer is not waiting in the restart banner";
pub const NO_SEAT_WATCH: &str = "this daemon cannot read its driver seat, so a timer from the app could not be fenced: set it at a terminal with /timer";
pub const SEAT_LOST: &str = "the driver seat changed hands since the app set this timer, so it was not run";
pub const NO_TIMER: &str = "no timer with that id";
/// The most ids one resume names.
pub const RESUME_MAX: usize = 64;

/// A timer id as the daemon makes one: `tm_` and four to nine digits.
pub fn timer_id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.strip_prefix("tm_").is_some_and(|d| (4..=9).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit())))
}

/// A timer as a caller other than the console is sent it (`specs/138b` §2.2 P6 item 2): its id, mission, role, who set it, its state and
/// times, whether the app set it and whether a restart holds it. **No prompt** (`note`), no canceller, no seat stamp.
pub fn timer_public(t: &Timer, now: i64, held: bool) -> Value {
    let at = |s: i64| delphi_core::time::format_unix_millis(s, 0).replace(".000Z", "Z");
    json!({
        "id": t.id, "mission_id": t.mission_id, "target": t.target, "creator": t.creator,
        "state": match t.state { TimerState::Pending => "pending", TimerState::Fired => "fired", TimerState::Cancelled => "cancelled" },
        "due_at": at(t.due_unix), "created_at": at(t.created_unix), "relative": timers::relative(t.due_unix, now),
        "every_secs": t.every_secs, "fires": t.fires, "from_app": t.seat.is_some(), "held": held,
    })
}

/// The daemon's hash of the restart banner as it is drawn (`specs/138b` §2.1 rule 6): the mission, the tasks waiting and the held timers
/// (each id with its role and due time), in order.
pub fn banner_hash(mission: &str, tasks: &[(String, String)], held: &[Timer]) -> String {
    let mut h = blake3::Hasher::new();
    h.update(b"delphi.138b.p6.restart-banner\0");
    h.update(mission.as_bytes());
    for (id, role) in tasks {
        h.update(format!("\0task\0{id}\0{role}").as_bytes());
    }
    for t in held {
        h.update(format!("\0timer\0{}\0{}\0{}", t.id, t.target, t.due_unix).as_bytes());
    }
    h.finalize().to_hex().to_string()
}

impl EngineService {
    /// Give the engine the daemon's seat to read (`specs/138b` §2.2 P6 item 3). The daemon sets it once at start; until then (and in a
    /// test that sets none) every app timer is held, never run.
    pub fn set_seat_watch(&self, w: SeatWatch) {
        self.app_asked.lock().unwrap().seat = Some(w);
    }

    fn seat_now(&self) -> Option<(String, u64)> {
        self.app_asked.lock().unwrap().seat.as_ref().map(|w| (w.instance().to_string(), w.generation()))
    }

    /// Where a timer stands against the seat now: `None` for a timer the app did not set (it runs as before).
    pub(crate) fn timer_seat(&self, t: &Timer) -> Option<SeatNow> {
        let now = self.seat_now();
        t.seat.as_ref().map(|s| s.holds(now.as_ref().map(|(d, g)| (d.as_str(), *g))))
    }

    /// The app's timers of `mission` that a restart holds: pending, and set under another daemon process.
    pub(crate) fn held_timers(&self, mission: &str) -> Vec<Timer> {
        self.engine.timers.pending().into_iter().filter(|t| t.mission_id == mission && self.timer_seat(t) == Some(SeatNow::Held)).collect()
    }

    /// What `session.snapshot`'s `recovery` adds for the restart banner: the held timers (no prompt), "left paused", and the hash.
    pub(crate) fn banner_extra(&self, mission: &str, tasks: &[(String, String)]) -> Value {
        let held = self.held_timers(mission);
        let now = (self.engine.clock_unix)();
        let paused = self.app_asked.lock().unwrap().recovery_paused.contains(mission);
        json!({
            "held_timers": held.iter().map(|t| timer_public(t, now, true)).collect::<Vec<_>>(),
            "paused": paused,
            "recovery_blake3": banner_hash(mission, tasks, &held),
        })
    }

    /// `timer.list` and `session.snapshot`'s timers for `scope`: whole for the console, each prompt stripped for anyone else (§2.2 P6
    /// item 2).
    pub(crate) fn timers_for(&self, scope: Scope) -> Vec<Value> {
        let now = (self.engine.clock_unix)();
        self.engine
            .timers
            .list()
            .iter()
            .map(|t| {
                let held = t.state == TimerState::Pending && self.timer_seat(t) == Some(SeatNow::Held);
                if scope == Scope::Console {
                    let mut v = t.to_json();
                    v["relative"] = json!(timers::relative(t.due_unix, now));
                    v["held"] = json!(held);
                    v
                } else {
                    timer_public(t, now, held)
                }
            })
            .collect()
    }

    /// `app.timer_get {id}` (`private`): one timer with its prompt, the operator's typed text. The desktop app's alone.
    pub(super) async fn app_timer_get(&self, p: Value, scope: Scope) -> RpcOutcome {
        if scope != Scope::App {
            return Err(err(code::FORBIDDEN, "`app.timer_get` is the desktop app's"));
        }
        let id = timer_id(&p["id"]).ok_or_else(|| err(code::INVALID_PARAMS, "`id` is a timer's id (`tm_` and digits)"))?;
        let t = self.engine.timers.list().into_iter().find(|t| t.id == id).ok_or_else(|| err(code::NOT_FOUND, NO_TIMER))?;
        let held = t.state == TimerState::Pending && self.timer_seat(&t) == Some(SeatNow::Held);
        let mut v = timer_public(&t, (self.engine.clock_unix)(), held);
        v["note"] = json!(t.note);
        Ok(json!({"timer": v}))
    }

    /// `app.timer_set {target, note, in_secs, every_secs?}`: the console's `timer.set` checks, in the app's mission, stamped with the
    /// seat. The server has checked the seat and holds its fence until this returns, so the generation read here is the caller's.
    pub(super) async fn timer_set_for_app(&self, p: &Value, by: &str) -> Result<(Value, Value), RpcError> {
        let bad = |m: &str| err(code::INVALID_PARAMS, m);
        let target = p["target"].as_str().filter(|t| !t.is_empty() && t.len() <= 64).ok_or_else(|| bad("`target` is a role's id"))?;
        let note = p["note"].as_str().ok_or_else(|| bad("`note` is the text you typed"))?;
        let in_secs = p["in_secs"].as_i64().filter(|s| *s >= 1).ok_or_else(|| bad("`in_secs` is a whole number of seconds, at least 1"))?;
        let every_secs = match &p["every_secs"] {
            Value::Null => None,
            v => Some(v.as_i64().ok_or_else(|| bad("`every_secs` is a whole number of seconds"))?),
        };
        let ids = json!({"target": target});
        if self.engine.is_forbidden(target) {
            return Err(bad(&format!("Agent '{}' is quarantined; a timer cannot wake it", target)));
        }
        if !self.engine.settings.is_dispatchable(target) {
            return Err(bad(&format!("`{}` is not an enabled or dispatchable role", target)));
        }
        let (daemon, generation) = self.seat_now().ok_or_else(|| err(-32000, NO_SEAT_WATCH))?;
        let m = self.app_mission_unheld().await?;
        let req = timers::NewTimer {
            mission_id: m.id.clone(),
            target: target.to_string(),
            note: note.to_string(),
            creator: timers::OPERATOR.into(),
            ceiling: delphi_core::provenance::Tier::L5.as_str().into(),
            in_secs: Some(in_secs),
            at_unix: None,
            every_secs,
            seat: Some(SeatStamp { daemon, generation }),
            by: Some(by.to_string()),
        };
        let t = self.engine.timers.set(req, (self.engine.clock_unix)()).map_err(|e| bad(&e.0))?;
        let _ = m.append(delphi_core::event::EventEnvelope::new(&m.id, "timer.set", t.to_json())).await;
        let mut ids = ids;
        ids["timer_id"] = json!(t.id);
        Ok((ids, timer_public(&t, (self.engine.clock_unix)(), false)))
    }

    /// `app.timer_cancel {id}`: the operator cancels any pending timer, as at a terminal. No seat: it stops work.
    pub(super) async fn timer_cancel_for_app(&self, p: &Value, by: &str) -> RpcOutcome {
        let id = timer_id(&p["id"]).ok_or_else(|| err(code::INVALID_PARAMS, "`id` is a timer's id (`tm_` and digits)"))?;
        let t = self.engine.timers.cancel(id, timers::OPERATOR).map_err(|e| err(code::NOT_FOUND, e.0))?;
        if let Ok(m) = self.mission(Some(&t.mission_id)).await {
            let mut payload = t.to_json();
            payload["by"] = json!(by);
            let _ = m.append(delphi_core::event::EventEnvelope::new(&m.id, "timer.cancelled", payload)).await;
        }
        Ok(timer_public(&t, (self.engine.clock_unix)(), false))
    }

    /// `app.recovery_pause {}`: the operator leaves the work a restart left paused. Nothing starts or stops; the banner says so.
    pub(super) fn recovery_pause_for_app(&self) -> Value {
        let mission = self.app_mission();
        self.app_asked.lock().unwrap().recovery_paused.insert(mission.clone());
        json!({"paused": true, "mission_id": mission})
    }

    /// `app.recovery_resume {payload_blake3, task_ids?, timer_ids?}`: what the banner drew, by id, bound by its hash.
    pub(super) async fn recovery_resume_for_app(&self, p: &Value) -> Result<(Value, Value), RpcError> {
        let bad = |m: &str| err(code::INVALID_PARAMS, m);
        let list = |k: &str| -> Result<Vec<String>, RpcError> {
            match &p[k] {
                Value::Null => Ok(vec![]),
                Value::Array(a) if a.len() <= RESUME_MAX => a.iter().map(|x| x.as_str().filter(|s| !s.is_empty() && s.len() <= 64).map(String::from).ok_or_else(|| bad(&format!("`{k}` is a list of ids")))).collect(),
                _ => Err(bad(&format!("`{k}` is a list of at most {RESUME_MAX} ids"))),
            }
        };
        let (tasks, timer_ids) = (list("task_ids")?, list("timer_ids")?);
        let hash = p["payload_blake3"].as_str().ok_or_else(|| bad("`payload_blake3` is the daemon's hash of the banner drawn"))?;
        let ids = json!({"task_ids": tasks, "timer_ids": timer_ids});
        if tasks.is_empty() && timer_ids.is_empty() {
            return Err(bad(NOTHING_NAMED));
        }
        let m = self.app_mission_unheld().await?;
        let waiting = self.recovery_tasks(&m.id);
        let held = self.held_timers(&m.id);
        if banner_hash(&m.id, &waiting, &held) != hash {
            return Err(bad(BANNER_CHANGED));
        }
        if !tasks.iter().all(|t| waiting.iter().any(|(w, _)| w == t)) || !timer_ids.iter().all(|t| held.iter().any(|h| &h.id == t)) {
            return Err(bad(NOT_IN_BANNER));
        }
        let mut rebound = vec![];
        if !timer_ids.is_empty() {
            let (daemon, generation) = self.seat_now().ok_or_else(|| err(-32000, NO_SEAT_WATCH))?;
            for id in &timer_ids {
                let t = self.engine.timers.rebind(id, SeatStamp { daemon: daemon.clone(), generation }).map_err(|e| bad(&e.0))?;
                rebound.push(t.id);
            }
        }
        let resumed = if tasks.is_empty() { vec![] } else { self.resume_recovered(&m, Some(tasks)) };
        self.app_asked.lock().unwrap().recovery_paused.remove(&m.id);
        Ok((ids, json!({"resumed": resumed, "timers": rebound, "mission_id": m.id})))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn timer(id: &str, seat: Option<SeatStamp>) -> Timer {
        Timer { id: id.into(), mission_id: "m1".into(), target: "orchestrator".into(), note: "MARKER-typed-prompt".into(), creator: "operator".into(), ceiling: "L5".into(), created_unix: 0, due_unix: 60, every_secs: None, state: TimerState::Pending, fires: 0, last_fired_unix: None, cancelled_by: None, seat, by: None }
    }

    /// `specs/138b` AC-10: a timer listed outside the console carries no prompt.
    #[test]
    fn spec_138b_ac_10_a_public_timer_has_no_prompt() {
        let v = timer_public(&timer("tm_0001", Some(SeatStamp { daemon: "d".into(), generation: 3 })), 0, true);
        assert!(!v.to_string().contains("MARKER") && v.get("note").is_none() && v.get("seat").is_none() && v.get("by").is_none(), "{v}");
        assert_eq!((v["from_app"].as_bool(), v["held"].as_bool()), (Some(true), Some(true)));
    }

    /// `specs/138b` AC-2: the seat rule of a timer the app set, by its three outcomes.
    #[test]
    fn spec_138b_ac_2_a_stamp_holds_only_for_its_daemon_and_generation() {
        let s = SeatStamp { daemon: "d1".into(), generation: 4 };
        assert_eq!(s.holds(Some(("d1", 4))), SeatNow::Holds);
        assert_eq!(s.holds(Some(("d1", 5))), SeatNow::Lost, "another holder claimed the seat since");
        assert_eq!(s.holds(Some(("d2", 4))), SeatNow::Held, "a restart: another daemon, whatever its generation");
        assert_eq!(s.holds(None), SeatNow::Held, "a daemon that cannot read its seat runs none");
    }

    #[test]
    fn timer_ids_and_the_banner_hash() {
        assert_eq!(timer_id(&json!("tm_0042")), Some("tm_0042"));
        for bad in [json!("tm_42"), json!("tm_00x2"), json!("../tm_0001"), json!(42), json!("tm_0001234567")] {
            assert_eq!(timer_id(&bad), None, "{bad}");
        }
        let t = vec![("t_1".to_string(), "builder".to_string())];
        let a = banner_hash("m1", &t, &[timer("tm_0001", None)]);
        assert_ne!(a, banner_hash("m1", &t, &[]), "a held timer is covered");
        assert_ne!(a, banner_hash("m1", &[], &[timer("tm_0001", None)]), "a task is covered");
        assert_ne!(a, banner_hash("m2", &t, &[timer("tm_0001", None)]), "the mission is covered");
    }

    use crate::model::Step;
    use crate::testkit::{events_of, setup, Fx};
    use delphi_core::server::CallContext;
    use std::sync::Arc;

    const KEY: &str = "app-0a1b2c";
    const MARK: &str = "MARK-p6-typed-prompt";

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

    /// A service on `f`'s engine whose daemon is `daemon` with the seat at `generation`: a second one on the same engine is the daemon
    /// after a restart (its timers file is the same; its process id is new).
    fn service(f: &Fx, daemon: &str, generation: u64) -> (Arc<EngineService>, SeatWatch) {
        let svc = EngineService::new(f.engine.clone(), &f.m.id);
        svc.adopt(f.m.clone());
        let w = SeatWatch::fixed(daemon, generation);
        svc.set_seat_watch(w.clone());
        (svc, w)
    }

    fn set_arg() -> Value {
        json!({"target": "orchestrator", "note": format!("{MARK} check the release"), "in_secs": 60})
    }

    /// `specs/138b` AC-2: a timer set from the app carries the seat's generation; when it is due after another holder claimed the seat, its
    /// turn does not start, and `timer.failed` says why; while the generation holds, it fires as any timer does.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_2_an_app_timer_does_not_start_its_turn_after_another_holder_took_the_seat() {
        let f = setup(vec![Step::text("Checked."), Step::text("Checked.")], 5.0, |_| {});
        key_holds(&f, &["read", "control"]);
        let (svc, seat) = service(&f, "d1", 3);
        let kept = act(&svc, "app.timer_set", set_arg()).await.unwrap();
        assert_eq!(kept["from_app"], true);
        assert!(!kept.to_string().contains(MARK), "the reply carries no prompt: {kept}");
        f.advance(61);
        svc.timer_tick().await;
        assert_eq!(events_of(&f, "timer.fired").len(), 1, "the generation held: it fired");
        let lost = act(&svc, "app.timer_set", set_arg()).await.unwrap();
        seat.set_generation(4);
        f.advance(61);
        svc.timer_tick().await;
        assert_eq!(events_of(&f, "timer.fired").len(), 1, "another holder claimed the seat: no turn");
        let failed = events_of(&f, "timer.failed");
        assert_eq!((failed.len(), failed[0].payload["timer_id"].as_str(), failed[0].payload["reason"].as_str()), (1, lost["id"].as_str(), Some(SEAT_LOST)));
        assert!(f.engine.timers.pending().is_empty(), "it is not left to fire later");
        // The console's timers carry no seat and run as before.
        assert!(f.engine.timers.list().iter().all(|t| t.by.as_deref() == Some("app:app-0a1b2c")));
        // `app.request` names the role and the timer, never the typed note (AC-1).
        let reqs = events_of(&f, "app.request");
        assert!(reqs.iter().any(|r| r.payload["method"] == "app.timer_set") && !reqs.iter().any(|r| r.payload.to_string().contains(MARK)), "{reqs:?}");
    }

    /// `specs/138b` AC-2 (the restart rule) and AC-10: after a daemon restart a timer set from the app never fires on its own and is
    /// listed in the restart banner, with no prompt; Resume, bound by the banner's hash, binds it to the seat now and it runs; a changed
    /// banner, nothing named and an id the banner did not draw are refused.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_2_after_a_restart_an_app_timer_never_fires_on_its_own_and_is_listed_in_the_banner() {
        let f = setup(vec![Step::text("Checked.")], 5.0, |_| {});
        key_holds(&f, &["read", "control"]);
        let (before, _) = service(&f, "d-before", 2);
        let t = act(&before, "app.timer_set", set_arg()).await.unwrap();
        let id = t["id"].as_str().unwrap().to_string();
        // The restart: a new daemon process, its seat claimed again from generation 0 up.
        let (after, _) = service(&f, "d-after", 2);
        f.advance(120);
        for _ in 0..3 {
            after.timer_tick().await;
        }
        assert!(events_of(&f, "timer.fired").is_empty() && events_of(&f, "timer.failed").is_empty(), "held: it neither ran nor was dropped");
        let snap = call(&after, Scope::App, "session.snapshot", json!({})).await.unwrap();
        let rec = &snap["recovery"];
        assert_eq!((rec["held_timers"][0]["id"].as_str(), rec["held_timers"][0]["held"].as_bool(), rec["paused"].as_bool()), (Some(id.as_str()), Some(true), Some(false)), "{rec}");
        assert!(!snap.to_string().contains(MARK), "the banner and the timers carry no prompt: {snap}");
        let hash = rec["recovery_blake3"].as_str().unwrap().to_string();
        // Leave paused: recorded, nothing runs.
        act(&after, "app.recovery_pause", json!({})).await.unwrap();
        after.timer_tick().await;
        assert!(events_of(&f, "timer.fired").is_empty());
        assert_eq!(call(&after, Scope::App, "session.snapshot", json!({})).await.unwrap()["recovery"]["paused"], true);
        // Refusals: nothing named, a changed banner, an id it did not draw.
        assert_eq!(act(&after, "app.recovery_resume", json!({"payload_blake3": hash})).await.unwrap_err().message, NOTHING_NAMED);
        assert_eq!(act(&after, "app.recovery_resume", json!({"payload_blake3": "0".repeat(64), "timer_ids": [id]})).await.unwrap_err().message, BANNER_CHANGED);
        assert_eq!(act(&after, "app.recovery_resume", json!({"payload_blake3": hash, "timer_ids": ["tm_0099"]})).await.unwrap_err().message, NOT_IN_BANNER);
        assert_eq!(act(&after, "app.recovery_resume", json!({"payload_blake3": hash, "task_ids": ["t_0001"]})).await.unwrap_err().message, NOT_IN_BANNER);
        assert!(act(&after, "app.recovery_resume", json!({"payload_blake3": hash, "timer_ids": [id], "cwd": "/tmp"})).await.is_err(), "no other field");
        let r = act(&after, "app.recovery_resume", json!({"payload_blake3": hash, "timer_ids": [id]})).await.unwrap();
        assert_eq!(r["timers"], json!([id]));
        after.timer_tick().await;
        assert_eq!(events_of(&f, "timer.fired").len(), 1, "resumed by the operator, it runs under the seat now");
        assert!(call(&after, Scope::App, "session.snapshot", json!({})).await.unwrap()["recovery"]["held_timers"].as_array().unwrap().is_empty());
    }

    /// `specs/138b` AC-10: under `read` the timers carry no prompt (`timer.list`, `session.snapshot`); the prompt is `app.timer_get`'s,
    /// the app scope's alone; the console's list is whole; cancel needs no seat and records the key.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_10_timers_under_read_carry_no_prompt_and_the_prompt_is_private() {
        let f = setup(vec![], 5.0, |_| {});
        key_holds(&f, &["read", "control", "private"]);
        let (svc, _) = service(&f, "d1", 1);
        let t = act(&svc, "app.timer_set", set_arg()).await.unwrap();
        let id = t["id"].as_str().unwrap();
        let app = call(&svc, Scope::App, "timer.list", json!({})).await.unwrap();
        assert_eq!(app["timers"][0]["id"].as_str(), Some(id));
        assert!(!app.to_string().contains(MARK), "{app}");
        assert!(call(&svc, Scope::Console, "timer.list", json!({})).await.unwrap().to_string().contains(MARK), "the console's list is whole");
        let got = call(&svc, Scope::App, "app.timer_get", json!({"id": id})).await.unwrap();
        assert!(got["timer"]["note"].as_str().unwrap().contains(MARK));
        for scope in [Scope::Console, Scope::Narrator, Scope::Host, Scope::Relay] {
            assert_eq!(call(&svc, scope, "app.timer_get", json!({"id": id})).await.unwrap_err().code, code::FORBIDDEN, "{scope:?}");
        }
        assert!(call(&svc, Scope::App, "app.timer_get", json!({"id": "../tm_0001"})).await.is_err());
        // Set refusals: an unknown role, a time not of its form, a field it does not take.
        assert!(act(&svc, "app.timer_set", json!({"target": "nobody", "note": "x", "in_secs": 60})).await.is_err());
        assert!(act(&svc, "app.timer_set", json!({"target": "orchestrator", "note": "x", "in_secs": 0})).await.is_err());
        assert!(act(&svc, "app.timer_set", json!({"target": "orchestrator", "note": "x", "in_secs": 60, "at": "2027-01-01T00:00:00Z"})).await.is_err());
        let c = act(&svc, "app.timer_cancel", json!({"id": id})).await.unwrap();
        assert_eq!(c["state"], "cancelled");
        let cancelled = events_of(&f, "timer.cancelled");
        assert_eq!(cancelled[0].payload["by"], "app:app-0a1b2c");
        assert!(act(&svc, "app.timer_cancel", json!({"id": id})).await.is_err(), "not pending any more");
        // Without `control` the acts are refused, and without `private` the prompt is (the server refuses the read; here the act).
        key_holds(&f, &["read"]);
        assert_eq!(act(&svc, "app.timer_set", set_arg()).await.unwrap_err().code, code::FORBIDDEN);
    }
}
