//! The grant inventory, the plan object and the launcher (`specs/058` §24.14, erratum 058-A12-E3, item E3-1; slice E3-S1).
//!
//! - **The inventory** ([`Inventory`]) is one versioned list of every grant that exists, each with a class. A grant that is not in it
//!   at evaluation does not exist for the plan: it is left out of the plan, listed as `unlisted`, and the plan is carded.
//! - **The plan** ([`Plan`]) is built once for a child's launch, from the inventory and the role's manifest. It holds the exact grants
//!   and E4's attach points (`source_ceiling`, `trust_deps`). [`Plan::grant_set_hash`] covers the canonical grant set;
//!   [`Plan::hash`] covers the whole object.
//! - **[`decide`]** is the one decision step: no card (a closed list), a standing match, or a card whose hash covers the plan hash.
//! - **The launcher** ([`Plan::launch`]) builds the child's configuration from the plan's grant set only, in allowlist form, and
//!   refuses to start when the plan's hash is not the one that was evaluated or carded. [`ToolFilter`] serves a launch token only
//!   the plan's Delphi tools. [`StartLocks::begin`] is E4 item 17C's start as one critical section.
//!
//! Not here (later slices): the approval clients and the bound token (E3-S2), the payload and display types (E3-S3), the reader's
//! isolation (E3-S4). The plan carries the payload's hash as a field for E3-S3 to fill.

use crate::workspace::AgentManifest;
use delphi_adapter::claude::ToolDef;
use delphi_core::provenance::Tier;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Mutex;

/// What a grant lets its holder do (`specs/058` §24.14 item 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Class {
    Read,
    Capture,
    Note,
    GovernedWrite,
    WorktreeWrite,
    Shell,
    Network,
    Outbound,
    Delegation,
    Timer,
    Connector,
    Setting,
}

impl Class {
    pub fn as_str(self) -> &'static str {
        match self {
            Class::Read => "read",
            Class::Capture => "capture",
            Class::Note => "note",
            Class::GovernedWrite => "governed_write",
            Class::WorktreeWrite => "worktree_write",
            Class::Shell => "shell",
            Class::Network => "network",
            Class::Outbound => "outbound",
            Class::Delegation => "delegation",
            Class::Timer => "timer",
            Class::Connector => "connector",
            Class::Setting => "setting",
        }
    }

    /// The classes a plan may hold and still need no card (item 3(a)): reading, handing text to Delphi, local notes and drafts.
    fn cardless(self) -> bool {
        matches!(self, Class::Read | Class::Capture | Class::Note)
    }
}

/// The kinds of entry an id can name. An id is `<kind>:<name>`.
pub mod kind {
    pub const NATIVE: &str = "native";
    pub const DELPHI: &str = "delphi";
    pub const CONNECTOR: &str = "connector";
    pub const DELEGATION: &str = "delegation";
    pub const TIMER: &str = "timer";
    pub const SETTING: &str = "setting";
    pub const AUTO_APPROVE: &str = "auto_approve";
    pub const WRITE: &str = "write";
    pub const EXEC: &str = "exec";
}

/// `<kind>:<name>`.
pub fn id(kind: &str, name: &str) -> String {
    format!("{kind}:{name}")
}

/// The Claude CLI's own tools, with their class.
const NATIVE: &[(&str, Class)] = &[
    ("Read", Class::Read),
    ("Grep", Class::Read),
    ("Glob", Class::Read),
    ("LS", Class::Read),
    ("NotebookRead", Class::Read),
    ("Edit", Class::WorktreeWrite),
    ("Write", Class::WorktreeWrite),
    ("NotebookEdit", Class::WorktreeWrite),
    ("MultiEdit", Class::WorktreeWrite),
    ("Bash", Class::Shell),
    ("WebSearch", Class::Network),
    ("WebFetch", Class::Network),
    ("Task", Class::Delegation),
    ("Agent", Class::Delegation),
    // The rest of the Claude CLI's standard set (`harness::NATIVE_TOOL_NAMES`), which a Builder holds.
    ("Skill", Class::Delegation),
    ("TodoWrite", Class::Note),
    ("BashOutput", Class::Shell),
    ("KillShell", Class::Shell),
    ("SlashCommand", Class::Delegation),
    ("ExitPlanMode", Class::Note),
    // The default set of Claude Code 2.1.348 beyond those (`harness::NATIVE_TOOL_NAMES`), classed by what each is for. `DesignSync`,
    // `ReportFindings` and `TaskCreate` are not classed here (their effect is not clear from the CLI): they are shell-class until they are.
    ("CronCreate", Class::Timer),
    ("CronDelete", Class::Timer),
    ("CronList", Class::Timer),
    ("ScheduleWakeup", Class::Timer),
    ("ListAgents", Class::Read),
    ("McpTaskCheck", Class::Read),
    ("ToolSearch", Class::Read),
    ("Monitor", Class::Shell),
    ("TaskStop", Class::Shell),
    ("EnterWorktree", Class::WorktreeWrite),
    ("ExitWorktree", Class::WorktreeWrite),
    ("PushNotification", Class::Outbound),
    ("RemoteTrigger", Class::Outbound),
    ("SendMessage", Class::Delegation),
    ("Workflow", Class::Delegation),
    // The Antigravity CLI's own web tools (`bridge::agy_native_tools`) and the Copilot CLI's file tools (`harness::COPILOT_ACP_BUILDER_TOOLS`).
    ("search_web", Class::Network),
    ("read_url_content", Class::Network),
    ("view", Class::Read),
    ("grep", Class::Read),
    ("glob", Class::Read),
    ("edit", Class::WorktreeWrite),
    ("create", Class::WorktreeWrite),
    ("apply_patch", Class::WorktreeWrite),
];

/// Delphi tools (MCP and engine) that only read.
const READ_TOOLS: &[&str] = &[
    "get_agent", "get_skill", "list_roles", "list_skills", "specs_status", "specs_show", "specs_list", "search_project", "search_memory", "query_memory", "kb_retrieve", "search_kb", "delphi_roster",
    "session_brief", "scaffold_status", "route", "recall_sessions", "handoff_get", "help_result", "council_status", "council_result", "research_status", "research_result", "research_feed", "ask_result",
    "read_file", "read_doc", "list_dir", "search", "kb_search", "recall_memory", "xenia_search", "check",
    // Engine tools whose own code only reads (each classifies Green/Read, `tools.rs`): `xenia_help` explains the store from a fixed text,
    // `external_available` answers whether a tool exists, `inspect_system` reads health (`classify_inspect_system`, "side-effect free"),
    // `strategy_trace` and `check_alignment` parse a document read through the same guarded path as `read_file`.
    "xenia_help", "external_available", "inspect_system", "strategy_trace", "check_alignment",
];
/// Delphi tools that write one inert, operator-facing record that carries the span's own tier: a lesson (`note` takes
/// `min(span ceiling, L3)`) and a thread label (`name_thread` emits one `thread.named` event and touches nothing else).
const NOTE_TOOLS: &[&str] = &["note", "name_thread"];
/// Delphi tools that hand text to Delphi to stage: nothing is changed until Delphi's own gates take it.
const CAPTURE_TOOLS: &[&str] = &["request_research", "record_research", "capture_source", "record_finding", "propose_kb_entry", "propose_note", "propose_council_record", "record_session_summary", "handoff_put", "suggest_rule"];
/// Delphi tools that start other work (a role, a Panel, a review, a foreign seat).
const DELEGATION_TOOLS: &[&str] =
    &["dispatch_agent", "spawn_agent_pack", "consult_orchestrator", "request_help", "request_council", "request_review", "council_frame", "council_open", "council_brief", "council_submit", "council_choose", "request_test_authorization", "cancel_job", "ask_family"];

