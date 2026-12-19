//! `specs/058` §24.15 item 4 (erratum 058-A12-E4), slice E4-S2 part 2a: the trusted planner's input record and final-taint
//! admission, end to end through the engine with a scripted model. The trusted planner is the orchestrator's attended chat turn.

use crate::engine::Status;
use crate::model::Step;
use crate::planner_inputs::{admit, classify, Admission, Class};
use crate::testkit::{events_of, setup, Fx};
use delphi_core::provenance::Tier;
use serde_json::{json, Value};

/// A file the test workspace holds at `L0` (vendored code).
const VENDOR: &str = "@project/app/vendor/x.js";
const REPORT: &str = "CHILD-REPORT-OSPREY-7";

/// These tests run one at a time: an attended turn takes one of the process's few retrieval permits.
async fn one_at_a_time() -> tokio::sync::MutexGuard<'static, ()> {
    static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    ONE.lock().await
}

fn bodies(f: &Fx) -> Vec<String> {
    f.model.requests().iter().map(|r| r.body.to_string()).collect()
}

/// The planner's recorded inputs for the mission, across every `planner.inputs` event.
fn recorded(f: &Fx) -> Vec<Value> {
    events_of(f, crate::planner_inputs::EVENT).iter().flat_map(|e| e.payload["inputs"].as_array().cloned().unwrap_or_default()).collect()
}

async fn attended(f: &Fx, prompt: &str) -> crate::engine::TaskOutcome {
    f.engine.run_task_attended(&f.m, f.m.next_task_id(), "orchestrator", prompt).await.unwrap()
}

#[test]
fn classify_places_every_input_by_label_and_tier_never_by_text() {
    // specs/058 AC-E4-2: the class comes from Delphi's label and tier; below the threshold or unplaceable is outside the closed list.
    assert_eq!(classify("@runtime/tool-inventory", "L3"), Class::DelphiText);
    assert_eq!(classify("@runtime/decision-answers", "L5"), Class::OperatorWords);
    assert_eq!(classify("@runtime/org-context", "L5"), Class::RatifiedItem);
    assert_eq!(classify("@runtime/retrieved", "L3"), Class::Knowledge);
    assert_eq!(classify("@runtime/retrieved", "L2"), Class::BelowThreshold);
    assert_eq!(classify("knowledge/x.md", "L0"), Class::BelowThreshold);
    assert_eq!(classify("findings/f.md", "pointer"), Class::Pointer);
    assert_eq!(classify("@library/claim/abc", "L3"), Class::Pointer);
    assert_eq!(classify("x", "unavailable"), Class::DelphiText);
    assert_eq!(classify("x", "trusted"), Class::Unclassified);
    assert!(!Class::BelowThreshold.closed() && !Class::Unclassified.closed() && Class::ChildResult.closed());
}

#[test]
fn admission_follows_the_final_tier_and_a_missing_record_is_the_lowest() {
    // specs/058 AC-E4-3: admitted by the final computed taint; a missing or unreadable record counts as the lowest tier.
    assert_eq!(admit("scout", Tier::L3, true), Admission::Planner(Tier::L3));
    assert_eq!(admit("scout", Tier::L5, true), Admission::Planner(Tier::L5));
    assert!(matches!(admit("scout", Tier::L2, true), Admission::Display { tier: Tier::L2, .. }));
    assert!(matches!(admit("scout", Tier::L5, false), Admission::Display { tier: Tier::L0, .. }));
    let Admission::Display { line, .. } = admit("scout", Tier::L0, true) else { panic!() };
    assert!(line.contains("`scout`") && line.contains("not shown to you"), "{line}");
}

#[test]
fn a_resumed_child_whose_start_carried_no_ceiling_has_no_recorded_ceiling() {
    // specs/058 AC-E4-3: a span whose start event recorded no ceiling is marked, so admission treats it as the lowest tier.
    let ev = |seq: u64, kind: &str, span: &str, p: Value| {
        let mut e = delphi_core::event::EventEnvelope::new("m1", kind, p);
        e.seq = seq;
        e.span_id = Some(span.into());
        e.task_id = Some("t1".into());
        e
    };
    let with = crate::recovery::rebuild(&[ev(1, "dag.node.added", "sp1", json!({"node_id": "sp1", "role": "scout", "depth": 1, "parent": "sp0", "ceiling": "L5"}))]);
    assert!(with.spans["sp1"].ceiling_recorded);
    let without = crate::recovery::rebuild(&[ev(1, "dag.node.added", "sp1", json!({"node_id": "sp1", "role": "scout", "depth": 1, "parent": "sp0"}))]);
    assert!(!without.spans["sp1"].ceiling_recorded);
}

/// specs/058 AC-E4-2: an attended turn records its inputs by class and tier, all on the closed list, and never their text.
#[tokio::test(flavor = "multi_thread")]
async fn planner_input_record_holds_only_the_closed_classes() {
    let _one = one_at_a_time().await;
    let f = setup(vec![Step::text("Noted.")], 5.0, |_| {});
    let prompt = "plan the osprey survey for next week";
    let out = attended(&f, prompt).await;
    assert_eq!(out.status, Status::Done);
    let ev = events_of(&f, crate::planner_inputs::EVENT);
    assert_eq!(ev.len(), 1, "one record at the turn's start");
    assert_eq!(ev[0].payload["at"], "turn_start");
    assert_eq!(ev[0].payload["outside_closed_list"], 0, "{}", ev[0].payload);
    let inputs = recorded(&f);
    assert_eq!(inputs[0]["class"], "operator_words");
    assert!(inputs.iter().all(|i| i["closed"] == true), "{inputs:?}");
    assert!(!ev[0].payload.to_string().contains("osprey survey"), "the record holds no text");
}

