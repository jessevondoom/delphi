//! The parity gate's tool table (`specs/058` §24.15 item 20(a), slice E4-S2 part 2a, AC-E4-16), kept by erratum E6 (§24.19.2 item 5)
//! as a regression against `main` with no new narrowing.
//!
//! Every tool the orchestrator's attended chat turn holds on `main` (pinned below, which already carries E2) and after E6 on this
//! branch, in the test workspace's configuration (no connectors, no worktree, no grant). A difference between the two columns must
//! carry a trace to §24.13 rule 1 or to a numbered narrowing of item 20; `planner_parity_tests` fails on an untraced difference and
//! on any drift between the live turn and the `branch` column, and on any drift between the `main` column and the tool set recorded on
//! `main` (`planner_workflows_main.json`). Neither 2a nor E6-S1 changes a tool; E6-S1 changes what two of them do below the
//! acting threshold, traced in their rows.

/// The `main` revision the `main` column was read at.
pub const MAIN_REVISION: &str = "1e23800a9";

/// One tool of the attended chat turn.
#[derive(Debug, Clone, Copy)]
pub struct Row {
    pub tool: &'static str,
    /// Held on `main`.
    pub main: bool,
    /// Held after E2, E4 and E6 on this branch.
    pub branch: bool,
    /// Why the columns differ (§24.13 rule 1 or item 20's narrowing number), or a note; empty when nothing differs.
    pub trace: &'static str,
}

/// The table, in the order the turn offers the tools.
pub const ROWS: &[Row] = &[
    Row { tool: "read_file", main: true, branch: true, trace: "" },
    Row { tool: "read_doc", main: true, branch: true, trace: "" },
    Row { tool: "list_dir", main: true, branch: true, trace: "" },
    Row { tool: "search", main: true, branch: true, trace: "" },
    Row { tool: "check", main: true, branch: true, trace: "" },
    Row { tool: "write_file", main: true, branch: true, trace: "" },
    Row { tool: "name_thread", main: true, branch: true, trace: "" },
    Row { tool: "raise_decision", main: true, branch: true, trace: "" },
    Row { tool: "record_change", main: true, branch: true, trace: "" },
    Row { tool: "note", main: true, branch: true, trace: "" },
    Row { tool: "suggest_rule", main: true, branch: true, trace: "" },
    Row { tool: "kb_search", main: true, branch: true, trace: "" },
    Row { tool: "recall_memory", main: true, branch: true, trace: "" },
    Row { tool: "xenia_search", main: true, branch: true, trace: "" },
    Row { tool: "xenia_help", main: true, branch: true, trace: "" },
    Row { tool: "external_available", main: true, branch: true, trace: "" },
    Row { tool: "request_research", main: true, branch: true, trace: "" },
    Row { tool: "inspect_system", main: true, branch: true, trace: "" },
    Row { tool: "propose_admin_action", main: true, branch: true, trace: "" },
    Row { tool: "request_test_authorization", main: true, branch: true, trace: "" },
    Row { tool: "write_archive", main: true, branch: true, trace: "" },
    Row { tool: "write_html", main: true, branch: true, trace: "" },
    Row { tool: "write_chart", main: true, branch: true, trace: "" },
    Row { tool: "write_report", main: true, branch: true, trace: "" },
    Row { tool: "write_deck", main: true, branch: true, trace: "" },
    Row { tool: "write_sheet", main: true, branch: true, trace: "" },
    Row { tool: "write_diagram", main: true, branch: true, trace: "" },
    Row { tool: "record_finding", main: true, branch: true, trace: "" },
    Row { tool: "flag_wrong", main: true, branch: true, trace: "" },
    Row { tool: "ratify_fact", main: true, branch: true, trace: "" },
    Row { tool: "validate_claims", main: true, branch: true, trace: "" },
    Row { tool: "dispatch_agent", main: true, branch: true, trace: "held; after a child's result the turn's ceiling drops and the next dispatch starts there (§24.19 rules 2 and 5)" },
    Row { tool: "timer", main: true, branch: true, trace: "held; set and cancel refused below the acting threshold (§24.19 rule 4(a))" },
    Row { tool: "change_setting", main: true, branch: true, trace: "held; below the acting threshold a widening, mixed or unclassifiable change is refused whole (§24.19 rule 4(b))" },
    Row { tool: "read_untrusted", main: true, branch: true, trace: "added by E2 (§24.13 rule 1, A12-S5); held on main and here" },
];

/// The rows whose columns differ and that carry no trace.
pub fn untraced() -> Vec<&'static str> {
    ROWS.iter().filter(|r| r.main != r.branch && r.trace.is_empty()).map(|r| r.tool).collect()
}

/// The table as Markdown, for the pull request.
pub fn markdown() -> String {
    let mut out = format!("| Tool | main (`{MAIN_REVISION}`) | after E2, E4 and E6 | Trace |\n| :-- | :-- | :-- | :-- |\n");
    for r in ROWS {
        let yes = |b: bool| if b { "yes" } else { "no" };
        out.push_str(&format!("| `{}` | {} | {} | {} |\n", r.tool, yes(r.main), yes(r.branch), if r.trace.is_empty() { "same" } else { r.trace }));
    }
    out
}
