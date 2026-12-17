//! The E3-S1 parity table (`specs/058` §24.16 item 6, which replaces E3-1 item 3(a)).
//!
//! A grant is waived from the launch card only when it is an **exact entry** here: the grant's identity, the roles it applies to, the
//! carriers and launch modes, the tier it applies at, the handler that enforces the existing call policy, and what a call does under
//! that policy (allowed, carded in a colour, or refused). A category, a prefix, a registry entry or a carrier's default is never a row.
//!
//! The table is derived from the audited `main` revision [`MAIN_REVISION`]: each row says what that revision does with the grant, and a
//! test compares the table with the real plan of every shipped role. Item 3(a) waives only the launch card: the handler named in a row
//! still runs on every call, with the call's own arguments and the span's current taint.

/// The `main` revision the rows were audited against (the parent of this slice's first commit).
pub const MAIN_REVISION: &str = "7cfe3e43ed1354aaf80877b49b97aa4d38c7e2e0";

/// The roles a row applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Roles {
    Any,
    Only(&'static [&'static str]),
}

/// What a call to the grant does under the existing policy, at the handler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call {
    /// Allowed with no card (a Green call, or a call that only reads or stages).
    Allow,
    /// Carded on every call, in this colour.
    Card(&'static str),
    /// Refused.
    Refuse,
    /// The handler decides each call from its arguments and the span's current taint: allowed, carded in the colour it names, or refused.
    PerCall,
    /// Allowed, filtered by the host and marked as taint (Antigravity's web read).
    HostFiltered,
}

/// One exact entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    /// `<kind>:<name>`.
    pub grant: &'static str,
    pub roles: Roles,
    /// `claude`, `agy`, `copilot` or `any` (the API path and the host bridge included).
    pub carrier: &'static str,
    /// `any`, `standard` (the CLI's own tools) or `none`.
    pub mode: &'static str,
    /// The tiers it applies at: `any`, or `below_acting` for a span under spec 145's threshold.
    pub tiers: &'static str,
    /// The existing handler that enforces the call policy, as `file: function`.
    pub handler: &'static str,
    pub call: Call,
}