/// The class of a Delphi tool by name. A name on no list is a governed write: it needs a card until someone classifies it.
pub fn delphi_class(name: &str) -> Class {
    if READ_TOOLS.contains(&name) {
        Class::Read
    } else if CAPTURE_TOOLS.contains(&name) {
        Class::Capture
    } else if NOTE_TOOLS.contains(&name) {
        Class::Note
    } else if DELEGATION_TOOLS.contains(&name) {
        Class::Delegation
    } else if name == "timer" {
        Class::Timer
    } else if name == "settings" || name == "change_setting" {
        Class::Setting
    } else if name == "run_command" || name == "shell" {
        Class::Shell
    } else if name == crate::talk_only::READ_TOOL || name == "verify_source" {
        Class::Read
    } else {
        Class::GovernedWrite
    }
}

/// Execute scopes that only read or ask (`talk_only::READING_EXECUTE`): class `read`.
const READING_EXECUTE: [&str; 9] = ["ast-search", "daemon-fetch", "dependency-auditor", "inspect-system", "kb-search", "org-context", "repo-mapper", "scoped-web-verify", "web-search"];
/// The shell execute scope (`engine::SHELL_SCOPE`).
const SHELL_SCOPE: &str = "shell-worktree-scoped";
/// Where a role may write and still hold only local notes and drafts (`talk_only::NOTE_WRITES`).
const NOTE_WRITES: [&str; 2] = ["missions/", "context/"];

/// Every grant that exists, with its class, under one version.
#[derive(Debug, Clone, PartialEq)]
pub struct Inventory {
    entries: BTreeMap<String, Class>,
}

impl Inventory {
    /// The grants Delphi knows without asking an engine: the carriers' native tools, every Delphi MCP tool and every role's worker
    /// tools, delegation, timers, privileged settings, auto-approval, the manifest write and execute forms, and the account's connectors.
    pub fn current() -> Inventory {
        let mut entries = BTreeMap::new();
        for (n, c) in NATIVE {
            entries.insert(id(kind::NATIVE, n), *c);
        }
        let mut names: BTreeSet<String> = crate::mcp_host::tools().as_array().into_iter().flatten().filter_map(|t| t["name"].as_str().map(String::from)).collect();
        for role in ["scout", "investigator", "red-team", "strategist", "orchestrator", "architect", "validator", "advocate", "assistant", "builder", "writer", "administrator", "messenger"] {
            names.extend(crate::mcp_hosts::worker_tools(role).into_iter().map(String::from));
        }
        for n in names {
            let c = delphi_class(&n);
            entries.insert(id(kind::DELPHI, &n), c);
        }
        entries.insert(id(kind::DELEGATION, "agent-dispatch"), Class::Delegation);
        entries.insert(id(kind::TIMER, "timers"), Class::Timer);
        entries.insert(id(kind::SETTING, "settings"), Class::Setting);
        entries.insert(id(kind::AUTO_APPROVE, "delegate"), Class::Setting);
        entries.insert(id(kind::CONNECTOR, "claudeai"), Class::Connector);
        entries.insert(id(kind::WRITE, "note"), Class::Note);
        entries.insert(id(kind::WRITE, "worktree"), Class::WorktreeWrite);
        entries.insert(id(kind::WRITE, "governed"), Class::GovernedWrite);
        entries.insert(id(kind::EXEC, SHELL_SCOPE), Class::Shell);
        for e in READING_EXECUTE {
            entries.insert(id(kind::EXEC, e), Class::Read);
        }
        // The other names a shipped manifest lists (`docs/reference/execute-names.md`): host labels for a shell, and the admin proposal.
        for e in ["benchmark-runner", "git-bisect-readonly", "git-worktree", "test-runner"] {
            entries.insert(id(kind::EXEC, e), Class::Shell);
        }
        entries.insert(id(kind::EXEC, "cli-harness-delegate"), Class::Delegation);
        entries.insert(id(kind::EXEC, "propose-admin-action"), Class::GovernedWrite);
        Inventory { entries }
    }

    /// Add the tools an engine offers a span at evaluation (its registry is the authority for its own tool table). A name already
    /// present keeps its class.
    pub fn with_engine_tools<'a>(mut self, names: impl IntoIterator<Item = &'a str>) -> Inventory {
        for n in names {
            self.entries.entry(id(kind::DELPHI, n)).or_insert_with(|| delphi_class(n));
        }
        self
    }

    /// Add the native tools a carrier's profile names at evaluation. A name the table does not class is a shell-class grant: it needs a card.
    pub fn with_native_tools<'a>(mut self, names: impl IntoIterator<Item = &'a str>) -> Inventory {
        for n in names {
            let c = NATIVE.iter().find(|(k, _)| *k == n).map(|(_, c)| *c).unwrap_or(Class::Shell);
            self.entries.entry(id(kind::NATIVE, n)).or_insert(c);
        }
        self
    }

    /// Add one connector the account or the operator enabled, as a connector-class grant.
    pub fn with_connector(mut self, name: &str) -> Inventory {
        self.entries.insert(id(kind::CONNECTOR, name), Class::Connector);
        self
    }

    pub fn class_of(&self, grant: &str) -> Option<Class> {
        self.entries.get(grant).copied()
    }

    pub fn contains(&self, grant: &str) -> bool {
        self.entries.contains_key(grant)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The version: a hash of every entry and class, so any change to what exists is a new version.
    pub fn version(&self) -> String {
        let body: Vec<(&String, &str)> = self.entries.iter().map(|(k, c)| (k, c.as_str())).collect();
        hex(&Sha256::digest(serde_json::to_vec(&body).unwrap_or_default()))[..16].to_string()
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// What a child's start depends on (E4 items 17A and 17B), written by Delphi. This slice carries it and checks only its shape.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustDeps {
    /// Items of the operator's principal context the start depends on.
    pub principal_items: Vec<String>,
    /// Entries of a source the start depends on.
    pub source_entries: Vec<String>,
    /// The launching span's lineage; `None` is `unknown`.
    pub lineage: Option<Vec<String>>,
}

impl TrustDeps {
    fn canonical(&self) -> Value {
        let sorted = |v: &Vec<String>| {
            let mut v = v.clone();
            v.sort();
            v
        };
        json!({"principal_items": sorted(&self.principal_items), "source_entries": sorted(&self.source_entries), "lineage": self.lineage.as_ref().map(|l| json!(l)).unwrap_or(Value::String("unknown".into()))})
    }

    /// The shape E4 item 17C's start checks: no empty or repeated id. (What a dependency must satisfy is E4's.)
    pub fn validate(&self) -> Result<(), String> {
        for i in self.principal_items.iter().chain(&self.source_entries).chain(self.lineage.iter().flatten()) {
            if i.trim().is_empty() {
                return Err("trust_deps holds an empty id".into());
            }
        }
        let mut seen = BTreeSet::new();
        for i in &self.principal_items {
            if !seen.insert(("p", i.as_str())) {
                return Err(format!("trust_deps names principal item `{i}` twice"));
            }
        }
        for i in &self.source_entries {
            if !seen.insert(("s", i.as_str())) {
                return Err(format!("trust_deps names source entry `{i}` twice"));
            }
        }
        Ok(())
    }
}

/// The identity of what is launched, outside the grants.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scope {
    pub workspace: String,
    pub project: Option<String>,
    pub mission: String,
}

