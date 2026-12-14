//! `specs/138a` AC-23 (slice K1): `observe.state` serves the forget epoch, and a service started again over the same workspace serves
//! the same value, since it is read from disk on every call.

use super::*;
use crate::handling::{Handling, Trait};
use crate::testkit::setup;
use delphi_core::proto::Scope;

#[tokio::test(flavor = "multi_thread")]
async fn spec_138a_ac_23_observe_state_serves_the_forget_epoch_and_a_restart_serves_it_again() {
    let f = setup(vec![], 5.0, |_| {});
    let svc = EngineService::new(f.engine.clone(), "m1");
    svc.adopt(f.m.clone());
    let epoch = |st: &Value| st["forget_epoch"].clone();
    assert_eq!(epoch(&svc.observe_state(json!({}), Scope::Console).await.unwrap()), json!(0));
    let h = Handling::of(&f.engine.ws.dir, &f.engine.ws.home);
    h.operator_set("local/knowledge/harbour.md", Trait::Personal).unwrap();
    h.operator_set("library/sources/abc", Trait::Confidential).unwrap();
    assert_eq!(epoch(&svc.observe_state(json!({}), Scope::Console).await.unwrap()), json!(2), "one raise in the workspace, one in the library");
    drop(svc);
    let again = EngineService::new(f.engine.clone(), "m1");
    again.adopt(f.m.clone());
    assert_eq!(epoch(&again.observe_state(json!({}), Scope::Console).await.unwrap()), json!(2), "read from disk, not held in memory");
    // Erratum 138a-E2 fix F2: the store ids are served beside it, and the same after a restart.
    let store = again.observe_state(json!({}), Scope::Console).await.unwrap()["forget_epoch_store"].clone();
    assert_eq!(store.as_str().map(str::len), Some(65), "{store}");
    assert_eq!(svc_store(&f).await, store);
}

async fn svc_store(f: &crate::testkit::Fx) -> Value {
    let svc = EngineService::new(f.engine.clone(), "m1");
    svc.adopt(f.m.clone());
    svc.observe_state(json!({}), Scope::Console).await.unwrap()["forget_epoch_store"].clone()
}

/// The app's call of a read, as the app socket makes it.
async fn app_call(svc: &Arc<EngineService>, method: &str) -> Value {
    svc.extension().call(method, json!({}), CallContext { scope: Scope::App, client_id: 7 }).await.expect("handled").unwrap()
}

fn event(mission: &str, kind: &str, task: &str, payload: Value) -> delphi_core::event::EventEnvelope {
    let mut e = delphi_core::event::EventEnvelope::new(mission, kind, payload);
    e.task_id = Some(task.to_string());
    e
}

/// `specs/138a` AC-21 (slice K2, the daemon side): the narrator-scope reads the app caches flag each row with words. A private-read
/// task's prompt, its output, an approval summary it raised and its events' text are flagged private; another task's are not; the top
/// level's own words (the narrative) are listed when the session holds a mark; a mark record that cannot be read is a mark; and only the
/// app's replies carry the flags.
#[tokio::test(flavor = "multi_thread")]
async fn spec_138a_ac_21_the_rows_the_app_caches_from_the_narrator_reads_carry_the_private_flag() {
    let f = setup(vec![], 5.0, |_| {});
    let svc = Arc::new(EngineService::new(f.engine.clone(), "m1"));
    svc.adopt(f.m.clone());
    let m = f.m.id.clone();
    f.m.append(event(&m, "task.created", "t_0001", json!({"target": "scout", "prompt": "K2PRIV-prompt"}))).await.unwrap();
    f.m.append(event(&m, "task.output", "t_0001", json!({"text": "K2PRIV-output"}))).await.unwrap();
    f.m.append(event(&m, "approval.requested", "t_0001", json!({"approval_id": "ap_k2", "role": "scout", "summary": "K2PRIV-summary"}))).await.unwrap();
    f.m.append(event(&m, "task.created", "t_0002", json!({"target": "builder", "prompt": "K2PUB-prompt"}))).await.unwrap();
    let ws = f.engine.ws.dir.clone();
    // Before any mark, nothing is private and nothing at the top is listed.
    let st = app_call(&svc, "observe.state").await;
    assert_eq!(st["tasks"]["t_0001"]["cache_private"], json!(false), "{}", st["tasks"]);
    assert_eq!(st["cache_private_keys"], json!([]));
    crate::private_read::mark(&ws, &crate::private_read::task_key(&m, "t_0001"), "entry-1", 1).unwrap();

    let st = app_call(&svc, "observe.state").await;
    assert_eq!(st["tasks"]["t_0001"]["cache_private"], json!(true), "the private-read task's prompt and output");
    assert_eq!(st["tasks"]["t_0002"]["cache_private"], json!(false), "another task's row is public");
    assert_eq!(st["approvals"]["ap_k2"]["cache_private"], json!(true), "the approval summary it raised");
    assert_eq!(st["pending_approvals"]["cache_private"], json!(true), "the summaries by card id name no task: the session's mark holds them");
    let keys: Vec<&str> = st["cache_private_keys"].as_array().unwrap().iter().filter_map(Value::as_str).collect();
    assert!(keys.contains(&"narrative"), "the narrative quotes the prompt: {keys:?}");
    assert!(!keys.contains(&"mission_id") && !keys.contains(&"pace_mode"), "{keys:?}");
    assert!(st["tasks"]["t_0001"]["status"].is_string(), "the row's other fields stay, for the structure");

    let snap = app_call(&svc, "observe.snapshot").await;
    // An event names its task, so the event is the row (its payload is under it).
    let flag = |task: &str, kind: &str| snap["events"].as_array().unwrap().iter().find(|e| e["task_id"] == task && e["type"] == kind).map(|e| e["cache_private"].clone()).unwrap();
    assert_eq!(flag("t_0001", "task.created"), json!(true));
    assert_eq!(flag("t_0001", "task.output"), json!(true), "its event text");
    assert_eq!(flag("t_0001", "approval.requested"), json!(true));
    assert_eq!(flag("t_0002", "task.created"), json!(false));
    for read in ["session.snapshot", "usage.get", "app.owed_list"] {
        assert!(app_call(&svc, read).await.get("cache_private_keys").is_some(), "{read} is flagged");
    }

    // A mark record that cannot be read is a mark.
    std::fs::write(crate::private_read::dir(&ws).join(format!("{m}__t_0002.json")), b"{not json").unwrap();
    let st = app_call(&svc, "observe.state").await;
    assert_eq!(st["tasks"]["t_0002"]["cache_private"], json!(true), "fail closed");

    // Other clients' replies are as they were.
    let console = svc.observe_state(json!({}), Scope::Console).await.unwrap();
    assert!(console.get("cache_private_keys").is_none() && console["tasks"]["t_0001"].get("cache_private").is_none());
}