fn rows_of(grants: &[&'static str], roles: Roles, carrier: &'static str, mode: &'static str, handler: &'static str, call: Call) -> Vec<Row> {
    grants.iter().map(|g| Row { grant: g, roles, carrier, mode, tiers: "any", handler, call }).collect()
}

/// Every row, in a fixed order.
pub fn rows() -> &'static [Row] {
    static ROWS: std::sync::OnceLock<Vec<Row>> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| {
        let any = Roles::Any;
        let mut r = Vec::new();
        // Delphi's read tools: a Green read at the bridge or the API path; nothing is changed.
        r.extend(rows_of(
            &[
                "delphi:get_agent", "delphi:get_skill", "delphi:list_roles", "delphi:list_skills", "delphi:specs_status", "delphi:specs_show", "delphi:specs_list", "delphi:search_project", "delphi:search_memory", "delphi:query_memory",
                "delphi:kb_retrieve", "delphi:search_kb", "delphi:delphi_roster", "delphi:session_brief", "delphi:scaffold_status", "delphi:route", "delphi:recall_sessions", "delphi:handoff_get", "delphi:help_result",
                "delphi:council_status", "delphi:council_result", "delphi:research_status", "delphi:research_result", "delphi:research_feed", "delphi:ask_result", "delphi:read_file", "delphi:read_doc", "delphi:list_dir",
                "delphi:search", "delphi:kb_search", "delphi:recall_memory", "delphi:xenia_search", "delphi:check", "delphi:xenia_help", "delphi:external_available", "delphi:inspect_system", "delphi:strategy_trace",
                "delphi:check_alignment", "delphi:verify_source",
            ],
            any, "any", "any", "tools.rs: classify_* (Green, read)", Call::Allow,
        ));
        // Tools that hand text to Delphi to stage, or write one taint-marked note; withheld from a span at L1 or lower where
        // `engine::outbound_withheld` says so.
        r.extend(rows_of(
            &[
                "delphi:request_research", "delphi:record_research", "delphi:capture_source", "delphi:record_finding", "delphi:propose_kb_entry", "delphi:propose_note", "delphi:propose_council_record", "delphi:record_session_summary",
                "delphi:handoff_put", "delphi:suggest_rule", "delphi:note", "delphi:name_thread",
            ],
            any, "any", "any", "tools.rs: classify_* (Green or Amber by tool); engine.rs: outbound_withheld", Call::PerCall,
        ));
        // A pointer flag: once per mission and role, counted only when the span is untainted.
        r.extend(rows_of(&["delphi:flag_wrong"], any, "any", "any", "tools.rs: flag_wrong (taint-aware)", Call::PerCall));
        // Writes a role's manifest scope allows: Green under `missions/` and `context/` notes, Amber elsewhere, refused outside the scope.
        r.extend(rows_of(
            &["delphi:write_file", "delphi:write_report", "delphi:write_html", "delphi:write_sheet", "delphi:write_deck", "delphi:write_chart", "delphi:write_diagram", "delphi:write_archive"],
            any, "any", "any", "tools.rs: classify_write_* and requires_write_scope; engine.rs: write guard", Call::PerCall,
        ));
        r.extend(rows_of(&["delphi:propose_admin_action"], any, "any", "any", "tools.rs: classify_propose_admin_action (Amber)", Call::Card("amber")));
        r.extend(rows_of(&["exec:propose-admin-action"], Roles::Only(&["administrator"]), "any", "any", "tools.rs: classify_propose_admin_action (Amber)", Call::Card("amber")));
        // The fact tools: the daemon checks URLs, budgets and its own fetches; `ratify_fact` stays available to a span at L1 or lower.
        r.extend(rows_of(&["delphi:ratify_fact", "delphi:validate_claims"], any, "any", "any", "fact_serve.rs: serve (URL policy, budgets, daemon-side fetch check)", Call::PerCall));
        r.extend(rows_of(&["delphi:request_test_authorization"], any, "any", "any", "tools.rs: classify_request_test_authorization (inert staging; refused after external input)", Call::PerCall));
        // The orchestrator's own.
        let orch = Roles::Only(&["orchestrator"]);
        r.extend(rows_of(&["delphi:dispatch_agent", "delegation:agent-dispatch"], orch, "any", "any", "engine.rs: exec_dispatch (plan::decide on the child; Red card below the acting threshold)", Call::PerCall));
        r.extend(rows_of(&["delphi:timer", "timer:timers"], orch, "any", "any", "engine.rs: exec_timer (every change logged)", Call::PerCall));
        r.extend(rows_of(&["delphi:change_setting", "setting:settings"], orch, "any", "any", "tools.rs: classify_change_setting (privileged: Red)", Call::Card("red")));
        // Manifest write scopes.
        r.extend(rows_of(&["write:note"], any, "any", "any", "engine.rs: write guard (`missions/`, `context/`)", Call::PerCall));
        r.extend(rows_of(&["write:worktree"], Roles::Only(&["builder", "writer"]), "any", "any", "engine.rs: write guard (`@worktree/`); harness_run.rs: harness_decide", Call::PerCall));
        r.extend(rows_of(&["write:governed"], Roles::Only(&["architect"]), "any", "any", "engine.rs: write guard (governed paths, Amber)", Call::PerCall));
        // Reading execute scopes (`talk_only::READING_EXECUTE`).
        r.extend(rows_of(
            &["exec:ast-search", "exec:daemon-fetch", "exec:dependency-auditor", "exec:inspect-system", "exec:kb-search", "exec:org-context", "exec:repo-mapper", "exec:scoped-web-verify", "exec:web-search"],
            any, "any", "any", "engine.rs: the host capability each names; egress and path refusals", Call::PerCall,
        ));
        // Shell scopes: an investigation runs in a sandboxed copy and a Builder in its worktree; a tainted span runs only sandboxed.
        let inv = Roles::Only(&["investigator"]);
        r.extend(rows_of(&["exec:benchmark-runner", "exec:git-bisect-readonly", "exec:git-worktree", "exec:shell-worktree-scoped"], inv, "any", "any", "engine.rs: run_command (investigation copy, OS sandbox); tainted_exec_refusal", Call::PerCall));
        let bld = Roles::Only(&["builder"]);
        r.extend(rows_of(
            &["exec:shell-worktree-scoped", "exec:git-worktree", "exec:test-runner", "exec:cli-harness-delegate", "delphi:run_command", "delphi:shell"],
            bld, "any", "any", "engine.rs: run_command (worktree, OS sandbox, Amber/Red card); tainted_exec_refusal", Call::PerCall,
        ));
        // The Claude CLI's own tools.
        r.extend(rows_of(&["native:WebFetch", "native:WebSearch"], any, "claude", "any", "harness_run.rs: harness_decide (outbound: Red, console-only from a tainted span; Amber when delegated)", Call::Card("red")));
        r.extend(rows_of(&["native:search_web", "native:read_url_content"], any, "agy", "any", "bridge.rs: HookPolicy::decide_call (host filter); harness_run.rs: agy taint update", Call::HostFiltered));
        r.extend(rows_of(&["auto_approve:delegate"], any, "claude", "any", "harness_run.rs: delegate (the profile's own choice; a separate Red gate still applies)", Call::PerCall));
        // A Builder's own tools: each is decided at the call by `harness_decide`.
        r.extend(rows_of(
            &["native:Read", "native:Grep", "native:Glob", "native:LS", "native:NotebookRead", "native:Edit", "native:Write", "native:NotebookEdit", "native:MultiEdit", "native:Bash", "native:BashOutput", "native:KillShell"],
            bld, "claude", "standard", "harness_run.rs: harness_decide (paths, worktree, sandbox; Amber/Red card)", Call::PerCall,
        ));
        r.extend(rows_of(
            &[
                "native:Task", "native:Agent", "native:Skill", "native:SlashCommand", "native:CronCreate", "native:CronDelete", "native:CronList", "native:ScheduleWakeup", "native:ListAgents", "native:McpTaskCheck", "native:ToolSearch",
                "native:Monitor", "native:TaskStop", "native:TaskCreate", "native:DesignSync", "native:ReportFindings", "native:EnterWorktree", "native:ExitWorktree", "native:PushNotification", "native:RemoteTrigger", "native:SendMessage",
                "native:Workflow",
            ],
            bld, "claude", "standard", "harness_run.rs: harness_decide default arm (`harness_tool`, Amber, every call)", Call::Card("amber"),
        ));
        r.extend(rows_of(&["native:TodoWrite", "native:ExitPlanMode"], bld, "claude", "standard", "harness_run.rs: harness_decide (allowed; touches nothing)", Call::Allow));
        r.extend(rows_of(
            &["native:view", "native:grep", "native:glob", "native:edit", "native:create", "native:apply_patch"],
            bld, "copilot", "standard", "harness.rs: the Copilot ACP deny rules and `harness_decide`", Call::PerCall,
        ));
        r
    })
}