/// One plan, built once per child launch (item 2). Two plans with the same content have the same hash.
///
/// The grant set is the one representation: `grants` (id to class). The hash, `decide` and the launch all read it, and nothing else
/// holds a grant, so what is hashed is what is launched. The fields are private; a plan is not edited after it is built.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    role: String,
    /// `min(plan tier, source_ceiling)` where E4 sets one.
    start_tier: Tier,
    /// E3-S3's payload hash; `None` until a payload is part of the launch.
    payload_hash: Option<String>,
    pointer_ids: Vec<String>,
    scope: Scope,
    /// E4 item 6. `None`: no ceiling from a source.
    source_ceiling: Option<Tier>,
    trust_deps: TrustDeps,
    inventory_version: String,
    /// Grants asked for that the inventory does not hold. They are not in the plan, and the plan is carded.
    unlisted: Vec<String>,
    grants: BTreeMap<String, Class>,
}

/// What a launch is asked to hold, before the inventory has judged it.
#[derive(Debug, Clone, Default)]
pub struct Want {
    pub role: String,
    pub tier: Option<Tier>,
    /// Grant ids (`<kind>:<name>`).
    pub grants: Vec<String>,
    pub payload_hash: Option<String>,
    pub pointer_ids: Vec<String>,
    pub scope: Scope,
    pub source_ceiling: Option<Tier>,
    pub trust_deps: TrustDeps,
}

impl Want {
    pub fn new(role: &str, tier: Tier) -> Want {
        Want { role: role.into(), tier: Some(tier), ..Want::default() }
    }

    /// Ask for one more grant.
    pub fn grant(mut self, g: String) -> Want {
        self.grants.push(g);
        self
    }

    /// The grants a role's ratified manifest holds, from the same tables the host packs use ([`crate::mcp_hosts::worker_tools`]) and
    /// the manifest's own write and execute forms. Item 8: this replaces `talk_only::scope_of`'s reading of the manifest.
    pub fn from_manifest(role: &str, tier: Tier, m: &AgentManifest) -> Want {
        let mut w = Want::new(role, tier);
        for t in crate::mcp_hosts::worker_tools(role) {
            w.grants.push(id(kind::DELPHI, t));
        }
        for g in &m.write {
            let form = if NOTE_WRITES.iter().any(|n| g.starts_with(n)) && !g.contains("..") {
                "note"
            } else if g.starts_with("@worktree/") {
                "worktree"
            } else {
                "governed"
            };
            w.grants.push(id(kind::WRITE, form));
        }
        for e in &m.execute {
            w.grants.push(match e.as_str() {
                "agent-dispatch" => id(kind::DELEGATION, e),
                "timers" => id(kind::TIMER, e),
                "settings" => id(kind::SETTING, e),
                other => id(kind::EXEC, other),
            });
        }
        w
    }
}

impl Plan {
    /// Build the plan, once. A grant the inventory does not hold is left out and listed.
    pub fn build(inv: &Inventory, want: Want) -> Plan {
        let mut p = Plan {
            role: want.role,
            start_tier: match (want.tier, want.source_ceiling) {
                (Some(t), Some(c)) => t.min(c),
                (Some(t), None) => t,
                (None, Some(c)) => c,
                (None, None) => Tier::L0,
            },
            payload_hash: want.payload_hash,
            pointer_ids: want.pointer_ids,
            scope: want.scope,
            source_ceiling: want.source_ceiling,
            trust_deps: want.trust_deps,
            inventory_version: inv.version(),
            unlisted: vec![],
            grants: BTreeMap::new(),
        };
        for g in want.grants {
            match inv.class_of(&g) {
                Some(class) => {
                    p.grants.insert(g, class);
                }
                None => p.unlisted.push(g),
            }
        }
        for l in [&mut p.pointer_ids, &mut p.unlisted] {
            l.sort();
            l.dedup();
        }
        p
    }

    pub fn role(&self) -> &str {
        &self.role
    }

    pub fn start_tier(&self) -> Tier {
        self.start_tier
    }

    pub fn unlisted(&self) -> &[String] {
        &self.unlisted
    }

    pub fn source_ceiling(&self) -> Option<Tier> {
        self.source_ceiling
    }

    pub fn trust_deps(&self) -> &TrustDeps {
        &self.trust_deps
    }

    /// The names of the plan's grants of one kind, sorted. The only way a grant list is read.
    pub fn names(&self, k: &str) -> Vec<String> {
        let prefix = format!("{k}:");
        self.grants.keys().filter_map(|g| g.strip_prefix(&prefix).map(String::from)).collect()
    }

    /// Does the plan hold any grant of this class?
    pub fn holds_class(&self, c: Class) -> bool {
        self.grants.values().any(|x| *x == c)
    }

    /// Every grant in the plan, as `<kind>:<name>`, sorted.
    pub fn grants(&self) -> Vec<String> {
        self.grants.keys().cloned().collect()
    }

    /// The class of a grant in the plan.
    pub fn class_of(&self, grant: &str) -> Option<Class> {
        self.grants.get(grant).copied()
    }

    fn grant_set(&self) -> Value {
        let g: Vec<Value> = self.grants.iter().map(|(k, c)| json!([k, c.as_str()])).collect();
        json!(g)
    }

