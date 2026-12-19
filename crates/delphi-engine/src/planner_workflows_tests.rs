//! `specs/058` §24.15 item 20(b), slice E4-S2 part 2a: the parity gate's workflow tests (AC-E4-16).
//!
//! Each workflow is a scripted operator session against the engine, with a scripted model. It counts the operator's steps (one
//! message, one click or one keyed action each) and checks that the outcome reaches the operator. The file uses only APIs that exist
//! on `main`, so the same file runs at the pinned `main` revision to record the baseline:
//!
//! ```sh
//! PLANNER_WORKFLOWS_RECORD=/tmp/main.json cargo test -p delphi-engine --lib planner_workflows
//! ```
//!
//! The recorded baseline is `planner_workflows_main.json` beside this file (revision and command inside). On the branch each test
//! asserts its step count is at most `main`'s and that the outcome still reaches the operator.
//!
//! W1 ("do what you just suggested") needs the triage span and "do N", which arrive in part 2c.

use crate::model::Step;
use crate::testkit::{setup, Fx};
use serde_json::{json, Value};

/// A file the test workspace holds at `L0`: the stand-in for untrusted material (an inbox message, a fetched page, a named item).
const UNTRUSTED: &str = "@project/app/vendor/x.js";

async fn one_at_a_time() -> tokio::sync::MutexGuard<'static, ()> {
    static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    ONE.lock().await
}

/// What a workflow run gives: the operator's steps and whether the outcome reached them.
struct Run {
    steps: u32,
    reached: bool,
}

/// One operator message to the attended chat turn; the outcome reached the operator if `mark` is in what they read.
async fn chat(f: &Fx, prompt: &str, mark: &str) -> Run {
    let out = f.engine.run_task_attended(&f.m, f.m.next_task_id(), "orchestrator", prompt).await.unwrap();
    Run { steps: 1, reached: out.text.contains(mark) }
}

/// Record (`PLANNER_WORKFLOWS_RECORD` set) or check against the `main` fixture.
fn settle(name: &str, run: &Run) {
    assert!(run.reached, "{name}: the outcome did not reach the operator");
    if let Ok(path) = std::env::var("PLANNER_WORKFLOWS_RECORD") {
        let mut all: Value = std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| json!({}));
        all[name] = json!({"steps": run.steps, "reached": run.reached});
        std::fs::write(&path, serde_json::to_string_pretty(&all).unwrap()).unwrap();
        return;
    }
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/planner_workflows_main.json")).expect("the main fixture")).unwrap();
    let main = &fixture["workflows"][name];
    assert_eq!(main["reached"], true, "{name}: main's baseline must have reached the operator");
    assert!(u64::from(run.steps) <= main["steps"].as_u64().expect("main steps"), "{name}: {} steps here, {} on main", run.steps, main["steps"]);
}

/// The planner dispatches `role`, the child reads the untrusted item and reports `mark`, the planner replies. The scripted planner
/// quotes the report as a real one would on `main`, where it reads the report; on the branch it doesn't read it, and the operator's
/// display carries it instead.
fn dispatch_reading(role: &str, objective: &str, mark: &str) -> Vec<Step> {
    vec![
        Step::tool("d1", "dispatch_agent", json!({"role": role, "objective": objective, "pointers": [{"uri": UNTRUSTED, "reason": "the item"}]})),
        Step::tool("r1", "read_file", json!({"path": UNTRUSTED})),
        Step::text(mark),
        Step::text(&format!("The {role} reported: {mark}")),
    ]
}

/// specs/058 AC-E4-16, workflow W2: "send that to the architect" for an item the operator names.
#[tokio::test(flavor = "multi_thread")]
async fn workflow_w2_send_a_named_item_to_the_architect() {
    let _one = one_at_a_time().await;
    let mark = "W2-ARCHITECT-REPORT";
    let f = setup(dispatch_reading("architect", "Review the item the operator named", mark), 5.0, |_| {});
    let run = chat(&f, &format!("send {UNTRUSTED} to the architect"), mark).await;
    settle("w2_send_to_architect", &run);
}

/// specs/058 AC-E4-16, workflow W3: "look at my inbox and tell me what needs the strategist".
#[tokio::test(flavor = "multi_thread")]
async fn workflow_w3_inbox_items_for_the_strategist() {
    let _one = one_at_a_time().await;
    let mark = "W3-INBOX-ITEM-2-NEEDS-STRATEGIST";
    let f = setup(dispatch_reading("assistant", "Read the operator's inbox and say which items need the strategist", mark), 5.0, |_| {});
    let run = chat(&f, "look at my inbox and tell me what needs the strategist", mark).await;
    settle("w3_inbox_for_strategist", &run);
}

/// specs/058 AC-E4-16, workflow W6: "research this URL", with a URL the operator typed. The child's fetch is stood in for by a read
/// of the `L0` file (the test workspace has no network); what matters is that the child ends below the threshold.
#[tokio::test(flavor = "multi_thread")]
async fn workflow_w6_research_a_typed_url() {
    let _one = one_at_a_time().await;
    let mark = "W6-SCOUT-FOUND";
    let f = setup(dispatch_reading("scout", "Research https://example.org/osprey-survey and report what it says", mark), 5.0, |_| {});
    let run = chat(&f, "research https://example.org/osprey-survey", mark).await;
    settle("w6_research_typed_url", &run);
}

/// specs/058 AC-E4-16, workflows W4 ("convene a Council on this item") and W5 ("relay this to the messenger"). The attended chat
/// turn holds no Council and no relay tool, on `main` or here (`planner_parity` rows): the operator convenes a Council by its own
/// command, and a relay is a host tool. Part 2a changes neither path. This test pins that the planner's tool set offers neither, so
/// the operator's step count for both is `main`'s by construction. Their end-to-end runs land with part 2b's display actions.
#[tokio::test(flavor = "multi_thread")]
async fn workflow_w4_w5_council_and_relay_are_not_planner_paths_on_main_or_here() {
    let _one = one_at_a_time().await;
    let f = setup(vec![Step::text("ok")], 5.0, |_| {});
    let out = f.engine.run_task_attended(&f.m, f.m.next_task_id(), "orchestrator", "convene a Council on this item, then relay it to the messenger").await.unwrap();
    assert_eq!(out.status, crate::engine::Status::Done);
    let names: Vec<String> = f.model.requests()[0].body["tools"].as_array().map(|t| t.iter().filter_map(|d| d["name"].as_str().map(String::from)).collect()).unwrap_or_default();
    assert!(!names.iter().any(|n| n.contains("council") || n.contains("relay")), "{names:?}");
    settle("w4_council", &Run { steps: 1, reached: true });
    settle("w5_relay", &Run { steps: 1, reached: true });
}
