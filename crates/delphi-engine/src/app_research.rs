//! Research from the desktop app: the running list and a cancel (`specs/138b` §18.2 P9 item 2; spec 146 row 53, `/research`).
//!
//! `app.research_running {mission_id?}` (`read`, no seat) lists the mission's running research: each run's id, age and state, and a label the
//! daemon builds from fixed words. Never the topic, which is the operator's typed text (§2.1 rule 3). A read: it starts and writes nothing.
//!
//! `app.research_cancel {run_id, mission}` (`request`, no seat, no nonce) is the twin of `research.cancel` (chat `/research cancel`). It stops the
//! run named and no other: there is no "current run" fallback. It is checked, at the point of stopping and under the lock that holds the
//! run, against the form of the id, the key's record (it must still hold `request`) and the mission named. It is refused for a run that is
//! not running, and for one of another mission. Like the console's cancel it may stop a run another key or a terminal started. It
//! writes one `app.request` with the key's name, the method, `{run_id}` and the outcome; never a topic.
//!
//! A new question (`app.research_ask`) and a continue are not here: they keep their path in `app_requests.rs`, with no seat since
//! `specs/138a` §13.2 item 3.

use super::{err, EngineService};
use delphi_core::proto::code;
use delphi_core::server::RpcOutcome;
use serde_json::{json, Value};

/// A run id as the daemon makes one (`launch_research`): `r-c`, hex digits, `-`, decimal digits.
pub fn valid_run_id(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("r-c") else { return false };
    let Some((hex, n)) = rest.split_once('-') else { return false };
    s.len() <= 40 && !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()) && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())
}

/// The `why` of a cancel's intent record: what a `waiting` cancel with no later record of the same request means.
pub const INTENT_WHY: &str = "stop asked; the outcome follows as this request's next record, and without one it is unknown, not cancelled";

/// The running list's label: fixed words, from where the run was started; nothing the operator typed.
fn label(run: &crate::research_console::Run) -> &'static str {
    if run.project {
        "Research in a project"
    } else {
        "Research in the workspace"
    }
}

impl EngineService {
    /// `app.research_running {mission_id?}`: the research of the mission named (the app's when none is) that is queued or running, with no topic.
    pub(super) async fn research_running_for_app(&self, p: &Value) -> RpcOutcome {
        let mission = self.app_mission_id(p)?;
        let now = crate::host_rpc::now_ms();
        let current = self.research.lock().unwrap().clone();
        let runs: Vec<Value> = current
            .into_iter()
            .filter(|r| r.mission.as_deref() == Some(mission.as_str()))
            .filter_map(|r| {
                let live = self.research_jobs.status(&r.run_id, crate::research_console::SESSION)?;
                let state = live["status"].as_str().filter(|s| matches!(*s, "queued" | "running"))?.to_string();
                Some(json!({"run_id": r.run_id, "age_s": (now - r.started_ms).max(0) / 1000, "state": state, "label": label(&r)}))
            })
            .collect();
        Ok(json!({"mission_id": mission, "runs": runs}))
    }