/// Does a launch's value (`any` when the evaluation does not know it yet) fit a row's?
fn fits(asked: &str, row: &str) -> bool {
    asked == "any" || row == "any" || asked == row
}

/// The row for this grant, role, carrier and launch mode, if any: exact identity, the role predicate, then the carrier (`claude`, `agy`,
/// `copilot`, `codex`, or `any` for the API path) and the mode (`standard` for the CLI's own tools, `none`, or `any`). `any` asked
/// matches every row, so a plan evaluated before its carrier is chosen is judged leniently once and strictly again at the launch.
pub fn row_at(grant: &str, role: &str, carrier: &str, mode: &str) -> Option<&'static Row> {
    rows().iter().find(|r| r.grant == grant && (matches!(r.roles, Roles::Any) || matches!(r.roles, Roles::Only(l) if l.contains(&role))) && fits(carrier, r.carrier) && fits(mode, r.mode))
}

/// The row for this grant and role at any carrier and mode (the envelope evaluation, before the launch has chosen them).
pub fn row_for(grant: &str, role: &str) -> Option<&'static Row> {
    row_at(grant, role, "any", "any")
}

/// Does the table hold a row that covers this grant for this role?
pub fn covers(grant: &str, role: &str) -> bool {
    row_for(grant, role).is_some()
}

/// Does the table hold a row that covers this grant for this role, carrier and launch mode?
pub fn covers_at(grant: &str, role: &str, carrier: &str, mode: &str) -> bool {
    row_at(grant, role, carrier, mode).is_some()
}