    /// The hash of the canonical grant set (E4 item 7 cites it): the grants and their classes, and nothing else.
    pub fn grant_set_hash(&self) -> String {
        hex(&Sha256::digest(self.grant_set().to_string().as_bytes()))
    }

    fn canonical(&self) -> Value {
        json!({
            "role": self.role,
            "start_tier": self.start_tier.as_str(),
            "grant_set": self.grant_set(),
            "unlisted": self.unlisted,
            "payload_hash": self.payload_hash,
            "pointer_ids": self.pointer_ids,
            "workspace": self.scope.workspace,
            "project": self.scope.project,
            "mission": self.scope.mission,
            "source_ceiling": self.source_ceiling.map(|t| t.as_str()),
            "trust_deps": self.trust_deps.canonical(),
            "inventory_version": self.inventory_version,
        })
    }

    /// The hash of the whole object.
    pub fn hash(&self) -> String {
        hex(&Sha256::digest(self.canonical().to_string().as_bytes()))
    }

    /// The plan, as it is logged and shown: hashes and grants, no text.
    pub fn summary(&self) -> Value {
        json!({"plan_hash": self.hash(), "grant_set_hash": self.grant_set_hash(), "inventory_version": self.inventory_version, "role": self.role, "start_tier": self.start_tier.as_str(), "grants": self.grants(), "unlisted": self.unlisted})
    }

    /// Build the child's launch from this plan's grant set only, in allowlist form. `evaluated` is the plan hash `decide` judged or
    /// the card named; a different hash starts nothing (item 7).
    pub fn launch(&self, evaluated: &str) -> Result<Launch, LaunchError> {
        let now = self.hash();
        if now != evaluated {
            return Err(LaunchError::HashChanged { evaluated: evaluated.into(), now });
        }
        let set = |k: &str| self.names(k).into_iter().collect::<BTreeSet<String>>();
        Ok(Launch { plan_hash: now, native: set(kind::NATIVE), delphi: set(kind::DELPHI), connectors: set(kind::CONNECTOR), auto_approve: !self.names(kind::AUTO_APPROVE).is_empty() })
    }
}

/// Why nothing started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchError {
    /// The plan changed between the decision (or the card) and the launch.
    HashChanged { evaluated: String, now: String },
    /// The carrier cannot be configured to hold exactly the plan's grants, so it is not started.
    Unenforceable(String),
}

impl std::fmt::Display for LaunchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LaunchError::HashChanged { .. } => write!(f, "the plan changed after it was evaluated; nothing was started, and a new plan must be evaluated"),
            LaunchError::Unenforceable(why) => write!(f, "the carrier cannot be held to the plan's grants, so nothing was started: {why}"),
        }
    }
}

/// The child's configuration, in allowlist form: an explicit native tool list (every other entry off), a strict MCP configuration
/// naming only Delphi's server, Delphi's tools filtered to the plan's, and only the connectors the plan names. Nothing here is
/// resolved again from the host's configuration, the role table or the manifest after the plan was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub plan_hash: String,
    native: BTreeSet<String>,
    delphi: BTreeSet<String>,
    connectors: BTreeSet<String>,
    auto_approve: bool,
}

impl Launch {
    /// The `--tools` list: exactly the plan's native tools, in order of the carrier's own list.
    pub fn native_tools(&self, carrier_list: &[String]) -> Vec<String> {
        carrier_list.iter().filter(|t| self.native.contains(t.as_str())).cloned().collect()
    }

    /// The Delphi tools offered: only the plan's, and the tools of a connector the plan names (`<connector>__<tool>`). A tool registered
    /// after evaluation is not in the plan, so it is not offered.
    pub fn defs(&self, offered: Vec<ToolDef>) -> Vec<ToolDef> {
        offered.into_iter().filter(|d| self.delphi.contains(&d.name) || d.name.split_once("__").is_some_and(|(c, _)| self.connectors.contains(c))).collect()
    }

    /// Does the plan name this Delphi tool? A call to any other is refused by name.
    pub fn allows_delphi(&self, name: &str) -> bool {
        self.delphi.contains(name)
    }

    /// Does the plan name this connector? No connector is launched that the plan does not name.
    pub fn allows_connector(&self, name: &str) -> bool {
        self.connectors.contains(name)
    }

    /// `--strict-mcp-config` is always passed: only the servers the launch itself names load, never the account's own. A connector is
    /// granted by its exact identity (`connector:<server>`), and a carrier that cannot load just that server is refused (`connectors`).
    pub fn strict_mcp(&self) -> bool {
        true
    }

    /// The exact connector identities the plan names, sorted. A carrier that cannot enable exactly these is not started.
    pub fn connectors(&self) -> Vec<String> {
        self.connectors.iter().cloned().collect()
    }

    /// Does the plan hold auto-approval? A carrier started with automatic approval without it is refused.
    pub fn auto_approve(&self) -> bool {
        self.auto_approve
    }

    /// The carrier's own tool names that are not the plan's. Empty when the carrier is held to the plan.
    pub fn extra_native(&self, carrier_list: &[String]) -> Vec<String> {
        carrier_list.iter().filter(|t| !self.native.contains(t.as_str())).cloned().collect()
    }

    /// The Delphi tool names, sorted, as the child is told them.
    pub fn delphi_names(&self) -> Vec<String> {
        self.delphi.iter().cloned().collect()
    }
}

/// Delphi's server filtering its tool table by launch token (item 5): a token is registered with its plan's Delphi tools, and
/// every list and call is judged by that set. An unknown token gets nothing.
#[derive(Debug, Default)]
pub struct ToolFilter {
    by_token: Mutex<HashMap<String, BTreeSet<String>>>,
}

impl ToolFilter {
    pub fn register(&self, token: &str, launch: &Launch) {
        if let Ok(mut m) = self.by_token.lock() {
            m.insert(token.to_string(), launch.delphi.clone());
        }
    }

    pub fn revoke(&self, token: &str) {
        if let Ok(mut m) = self.by_token.lock() {
            m.remove(token);
        }
    }

    /// May this token call this tool? An unregistered token may call nothing.
    pub fn allows(&self, token: &str, tool: &str) -> bool {
        self.by_token.lock().ok().is_some_and(|m| m.get(token).is_some_and(|s| s.contains(tool)))
    }

    /// The tool table this token is served.
    pub fn table(&self, token: &str, all: Vec<ToolDef>) -> Vec<ToolDef> {
        match self.by_token.lock().ok().and_then(|m| m.get(token).cloned()) {
            Some(set) => all.into_iter().filter(|d| set.contains(&d.name)).collect(),
            None => Vec::new(),
        }
    }
}

/// A standing approval E4 item 7 records: its id and version, checked against this plan's grant-set hash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    pub id: String,
    pub version: u32,
    pub grant_set_hash: String,
}

