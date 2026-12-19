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
