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
}