/// Is `propose_spec` (the architect's cardless draft, item 4) on? Off until spec 126 amendment A2's slices A2-S1, A2-S3, A2-S4, A2-S2
/// and E3-S2 are built (#1273). A feature gate: nothing sets it today.
pub const PROPOSE_SPEC_PREREQUISITES_BUILT: bool = false;

/// What `decide` returned: exactly one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Every grant is on the closed list (item 3(a)) and no other rule forbids it.
    NoCard,
    /// E4 item 7's entry matches this plan.
    Standing { id: String, version: u32 },
    /// A card whose hash covers the plan hash.
    Card { plan_hash: String },
}

impl Decision {
    pub fn as_str(&self) -> &'static str {
        match self {
            Decision::NoCard => "no_card",
            Decision::Standing { .. } => "standing",
            Decision::Card { .. } => "card",
        }
    }
}

/// Is this a tool the engine's own registry registers (not one of the MCP host's)?
fn engine_tool(name: &str) -> bool {
    static NAMES: std::sync::OnceLock<BTreeSet<String>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| crate::tools::Registry::builtin().defs(true).into_iter().map(|d| d.name).collect()).contains(name)
}

/// Item 3(a): is every grant on the closed list? Delphi's read and capture tools, local notes and drafts, reading scopes, the
/// reading native tools, and (for the `architect` only, once built) `propose_spec`. Anything else, a grant not in the inventory
/// included, is not.
fn closed_list(plan: &Plan) -> bool {
    if !plan.unlisted.is_empty() {
        return false;
    }
    let role_tools = crate::mcp_hosts::worker_tools(&plan.role);
    plan.grants.iter().all(|(g, c)| {
        let Some((k, name)) = g.split_once(':') else { return false };
        match k {
            kind::DELPHI if name == "propose_spec" => plan.role == "architect" && PROPOSE_SPEC_PREREQUISITES_BUILT,
            // By identity: the tool is one of Delphi's read, capture or note tools, its class says so, and it is the role's own: in the
            // role's MCP table (`worker_tools`) or in the engine's own registry (`engine_tool`, whose tools no MCP table lists).
            kind::DELPHI => c.cardless() && (READ_TOOLS.contains(&name) || CAPTURE_TOOLS.contains(&name) || NOTE_TOOLS.contains(&name)) && (role_tools.contains(&name) || engine_tool(name)),
            kind::WRITE => name == "note" && *c == Class::Note,
            kind::EXEC => READING_EXECUTE.contains(&name) && *c == Class::Read,
            // A native tool, a connector, a delegation, a timer, a setting, auto-approval: never on the list.
            _ => false,
        }
    })
}

/// Item 3(b): the standing entry matches only when the grant-set hash is equal, there is no `source_ceiling`, and `trust_deps` holds
/// no principal item, no source entry and a lineage that is not `unknown`.
fn standing_matches(plan: &Plan, s: &Standing) -> bool {
    s.grant_set_hash == plan.grant_set_hash()
        && plan.unlisted.is_empty()
        && plan.source_ceiling.is_none()
        && plan.trust_deps.principal_items.is_empty()
        && plan.trust_deps.source_entries.is_empty()
        && plan.trust_deps.lineage.is_some()
}

/// The one decision step, on both paths (item 3). Spec 106's capability card is never consulted.
pub fn decide(plan: &Plan, standing: Option<&Standing>) -> Decision {
    if closed_list(plan) {
        return Decision::NoCard;
    }
    if let Some(s) = standing.filter(|s| standing_matches(plan, s)) {
        return Decision::Standing { id: s.id.clone(), version: s.version };
    }
    Decision::Card { plan_hash: plan.hash() }
}

/// What a refusal at a child's start begins with, so the dispatching caller can tell it from a failure of the engine.
pub const CHANGED_PREFIX: &str = "the child's plan changed after it was evaluated; nothing was started";

/// Why a start was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartError {
    Launch(LaunchError),
    TrustDeps(String),
    Record(String),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartError::Launch(e) => write!(f, "{e}"),
            StartError::TrustDeps(e) => write!(f, "the start's trust dependencies were not valid: {e}"),
            StartError::Record(e) => write!(f, "the start was not recorded, so nothing started: {e}"),
        }
    }
}

/// E4 item 17C's locks. E4 holds what they guard; this slice only fixes the order they are taken in.
#[derive(Debug, Default)]
pub struct StartLocks {
    trust: tokio::sync::RwLock<()>,
    /// One lock per span, so two spans start side by side and only a start of the same span waits.
    spans: Mutex<HashMap<String, std::sync::Arc<tokio::sync::Mutex<()>>>>,
}

impl StartLocks {
    /// The start, as one critical section: take the trust lock shared, take the span lock, validate `trust_deps`, write `begun` with
    /// the plan hash, then spawn. `begun` failing, or `trust_deps` failing validation, spawns nothing.
    pub async fn begin<R, Fut, SFut>(&self, span_key: &str, plan: &Plan, evaluated: &str, begun: impl FnOnce(String) -> Fut, spawn: impl FnOnce(Launch) -> SFut) -> Result<R, StartError>
    where
        Fut: std::future::Future<Output = Result<(), String>>,
        SFut: std::future::Future<Output = R>,
    {
        let lock = self.spans.lock().unwrap().entry(span_key.to_string()).or_default().clone();
        let out = {
            let _trust = self.trust.read().await;
            let _span = lock.lock().await;
            self.start_inner(plan, evaluated, begun, spawn).await
            // Both locks drop here: the child is spawned (`spawn` is awaited), and nothing that follows (a connector settle, the first
            // turn) is held under them.
        };
        let mut spans = self.spans.lock().unwrap();
        if std::sync::Arc::strong_count(&lock) == 2 {
            spans.remove(span_key);
        }
        out
    }

    async fn start_inner<R, Fut, SFut>(&self, plan: &Plan, evaluated: &str, begun: impl FnOnce(String) -> Fut, spawn: impl FnOnce(Launch) -> SFut) -> Result<R, StartError>
    where
        Fut: std::future::Future<Output = Result<(), String>>,
        SFut: std::future::Future<Output = R>,
    {
        plan.trust_deps.validate().map_err(StartError::TrustDeps)?;
        let launch = plan.launch(evaluated).map_err(StartError::Launch)?;
        begun(launch.plan_hash.clone()).await.map_err(StartError::Record)?;
        Ok(spawn(launch).await)
    }

    /// The trust lock taken exclusively, for the writer E4 builds (a raise or a revocation): no start overlaps it.
    pub async fn trust_exclusive(&self) -> tokio::sync::RwLockWriteGuard<'_, ()> {
        self.trust.write().await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::AgentManifest;

    fn inv() -> Inventory {
        Inventory::current()
    }

    fn role_plan(role: &str) -> Plan {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../agents");
        let m = AgentManifest::parse(&std::fs::read_to_string(dir.join(role).join("AGENT.md")).unwrap()).unwrap();
        Plan::build(&inv(), Want::from_manifest(role, Tier::L0, &m))
    }