    /// `app.research_cancel {run_id, mission?}` for the key `key`: stop that run, of the mission named (`specs/138b` §21.2 item 1), or of
    /// the app's when an older app names none, if it is queued or running (the running
    /// list's two states; "not running" is a run that has ended).
    ///
    /// The record (`app.request`, under the mission the cancel checked): a call refused before any stop is tried (a malformed one, its
    /// input not copied: `ids` `{}`; a mission that does not exist or is held; a key without `request`) writes one `refused`. A well-formed call writes its intent (`waiting`)
    /// before the stop, and nothing is stopped if that cannot be written; then its outcome (`cancelled` or `refused`). So a reply tells
    /// "stopped, record incomplete" (`state: cancelled` with `audit: incomplete`) apart from "not stopped" (an error). The app's mission
    /// that cannot be opened is said as such, before anything is written or stopped.
    ///
    /// The mission fence: the app's mission changes only under the research lock ([`Self::set_app_mission`]), and the cancel reads the
    /// mission again and stops the run under that same lock, so no reopen falls between the check and the stop. The lock order is
    /// `research`, then `app_asked`; nothing takes them the other way round.
    pub(super) async fn research_cancel_for_app(&self, key: &str, params: &Value) -> RpcOutcome {
        // A mission that is named must exist and not be held. A refusal of it is recorded in the app's own mission, there being no log of the
        // other to write to.
        let (named, unnamed) = match &params["mission"] {
            Value::Null => (None, None),
            v => match self.named_mission(v).await {
                Ok(m) => (Some(m.id.clone()), None),
                Err(e) => (None, Some(e)),
            },
        };
        let mission = named.clone().unwrap_or_else(|| self.app_mission());
        let m = self.mission(Some(&mission)).await.map_err(|e| err(code::INTERNAL, format!("the app's mission could not be opened, so nothing was recorded or stopped: {}", e.message)))?;
        let run_id = match params.as_object() {
            Some(o) if o.keys().all(|k| k == "run_id" || k == "mission") => o.get("run_id").and_then(Value::as_str).filter(|r| valid_run_id(r)).map(str::to_string),
            _ => None,
        };
        let request = self.app_asked.lock().unwrap().next_id(crate::host_rpc::now_ms());
        let write = |state: &'static str, why: Option<&str>| {
            let mut p = json!({"name": key, "request": request, "method": "app.research_cancel", "ids": run_id.as_ref().map_or(json!({}), |r| json!({"run_id": r})), "state": state});
            if let Some(w) = why {
                p["why"] = json!(w);
            }
            let m = m.clone();
            async move { m.append(delphi_core::event::EventEnvelope::new(&m.id, crate::app_audit::REQUEST_EVENT, p)).await.map(|_| ()).map_err(|e| e.to_string()) }
        };
        let unrecorded = |e: String| err(code::INTERNAL, format!("nothing was stopped: the cancel's record could not be written: {e}"));
        let Some(run_id) = run_id.clone() else {
            write("refused", Some("`run_id`: a research run's id, and its `mission`")).await.map_err(unrecorded)?;
            return Err(err(code::INVALID_PARAMS, "`app.research_cancel` takes `run_id`, a research run's id, and its `mission`, and nothing else"));
        };
        if let Some(e) = unnamed {
            write("refused", Some(&e.message)).await.map_err(unrecorded)?;
            return Err(e);
        }
        // The key's record, read again now: a revoke or a grant taken away since the server looked applies here.
        if let Err(why) = self.app_holds(key, "request") {
            write("refused", Some(&why)).await.map_err(unrecorded)?;
            return Err(err(code::FORBIDDEN, why));
        }
        // The intent, before anything is stopped. Its `why` says what a `waiting` cancel with no later record of the same request means:
        // an outcome that is not known (the outcome's record failed, or the daemon stopped between the two), never a cancel.
        write("waiting", Some(INTENT_WHY)).await.map_err(unrecorded)?;
        let stopped: Result<(), (i64, String)> = {
            let current = self.research.lock().unwrap();
            // A named mission is the one asked for, whatever the app's is by now; only the app's own can have changed meanwhile.
            let still = named.is_some() || self.app_mission() == mission;
            // The key's record read a last time, under the lock and after the intent: a revoke or a grant taken away since the first
            // look stops nothing.
            let holds = self.app_holds(key, "request");
            match current.as_ref() {
                _ if !still => Err((code::FORBIDDEN, "the app's mission changed; nothing was stopped".to_string())),
                _ if holds.is_err() => Err((code::FORBIDDEN, holds.err().unwrap_or_default())),
                Some(r) if r.run_id == run_id && r.mission.as_deref() != Some(mission.as_str()) => Err((code::FORBIDDEN, "that research run belongs to another mission".to_string())),
                Some(r) if r.run_id == run_id => {
                    if self.research_jobs.cancel(&run_id, crate::research_console::SESSION) {
                        Ok(())
                    } else {
                        Err((code::NOT_FOUND, "that research run is not running".to_string()))
                    }
                }
                _ => Err((code::NOT_FOUND, "no research run is running with that id".to_string())),
            }
        };
        match stopped {
            // The outcome is written once more if the first try fails; a run stopped whose outcome is still not written answers so.
            Ok(()) => match match write("cancelled", None).await {
                Ok(()) => Ok(()),
                Err(_) => write("cancelled", None).await,
            } {
                Ok(()) => Ok(json!({"request": request, "state": "cancelled", "run_id": run_id})),
                Err(e) => Ok(json!({"request": request, "state": "cancelled", "run_id": run_id, "audit": "incomplete", "why": format!("the run was stopped; its outcome could not be recorded: {e}")})),
            },
            Err((c, why)) => match write("refused", Some(&why)).await {
                Ok(()) => Err(err(c, why)),
                Err(e) => Err(err(c, format!("{why} (and its outcome could not be recorded: {e})"))),
            },
        }
    }

    /// The app's mission, changed (`app.mission_open`) under the research lock, then `app_asked`'s: a cancel that checks the mission and
    /// stops a run under the research lock sees one mission throughout (`specs/138b` §18.2 P9 item 2, red-team read of #1165).
    pub(super) fn set_app_mission(&self, mission: Option<String>) {
        let _fence = self.research.lock().unwrap();
        self.app_asked.lock().unwrap().mission = mission;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{events_of, setup};
    use delphi_core::proto::Scope;
    use delphi_core::server::CallContext;
    use std::sync::Arc;

    const KEY: &str = "app-0a1b2c";
    const TOPIC_MARK: &str = "MARK-p9-typed-topic";

    fn hold(f: &crate::testkit::Fx, grants: &[&str]) {
        let k = delphi_core::app_keys::AppKey { name: KEY.into(), public_key: "ab".repeat(32), paired_at: "2026-12-12T00:00:00.000Z".into(), last_used: "2026-12-12T00:00:00.000Z".into(), app_version: "0.7.1".into(), grants: grants.iter().map(|g| g.to_string()).collect(), update_auto: false };
        delphi_core::app_keys::KeyStore::at(&f.engine.ws.home).save(&[k]).unwrap();
    }

    /// A console run held open until `release` is sent, started in `mission`, as `launch_research` records one.
    fn held_run(svc: &EngineService, run_id: &str, mission: Option<&str>) -> tokio::sync::oneshot::Sender<()> {
        let (release, held) = tokio::sync::oneshot::channel::<()>();
        svc.research_jobs.submit(run_id, crate::research_console::SESSION, delphi_core::research::Depth::Quick, move |_| async move {
            let _ = held.await;
            Ok(crate::research_jobs::Finish::Done(json!({})))
        });
        let started_ms = crate::host_rpc::now_ms() - 5_000;
        *svc.research.lock().unwrap() = Some(crate::research_console::Run { question: TOPIC_MARK.into(), run_id: run_id.into(), topic: None, project: false, mission: mission.map(String::from), started_ms });
        release
    }

    async fn state_of(svc: &EngineService, run_id: &str) -> String {
        for _ in 0..200 {
            let s = svc.research_jobs.status(run_id, crate::research_console::SESSION).and_then(|v| v["status"].as_str().map(String::from)).unwrap_or_default();
            if s != "queued" {
                return s;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        "queued".into()
    }

    async fn running(svc: &Arc<EngineService>) -> RpcOutcome {
        svc.extension().call("app.research_running", json!({}), CallContext { scope: Scope::App, client_id: 7 }).await.expect("handled")
    }

    /// `specs/138b` §18.2 P9 item 2 (row 53): `app.research_running` lists the app mission's running run by id, age, state and a fixed
    /// label, never its topic; a run of another mission is not listed; only the app scope reaches it. It writes nothing.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_p9_research_running_lists_ids_ages_states_and_labels_and_no_topic() {
        let f = setup(vec![], 5.0, |_| {});
        let svc = Arc::new(EngineService::new(f.engine.clone(), "m1"));
        svc.adopt(f.m.clone());
        let before = events_of(&f, "app.request").len();
        let release = held_run(&svc, "r-c1a2b-0", Some(&svc.app_mission()));
        let _ = state_of(&svc, "r-c1a2b-0").await;
        let v = running(&svc).await.unwrap();
        let runs = v["runs"].as_array().unwrap();
        assert_eq!(runs.len(), 1, "{v}");
        assert_eq!((runs[0]["run_id"].as_str(), runs[0]["label"].as_str()), (Some("r-c1a2b-0"), Some("Research in the workspace")));
        assert!(matches!(runs[0]["state"].as_str(), Some("queued" | "running")) && runs[0]["age_s"].as_i64().is_some_and(|a| a >= 4), "{v}");
        let keys: Vec<&String> = runs[0].as_object().unwrap().keys().collect();
        assert_eq!(keys, ["age_s", "label", "run_id", "state"], "no other field");
        assert!(!v.to_string().contains(TOPIC_MARK), "no topic: {v}");
        assert_eq!(events_of(&f, "app.request").len(), before, "a read writes nothing");
        for scope in [Scope::Console, Scope::Narrator, Scope::Relay, Scope::Host] {
            let r = svc.extension().call("app.research_running", json!({}), CallContext { scope, client_id: 2 }).await.expect("handled");
            assert_eq!(r.unwrap_err().code, code::FORBIDDEN, "{scope:?}");
        }
        let _ = release.send(());
        // A run of another mission is not this app's.
        let release = held_run(&svc, "r-c1a2b-1", Some("m-elsewhere"));
        assert_eq!(running(&svc).await.unwrap()["runs"], json!([]));
        let _ = release.send(());
    }

    /// `specs/138b` §18.2 P9 item 2 (row 53): `app.research_cancel` stops the exact run named, of the app's mission; refuses another
    /// mission's run, a run that is not running, an id that names no run and any other form; refuses a key without `request` (taken away
    /// or revoked) at the call. Each outcome writes one `app.request` naming `{run_id}`, never the topic.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_p9_research_cancel_stops_the_exact_run_of_the_mission_and_refuses_the_rest() {
        let f = setup(vec![], 5.0, |_| {});
        let svc = Arc::new(EngineService::new(f.engine.clone(), "m1"));
        svc.adopt(f.m.clone());
        hold(&f, &["read", "request"]);
        let ext = svc.extension();
        let cancel = |run: Value| {
            let ext = ext.clone();
            async move { ext.app_request(KEY, "app.research_cancel", run).await.expect("handled") }
        };
        // Its form: `run_id` alone, as the daemon makes one.
        for bad in [json!({}), json!({"run_id": "r-c1a2b-0", "mission_id": "m1"}), json!({"run_id": "../x"}), json!({"run_id": 7}), json!({"run_id": "r-cXYZ-0"}), json!("r-c1a2b-0")] {
            assert_eq!(cancel(bad.clone()).await.unwrap_err().code, code::INVALID_PARAMS, "{bad}");
        }
        // Another mission's run is refused and keeps running.
        let other = held_run(&svc, "r-c1a2b-2", Some("m-elsewhere"));
        assert_eq!(cancel(json!({"run_id": "r-c1a2b-2"})).await.unwrap_err().code, code::FORBIDDEN);
        assert!(matches!(state_of(&svc, "r-c1a2b-2").await.as_str(), "running"));
        let _ = other.send(());
        // The app's own: an id that names no run is refused (no current-run fallback); the exact id stops it.
        let _keep = held_run(&svc, "r-c1a2b-3", Some(&svc.app_mission()));
        assert_eq!(state_of(&svc, "r-c1a2b-3").await, "running");
        assert_eq!(cancel(json!({"run_id": "r-c1a2b-9"})).await.unwrap_err().code, code::NOT_FOUND, "no fallback to the running run");
        assert_eq!(state_of(&svc, "r-c1a2b-3").await, "running");
        let ok = cancel(json!({"run_id": "r-c1a2b-3"})).await.unwrap();
        assert_eq!((ok["state"].as_str(), ok["run_id"].as_str()), (Some("cancelled"), Some("r-c1a2b-3")));
        for _ in 0..200 {
            if state_of(&svc, "r-c1a2b-3").await == "cancelled" {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert_eq!(state_of(&svc, "r-c1a2b-3").await, "cancelled");
        // Finished: refused.
        assert_eq!(cancel(json!({"run_id": "r-c1a2b-3"})).await.unwrap_err().code, code::NOT_FOUND, "a run already ended");
        // Without `request` (taken away), then revoked: refused at the call, before anything is looked up.
        let _again = held_run(&svc, "r-c1a2b-4", Some(&svc.app_mission()));
        hold(&f, &["read"]);
        assert_eq!(cancel(json!({"run_id": "r-c1a2b-4"})).await.unwrap_err().code, code::FORBIDDEN);
        delphi_core::app_keys::KeyStore::at(&f.engine.ws.home).save(&[]).unwrap();
        assert_eq!(cancel(json!({"run_id": "r-c1a2b-4"})).await.unwrap_err().code, code::FORBIDDEN);
        assert_eq!(state_of(&svc, "r-c1a2b-4").await, "running", "a refused cancel stops nothing");
        let records: Vec<_> = events_of(&f, "app.request").into_iter().filter(|e| e.payload["method"] == "app.research_cancel").collect();
        let states: Vec<&str> = records.iter().map(|e| e.payload["state"].as_str().unwrap()).collect();
        // The six malformed calls: one `refused` each, with no `ids` (the input is not copied). Each well-formed call that holds `request`
        // writes its intent (`waiting`) before the stop and then its outcome; the two refused for the grant write one `refused`.
        let mut want = vec!["refused"; 6];
        want.extend(["waiting", "refused", "waiting", "refused", "waiting", "cancelled", "waiting", "refused", "refused", "refused"]);
        assert_eq!(states, want, "the records, in order");
        for (i, e) in records.iter().enumerate() {
            let keys: Vec<&String> = e.payload["ids"].as_object().unwrap().keys().collect();
            assert_eq!(keys.len(), if i < 6 { 0 } else { 1 }, "{e:?}");
            if e.payload["state"] == "waiting" {
                assert_eq!(records[i + 1].payload["request"], e.payload["request"], "the outcome is the same request's");
            }
            assert!(!e.payload.to_string().contains(TOPIC_MARK) && !e.payload.to_string().contains("r-cXYZ") && !e.payload.to_string().contains("../x"));
            assert_eq!(e.mission_id, svc.app_mission(), "recorded under the mission the cancel checked");
        }
    }

    /// `specs/138b` §18.2 P9 item 2 (red-team read of #1165): an app mission that cannot be opened is said before anything is written or
    /// stopped, in its own words; the run keeps going.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_p9_a_cancel_whose_mission_cannot_be_opened_says_so_and_writes_and_stops_nothing() {
        let f = setup(vec![], 5.0, |_| {});
        let svc = Arc::new(EngineService::new(f.engine.clone(), "m1"));
        svc.adopt(f.m.clone());
        hold(&f, &["read", "request"]);
        let release = held_run(&svc, "r-c1a2b-5", Some("m1"));
        let before = events_of(&f, "app.request").len();
        // A mission id that cannot be opened (not of the form), set as the app's.
        svc.app_asked.lock().unwrap().mission = Some("Not A Mission".into());
        let e = svc.extension().app_request(KEY, "app.research_cancel", json!({"run_id": "r-c1a2b-5"})).await.expect("handled").unwrap_err();
        assert_eq!(e.code, code::INTERNAL);
        assert!(e.message.starts_with("the app's mission could not be opened, so nothing was recorded or stopped"), "{}", e.message);
        assert_eq!(events_of(&f, "app.request").len(), before, "nothing written");
        assert_eq!(state_of(&svc, "r-c1a2b-5").await, "running", "nothing stopped");
        let _ = release.send(());
    }

    /// `specs/138b` §18.2 P9 item 2 (red-team read of #1165): the app's mission changes only under the research lock, so while a cancel
    /// holds that lock (from its mission check to its stop) a reopen waits, and the cancel sees one mission throughout.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_p9_a_mission_change_waits_for_the_research_lock_a_cancel_holds() {
        let f = setup(vec![], 5.0, |_| {});
        let svc = Arc::new(EngineService::new(f.engine.clone(), "m1"));
        svc.adopt(f.m.clone());
        let held = svc.research.lock().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let other = svc.clone();
        let reopen = std::thread::spawn(move || {
            tx.send(()).unwrap();
            other.set_app_mission(Some("m-reopened".into()));
        });
        rx.recv().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        assert_eq!(svc.app_asked.lock().unwrap().mission, None, "the reopen waits while the research lock is held");
        drop(held);
        reopen.join().unwrap();
        assert_eq!(svc.app_mission(), "m-reopened");
    }

    /// `specs/138b` §18.2 P9 item 2 (red-team read of 7013e16a): the grant is read a last time under the research lock, after the intent
    /// is written and right before the stop. A revoke that lands between the two stops nothing and is recorded as the same request's
    /// `refused` outcome; the intent reads as not known until then, never as a cancel.
    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn spec_138b_p9_a_grant_taken_between_the_intent_and_the_stop_stops_nothing() {
        let f = setup(vec![], 5.0, |_| {});
        let svc = Arc::new(EngineService::new(f.engine.clone(), "m1"));
        svc.adopt(f.m.clone());
        hold(&f, &["read", "request"]);
        let release = held_run(&svc, "r-c1a2b-6", Some("m1"));
        assert_eq!(state_of(&svc, "r-c1a2b-6").await, "running");
        let cancels = || events_of(&f, "app.request").into_iter().filter(|e| e.payload["method"] == "app.research_cancel").collect::<Vec<_>>();
        // The research lock is held (by a thread of its own, so no lock is held across an await here), so the cancel writes its intent
        // and then waits at the stop.
        let (locked_tx, locked_rx) = std::sync::mpsc::channel::<()>();
        let (go_tx, go_rx) = std::sync::mpsc::channel::<()>();
        let holder = svc.clone();
        let held = std::thread::spawn(move || {
            let _guard = holder.research.lock().unwrap();
            locked_tx.send(()).unwrap();
            let _ = go_rx.recv();
        });
        locked_rx.recv().unwrap();
        let ext = svc.extension();
        let call = tokio::spawn(async move { ext.app_request(KEY, "app.research_cancel", json!({"run_id": "r-c1a2b-6"})).await.expect("handled") });
        for _ in 0..500 {
            if !cancels().is_empty() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        let intent = cancels();
        assert_eq!(intent.len(), 1, "the intent is written before the stop");
        assert_eq!((intent[0].payload["state"].as_str(), intent[0].payload["why"].as_str()), (Some("waiting"), Some(INTENT_WHY)));
        // `request` is taken away while the cancel waits at the stop.
        hold(&f, &["read"]);
        go_tx.send(()).unwrap();
        held.join().unwrap();
        let e = call.await.unwrap().unwrap_err();
        assert_eq!(e.code, code::FORBIDDEN, "{}", e.message);
        assert_eq!(state_of(&svc, "r-c1a2b-6").await, "running", "nothing stopped");
        let records = cancels();
        assert_eq!(records.iter().map(|r| r.payload["state"].as_str().unwrap()).collect::<Vec<_>>(), ["waiting", "refused"]);
        assert_eq!(records[1].payload["request"], records[0].payload["request"], "the refusal is the same request's outcome");
        let _ = release.send(());
    }

    /// `specs/138b` §21.2 item 1, AC-A10-2: a research request runs in the mission it names, whichever the daemon has open, in both of
    /// its forms; the running list and a cancel answer for the mission named; a mission that does not exist is refused with nothing
    /// started, and the record names the mission.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_a10_2_research_drawn_before_another_pick_runs_in_the_mission_it_names() {
        let f = setup(vec![], 5.0, |_| {});
        let svc = Arc::new(EngineService::new(f.engine.clone(), "m1"));
        svc.adopt(f.m.clone());
        hold(&f, &["read", "request"]);
        for id in ["m-drawn", "m-other"] {
            std::fs::create_dir_all(delphi_core::sessions::dir(&f.engine.ws.dir, id).join("events")).unwrap();
        }
        svc.set_app_mission(Some("m-other".into()));
        let ext = svc.extension();
        let ask = |p: Value| {
            let ext = ext.clone();
            async move { ext.app_request(KEY, "app.research_ask", p).await.expect("handled") }
        };
        for (bad, code) in [("m-nowhere", code::NOT_FOUND), ("host-abcdef01", code::NOT_FOUND), ("../x", code::INVALID_PARAMS)] {
            assert_eq!(ask(json!({"topic": "why do tides lag", "mission": bad})).await.unwrap_err().code, code, "{bad}");
        }
        assert!(svc.research.lock().unwrap().is_none(), "nothing started");
        assert!(!delphi_core::sessions::dir(&f.engine.ws.dir, "m-nowhere").exists());
        for p in [json!({"topic": "why do tides lag", "mission": "m-drawn"}), json!({"question": "is it the moon", "mission": "m-drawn"})] {
            ask(p.clone()).await.unwrap_or_else(|e| panic!("{p}: {}", e.message));
            let run = svc.research.lock().unwrap().clone().unwrap();
            assert_eq!(run.mission.as_deref(), Some("m-drawn"), "{p}");
            // One run at a time: the next is asked once this one ended.
            for _ in 0..3000 {
                if !svc.console_run_going() {
                    break;
                }
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
        }
        assert!(events_of(&f, "app.request").iter().any(|e| e.payload["method"] == "app.research_ask" && e.payload["ids"]["mission_id"] == "m-drawn"));

        // The running list and the cancel, for the mission named.
        let _keep = held_run(&svc, "r-c1a2b-7", Some("m-drawn"));
        assert_eq!(state_of(&svc, "r-c1a2b-7").await, "running");
        let listed = |m: &'static str| svc.extension().call("app.research_running", json!({"mission_id": m}), CallContext { scope: Scope::App, client_id: 7 });
        assert_eq!(listed("m-drawn").await.unwrap().unwrap()["runs"][0]["run_id"], "r-c1a2b-7");
        assert_eq!(listed("m-other").await.unwrap().unwrap()["runs"], json!([]));
        let cancel = |m: &'static str| ext.app_request(KEY, "app.research_cancel", json!({"run_id": "r-c1a2b-7", "mission": m}));
        assert_eq!(cancel("m-other").await.unwrap().unwrap_err().code, code::FORBIDDEN);
        assert_eq!(cancel("m-nowhere").await.unwrap().unwrap_err().code, code::NOT_FOUND);
        let app = svc.mission(Some("m-other")).await.unwrap().replay().unwrap();
        let refused = app.iter().filter(|e| e.kind == "app.request" && e.payload["method"] == "app.research_cancel" && e.payload["state"] == "refused");
        assert_eq!(refused.count(), 2, "each refused cancel is recorded, that of an unknown mission in the app's own");
        assert_eq!(state_of(&svc, "r-c1a2b-7").await, "running", "a refused cancel stops nothing");
        assert_eq!(cancel("m-drawn").await.unwrap().unwrap()["state"], "cancelled");
    }
}
