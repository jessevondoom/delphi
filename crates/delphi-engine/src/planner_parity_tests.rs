//! The parity gate's tool table against the live attended chat turn (`specs/058` §24.15 item 20(a), AC-E4-16).

use crate::model::Step;
use crate::planner_parity::{markdown, untraced, ROWS};
use crate::testkit::setup;

/// specs/058 AC-E4-16 (tools): the live turn's tool set equals the table's `branch` column, in order, and every difference from
/// `main` is traced.
#[tokio::test(flavor = "multi_thread")]
async fn planner_tool_table_matches_the_live_turn_and_every_difference_is_traced() {
    let f = setup(vec![Step::text("ok")], 5.0, |_| {});
    f.engine.run_task_attended(&f.m, f.m.next_task_id(), "orchestrator", "hello").await.unwrap();
    let live: Vec<String> = f.model.requests()[0].body["tools"].as_array().map(|t| t.iter().filter_map(|d| d["name"].as_str().map(String::from)).collect()).unwrap_or_default();
    let table: Vec<&str> = ROWS.iter().filter(|r| r.branch).map(|r| r.tool).collect();
    assert_eq!(live, table, "the live attended turn drifted from planner_parity::ROWS");
    assert!(untraced().is_empty(), "untraced differences: {:?}", untraced());
    assert!(markdown().lines().count() == ROWS.len() + 2);
}

/// specs/058 AC-E4-16 (tools): the table's `main` column equals the tool set recorded on `main` at the pinned revision (the workflow
/// fixture, written by `planner_workflows_tests` in record mode), in order.
#[test]
fn the_main_column_is_the_tool_set_recorded_on_main() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!("planner_workflows_main.json")).unwrap();
    let recorded: Vec<&str> = fixture["tools"].as_array().expect("the fixture records main's tools").iter().filter_map(|t| t.as_str()).collect();
    let main: Vec<&str> = ROWS.iter().filter(|r| r.main).map(|r| r.tool).collect();
    assert_eq!(main, recorded, "the main column drifted from the recorded main tool set");
    assert!(fixture["revision"].as_str().is_some_and(|r| r.starts_with(crate::planner_parity::MAIN_REVISION) || crate::planner_parity::MAIN_REVISION.starts_with(r)), "recorded at the pinned revision");
}