/// specs/058 AC-E4-2 (2a records, does not withhold): a path the operator typed to an `L0` file is given to the turn as on `main`,
/// and the record counts it outside the closed list. Withholding it waits for the coordinator's ruling (tracker, "Open in 2a").
#[tokio::test(flavor = "multi_thread")]
async fn an_input_outside_the_closed_classes_is_recorded_as_outside() {
    let _one = one_at_a_time().await;
    let f = setup(vec![Step::text("Read it.")], 5.0, |_| {});
    attended(&f, &format!("summarize {VENDOR}")).await;
    let ev = events_of(&f, crate::planner_inputs::EVENT);
    assert_eq!(ev[0].payload["outside_closed_list"], 1, "{}", ev[0].payload);
    let below: Vec<&Value> = ev[0].payload["inputs"].as_array().unwrap().iter().filter(|i| i["class"] == "below_threshold").collect();
    assert_eq!(below.len(), 1);
    assert_eq!(below[0]["tier"], "L0");
}

/// specs/058 AC-E4-3: a child launched at the planner's tier that reads an `L0` file during its run reports to the operator's
/// display; the planner gets Delphi's line, never the report, and is not tainted by it. The task's output carries the `L0` tier.
#[tokio::test(flavor = "multi_thread")]
async fn a_child_launched_high_that_reads_below_threshold_reports_to_the_display() {
    let _one = one_at_a_time().await;
    let f = setup(
        vec![
            Step::tool("d1", "dispatch_agent", json!({"role": "architect", "objective": "Summarize the vendored file"})),
            Step::tool("r1", "read_file", json!({"path": VENDOR})),
            Step::text(REPORT),
            Step::text("I sent the architect."),
        ],
        5.0,
        |_| {},
    );
    let out = attended(&f, "have the architect summarize the vendored file").await;
    assert_eq!(out.status, Status::Done, "{}", out.text);
    let b = bodies(&f);
    assert_eq!(b.len(), 4, "planner, child, child, planner");
    assert!(!b[3].contains(REPORT) && b[3].contains("reported to the operator directly"), "the planner gets Delphi's line only: {}", b[3]);
    assert!(out.text.starts_with("I sent the architect.") && out.text.contains(REPORT) && out.text.contains("untrusted, L0"), "the operator reads it: {}", out.text);
    let adm = events_of(&f, crate::planner_inputs::ADMISSION).pop().unwrap();
    assert_eq!((adm.payload["admitted"].as_bool(), adm.payload["final_tier"].as_str()), (Some(false), Some("L0")));
    let child = events_of(&f, "dag.node.added").into_iter().find(|e| e.payload["role"] == "architect").unwrap();
    assert_ne!(child.payload["ceiling"], "L0", "launched at the planner's tier, tainted only by its own read");
    let parent = events_of(&f, "dag.node.added").into_iter().find(|e| e.payload["depth"] == 0).unwrap().payload["node_id"].as_str().unwrap().to_string();
    assert!(!events_of(&f, "span.taint").iter().any(|e| e.span_id.as_deref() == Some(parent.as_str())), "the planner is not tainted by text it never saw");
    assert_eq!(events_of(&f, "task.output").pop().unwrap().payload["tier"], "L0", "the output holds the L0 report");
    assert!(recorded(&f).iter().all(|i| i["class"] != "child_result"), "nothing was admitted");
}

/// specs/058 AC-E4-3: a child that ends at or above the threshold reaches the planner as text, recorded as a `child_result`.
#[tokio::test(flavor = "multi_thread")]
async fn a_child_at_or_above_threshold_reaches_the_planner_tagged() {
    let _one = one_at_a_time().await;
    let f = setup(vec![Step::tool("d1", "dispatch_agent", json!({"role": "architect", "objective": "Draft a plan"})), Step::text(REPORT), Step::text("Plan drafted.")], 5.0, |_| {});
    let out = attended(&f, "have the architect draft a plan").await;
    assert_eq!(out.status, Status::Done, "{}", out.text);
    assert!(bodies(&f)[2].contains(REPORT), "the planner reads the report");
    let adm = events_of(&f, crate::planner_inputs::ADMISSION).pop().unwrap();
    assert_eq!(adm.payload["admitted"], true);
    let child = recorded(&f).into_iter().find(|i| i["class"] == "child_result").expect("recorded");
    assert_eq!(child["label"], "child:architect");
    assert!(Tier::parse(child["tier"].as_str().unwrap()).unwrap() >= crate::session::ACTING_THRESHOLD);
}

/// specs/058 §24.15 item 4, as decided 2026-12-19 (the orchestrator's chat only): a parent that is not the attended chat turn keeps
/// `main`'s rule and inherits the child's taint with its report.
#[tokio::test(flavor = "multi_thread")]
async fn a_parent_that_is_not_the_chat_turn_keeps_mains_rule() {
    let f = setup(
        vec![Step::tool("d1", "dispatch_agent", json!({"role": "architect", "objective": "Summarize it"})), Step::tool("r1", "read_file", json!({"path": VENDOR})), Step::text(REPORT), Step::text("done")],
        5.0,
        |_| {},
    );
    f.engine.run_task(&f.m, "orchestrator", "summarize the vendored file via the architect").await.unwrap();
    assert!(bodies(&f)[3].contains(REPORT), "an unattended parent reads the report, as on main");
    assert!(events_of(&f, crate::planner_inputs::ADMISSION).is_empty());
    assert!(events_of(&f, crate::planner_inputs::EVENT).is_empty());
}