    fn read_plan() -> Plan {
        Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::DELPHI, "get_skill")).grant(id(kind::WRITE, "note")).grant(id(kind::EXEC, "web-search")))
    }

    fn standing_for(p: &Plan) -> Standing {
        Standing { id: "st_1".into(), version: 3, grant_set_hash: p.grant_set_hash() }
    }

    /// E3-1 item 8: the shipped roles are judged as `talk_only::scope_of` judged them. Only the roles that act need a card.
    #[test]
    fn spec_058_e3_s1_the_plan_decision_agrees_with_the_manifest_scope_for_every_shipped_role() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../agents");
        let mut cards = vec![];
        for r in std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|r| dir.join(r).join("AGENT.md").exists()) {
            let m = AgentManifest::parse(&std::fs::read_to_string(dir.join(&r).join("AGENT.md")).unwrap()).unwrap();
            let p = Plan::build(&inv(), Want::from_manifest(&r, Tier::L0, &m));
            assert!(p.unlisted.is_empty(), "{r}: every grant of a shipped manifest is in the inventory: {:?}", p.unlisted);
            let carded = matches!(decide(&p, None), Decision::Card { .. });
            assert_eq!(carded, crate::talk_only::scope_of(&m) == crate::talk_only::Scope::Acts, "{r}");
            if carded {
                cards.push(r);
            }
        }
        cards.sort();
        assert_eq!(cards, ["administrator", "architect", "builder", "investigator", "orchestrator", "writer"]);
    }

    #[test]
    fn spec_058_e3_s1_a_no_card_plan_holding_any_grant_outside_the_closed_list_is_carded() {
        assert_eq!(decide(&read_plan(), None), Decision::NoCard);
        for extra in [id(kind::NATIVE, "Bash"), id(kind::NATIVE, "WebFetch"), id(kind::NATIVE, "Edit"), id(kind::DELEGATION, "agent-dispatch"), id(kind::TIMER, "timers"), id(kind::SETTING, "settings"), id(kind::CONNECTOR, "claudeai"), id(kind::WRITE, "worktree"), id(kind::WRITE, "governed"), id(kind::DELPHI, "spawn_agent_pack"), id(kind::AUTO_APPROVE, "delegate")] {
            let p = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(extra.clone()));
            assert!(matches!(decide(&p, None), Decision::Card { .. }), "{extra} needs a card");
        }
        // Whatever the role is called.
        let p = Plan::build(&inv(), Want::new("orchestrator", Tier::L0).grant(id(kind::NATIVE, "Bash")));
        assert!(matches!(decide(&p, None), Decision::Card { .. }));
    }

    #[test]
    fn spec_058_e3_s1_a_grant_missing_from_the_inventory_does_not_exist_for_the_plan_and_the_plan_is_carded() {
        let p = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::DELPHI, "a_tool_registered_later")));
        assert_eq!(p.unlisted, ["delphi:a_tool_registered_later"]);
        assert!(!p.names(kind::DELPHI).contains(&"a_tool_registered_later".to_string()));
        let launch = p.launch(&p.hash()).unwrap();
        assert!(!launch.allows_delphi("a_tool_registered_later"), "denied in the child");
        assert!(matches!(decide(&p, None), Decision::Card { .. }), "an unknown grant asks, as main's scope_of does");
    }

    #[test]
    fn spec_058_e3_s1_the_hashes_are_canonical_and_cover_what_they_say() {
        let a = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::NATIVE, "Read")));
        let b = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::NATIVE, "Read")).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::DELPHI, "search_kb")));
        assert_eq!((a.hash(), a.grant_set_hash()), (b.hash(), b.grant_set_hash()), "order and repeats do not matter");
        // A change outside the grants changes the plan hash, not the grant-set hash.
        let mut c = a.clone();
        c.pointer_ids.push("p1".into());
        assert_ne!(c.hash(), a.hash());
        assert_eq!(c.grant_set_hash(), a.grant_set_hash());
        let mut d = a.clone();
        d.scope.mission = "m2".into();
        assert_ne!(d.hash(), a.hash());
        // A grant changes both.
        let e = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::NATIVE, "Grep")));
        assert_ne!((e.hash(), e.grant_set_hash()), (a.hash(), a.grant_set_hash()));
        assert_eq!(a.inventory_version, inv().version());
    }

    #[test]
    fn spec_058_e3_s1_the_start_tier_is_the_lower_of_the_plan_tier_and_the_source_ceiling() {
        let mut w = Want::new("scout", Tier::L5);
        w.source_ceiling = Some(Tier::L1);
        assert_eq!(Plan::build(&inv(), w).start_tier, Tier::L1);
        assert_eq!(Plan::build(&inv(), Want::new("scout", Tier::L3)).start_tier, Tier::L3);
        let mut w = Want::new("scout", Tier::L0);
        w.source_ceiling = Some(Tier::L4);
        assert_eq!(Plan::build(&inv(), w).start_tier, Tier::L0);
    }

    #[test]
    fn spec_058_e3_s1_decide_returns_a_standing_match_only_when_every_check_passes_and_one_added_grant_gives_a_card() {
        let acting = Plan::build(&inv(), {
            let mut w = Want::new("builder", Tier::L5).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::NATIVE, "Edit"));
            w.trust_deps.lineage = Some(vec!["span_1".into()]);
            w
        });
        let s = standing_for(&acting);
        assert_eq!(decide(&acting, Some(&s)), Decision::Standing { id: "st_1".into(), version: 3 });
        // One added grant: the hash differs, so a card.
        let more = Plan::build(&inv(), {
            let mut w = Want::new("builder", Tier::L5).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::NATIVE, "Edit")).grant(id(kind::NATIVE, "Bash"));
            w.trust_deps.lineage = Some(vec!["span_1".into()]);
            w
        });
        assert!(matches!(decide(&more, Some(&s)), Decision::Card { .. }));
        // A source ceiling, a principal item, a source entry, or an unknown lineage: a card.
        for tweak in [
            (|p: &mut Plan| p.source_ceiling = Some(Tier::L3)) as fn(&mut Plan),
            |p| p.trust_deps.principal_items.push("pi".into()),
            |p| p.trust_deps.source_entries.push("se".into()),
            |p| p.trust_deps.lineage = None,
        ] {
            let mut p = acting.clone();
            tweak(&mut p);
            assert!(matches!(decide(&p, Some(&s)), Decision::Card { .. }), "{:?}", p.trust_deps);
        }
    }

    #[test]
    fn spec_058_e3_s1_the_card_names_the_plan_hash_and_a_plan_that_changed_starts_nothing() {
        let p = Plan::build(&inv(), Want::new("builder", Tier::L5).grant(id(kind::NATIVE, "Bash")));
        let Decision::Card { plan_hash } = decide(&p, None) else { panic!("card") };
        assert_eq!(plan_hash, p.hash());
        assert!(p.launch(&plan_hash).is_ok());
        let mut changed = p.clone();
        changed.pointer_ids.push("late".into());
        assert!(matches!(changed.launch(&plan_hash), Err(LaunchError::HashChanged { .. })), "a plan hash mismatch between card and launch starts nothing");
    }

    fn def(n: &str) -> ToolDef {
        ToolDef { name: n.into(), description: String::new(), input_schema: json!({}) }
    }

    /// Item 5: a tool, connector or manifest change after evaluation does not change what is launched.
    #[test]
    fn spec_058_e3_s1_what_is_launched_is_the_plan_byte_for_byte_whatever_registers_later() {
        let p = Plan::build(&inv().with_connector("drive"), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::DELPHI, "get_skill")).grant(id(kind::NATIVE, "Read")).grant(id(kind::NATIVE, "Grep")));
        let launch = p.launch(&p.hash()).unwrap();
        // The carrier's own list and the engine's offer, as they stand at launch: a later tool and a later native are in them.
        let carrier: Vec<String> = ["Read", "Grep", "Bash", "WebFetch", "ANewNativeTool"].iter().map(|s| s.to_string()).collect();
        let offered = vec![def("search_kb"), def("get_skill"), def("a_tool_registered_after_evaluation"), def("dispatch_agent")];
        let names = |v: Vec<ToolDef>| v.into_iter().map(|d| d.name).collect::<Vec<_>>();
        assert_eq!(launch.native_tools(&carrier), ["Read", "Grep"]);
        assert_eq!(names(launch.defs(offered.clone())), ["search_kb", "get_skill"]);
        assert!(launch.strict_mcp());
        assert!(!launch.allows_delphi("a_tool_registered_after_evaluation") && !launch.allows_delphi("dispatch_agent"));
        // A connector enabled after evaluation (`drive` was in the inventory, never in the plan) is not named.
        assert!(!launch.allows_connector("drive") && !launch.allows_connector("a-connector-added-later"));
        // The same plan launched twice, and after the inventory grew, is the same launch.
        let later = inv().with_connector("slack").with_engine_tools(["a_tool_registered_after_evaluation"]);
        assert_ne!(later.version(), p.inventory_version);
        assert_eq!(p.launch(&p.hash()).unwrap(), launch);
    }

    #[test]
    fn spec_058_e3_s1_a_launch_token_is_served_only_its_plans_tools() {
        let p = read_plan();
        let launch = p.launch(&p.hash()).unwrap();
        let f = ToolFilter::default();
        f.register("tok", &launch);
        assert!(f.allows("tok", "search_kb"));
        assert!(!f.allows("tok", "spawn_agent_pack") && !f.allows("other", "search_kb"), "another tool, another token: refused by name");
        let all = vec![def("search_kb"), def("spawn_agent_pack"), def("route")];
        assert_eq!(f.table("tok", all.clone()).len(), 1);
        assert!(f.table("unknown", all).is_empty());
        f.revoke("tok");
        assert!(!f.allows("tok", "search_kb"));
    }

    #[test]
    fn spec_058_e3_s1_the_architects_cardless_path_is_refused_while_a_prerequisite_is_unbuilt() {
        const { assert!(!PROPOSE_SPEC_PREREQUISITES_BUILT) };
        let inv = inv().with_engine_tools(["propose_spec"]);
        let p = Plan::build(&inv, Want::new("architect", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::DELPHI, "propose_spec")));
        assert!(matches!(decide(&p, None), Decision::Card { .. }));
        assert_ne!(delphi_class("propose_spec"), Class::Read, "never a read by default");
    }

    #[test]
    fn spec_058_e3_s1_the_inventory_has_a_class_for_every_kind_of_grant_and_a_stable_version() {
        let i = inv();
        for (g, c) in [
            ("native:Read", Class::Read),
            ("delphi:search_kb", Class::Read),
            ("delphi:record_research", Class::Capture),
            ("write:note", Class::Note),
            ("write:governed", Class::GovernedWrite),
            ("write:worktree", Class::WorktreeWrite),
            ("exec:shell-worktree-scoped", Class::Shell),
            ("native:WebFetch", Class::Network),
            ("delegation:agent-dispatch", Class::Delegation),
            ("delphi:spawn_agent_pack", Class::Delegation),
            ("timer:timers", Class::Timer),
            ("connector:claudeai", Class::Connector),
            ("setting:settings", Class::Setting),
        ] {
            assert_eq!(i.class_of(g), Some(c), "{g}");
        }
        assert_eq!(i.version(), inv().version());
        assert_ne!(i.version(), inv().with_connector("x").version());
        assert!(!i.is_empty() && i.len() > 40);
    }

    #[tokio::test]
    async fn spec_058_e3_s1_the_start_takes_the_locks_validates_records_begun_with_the_plan_hash_and_then_spawns() {
        let locks = StartLocks::default();
        let p = read_plan();
        let order = std::sync::Arc::new(Mutex::new(Vec::<String>::new()));
        let (o1, o2) = (order.clone(), order.clone());
        let r = locks
            .begin(
                "sp_1",
                &p,
                &p.hash(),
                |h| async move {
                    o1.lock().unwrap().push(format!("begun {h}"));
                    Ok(())
                },
                |l| async move {
                    tokio::task::yield_now().await;
                    o2.lock().unwrap().push(format!("spawn {}", l.plan_hash));
                    7
                },
            )
            .await;
        assert_eq!(r, Ok(7));
        assert_eq!(*order.lock().unwrap(), [format!("begun {}", p.hash()), format!("spawn {}", p.hash())]);
        // A hash that changed, a record that failed, and trust_deps that are not valid each spawn nothing.
        let spawned = std::sync::atomic::AtomicBool::new(false);
        let go = |_: Launch| async { spawned.store(true, std::sync::atomic::Ordering::SeqCst) };
        assert!(matches!(locks.begin("sp_1", &p, "stale", |_| async { Ok(()) }, go).await, Err(StartError::Launch(_))));
        assert!(matches!(locks.begin("sp_1", &p, &p.hash(), |_| async { Err("log down".to_string()) }, go).await, Err(StartError::Record(_))));
        let mut bad = p.clone();
        bad.trust_deps.principal_items = vec!["x".into(), "x".into()];
        assert!(matches!(locks.begin("sp_1", &bad, &bad.hash(), |_| async { Ok(()) }, go).await, Err(StartError::TrustDeps(_))));
        assert!(!spawned.load(std::sync::atomic::Ordering::SeqCst));
        // The exclusive trust lock excludes a start while it is held.
        let w = locks.trust_exclusive().await;
        let blocked = tokio::time::timeout(std::time::Duration::from_millis(50), locks.begin("sp_1", &p, &p.hash(), |_| async { Ok(()) }, |_| async {})).await;
        assert!(blocked.is_err(), "a start waits for the trust writer");
        drop(w);
    }

    /// Review P1: a start holds its own span's lock, not an engine-wide one: two spans start together, one span's starts are serial,
    /// and the lock is gone before whatever follows the spawn (a connector settle) runs.
    #[tokio::test]
    async fn spec_058_e3_s1_the_start_lock_is_per_span_and_released_after_the_spawn() {
        let locks = std::sync::Arc::new(StartLocks::default());
        let p = read_plan();
        let gate = std::sync::Arc::new(tokio::sync::Notify::new());
        let (l1, p1, g1) = (locks.clone(), p.clone(), gate.clone());
        // Span A's spawn is held open; span B still starts.
        let a = tokio::spawn(async move { l1.begin("sp_a", &p1, &p1.hash(), |_| async { Ok(()) }, |_| async move { g1.notified().await }).await });
        tokio::task::yield_now().await;
        let b = tokio::time::timeout(std::time::Duration::from_millis(500), locks.begin("sp_b", &p, &p.hash(), |_| async { Ok(()) }, |_| async { 2 })).await;
        assert_eq!(b.expect("another span's start is not blocked"), Ok(2));
        // The same span's second start waits for the first.
        let again = tokio::time::timeout(std::time::Duration::from_millis(50), locks.begin("sp_a", &p, &p.hash(), |_| async { Ok(()) }, |_| async {})).await;
        assert!(again.is_err(), "one span's starts are serial");
        gate.notify_one();
        a.await.unwrap().unwrap();
        // Done: nothing is held, and the entry is gone.
        locks.begin("sp_a", &p, &p.hash(), |_| async { Ok(()) }, |_| async {}).await.unwrap();
        assert!(locks.spans.lock().unwrap().is_empty());
    }

    #[test]
    fn spec_058_e3_s1_the_orchestrators_plan_holds_delegation_and_needs_a_card() {
        let p = role_plan("orchestrator");
        assert!(matches!(decide(&p, None), Decision::Card { .. }), "{:?}", p.grants());
    }

    /// Review P1: the closed list matches a grant by kind and identity, and a role's own table, not by class alone.
    #[test]
    fn spec_058_e3_s1_the_closed_list_matches_by_identity_and_the_roles_own_tools_and_a_native_read_is_carded() {
        let card = |w: Want| matches!(decide(&Plan::build(&inv(), w), None), Decision::Card { .. });
        assert!(!card(Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::WRITE, "note")).grant(id(kind::EXEC, "web-search"))));
        // A native tool of class read is not a Delphi read or capture tool: item 3(a) does not list it.
        assert_eq!(inv().class_of("native:Read"), Some(Class::Read));
        assert!(card(Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::NATIVE, "Read"))));
        // An MCP tool that is not on this role's table (the assistant has no capture tools) is carded; an engine tool of the registry is
        // the role's own when the engine offers it, and `read_file` is one (it is on no MCP table).
        assert!(card(Want::new("assistant", Tier::L0).grant(id(kind::DELPHI, "record_research"))));
        let with_read = inv().with_engine_tools(["read_file"]);
        assert!(!matches!(decide(&Plan::build(&with_read, Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "read_file"))), None), Decision::Card { .. }));
        assert!(card(Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "read_file"))), "an inventory that does not offer it never lists it");
        // An unclassified name is a governed write, and a name the lists do not carry is never cardless even when the inventory says read.
        let wide = inv().with_engine_tools(["brand_new_tool"]);
        assert!(matches!(decide(&Plan::build(&wide, Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "brand_new_tool"))), None), Decision::Card { .. }));
        // A manifest execute name of class read that is not a reading scope is carded.
        assert!(card(Want::new("scout", Tier::L0).grant(id(kind::EXEC, "test-runner"))));
    }

    /// Cause B: an engine tool is classed by what its own code does, not carded for being unlisted. A reader holding only these is cardless;
    /// a tool that writes, sends, fetches or delegates is not.
    #[test]
    fn spec_058_e3_s1_engine_tools_are_classed_by_what_they_do() {
        let card = |role: &str, tool: &str| matches!(decide(&Plan::build(&inv().with_engine_tools([tool]), Want::new(role, Tier::L0).grant(id(kind::DELPHI, tool))), None), Decision::Card { .. });
        for t in ["read_file", "read_doc", "list_dir", "search", "check", "kb_search", "recall_memory", "xenia_search", "xenia_help", "external_available", "inspect_system", "strategy_trace", "check_alignment", "verify_source"] {
            assert_eq!(delphi_class(t), Class::Read, "{t}");
        }
        for t in ["note", "name_thread"] {
            assert_eq!(delphi_class(t), Class::Note, "{t}");
        }
        assert_eq!(delphi_class("suggest_rule"), Class::Capture);
        for t in ["read_file", "kb_search", "xenia_help", "note", "name_thread", "suggest_rule", "record_finding"] {
            assert!(!card("strategist", t), "{t} is a read, capture or note tool of the engine");
        }
        for t in ["write_file", "write_report", "ratify_fact", "validate_claims", "propose_admin_action", "run_command", "dispatch_agent", "timer", "change_setting", "raise_decision", "record_change"] {
            assert!(card("strategist", t), "{t} is not a read, capture or note tool");
        }
    }

    /// Review P1: one grant representation. Everything the launch reads is in the hash, and the launch is derived from the grants alone.
    #[test]
    fn spec_058_e3_s1_every_grant_the_launch_exposes_moves_the_plan_hash() {
        let base = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")));
        let base_launch = base.launch(&base.hash()).unwrap();
        for extra in [id(kind::NATIVE, "Grep"), id(kind::DELPHI, "get_skill"), id(kind::CONNECTOR, "claudeai"), id(kind::AUTO_APPROVE, "delegate")] {
            let p = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(extra.clone()));
            assert_ne!(p.hash(), base.hash(), "{extra}");
            assert_ne!(p.grant_set_hash(), base.grant_set_hash(), "{extra}");
            assert_ne!(p.launch(&p.hash()).unwrap(), base_launch, "{extra}");
        }
        assert!(base_launch.strict_mcp() && !base_launch.auto_approve());
        // A connector is an exact identity, and naming one never turns the strict configuration off.
        let conn = Plan::build(&inv().with_connector("drive"), Want::new("scout", Tier::L0).grant(id(kind::CONNECTOR, "drive")));
        let l = conn.launch(&conn.hash()).unwrap();
        assert!(l.strict_mcp() && l.allows_connector("drive") && !l.allows_connector("claudeai") && l.connectors() == ["drive"]);
        assert_eq!(l.extra_native(&["Bash".to_string()]), ["Bash"], "a carrier tool the plan does not name is reported");
    }
}
