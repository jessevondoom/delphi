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
    pub fn canonical(&self) -> Value {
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

/// How a Claude account connector is bound (`specs/058` §24.16 item 6), fixed when the plan is evaluated and never changed after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindMode {
    /// The carrier exposes trusted provider, account or connector-instance metadata: every bound identity value is verified at
    /// evaluation and again at every call.
    Identity,
    /// A carrier version known at evaluation not to expose that metadata (CLI 2.1.348): the exact tool name from the verified account
    /// inventory under the signed-in account. The name is not proof of the account or the instance.
    ExactName,
}

impl BindMode {
    pub fn as_str(self) -> &'static str {
        match self {
            BindMode::Identity => "identity",
            BindMode::ExactName => "exact_name",
        }
    }
}

/// The carriers whose account connectors are bound. The grant id is `connector:<carrier>:<tool>`.
pub const CLAUDE: &str = "claude";

/// One Claude account connector the plan holds: its carrier, exact tool name, binding mode and any bound identity metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Binding {
    pub carrier: String,
    pub tool: String,
    pub mode: BindMode,
    /// The bound identity values (provider, account, instance), empty in exact-name mode.
    pub identity: BTreeMap<String, String>,
}

impl Binding {
    /// An exact-name binding on the Claude carrier.
    pub fn exact_name(tool: &str) -> Binding {
        Binding { carrier: CLAUDE.into(), tool: tool.into(), mode: BindMode::ExactName, identity: BTreeMap::new() }
    }

    /// An identity binding: the tool name and every value the carrier's metadata verified at evaluation.
    pub fn with_identity(tool: &str, identity: &[(&str, &str)]) -> Binding {
        Binding { carrier: CLAUDE.into(), tool: tool.into(), mode: BindMode::Identity, identity: identity.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() }
    }

    /// The grant id.
    pub fn grant(&self) -> String {
        id(kind::CONNECTOR, &format!("{}:{}", self.carrier, self.tool))
    }

    pub fn canonical(&self) -> Value {
        json!({"carrier": self.carrier, "tool": self.tool, "mode": self.mode.as_str(), "identity": self.identity})
    }
}

/// The Claude CLI versions known at evaluation not to expose trusted provider, account or connector-instance metadata on a call. Evidence:
/// the call events this build reads (`can_use_tool` permission requests and `PreToolUse` hook events) carry no identity field on 2.1.348
/// or on 2.1.351. 2.1.351's `mcp_status` does show a `config.id` per connector, but that is start-up report data, not call metadata, so
/// it cannot be compared at call time: those versions bind by exact name, and a `config.id` pinned from a verified discovery is kept as a
/// launch-time precheck (a mismatch withholds that connector).
pub const NO_IDENTITY_METADATA: &[&str] = &["2.1.348", "2.1.351"];

/// The releases whose table row requires a nonempty `config.id` launch pin on every exact-name binding (§24.17 item 2). A row that is
/// in [`NO_IDENTITY_METADATA`] but not here (2.1.348, which reports no launch identifier) documents the absence and binds by name alone.
pub const PIN_REQUIRED: &[&str] = &["2.1.351"];

/// The table row a version line matches (`2.1.351 (Claude Code)` is row `2.1.351`), if the release is listed.
pub fn exe_row(version_line: &str) -> Option<&'static str> {
    let v = version_line.split_whitespace().next()?;
    NO_IDENTITY_METADATA.iter().copied().find(|r| *r == v)
}

/// A launch pin that is usable: present, nonempty, bounded, and made only of identifier characters.
pub fn pin_ok(v: &str) -> bool {
    !v.is_empty() && v.len() <= 128 && v.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'))
}

/// What `stat`/`fstat` says of one file: device, inode, size and modification time. Two reads of the same executable must agree on all
/// of them (§24.17 item 1), so a file replaced by another (even with the same bytes) is not the one the plan was evaluated against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct FileId {
    pub dev: u64,
    pub ino: u64,
    pub size: u64,
    pub mtime_ns: i128,
    /// Change time: moves on a rename-over, a chmod or a content write, and cannot be set back from userland.
    pub ctime_ns: i128,
}

fn file_id_of(m: &std::fs::Metadata) -> FileId {
    use std::os::unix::fs::MetadataExt;
    FileId { dev: m.dev(), ino: m.ino(), size: m.size(), mtime_ns: i128::from(m.mtime()) * 1_000_000_000 + i128::from(m.mtime_nsec()), ctime_ns: i128::from(m.ctime()) * 1_000_000_000 + i128::from(m.ctime_nsec()) }
}

/// `stat` of a path now.
pub fn stat_file(path: &str) -> Option<FileId> {
    std::fs::metadata(path).ok().map(|m| file_id_of(&m))
}

/// The Claude executable one plan was evaluated against (§24.17 item 1): its canonical path, device and inode, content hash, the version
/// it reported and the table row that version matched. Path, hash, version and row are in the plan hash; the launch rechecks the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExeIdentity {
    pub path: String,
    pub sha256: String,
    pub version: String,
    pub row: String,
    /// `fstat` of the file the hash was read from.
    pub file: FileId,
}

impl ExeIdentity {
    pub fn canonical(&self) -> Value {
        json!({"path": self.path, "sha256": self.sha256, "version": self.version, "row": self.row})
    }

    /// Whether this release's table row requires a nonempty `config.id` launch pin on every binding. Read from the row recorded here.
    pub fn pin_required(&self) -> bool {
        PIN_REQUIRED.contains(&self.row.as_str())
    }
}

/// Resolve a program (a path, or a name looked up on `PATH`) to its canonical path.
fn resolve_exe(program: &str) -> Option<std::path::PathBuf> {
    let candidate = if program.contains('/') {
        std::path::PathBuf::from(program)
    } else {
        std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(program)).find(|p| p.is_file())?
    };
    std::fs::canonicalize(candidate).ok()
}

/// Open the canonical path, hash the bytes read from that descriptor, and `fstat` it before and after the read: a file that changed while
/// it was read yields nothing. The ctime is returned for the memo key only.
fn open_hash(path: &std::path::Path) -> Option<(String, FileId, i128)> {
    use std::io::Read;
    use std::os::unix::fs::MetadataExt;
    let mut f = std::fs::File::open(path).ok()?;
    let m = f.metadata().ok()?;
    let (mut h, mut buf) = (Sha256::new(), vec![0u8; 1 << 16]);
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    let after = f.metadata().ok()?;
    let ctime = |m: &std::fs::Metadata| i128::from(m.ctime()) * 1_000_000_000 + i128::from(m.ctime_nsec());
    if file_id_of(&m) != file_id_of(&after) || ctime(&m) != ctime(&after) {
        return None;
    }
    Some((hex(&h.finalize()), file_id_of(&m), ctime(&m)))
}

/// A program resolved once: canonical path, content hash and the `fstat` of the file that was hashed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedExe {
    pub path: String,
    pub sha256: String,
    pub file: FileId,
}

type MemoKey = (String, FileId, i128);
static EXE_MEMO: Mutex<Option<HashMap<MemoKey, String>>> = Mutex::new(None);

/// Resolve a program once. With `fresh` the file is always read and hashed (the launch); otherwise a hash remembered for the same path,
/// device, inode, size, mtime and ctime is reused (a multi-hundred-megabyte binary is not read for every evaluation). Every fresh read
/// replaces what the memo held for that key, so a fresh check that disagrees with the memo invalidates it.
pub fn resolve_exe_identity(program: &str, fresh: bool) -> Option<ResolvedExe> {
    use std::os::unix::fs::MetadataExt;
    let path = resolve_exe(program)?;
    let p = path.to_string_lossy().into_owned();
    if !fresh {
        let m = std::fs::metadata(&path).ok()?;
        let key = (p.clone(), file_id_of(&m), i128::from(m.ctime()) * 1_000_000_000 + i128::from(m.ctime_nsec()));
        if let Some(h) = EXE_MEMO.lock().ok()?.as_ref().and_then(|m| m.get(&key)) {
            return Some(ResolvedExe { path: p, sha256: h.clone(), file: key.1 });
        }
    }
    let (sha256, file, ctime) = open_hash(&path)?;
    EXE_MEMO.lock().ok()?.get_or_insert_with(HashMap::new).insert((p.clone(), file, ctime), sha256.clone());
    Some(ResolvedExe { path: p, sha256, file })
}

/// The canonical path and the content hash of a program, hashed now: nothing is cached. The launch recheck uses this.
pub fn exe_path_and_fresh_hash(program: &str) -> Option<(String, String)> {
    resolve_exe_identity(program, true).map(|r| (r.path, r.sha256))
}

/// The canonical path and content hash of a program for an evaluation (see [`resolve_exe_identity`]).
pub fn exe_path_and_hash(program: &str) -> Option<(String, String)> {
    resolve_exe_identity(program, false).map(|r| (r.path, r.sha256))
}

/// §24.17 item 1: why the executable about to start is not the one `plan` was evaluated against (path, content, or the file's device,
/// inode, size and modification time differ), or `None` when it is the same one or the plan holds no connector binding. Always hashes
/// the file now: nothing is cached at launch.
pub fn exe_drift(plan: &Plan, program: &str) -> Option<String> {
    let want = plan.exe()?;
    match resolve_exe_identity(program, true) {
        None => Some("it cannot be resolved or read now".into()),
        Some(r) if r.path != want.path => Some(format!("its path is now {}, not {}", r.path, want.path)),
        Some(r) if r.sha256 != want.sha256 => Some("its content changed after the plan was evaluated".into()),
        Some(r) if r.file != want.file => Some("its file (device, inode, size or modification time) is not the one the plan was evaluated against".into()),
        Some(_) => None,
    }
}

/// A cheap `stat` recheck of the canonical path against the file the plan recorded: used just before the spawn and again right after it.
pub fn exe_stat_drift(path: &str, file: FileId) -> Option<String> {
    match stat_file(path) {
        None => Some("it cannot be read now".into()),
        Some(now) if now != file => Some("its device, inode, size or modification time changed".into()),
        Some(_) => None,
    }
}

/// The identity of the Claude executable the host selected (`program` is the trusted host setting, never project or child input), with the
/// version it reports. The program is resolved once (canonical path, device and inode, hash from the opened file); the version is read
/// from that same resolved file, and the file must still be the one hashed afterwards. `None` when it cannot be resolved, hashed or read.
/// The `row` is the table row the version matches, empty for a release the table does not list (identity mode keeps its bindings there;
/// exact-name mode needs the row and the caller refuses without it).
pub fn exe_identity(program: &str) -> Option<ExeIdentity> {
    let r = resolve_exe_identity(program, false)?;
    let version = claude_version_of(&r.path, &r.sha256)?;
    if stat_file(&r.path) != Some(r.file) {
        return None;
    }
    let row = exe_row(&version).unwrap_or("").to_string();
    Some(ExeIdentity { path: r.path, sha256: r.sha256, version, row, file: r.file })
}

/// The binding mode for a CLI version line (`2.1.351 (Claude Code)`), fixed at evaluation from the version alone. A version in
/// [`NO_IDENTITY_METADATA`] binds by exact name. Any other version binds by identity, whatever stored evidence shows: exact-name mode is
/// never inferred from absent fields, so on such a version a call with no identity metadata is refused. An unreadable version has no mode.
pub fn claude_binding_mode(version_line: Option<&str>) -> Option<BindMode> {
    let v = version_line?.split_whitespace().next()?;
    if !v.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(if NO_IDENTITY_METADATA.contains(&v) { BindMode::ExactName } else { BindMode::Identity })
}

/// The stored evidence one evaluation may use: this executable's, at this version, from this seat. Evidence is never pooled across
/// seats, executables or versions (§24.16 item 6); it only plans which connectors to offer, and each launch verifies its own.
pub fn evidence_for(seats: &[crate::inventory::SeatRecord], executable: &str, version_line: Option<&str>, endpoint: Option<&str>) -> Vec<crate::inventory::SeatRecord> {
    let v = version_line.and_then(|l| l.split_whitespace().next());
    seats
        .iter()
        .filter(|r| r.harness == "claude" && r.executable.as_deref() == Some(executable) && r.cli_version.as_deref().and_then(|l| l.split_whitespace().next()) == v && endpoint.is_none_or(|e| r.endpoint_id == e))
        .cloned()
        .collect()
}

/// The key a seat's "gate not verified" failure is recorded under: the seat and the executable, so another seat or executable is not affected.
pub fn seat_key(seat: &str, executable: &str) -> String {
    format!("{seat}|{executable}")
}

/// The one name normalisation of server and tool names (every non-alphanumeric character as `_`), shared by discovery and the launch check.
pub fn norm_server(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect()
}

/// What one launch's own `mcp_status` report verified of the planned connector bindings (§24.16 item 6).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LaunchVerdict {
    /// Tool name to the identity this process reported for the connector that carries it: the only tools a call may name.
    pub verified: BTreeMap<String, BTreeMap<String, String>>,
    /// `(tool, why)` for each planned connector this process did not confirm: missing, ambiguous, not an account connector, not
    /// connected, lacking the tool, or (identity mode) not carrying the bound identity.
    pub refused: Vec<(String, String)>,
    /// `(server, status)` as reported.
    pub servers: Vec<(String, String)>,
}

/// Verify the planned bindings against what this process itself reported. A planned connector that is not exactly one connected
/// `claudeai` server offering that tool is refused; a bound identity must match the one reported, value for value.
pub fn verify_launch(planned: &[Binding], reported: &[crate::harness::ReportedServer]) -> LaunchVerdict {
    verify_launch_with(planned, reported, false)
}

/// [`verify_launch`] under the pin policy of the table row the plan recorded (§24.17 item 2). With `pin_required` (a 2.1.351 row) every
/// binding must hold a nonempty valid `config.id` and this process must report that same one, whatever else the binding's map holds; a
/// tool the server lists more than once, or not at all, is refused.
pub fn verify_launch_with(planned: &[Binding], reported: &[crate::harness::ReportedServer], pin_required: bool) -> LaunchVerdict {
    let mut out = LaunchVerdict { servers: reported.iter().map(|s| (s.name.clone(), s.status.clone())).collect(), ..Default::default() };
    for b in planned.iter().filter(|b| b.carrier == CLAUDE) {
        let Some((server, bare)) = b.tool.strip_prefix("mcp__").and_then(|r| r.split_once("__")) else {
            out.refused.push((b.tool.clone(), "not an MCP tool name".into()));
            continue;
        };
        let same: Vec<&crate::harness::ReportedServer> = reported.iter().filter(|s| norm_server(&s.name) == server).collect();
        let offered = |s: &crate::harness::ReportedServer| s.tools.iter().filter(|t| *t == bare || norm_server(t) == norm_server(bare)).count();
        let pinned = b.identity.get("config.id").is_some_and(|v| pin_ok(v));
        let why = match same.as_slice() {
            [] => Some("this process did not report the server".to_string()),
            [s] if s.source.as_deref() != Some("claudeai") => Some(format!("the server's source is {:?}, not an account connector", s.source)),
            [s] if s.status != "connected" => Some(format!("the server is {}", s.status)),
            [s] if offered(s) == 0 => Some("the server does not offer the tool".to_string()),
            [s] if offered(s) > 1 => Some("the server lists the tool more than once".to_string()),
            [_] if pin_required && !pinned => Some("this release requires a nonempty launch pin and the binding holds none".to_string()),
            [s] if pin_required && !s.identity.get("config.id").is_some_and(|v| pin_ok(v)) => Some("this process reported no usable launch pin".to_string()),
            [s] if (b.mode == BindMode::Identity && b.identity.is_empty()) || b.identity.iter().any(|(k, v)| s.identity.get(k) != Some(v)) => Some("the identity this process reported is not the bound one".to_string()),
            [_] => None,
            _ => Some("the server was reported more than once".to_string()),
        };
        match (why, same.as_slice()) {
            (None, [s]) => {
                out.verified.insert(b.tool.clone(), s.identity.clone());
            }
            (Some(w), _) => out.refused.push((b.tool.clone(), w)),
            _ => {}
        }
    }
    out
}

/// The `mcp__claude_ai_*` tools the account's seats reported (a seat's last launch that loaded the connectors, or its tool list), bound in
/// the mode [`claude_binding_mode`] gives. An identity binding carries the identity fields of the connector server the tool belongs to
/// (matched by name with every non-alphanumeric character as `_`); a tool whose server showed none is not named.
pub fn claude_bindings_from(version_line: Option<&str>, seats: &[crate::inventory::SeatRecord]) -> Vec<Binding> {
    let Some(mode) = claude_binding_mode(version_line) else { return vec![] };
    let norm = |s: &str| -> String { s.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect() };
    let mut tools: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut identity: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    let mut dup: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut dup_tools: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for seat in seats.iter().filter(|r| r.harness == "claude") {
        // A tool or a server the record lists twice is ambiguous, whatever the two records say: it stays visible here, and no binding rests on it.
        for list in [&seat.tools, &seat.connector_tools] {
            let mut once: std::collections::BTreeSet<&String> = Default::default();
            for t in list.iter().filter(|t| t.starts_with("mcp__claude_ai_")) {
                if !once.insert(t) {
                    dup_tools.insert(t.clone());
                }
            }
        }
        tools.extend(seat.tools.iter().chain(seat.connector_tools.iter()).filter(|t| t.starts_with("mcp__claude_ai_")).cloned());
        let mut listed: std::collections::BTreeSet<String> = Default::default();
        for (server, fields) in &seat.connector_identity {
            let fields: BTreeMap<String, String> = fields.iter().filter(|(k, _)| k.as_str() != crate::harness::SOURCE_FIELD).map(|(k, v)| (k.clone(), v.clone())).collect();
            if !listed.insert(norm(server)) || identity.get(&norm(server)).is_some_and(|old| *old != fields) {
                dup.insert(norm(server));
            }
            identity.insert(norm(server), fields);
        }
    }
    tools.retain(|t| !dup_tools.contains(t) && t.strip_prefix("mcp__").and_then(|r| r.split_once("__")).is_none_or(|(s, _)| !dup.contains(s)));
    match mode {
        // Exact-name: the tool name is the binding; a pinned identity from a verified discovery rides along as the launch-time precheck.
        // The stored evidence for this version carries a `config.id` (2.1.351 reports one): a connector then needs a non-empty pinned
        // `config.id`, so an empty pin withholds it. A version whose evidence has none (2.1.348) binds by name alone, as before.
        BindMode::ExactName => {
            let pin_required = version_line.and_then(|l| l.split_whitespace().next()).is_some_and(|v| PIN_REQUIRED.contains(&v));
            // A server the inventory lists twice with different identity is ambiguous: no binding rests on it (§24.17 item 2).
            tools
                .iter()
                .map(|t| {
                    let pinned = t.strip_prefix("mcp__").and_then(|r| r.split_once("__")).and_then(|(s, _)| identity.get(s)).cloned().unwrap_or_default();
                    Binding { carrier: CLAUDE.into(), tool: t.clone(), mode: BindMode::ExactName, identity: pinned }
                })
                .filter(|b| !pin_required || b.tool.strip_prefix("mcp__").and_then(|r| r.split_once("__")).is_some_and(|(s, _)| !dup.contains(s)))
                .filter(|b| !pin_required || b.identity.get("config.id").is_some_and(|v| pin_ok(v)))
                .collect()
        }
        BindMode::Identity => tools
            .iter()
            .filter_map(|t| {
                let server = t.strip_prefix("mcp__")?.split_once("__")?.0;
                let fields = identity.get(server).filter(|f| !f.is_empty())?;
                Some(Binding { carrier: CLAUDE.into(), tool: t.clone(), mode: BindMode::Identity, identity: fields.clone() })
            })
            .collect(),
    }
}

/// The installed Claude CLI's version line: the program is resolved, and the version is read from that canonical file.
pub fn claude_version(program: &str) -> Option<String> {
    let (path, hash) = exe_path_and_hash(program)?;
    claude_version_of(&path, &hash)
}

/// The version line a resolved executable reports, run from its canonical path and remembered by canonical path and content hash: the
/// same bytes at the same path report the same version, and an in-place upgrade (same path, new content) is a new key. A read that
/// failed is not remembered for more than a minute.
pub fn claude_version_of(path: &str, sha256: &str) -> Option<String> {
    type Seen = HashMap<(String, String), (std::time::Instant, Option<String>)>;
    static CACHE: Mutex<Option<Seen>> = Mutex::new(None);
    let key = (path.to_string(), sha256.to_string());
    if let Some((at, v)) = CACHE.lock().ok()?.as_ref().and_then(|m| m.get(&key)) {
        if v.is_some() || at.elapsed() < std::time::Duration::from_secs(60) {
            return v.clone();
        }
    }
    let v = crate::capabilities::cli_version_bounded(path, crate::capabilities::VERSION_PROBE_SECS);
    CACHE.lock().ok()?.get_or_insert_with(HashMap::new).insert(key, (std::time::Instant::now(), v.clone()));
    v
}

/// What the evaluated binding says about one call, before anything is forwarded, read or asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectorCall<'a> {
    /// The call matches one unambiguous binding in its recorded mode.
    Bound(&'a Binding),
    /// Refused, with why.
    Refused(String),
}

/// The fail-closed pre-effect gate over every non-Delphi MCP call (§24.16): the call must match one evaluated binding, by exact tool
/// name, route to a Claude account connector, and (in identity mode) carry every bound identity value unchanged. `servers` are the
/// MCP servers the CLI reported at start; a server it reported twice, or not at all, is not an unambiguous route. A mismatch never
/// switches the binding's mode or resolves a replacement.
pub fn gate_connector_call<'a>(bindings: &'a [Binding], tool: &str, servers: Option<&[(String, String)]>, presented: &BTreeMap<String, String>) -> ConnectorCall<'a> {
    let matching: Vec<&Binding> = bindings.iter().filter(|b| b.carrier == CLAUDE && b.tool == tool).collect();
    let [b] = matching.as_slice() else {
        return ConnectorCall::Refused(if matching.is_empty() { format!("`{tool}` is not a connector tool this plan names") } else { format!("`{tool}` matches more than one binding") });
    };
    // The route: `mcp__claude_ai_<Server>__<tool>` is the account's connector, and its server is reported once.
    let Some(server) = tool.strip_prefix("mcp__").and_then(|r| r.split_once("__")).map(|(s, _)| s) else {
        return ConnectorCall::Refused(format!("`{tool}` is not an MCP tool name"));
    };
    if !server.starts_with("claude_ai_") {
        return ConnectorCall::Refused(format!("`{tool}` does not route to a Claude account connector"));
    }
    // This process's own report is required: a missing list is a refusal, not a skipped check.
    let Some(servers) = servers else {
        return ConnectorCall::Refused("this launch's server report is missing".into());
    };
    let n = servers.iter().filter(|(s, _)| norm_server(s) == server).count();
    if n != 1 {
        return ConnectorCall::Refused(format!("the server `{server}` was reported {n} times: the call does not route to one account connector"));
    }
    if b.mode == BindMode::Identity {
        if b.identity.is_empty() {
            return ConnectorCall::Refused("an identity binding holds no identity value".into());
        }
        for (k, want) in &b.identity {
            match presented.get(k) {
                None => return ConnectorCall::Refused(format!("the call carries no `{k}` identity and the binding is bound to it")),
                Some(have) if have.is_empty() => return ConnectorCall::Refused(format!("the call's `{k}` identity cannot be verified")),
                Some(have) if have != want => return ConnectorCall::Refused(format!("the call's `{k}` identity is not the one the plan bound")),
                Some(_) => {}
            }
        }
    }
    ConnectorCall::Bound(b)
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
    /// Grants asked for that are not eligible (absent from the inventory, withheld from this launch mode or tier). They are not in the
    /// plan: eligibility comes before `decide`, and neither a card nor a standing match restores one.
    unlisted: Vec<String>,
    /// Grants the launch cannot run without (`Want::required`) that were not eligible. A plan with any is refused.
    refused: Vec<String>,
    grants: BTreeMap<String, Class>,
    /// The Claude account connectors the plan holds, with their binding mode and bound identity.
    bindings: BTreeMap<String, Binding>,
    /// The executable the connector bindings were evaluated against; `None` when the plan holds no binding.
    exe: Option<ExeIdentity>,
    /// Set for a launch the talk-only dispatch card judged (`specs/058` §24.20.2 item 10): the final start runs [`launch_gate`] again.
    /// Not part of the hash: it is how the launch is judged, not what it holds.
    gated: bool,
}

/// The launch mode an eligibility rule reads (§24.16: "the carrier, span mode, ceiling or another governing rule").
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mode {
    pub readonly: bool,
    pub toolless: bool,
    pub forge: bool,
    pub granted: bool,
    pub builder: bool,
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
    /// Grants the launch cannot run without: one that is not eligible refuses the launch.
    pub required: Vec<String>,
    /// The Claude account connectors the evaluation verified, each with its binding mode.
    pub bindings: Vec<Binding>,
    /// The Claude executable the bindings were evaluated against (§24.17 item 1); part of the plan only when a binding is.
    pub exe: Option<ExeIdentity>,
    pub mode: Mode,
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
            refused: vec![],
            grants: BTreeMap::new(),
            bindings: BTreeMap::new(),
            exe: None,
            gated: false,
        };
        let mode = want.mode;
        // E4's restricted paths (a source ceiling or pointer handoffs) hold no grant that acts: they are judged before the parity table,
        // so a parity row never makes one eligible. The grant is left out of the plan, and refuses the launch if it was required.
        let restricted = p.source_ceiling.is_some() || !p.pointer_ids.is_empty();
        let mut grants = want.grants;
        grants.extend(want.bindings.iter().map(Binding::grant));
        for g in grants {
            let class = inv.class_of(&g);
            if class.is_none() || withheld(&g, mode) || (restricted && e4_ineligible(&g, class)) {
                p.unlisted.push(g);
                continue;
            }
            p.grants.insert(g, class.unwrap_or(Class::Connector));
        }
        for b in want.bindings {
            if p.grants.contains_key(&b.grant()) {
                p.bindings.insert(b.grant(), b);
            }
        }
        // §24.17 item 1: the executable is part of the plan only with a binding that rests on it.
        p.exe = if p.bindings.is_empty() { None } else { want.exe };
        p.refused = want.required.into_iter().filter(|g| !p.grants.contains_key(g)).collect();
        for l in [&mut p.pointer_ids, &mut p.unlisted, &mut p.refused] {
            l.sort();
            l.dedup();
        }
        p
    }

    pub fn role(&self) -> &str {
        &self.role
    }

    /// The strict-MCP plan derived from this one (round 7, item 1): the same plan with the Claude account-connector bindings (their grants
    /// and the executable that rested on them) removed, nothing else changed. It is asserted to be a subset (every grant of the result is
    /// one of this plan's, none was added, the tier and the scope are unchanged); a result that is not one is `None`, and the caller
    /// refuses. A plan with no binding derives itself.
    pub fn strict_derived(&self) -> Option<Plan> {
        let mut s = self.clone();
        for g in self.bindings.keys() {
            s.grants.remove(g);
        }
        s.bindings.clear();
        s.exe = None;
        let subset = s.grants.iter().all(|(g, c)| self.grants.get(g) == Some(c)) && s.grants.len() + self.bindings.len() == self.grants.len() && s.start_tier == self.start_tier && s.role == self.role && s.scope == self.scope && s.payload_hash == self.payload_hash && s.pointer_ids == self.pointer_ids && s.unlisted == self.unlisted && s.refused == self.refused;
        subset.then_some(s)
    }

    pub fn start_tier(&self) -> Tier {
        self.start_tier
    }

    pub fn unlisted(&self) -> &[String] {
        &self.unlisted
    }

    /// Required grants that were not eligible: the launch is refused.
    pub fn refused(&self) -> &[String] {
        &self.refused
    }

    /// The Claude account connectors the plan holds, sorted by grant.
    pub fn bindings(&self) -> Vec<Binding> {
        self.bindings.values().cloned().collect()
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
        // A connector with a binding carries its carrier, exact tool name, mode and bound identity in the same entry.
        let g: Vec<Value> = self.grants.iter().map(|(k, c)| match self.bindings.get(k) {
            Some(b) => json!([k, c.as_str(), b.canonical()]),
            None => json!([k, c.as_str()]),
        }).collect();
        json!(g)
    }

    /// The hash of the canonical grant set (E4 item 7 cites it): the grants and their classes, and nothing else.
    pub fn grant_set_hash(&self) -> String {
        hex(&Sha256::digest(self.grant_set().to_string().as_bytes()))
    }

    pub fn canonical(&self) -> Value {
        json!({
            "role": self.role,
            "start_tier": self.start_tier.as_str(),
            "grant_set": self.grant_set(),
            "unlisted": self.unlisted,
            "refused": self.refused,
            "payload_hash": self.payload_hash,
            "pointer_ids": self.pointer_ids,
            "workspace": self.scope.workspace,
            "project": self.scope.project,
            "mission": self.scope.mission,
            "source_ceiling": self.source_ceiling.map(|t| t.as_str()),
            "trust_deps": self.trust_deps.canonical(),
            "inventory_version": self.inventory_version,
            "executable": self.exe.as_ref().map(ExeIdentity::canonical),
        })
    }

    /// The executable the plan's connector bindings were evaluated against, if it holds a binding.
    pub fn exe(&self) -> Option<&ExeIdentity> {
        self.exe.as_ref()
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
        let claude_prefix = format!("{CLAUDE}:");
        let connectors = set(kind::CONNECTOR).into_iter().filter(|c| !c.starts_with(&claude_prefix)).collect();
        Ok(Launch { plan_hash: now, native: set(kind::NATIVE), delphi: set(kind::DELPHI), connectors, claude_bindings: self.bindings(), auto_approve: !self.names(kind::AUTO_APPROVE).is_empty() })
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
    claude_bindings: Vec<Binding>,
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

    /// `--strict-mcp-config` stays on unless the plan holds a Claude account connector, which the CLI can load only without it
    /// (§24.16 item 6). The caller turns it off only when the fail-closed pre-effect gate is established for the launch.
    pub fn strict_mcp(&self) -> bool {
        self.claude_bindings.is_empty()
    }

    /// The Claude account connectors the plan holds, each with its carrier, exact tool name, binding mode and bound identity.
    pub fn claude_bindings(&self) -> &[Binding] {
        &self.claude_bindings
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
    /// A grant the launch needs is not eligible: nothing starts, and neither a card nor a standing match restores it.
    Refuse { grants: Vec<String> },
}

impl Decision {
    pub fn as_str(&self) -> &'static str {
        match self {
            Decision::NoCard => "no_card",
            Decision::Standing { .. } => "standing",
            Decision::Card { .. } => "card",
            Decision::Refuse { .. } => "refuse",
        }
    }
}

/// E4 (§24.16 item 6 "E4 first"): the grants that act or reach outside Delphi are not held by a plan on one of E4's restricted paths
/// (a source ceiling, or pointer handoffs), whatever the parity table says for the role.
fn e4_ineligible(grant: &str, class: Option<Class>) -> bool {
    // Judged by what the grant does (rounds 9 and 10), across every grant kind: a network, shell, worktree-write, outbound, delegation,
    // timer, setting or connector effect (`native:search_web`, `native:Bash`, `delphi:timer`, `timer:timers`) is not held on a
    // restricted path, whatever its kind or name.
    if matches!(class, Some(Class::Shell | Class::Network | Class::Outbound | Class::Delegation | Class::Timer | Class::Setting | Class::Connector | Class::WorktreeWrite | Class::GovernedWrite)) {
        return true;
    }
    if let (Some((kind::NATIVE, _)), Some(c)) = (grant.split_once(':'), class) {
        return !matches!(c, Class::Read | Class::Capture | Class::Note);
    }
    let Some((k, name)) = grant.split_once(':') else { return false };
    match k {
        kind::EXEC | kind::AUTO_APPROVE | kind::CONNECTOR | kind::SETTING | kind::DELEGATION | kind::TIMER => true,
        kind::WRITE => name != "note",
        _ => false,
    }
}

/// Is this grant withheld from this launch? Eligibility (§24.16): the carrier, span mode or tier does not permit it, so it is left out
/// of the plan before `decide` runs.
fn withheld(grant: &str, mode: Mode) -> bool {
    let Some((k, name)) = grant.split_once(':') else { return false };
    match k {
        // The account's connectors are for a Claude seat that acts: not a sensor, a talk-only or forge reader, a tool-less seat, a
        // read-only span, a Builder (it keeps its own tool set) or a run that holds an operator authorization.
        kind::CONNECTOR if name.starts_with(&format!("{CLAUDE}:")) => mode.readonly || mode.toolless || mode.forge || mode.granted || mode.builder,
        kind::AUTO_APPROVE => mode.readonly || mode.toolless || mode.granted || mode.builder,
        _ => false,
    }
}

/// Add one Claude account connector tool the verified account inventory holds, as a connector-class grant.
impl Inventory {
    pub fn with_claude_connector(mut self, tool: &str) -> Inventory {
        self.entries.insert(Binding::exact_name(tool).grant(), Class::Connector);
        self
    }
}

/// Item 3(a): is every grant on the closed list? Delphi's read and capture tools, local notes and drafts, reading scopes, the
/// reading native tools, and (for the `architect` only, once built) `propose_spec`. Anything else, a grant not in the inventory
/// included, is not.
fn closed_list(plan: &Plan) -> bool {
    plan.off_list().is_empty()
}

impl Plan {
    /// This plan, to be judged by [`launch_gate`] again at its final start (before `span.begun`, before any child effect).
    pub fn with_launch_gate(mut self) -> Plan {
        self.gated = true;
        self
    }

    /// Whether the final start runs [`launch_gate`].
    pub fn launch_gated(&self) -> bool {
        self.gated
    }

    /// The grants that are not an exact row of the parity table (`parity::rows`), for this role. `propose_spec` is the one other
    /// cardless grant, under item 4's unchanged prerequisites. Any other, an account connector included, needs a card.
    pub fn off_list(&self) -> Vec<String> {
        self.off_list_at("any", "any")
    }

    /// [`Plan::off_list`] for a launch's carrier (`claude`, `agy`, `copilot`, `codex`) and mode (`standard` or `none`): a row applies
    /// only where all four of grant, role, carrier and mode match (§24.16 item 6). With `any` it is the envelope check.
    pub fn off_list_at(&self, carrier: &str, mode: &str) -> Vec<String> {
        self.grants
            .keys()
            .filter(|g| {
                if g.as_str() == "delphi:propose_spec" {
                    return !(self.role == "architect" && PROPOSE_SPEC_PREREQUISITES_BUILT);
                }
                // A planned account connector is bound by its evaluated binding, and each call is gated against it before any effect.
                if self.bindings.contains_key(g.as_str()) {
                    return false;
                }
                // A connector the operator configured for this role (not a Claude account connector, which is bound above) is a row of
                // main's behaviour for a reading role: no launch card, and every call to it still runs the engine's connector gate (the
                // role's `connectors` list, `connector_reads`, taint and the Red card of a call that may write). §24.16 item 6 parity.
                if let Some(name) = g.strip_prefix("connector:") {
                    if !name.starts_with(&format!("{CLAUDE}:")) && self.role != "builder" {
                        return false;
                    }
                }
                !crate::parity::covers_at(g, &self.role, carrier, mode)
            })
            .cloned()
            .collect()
    }

    /// The grants this launch's carrier and mode actually expose, judged against the parity table: the one set that exposure, the parity
    /// check and call-time enforcement all read. A grant the carrier does not carry (Claude's auto-approval on another carrier, a Claude
    /// account connector, a native tool the carrier has no name for) is not exposed and so is not judged; a Builder on Antigravity
    /// exposes its file and shell tools through the hook's ask path whatever the plan names, so the plan must hold `write:worktree`.
    pub fn projected_off_list(&self, carrier: &str, mode: &str, native_exposed: &[String], agy_builder: bool) -> Vec<String> {
        let mut off: Vec<String> = self
            .off_list_at(carrier, mode)
            .into_iter()
            .filter(|g| match g.split_once(':') {
                Some((kind::NATIVE, n)) => native_exposed.iter().any(|c| c == n),
                Some((kind::AUTO_APPROVE, _)) => carrier == CLAUDE,
                Some((kind::CONNECTOR, n)) if n.starts_with(&format!("{CLAUDE}:")) => carrier == CLAUDE,
                _ => true,
            })
            .collect();
        if agy_builder && !self.grants.contains_key("write:worktree") {
            off.push("write:worktree".into());
        }
        off
    }
}

/// Item 3(b): the standing entry matches only when the grant-set hash is equal, there is no `source_ceiling`, and `trust_deps` holds
/// no principal item, no source entry and a lineage that is not `unknown`. `specs/058` §24.19 rule 4(c) (E6-S1): nor when the plan starts
/// below the acting threshold, so a standing entry never waives the card of a plan launched from a tainted turn. That bar is the start
/// tier, not a `source_ceiling`, which would strip the grants rule 5 keeps (`e4_ineligible`).
fn standing_matches(plan: &Plan, s: &Standing) -> bool {
    s.grant_set_hash == plan.grant_set_hash()
        && plan.start_tier >= crate::session::ACTING_THRESHOLD
        && plan.source_ceiling.is_none()
        && plan.trust_deps.principal_items.is_empty()
        && plan.trust_deps.source_entries.is_empty()
        && plan.trust_deps.lineage.is_some()
}

/// What the same-seat strict retry does with its own fresh plan (round 6, item 3): the plan is decided on its own hash. No card launches it,
/// a card is raised the normal way for that hash and nothing starts unapproved, and a refusal starts nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrictRetry {
    Launch,
    NeedsCard,
    Refuse,
}

pub fn strict_retry_decision(plan: &Plan) -> StrictRetry {
    match decide(plan, None) {
        Decision::NoCard => StrictRetry::Launch,
        Decision::Refuse { .. } => StrictRetry::Refuse,
        Decision::Card { .. } | Decision::Standing { .. } => StrictRetry::NeedsCard,
    }
}

/// The one decision step, on both paths (item 3). Spec 106's capability card is never consulted.
pub fn decide(plan: &Plan, standing: Option<&Standing>) -> Decision {
    // Eligibility comes first (§24.16): an ineligible grant the launch needs is refused, whatever else holds.
    if !plan.refused.is_empty() {
        return Decision::Refuse { grants: plan.refused.clone() };
    }
    if closed_list(plan) {
        return Decision::NoCard;
    }
    if let Some(s) = standing.filter(|s| standing_matches(plan, s)) {
        return Decision::Standing { id: s.id.clone(), version: s.version };
    }
    Decision::Card { plan_hash: plan.hash() }
}

/// What the team capability card (`specs/106` §16, A5) says about a launch card for `role`, from the role's possible plans, each decided
/// by [`decide`]: the plan its manifest gives, and the read-only span's plan (the manifest with no write scope and only `agent-dispatch`
/// and `org-context` left of `execute`, as `plan_of_child` narrows it). Never a bare `no`: approval depends on the plan and on whether a
/// principal-admitted item is in context. The label is advice and decides nothing; the launcher decides from the evaluated plan.
pub fn card_need(role: &str, m: &AgentManifest) -> &'static str {
    let carded = |m: &AgentManifest| {
        let p = Plan::build(&Inventory::current(), Want::from_manifest(role, Tier::L0, m));
        (matches!(decide(&p, None), Decision::Card { .. }), p)
    };
    let (full_carded, full) = carded(m);
    if !full_carded {
        return "no, read-only plan";
    }
    let mut read_only = m.clone();
    read_only.write = Vec::new();
    read_only.execute.retain(|e| e == "agent-dispatch" || e == "org-context");
    if carded(&read_only).0 {
        return "always";
    }
    let only_worktree_or_shell = full.off_list().iter().all(|g| matches!(full.class_of(g), Some(Class::WorktreeWrite | Class::Shell)));
    if only_worktree_or_shell {
        "yes, if the plan writes the worktree or uses a shell"
    } else {
        "depends on the plan; see the card"
    }
}

/// The wait before an account-connector discovery that failed is tried again: 30 s, doubling each failure, to at most 10 minutes.
pub fn discovery_delay(prev: Option<std::time::Duration>) -> std::time::Duration {
    use std::time::Duration;
    match prev {
        None => Duration::from_secs(30),
        Some(p) => (p * 2).min(Duration::from_secs(600)),
    }
}

/// What the API-to-harness fallback launches (round 12): the plan the launcher is handed, which it launches exactly and never rebuilds.
#[derive(Debug, Clone)]
pub enum FallbackPlan {
    /// The plan evaluated again for the Claude seat (its connector bindings, a new hash), because it needs no card: it launches with the
    /// gate and the same-seat strict retry.
    Gated(Plan),
    /// A plan with no connector binding: the API plan's own grants when it needs a card to add the connectors, or, with no API plan (a
    /// resumed span), the plan evaluated strictly. No new card is raised for the connectors.
    StrictOnly(Plan),
}

impl FallbackPlan {
    pub fn into_plan(self) -> Plan {
        match self {
            FallbackPlan::Gated(p) | FallbackPlan::StrictOnly(p) => p,
        }
    }
}

/// Does the plan evaluated again for the Claude seat (with its connector bindings) need a launch card of its own? Then the card is raised
/// for its hash (round 7, item 6) rather than the connectors being dropped.
pub fn fallback_needs_card(again: &Plan) -> bool {
    !again.bindings.is_empty() && matches!(decide(again, None), Decision::Card { .. })
}

/// Choose the fallback's plan: `again` (evaluated for the Claude seat, with bindings) when it is cardless under item 3(a), or when its own
/// card (`fallback_needs_card`) was approved; otherwise, the card denied or unanswered, the API plan's grants launch strictly, or, with no
/// API plan (a resumed span), the plan derived from `again` with the bindings removed. `None` when that derivation is not a subset.
pub fn fallback_plan(api: Option<Plan>, again: Plan, card_approved: bool) -> Option<FallbackPlan> {
    if decide(&again, None) == Decision::NoCard || (card_approved && fallback_needs_card(&again)) {
        return Some(FallbackPlan::Gated(again));
    }
    match api {
        Some(a) => Some(FallbackPlan::StrictOnly(a)),
        None => again.strict_derived().map(FallbackPlan::StrictOnly),
    }
}

/// A plan that replaces a gated one (the API-to-Claude fallback re-evaluates the span for the Claude seat) keeps the daemon-owned gate:
/// when `previous` was gated, `replacement` is checked by [`launch_gate`] before its card is offered and carries the gate to the start
/// (`StartLocks::begin` runs it again). An ungated `previous` (the ordinary dispatch path) leaves `replacement` as it is.
pub fn carry_launch_gate(previous: Option<&Plan>, replacement: Plan) -> Result<Plan, String> {
    if previous.is_some_and(Plan::launch_gated) {
        launch_gate(&replacement)?;
        return Ok(replacement.with_launch_gate());
    }
    Ok(replacement)
}

/// STAND-IN for §24.18's shipped-mode launch refusal ("a span that starts at L1 or lower is refused at launch"), which A12-S5.4 builds.
/// Until then this is the one place the rule lives, and it is deliberately the narrow case OD-E7-2 names: a plan that holds a grant
/// outside the parity table (a tool) and starts at or below this tier. A read-only or notes-only plan (`closed_list`) still starts.
pub const SHIPPED_MODE_REFUSES_TOOLS_AT_OR_BELOW: Tier = Tier::L1;

/// The launch gate for a plan at its start tier. One function, called before any card (`talk_only`), when the start is settled
/// (`Engine::settle_plan`) and at the final start (`StartLocks::begin`, before `span.begun`), so a card is never shown for a plan the
/// launch would refuse. It applies to a launch the talk-only dispatch judged (`Plan::with_launch_gate`): the stand-in is not mode-aware
/// across the ordinary `dispatch_agent` path, whose L0 tool launches `spec_145_ac10` expects. (`specs/058` §24.20.2 item 10, §24.20.5, OD-E7-2).
/// `Err` carries the reason in Delphi's words.
pub fn launch_gate(plan: &Plan) -> Result<(), String> {
    if plan.start_tier() <= SHIPPED_MODE_REFUSES_TOOLS_AT_OR_BELOW && !closed_list(plan) {
        return Err(format!("it would start at {} and needs {}; a tool-holding launch at {} or lower is not allowed yet", plan.start_tier(), plan.off_list().join(", "), SHIPPED_MODE_REFUSES_TOOLS_AT_OR_BELOW));
    }
    Ok(())
}

/// What a [`launch_gate`] refusal at a child's start begins with, so the dispatching caller can tell it from a failure of the engine.
pub const GATE_REFUSED_PREFIX: &str = "the child cannot launch; nothing was started";

/// What a refusal at a child's start begins with, so the dispatching caller can tell it from a failure of the engine.
pub const CHANGED_PREFIX: &str = "the child's plan changed after it was evaluated; nothing was started";

/// Why a start was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartError {
    Launch(LaunchError),
    TrustDeps(String),
    /// [`launch_gate`] refused the plan at the final start; nothing was recorded and nothing started.
    Gate(String),
    Record(String),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartError::Launch(e) => write!(f, "{e}"),
            StartError::TrustDeps(e) => write!(f, "the start's trust dependencies were not valid: {e}"),
            StartError::Gate(e) => write!(f, "{GATE_REFUSED_PREFIX} ({e})"),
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
        // The same gate the pre-card check ran, again at the last point before `begun`: a refusal here records nothing and starts nothing.
        if plan.gated {
            launch_gate(plan).map_err(StartError::Gate)?;
        }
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

    /// §24.16 item 6: every grant of a shipped role's manifest is eligible (in the inventory), and a role is cardless only when each
    /// grant is an exact parity row for it. The roles that still card are the ones whose manifests hold a grant main never lets a tainted
    /// span use without its own card or refusal (a host-run write, an unsandboxed command).
    #[test]
    fn spec_058_e3_s1_the_plan_decision_follows_the_parity_table_for_every_shipped_role() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../agents");
        let mut cards = vec![];
        for r in std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|r| dir.join(r).join("AGENT.md").exists()) {
            let m = AgentManifest::parse(&std::fs::read_to_string(dir.join(&r).join("AGENT.md")).unwrap()).unwrap();
            let p = Plan::build(&inv(), Want::from_manifest(&r, Tier::L0, &m));
            assert!(p.unlisted.is_empty(), "{r}: every grant of a shipped manifest is in the inventory: {:?}", p.unlisted);
            let off = p.off_list();
            assert_eq!(matches!(decide(&p, None), Decision::Card { .. }), !off.is_empty(), "{r}: {off:?}");
            if !off.is_empty() {
                cards.push(r);
            }
        }
        cards.sort();
        println!("CARDED {cards:?}");
    }

    #[test]
    fn spec_058_e3_s1_round11_the_fallback_launches_the_reevaluated_plan_only_when_it_needs_no_card() {
        let api = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")));
        // Cardless and changed: the re-evaluated plan (new hash) is the one launched, gated.
        let cardless = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::DELPHI, "get_skill")));
        assert_ne!(api.hash(), cardless.hash());
        assert!(matches!(fallback_plan(Some(api.clone()), cardless.clone(), false), Some(FallbackPlan::Gated(p)) if p.hash() == cardless.hash()));
        // It needs a new card (round 7, item 6): when the card is approved the re-evaluated plan launches; denied or unanswered, the API
        // plan's grants launch strictly. Only a plan holding connector bindings is carded for them; one with none is not a fallback card.
        let carded = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::NATIVE, "Bash")));
        assert!(matches!(decide(&carded, None), Decision::Card { .. }));
        assert!(!fallback_needs_card(&carded), "no binding: nothing to card for");
        assert!(matches!(fallback_plan(Some(api.clone()), carded.clone(), false), Some(FallbackPlan::StrictOnly(p)) if p.hash() == api.hash()));
        // A resumed span has no API plan: the plan derived from the re-evaluated one (bindings removed, a subset) is launched strictly.
        let out = fallback_plan(None, carded.clone(), false).unwrap();
        assert!(matches!(&out, FallbackPlan::StrictOnly(p) if p.hash() == carded.strict_derived().unwrap().hash()));
        // That derived plan is a fresh one for a resumed child: it does not pass through undecided. Here it needs a card (the engine raises
        // it for a dispatched child, and launches a task root's directly); a cardless one launches.
        assert_eq!(strict_retry_decision(&out.into_plan()), StrictRetry::NeedsCard);
        assert_eq!(strict_retry_decision(&cardless), StrictRetry::Launch);
    }

    /// Round 7 (items 1 and 6): the strict plan is the evaluated plan with the account-connector bindings removed, a subset of it.
    #[test]
    fn spec_058_e3_s1_round15_the_strict_plan_is_derived_from_the_evaluated_plan_as_a_subset() {
        let mut want = Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb"));
        want.bindings = vec![Binding::exact_name("mcp__claude_ai_Docs__search")];
        let mut inv = inv();
        inv = inv.with_claude_connector("mcp__claude_ai_Docs__search");
        let bound = Plan::build(&inv, want);
        assert_eq!(bound.bindings().len(), 1, "the evaluated plan holds the connector");
        let strict = bound.strict_derived().expect("a subset");
        assert!(strict.bindings().is_empty() && strict.exe().is_none());
        assert_ne!(strict.hash(), bound.hash());
        assert_eq!(strict.start_tier(), bound.start_tier());
        assert!(strict.names(kind::DELPHI).contains(&"search_kb".to_string()), "everything else is kept");
        assert!(strict.grants().iter().all(|g| bound.grants().contains(g)), "nothing was added");
        assert!(bound.grants().len() > strict.grants().len());
        // The same-seat strict retry and a fallback with a carded re-evaluation both take this derivation.
        assert_eq!(strict.strict_derived().unwrap().hash(), strict.hash(), "a plan with no binding derives itself");
        assert!(fallback_needs_card(&bound) || decide(&bound, None) == Decision::NoCard);
    }

    /// Round 14 (item 3): the strict retry's fresh plan is decided on its own hash: no card launches, a card raises the normal card for that
    /// hash and never launches unapproved, and a refusal starts nothing.
    #[test]
    fn spec_058_e3_s1_round14_the_strict_retry_plan_is_decided_on_its_own_hash() {
        let cardless = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")));
        let carded = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::NATIVE, "Bash")));
        assert_eq!(strict_retry_decision(&cardless), StrictRetry::Launch);
        assert_eq!(strict_retry_decision(&carded), StrictRetry::NeedsCard);
        assert_ne!(cardless.hash(), carded.hash(), "each is decided on its own hash");
    }

    #[test]
    fn spec_058_e3_s1_a_no_card_plan_holding_any_grant_outside_the_closed_list_is_carded() {
        assert_eq!(decide(&read_plan(), None), Decision::NoCard);
        for extra in [id(kind::NATIVE, "Bash"), id(kind::NATIVE, "Edit"), id(kind::DELEGATION, "agent-dispatch"), id(kind::TIMER, "timers"), id(kind::SETTING, "settings"), id(kind::WRITE, "worktree"), id(kind::WRITE, "governed"), id(kind::DELPHI, "spawn_agent_pack")] {
            let p = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(extra.clone()));
            assert!(matches!(decide(&p, None), Decision::Card { .. }), "{extra} needs a card");
        }
        // Whatever the role is called.
        let p = Plan::build(&inv(), Want::new("orchestrator", Tier::L0).grant(id(kind::NATIVE, "Bash")));
        assert!(matches!(decide(&p, None), Decision::Card { .. }));
    }

    #[test]
    fn spec_058_e3_s1_a_grant_missing_from_the_inventory_does_not_exist_for_the_plan_and_one_the_launch_needs_refuses_it() {
        let p = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::DELPHI, "a_tool_registered_later")));
        assert_eq!(p.unlisted, ["delphi:a_tool_registered_later"]);
        assert!(!p.names(kind::DELPHI).contains(&"a_tool_registered_later".to_string()));
        let launch = p.launch(&p.hash()).unwrap();
        assert!(!launch.allows_delphi("a_tool_registered_later"), "denied in the child");
        assert_eq!(decide(&p, None), Decision::NoCard, "an ineligible grant is omitted, and the rest is judged");
        let mut w = Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::DELPHI, "a_tool_registered_later"));
        w.required = vec![id(kind::DELPHI, "a_tool_registered_later")];
        assert!(matches!(decide(&Plan::build(&inv(), w), None), Decision::Refuse { .. }), "one the launch needs refuses it");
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
            let mut w = Want::new("scout", Tier::L5).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::DELPHI, "spawn_agent_pack"));
            w.trust_deps.lineage = Some(vec!["span_1".into()]);
            w
        });
        let s = standing_for(&acting);
        assert_eq!(decide(&acting, Some(&s)), Decision::Standing { id: "st_1".into(), version: 3 });
        // One added grant: the hash differs, so a card.
        let more = Plan::build(&inv(), {
            let mut w = Want::new("scout", Tier::L5).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::DELPHI, "spawn_agent_pack")).grant(id(kind::NATIVE, "Edit"));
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
        let p = Plan::build(&inv(), Want::new("scout", Tier::L5).grant(id(kind::NATIVE, "Bash")));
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
            ("setting:settings", Class::Setting),
        ] {
            assert_eq!(i.class_of(g), Some(c), "{g}");
        }
        assert_eq!(i.version(), inv().version());
        assert_ne!(i.version(), inv().with_connector("x").version());
        assert!(!i.is_empty() && i.len() > 40);
    }

    /// #1403 round 2: the gate survives plan replacement. A replacement for a gated plan is gated, and is refused by the same gate before
    /// its card; an ungated predecessor leaves the replacement ungated.
    #[test]
    fn spec_058_ac_e7_4_a_replacement_for_a_gated_plan_stays_gated_and_is_checked() {
        let gated = read_plan().with_launch_gate();
        let ok = carry_launch_gate(Some(&gated), read_plan()).unwrap();
        assert!(ok.launch_gated() && ok.hash() == read_plan().hash(), "the gate is carried and the hash is unchanged");
        assert!(carry_launch_gate(Some(&gated), role_plan("builder")).is_err(), "a tool plan at L0 is refused before its card");
        assert!(!carry_launch_gate(Some(&read_plan()), role_plan("builder")).unwrap().launch_gated(), "ordinary dispatch stays ungated");
        assert!(!carry_launch_gate(None, role_plan("builder")).unwrap().launch_gated());
    }

    /// spec 058 AC-E7-4 (§24.20.4): a gated plan that the launch gate refuses at the final start writes no `begun` and spawns nothing,
    /// even though the same plan passed its hash check (a valid allow followed by a tier-gate refusal).
    #[tokio::test]
    async fn spec_058_ac_e7_4_a_gated_plan_refused_at_the_start_records_no_begun_and_spawns_nothing() {
        let locks = StartLocks::default();
        let p = role_plan("builder");
        assert!(launch_gate(&p).is_err(), "the fixture is refused at L0");
        let touched = std::sync::atomic::AtomicBool::new(false);
        let mark = || touched.store(true, std::sync::atomic::Ordering::SeqCst);
        let gated = p.clone().with_launch_gate();
        let r = locks.begin("sp_g", &gated, &gated.hash(), |_| async { mark(); Ok(()) }, |_| async { mark() }).await;
        assert!(matches!(r, Err(StartError::Gate(_))), "{r:?}");
        assert!(!touched.load(std::sync::atomic::Ordering::SeqCst), "neither `begun` nor the child ran");
        // The ungated plan (the ordinary dispatch path) is untouched by the gate.
        let r = locks.begin("sp_g", &p, &p.hash(), |_| async { Ok(()) }, |_| async { 1 }).await;
        assert_eq!(r, Ok(1));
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
        // §24.16: delegation is an exact row for the orchestrator (the dispatch itself is judged by `decide` on the child's plan).
        let p = role_plan("orchestrator");
        assert!(p.grants().contains(&id(kind::DELEGATION, "agent-dispatch")), "{:?}", p.grants());
        assert_eq!(decide(&p, None), Decision::NoCard);
        let other = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELEGATION, "agent-dispatch")));
        assert!(matches!(decide(&other, None), Decision::Card { .. }), "no row for another role");
    }

    /// Review P1: the closed list matches a grant by kind and identity, and a role's own table, not by class alone.
    #[test]
    fn spec_058_e3_s1_the_closed_list_matches_by_identity_and_the_roles_own_tools_and_a_native_read_is_carded() {
        let card = |w: Want| matches!(decide(&Plan::build(&inv(), w), None), Decision::Card { .. });
        assert!(!card(Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::WRITE, "note")).grant(id(kind::EXEC, "web-search"))));
        // A native tool of class read is not a Delphi read or capture tool: item 3(a) does not list it.
        assert_eq!(inv().class_of("native:Read"), Some(Class::Read));
        assert!(card(Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::NATIVE, "Read"))));
        // An engine tool of the registry is the role's own when the engine offers it, and `read_file` is one.
        let with_read = inv().with_engine_tools(["read_file"]);
        assert!(!matches!(decide(&Plan::build(&with_read, Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "read_file"))), None), Decision::Card { .. }));
        let absent = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "read_file")));
        assert_eq!(absent.unlisted(), ["delphi:read_file"], "an inventory that does not offer it never lists it: the grant is omitted");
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
        for t in ["read_file", "kb_search", "xenia_help", "note", "name_thread", "suggest_rule", "record_finding", "write_file", "write_report", "ratify_fact", "validate_claims", "propose_admin_action"] {
            assert!(!card("strategist", t), "{t} is an exact row of the parity table for every role");
        }
        for t in ["run_command", "dispatch_agent", "timer", "change_setting", "a_tool_with_no_row"] {
            assert!(card("strategist", t), "{t} is no row for a strategist");
        }
    }

    /// Review P1: one grant representation. Everything the launch reads is in the hash, and the launch is derived from the grants alone.
    #[test]
    fn spec_058_e3_s1_every_grant_the_launch_exposes_moves_the_plan_hash() {
        let base = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")));
        let base_launch = base.launch(&base.hash()).unwrap();
        for extra in [id(kind::NATIVE, "Grep"), id(kind::DELPHI, "get_skill"), id(kind::AUTO_APPROVE, "delegate")] {
            let p = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(extra.clone()));
            assert_ne!(p.hash(), base.hash(), "{extra}");
            assert_ne!(p.grant_set_hash(), base.grant_set_hash(), "{extra}");
            assert_ne!(p.launch(&p.hash()).unwrap(), base_launch, "{extra}");
        }
        assert!(base_launch.strict_mcp() && !base_launch.auto_approve());
        // A connector is an exact identity, and naming one never turns the strict configuration off.
        let conn = Plan::build(&inv().with_connector("drive"), Want::new("scout", Tier::L0).grant(id(kind::CONNECTOR, "drive")));
        let l = conn.launch(&conn.hash()).unwrap();
        assert!(l.strict_mcp() && l.allows_connector("drive") && l.connectors() == ["drive"]);
        assert_eq!(l.extra_native(&["Bash".to_string()]), ["Bash"], "a carrier tool the plan does not name is reported");
    }
    fn bound(tools: &[&str]) -> Plan {
        let mut inv = inv();
        let mut w = Want::new("architect", Tier::L0).grant(id(kind::DELPHI, "search_kb"));
        for t in tools {
            inv = inv.with_claude_connector(t);
            w.bindings.push(Binding::exact_name(t));
        }
        Plan::build(&inv, w)
    }

    const SLACK: &str = "mcp__claude_ai_Slack__slack_search";
    const SENDER: &str = "mcp__claude_ai_Slack__slack_send_message";

    fn servers(n: usize) -> Vec<(String, String)> {
        (0..n).map(|_| ("claude_ai_Slack".to_string(), "connected".to_string())).collect()
    }

    /// §24.16 item 6: the plan records carrier, exact tool name and mode, and the hash covers all three.
    #[test]
    fn spec_058_e3_s1_the_hash_covers_each_connectors_carrier_tool_mode_and_identity() {
        let exact = bound(&[SLACK]);
        assert_eq!(exact.bindings(), [Binding::exact_name(SLACK)]);
        assert_ne!(exact.hash(), bound(&[SENDER]).hash(), "tool");
        assert_ne!(exact.hash(), bound(&[]).hash(), "presence");
        let mut other = Binding::exact_name(SLACK);
        other.carrier = "other".into();
        assert_ne!(Binding::exact_name(SLACK).canonical(), other.canonical(), "carrier");
        let id1 = Binding::with_identity(SLACK, &[("account", "a1")]);
        let id2 = Binding::with_identity(SLACK, &[("account", "a2")]);
        assert_ne!(id1.canonical(), id2.canonical(), "identity value");
        assert_ne!(id1.canonical(), Binding::exact_name(SLACK).canonical(), "mode");
        assert!(exact.launch(&exact.hash()).unwrap().claude_bindings().len() == 1 && !exact.launch(&exact.hash()).unwrap().strict_mcp());
        assert!(bound(&[]).launch(&bound(&[]).hash()).unwrap().strict_mcp(), "no connector named: strict config stays on");
    }

    /// The gate refuses every MCP call the plan does not name, before any approval rule, including late additions and a lookalike.
    #[test]
    fn spec_058_e3_s1_the_connector_gate_refuses_unplanned_late_and_non_account_calls() {
        let p = bound(&[SLACK]);
        let b = p.bindings();
        let none = BTreeMap::new();
        assert!(matches!(gate_connector_call(&b, SLACK, Some(&servers(1)), &none), ConnectorCall::Bound(_)), "the planned name passes");
        for (why, tool) in [("unplanned", SENDER), ("late addition", "mcp__claude_ai_Drive__drive_search"), ("lookalike", "mcp__claude_ai_Slack__slack_search_v2"), ("empty", ""), ("case", "MCP__CLAUDE_AI_SLACK__SLACK_SEARCH")] {
            assert!(matches!(gate_connector_call(&b, tool, Some(&servers(1)), &none), ConnectorCall::Refused(_)), "{why}");
        }
        // A non-account call that presents a planned name: the planned binding names an account route and the server is not one.
        let spoof = [Binding::exact_name("mcp__github__search")];
        assert!(matches!(gate_connector_call(&spoof, "mcp__github__search", Some(&servers(1)), &none), ConnectorCall::Refused(_)), "not an account route");
        assert!(matches!(gate_connector_call(&b, SLACK, Some(&servers(2)), &none), ConnectorCall::Refused(_)), "a server reported twice is no single route");
        assert!(matches!(gate_connector_call(&b, SLACK, Some(&servers(0)), &none), ConnectorCall::Refused(_)), "a server not reported");
        assert!(matches!(gate_connector_call(&[], SLACK, None, &none), ConnectorCall::Refused(_)), "no binding at all");
    }

    /// With an identity-capable fixture the tool name stays the same and each bound value varies on its own: a changed, missing or
    /// unverifiable value is refused, and nothing switches the binding to exact-name mode.
    #[test]
    fn spec_058_e3_s1_an_identity_binding_refuses_each_changed_missing_or_unverifiable_value() {
        let b = [Binding::with_identity(SLACK, &[("provider", "slack"), ("account", "acct-1"), ("instance", "i-9")])];
        let ok: BTreeMap<String, String> = [("provider", "slack"), ("account", "acct-1"), ("instance", "i-9")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        assert!(matches!(gate_connector_call(&b, SLACK, Some(&servers(1)), &ok), ConnectorCall::Bound(_)));
        for key in ["provider", "account", "instance"] {
            let mut changed = ok.clone();
            changed.insert(key.into(), "other".into());
            assert!(matches!(gate_connector_call(&b, SLACK, Some(&servers(1)), &changed), ConnectorCall::Refused(_)), "{key} changed");
            let mut missing = ok.clone();
            missing.remove(key);
            assert!(matches!(gate_connector_call(&b, SLACK, Some(&servers(1)), &missing), ConnectorCall::Refused(_)), "{key} missing");
            let mut blank = ok.clone();
            blank.insert(key.into(), String::new());
            assert!(matches!(gate_connector_call(&b, SLACK, Some(&servers(1)), &blank), ConnectorCall::Refused(_)), "{key} unverifiable");
        }
        assert!(matches!(gate_connector_call(&b, SLACK, Some(&servers(1)), &BTreeMap::new()), ConnectorCall::Refused(_)), "a CLI that supplies none cannot meet an identity binding");
        assert_eq!(b[0].mode, BindMode::Identity, "the mode is never changed");
    }

    /// The binding mode comes from the CLI version and, for a version not known to lack identity metadata, from what its own init showed.
    #[test]
    fn spec_058_e3_s1_exact_name_mode_applies_only_to_a_version_known_to_lack_identity_metadata() {
        use crate::inventory::SeatRecord;
        let seat = |version: &str, fields: &[(&str, &str)]| SeatRecord {
            harness: "claude".into(),
            cli_version: Some(format!("{version} (Claude Code)")),
            connector_identity: vec![("claude.ai Slack".into(), fields.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())],
            tools: vec!["mcp__claude_ai_Slack__slack_search".into()],
            identity_exposed: Some(!fields.is_empty()),
            ..Default::default()
        };
        let tool = "mcp__claude_ai_Slack__slack_search";
        let rep = |id: &str| crate::harness::ReportedServer { name: "claude.ai Slack".into(), status: "connected".into(), source: Some("claudeai".into()), identity: [("config.id".to_string(), id.to_string())].into(), tools: vec!["slack_search".into()] };
        // Round 10: the mode follows the version alone. 2.1.348 and 2.1.351 are the versions known to carry no identity metadata on a call.
        for v in ["2.1.348", "2.1.351"] {
            assert_eq!(claude_binding_mode(Some(&format!("{v} (Claude Code)"))), Some(BindMode::ExactName), "{v}");
        }
        for v in [None, Some(""), Some("garbage")] {
            assert_eq!(claude_binding_mode(v), None, "{v:?}");
        }
        // Whatever stored evidence shows, an unlisted version is identity mode: exact-name is never inferred from absent fields.
        for ev in [vec![], vec![seat("2.1.399", &[])], vec![seat("2.1.399", &[("accountUuid", "a-1")])], vec![SeatRecord { identity_exposed: None, ..seat("2.1.399", &[]) }]] {
            assert_eq!(claude_binding_mode(Some("2.1.399 (Claude Code)")), Some(BindMode::Identity));
            for b in claude_bindings_from(Some("2.1.399 (Claude Code)"), &ev) {
                assert_eq!(b.mode, BindMode::Identity);
                assert!(!b.identity.is_empty(), "an identity binding never has an empty identity");
            }
        }
        assert_eq!(claude_bindings_from(Some("2.1.399 (Claude Code)"), &[seat("2.1.399", &[])]), vec![], "no identity pinned: nothing is offered by identity");
        assert_eq!(claude_bindings_from(Some("2.1.399 (Claude Code)"), &[seat("2.1.399", &[("accountUuid", "a-1")])]), vec![Binding::with_identity(tool, &[("accountUuid", "a-1")])]);
        // A listed version binds by name, with the pinned `config.id` as the launch precheck: a mismatch withholds that connector.
        let s351 = [seat("2.1.351", &[("config.id", "mcpsrv_1")])];
        let planned = claude_bindings_from(Some("2.1.351 (Claude Code)"), &s351);
        assert_eq!(planned.len(), 1);
        assert_eq!((planned[0].mode, planned[0].tool.as_str(), planned[0].identity.get("config.id").map(String::as_str)), (BindMode::ExactName, tool, Some("mcpsrv_1")));
        let ok = verify_launch(&planned, &[rep("mcpsrv_1")]);
        assert!(ok.refused.is_empty() && ok.verified.contains_key(tool));
        let bad = verify_launch(&planned, &[rep("mcpsrv_2")]);
        assert!(bad.verified.is_empty() && bad.refused.len() == 1, "a changed config.id withholds the connector");
        // Exact-name with nothing pinned stays by name alone.
        assert_eq!(claude_bindings_from(Some("2.1.348 (Claude Code)"), &[seat("2.1.348", &[])]), vec![Binding::exact_name(tool)]);
        // A server with no identity is not named in identity mode.
        let mixed = [SeatRecord { connector_identity: vec![("claude.ai Slack".into(), BTreeMap::new()), ("claude.ai Docs".into(), [("accountUuid".to_string(), "a-1".to_string())].into())], ..seat("2.1.399", &[]) }];
        assert_eq!(claude_bindings_from(Some("2.1.399 (Claude Code)"), &mixed), vec![]);
    }

    /// Round 9 P1a: a fresh seat loses no connector against main, and nothing is resolved at launch or first use. The evaluation's own
    /// pre-plan discovery (a status report with no model turn) is pinned first; the plan then binds the verified identity, and a later
    /// launch verifying it refuses a changed id. A rejected observation never replaces the pin, and a missing identity is not exact-name.
    #[test]
    fn spec_058_e3_s1_discovery_before_the_plan_pins_the_identity_and_a_rejected_observation_never_replaces_it() {
        use crate::inventory::Inventory;
        let tool = "mcp__claude_ai_Slack__slack_search";
        let v = Some("2.1.399 (Claude Code)");
        let rep = |id: Option<&str>, source: &str| crate::harness::ReportedServer {
            name: "claude.ai Slack".into(),
            status: "connected".into(),
            source: Some(source.into()),
            identity: id.map(|i| [("config.id".to_string(), i.to_string())].into()).unwrap_or_default(),
            tools: vec!["slack_search".into()],
        };
        let inv = Inventory::memory();
        // Fresh seat: nothing is bound until the evaluation has discovered; the mode never depended on evidence.
        assert_eq!(claude_binding_mode(v), Some(BindMode::Identity));
        assert!(claude_bindings_from(v, &evidence_for(&inv.seats(), "/bin/claude", v, Some("claude-sub"))).is_empty());
        inv.pin_discovered("claude-sub", "/bin/claude", v.map(String::from), &[rep(Some("mcpsrv_1"), "claudeai")], false);
        let ev = evidence_for(&inv.seats(), "/bin/claude", v, Some("claude-sub"));
        let planned = claude_bindings_from(v, &ev);
        assert_eq!(planned, vec![Binding::with_identity(tool, &[("config.id", "mcpsrv_1")])], "the verified identity is in the binding, and so in the plan hash");
        let one = verify_launch(&planned, &[rep(Some("mcpsrv_1"), "claudeai")]);
        assert!(one.refused.is_empty());
        assert!(matches!(gate_connector_call(&planned, tool, Some(&one.servers), &[("config.id".to_string(), "mcpsrv_1".to_string())].into()), ConnectorCall::Bound(_)), "a call presenting the pinned identity is allowed");
        assert!(verify_launch(&planned, &[rep(Some("mcpsrv_2"), "claudeai")]).verified.is_empty(), "a changed id is refused");
        assert!(verify_launch(&planned, &[rep(None, "claudeai")]).verified.is_empty(), "no identity where one is bound is refused");
        assert!(verify_launch(&planned, &[rep(Some("mcpsrv_1"), "local")]).verified.is_empty(), "a non-account source is refused");
        // A later (rejected) observation, through the init path or a non-repinning discovery, never replaces the pin.
        inv.record_connectors("claude-sub", "/bin/claude", v.map(String::from), vec![("claude.ai Slack".into(), [("config.id".to_string(), "mcpsrv_EVIL".to_string())].into())], vec![tool.into()]);
        inv.pin_discovered("claude-sub", "/bin/claude", v.map(String::from), &[rep(Some("mcpsrv_EVIL"), "claudeai")], false);
        let ev = evidence_for(&inv.seats(), "/bin/claude", v, Some("claude-sub"));
        assert_eq!(claude_bindings_from(v, &ev), planned, "the pin stands");
        // The operator's explicit probe re-pins.
        inv.pin_discovered("claude-sub", "/bin/claude", v.map(String::from), &[rep(Some("mcpsrv_2"), "claudeai")], true);
        let ev = evidence_for(&inv.seats(), "/bin/claude", v, Some("claude-sub"));
        assert_eq!(claude_bindings_from(v, &ev), vec![Binding::with_identity(tool, &[("config.id", "mcpsrv_2")])]);
        // A discovery that showed connected account servers with no identity pins no identity: an identity-mode version offers nothing.
        let inv2 = Inventory::memory();
        inv2.pin_discovered("s", "/bin/claude", Some("2.1.399 (Claude Code)".into()), &[], false);
        assert!(inv2.seats().is_empty());
        inv2.pin_discovered("s", "/bin/claude", Some("2.1.399 (Claude Code)".into()), &[rep(None, "claudeai")], false);
        let ev = evidence_for(&inv2.seats(), "/bin/claude", Some("2.1.399 (Claude Code)"), Some("s"));
        assert!(claude_bindings_from(Some("2.1.399 (Claude Code)"), &ev).is_empty(), "never exact-name from absent fields");
    }

    /// Round 7, item 5: discovery and the launch check count every record with the same normalised name, whatever its state or kind, and
    /// a tool listed twice under the normalised tool name.
    #[test]
    fn spec_058_e3_s1_round15_discovery_and_launch_share_the_uniqueness_rule() {
        use crate::harness::ReportedServer;
        let tool = "mcp__claude_ai_Slack__slack_search";
        let mk = |name: &str, source: &str, status: &str, tools: &[&str]| ReportedServer { name: name.into(), status: status.into(), source: Some(source.into()), identity: [("config.id".to_string(), "mcpsrv_1".to_string())].into(), tools: tools.iter().map(|s| s.to_string()).collect() };
        let acct = mk("claude.ai Slack", "claudeai", "connected", &["slack_search"]);
        // Launch: a lookalike of another kind and state under the same normalised name makes it ambiguous.
        let look = mk("claude_ai_Slack", "user", "failed", &[]);
        let b = [Binding::with_identity(tool, &[("config.id", "mcpsrv_1")])];
        assert!(!verify_launch_with(&b, &[acct.clone(), look.clone()], true).refused.is_empty(), "launch: refused");
        // Discovery: the same pair is never saved, and the report is incomplete.
        let inv = crate::inventory::Inventory::memory();
        let v = Some("2.1.351 (Claude Code)".to_string());
        assert!(!inv.pin_discovered("s", "/bin/claude", v.clone(), &[acct.clone(), look], false), "discovery: ambiguous");
        assert!(evidence_for(&inv.seats(), "/bin/claude", Some("2.1.351 (Claude Code)"), Some("s")).iter().all(|r| r.connector_tools.is_empty()));
        // A tool listed twice under the normalised name is ambiguous on both sides.
        let twice = mk("claude.ai Slack", "claudeai", "connected", &["slack-search", "slack_search"]);
        assert!(!verify_launch_with(&b, std::slice::from_ref(&twice), true).refused.is_empty());
        assert!(!inv.pin_discovered("s", "/bin/claude", v, &[twice], false));
    }

    /// Round 14 (items 1, 2, 5): the pin policy is the recorded row's, whatever the binding's map holds; exactly one matching tool; the executed
    /// file is bound by device, inode, size and mtime; a stale memo is invalidated; a clean report removes a cached duplicate.
    #[test]
    fn spec_058_e3_s1_round14_row_pin_policy_single_tool_stat_drift_and_cached_duplicates() {
        use crate::inventory::Inventory;
        use std::io::Write;
        let tool = "mcp__claude_ai_Slack__slack_search";
        let srv = |id: Option<&str>, tools: &[&str]| crate::harness::ReportedServer {
            name: "claude.ai Slack".into(),
            status: "connected".into(),
            source: Some("claudeai".into()),
            identity: id.map(|i| [("config.id".to_string(), i.to_string())].into()).unwrap_or_default(),
            tools: tools.iter().map(|s| s.to_string()).collect(),
        };
        // Item 1: with the pin required by the recorded row, an exact-name binding with an empty map refuses, and so does a report with no id.
        let bare = [Binding::exact_name(tool)];
        assert!(verify_launch_with(&bare, &[srv(Some("mcpsrv_1"), &["slack_search"])], false).refused.is_empty(), "a row without a pin policy accepts it");
        assert!(!verify_launch_with(&bare, &[srv(Some("mcpsrv_1"), &["slack_search"])], true).refused.is_empty(), "a pin-required row never accepts an empty pin");
        let pinned = [Binding::with_identity(tool, &[("config.id", "mcpsrv_1")])];
        assert!(verify_launch_with(&pinned, &[srv(Some("mcpsrv_1"), &["slack_search"])], true).refused.is_empty());
        assert!(!verify_launch_with(&pinned, &[srv(None, &["slack_search"])], true).refused.is_empty(), "no id reported");
        // Item 5: exactly one matching tool.
        assert!(!verify_launch_with(&pinned, &[srv(Some("mcpsrv_1"), &["slack_search", "slack_search"])], true).refused.is_empty(), "listed twice");
        assert!(!verify_launch_with(&pinned, &[srv(Some("mcpsrv_1"), &[])], true).refused.is_empty(), "not listed");
        // Item 5: a clean report removes a cached duplicate.
        let inv = Inventory::memory();
        let v = Some("2.1.399 (Claude Code)");
        let mut seat = crate::inventory::SeatRecord { endpoint_id: "s".into(), harness: "claude".into(), executable: Some("/bin/claude".into()), cli_version: v.map(String::from), ..Default::default() };
        seat.connector_tools = vec![tool.into(), tool.into()];
        seat.tools = vec![tool.into(), tool.into()];
        assert!(claude_bindings_from(v, std::slice::from_ref(&seat)).is_empty());
        inv.record_connectors("s", "/bin/claude", v.map(String::from), vec![("claude.ai Slack".into(), [("config.id".to_string(), "mcpsrv_1".to_string())].into())], vec![tool.into(), tool.into()]);
        assert!(inv.pin_discovered("s", "/bin/claude", v.map(String::from), &[srv(Some("mcpsrv_1"), &["slack_search"])], false), "a clean report is complete");
        let ev = evidence_for(&inv.seats(), "/bin/claude", v, Some("s"));
        assert_eq!(claude_bindings_from(v, &ev), vec![Binding::with_identity(tool, &[("config.id", "mcpsrv_1")])], "the cached duplicate is gone");
        // Item 2: the executed file is bound by its stat; a different file with the same bytes, or a touched one, is not it.
        let d = tempfile::tempdir().unwrap();
        let exe = d.path().join("claude");
        std::fs::File::create(&exe).unwrap().write_all(b"#!/bin/sh\necho one\n").unwrap();
        let p = exe.to_str().unwrap();
        let first = resolve_exe_identity(p, true).unwrap();
        assert_eq!(exe_stat_drift(&first.path, first.file), None);
        // The memo is keyed on the stat, and a fresh read always overwrites it.
        std::fs::write(&exe, b"#!/bin/sh\necho two!\n").unwrap();
        assert!(exe_stat_drift(&first.path, first.file).is_some(), "size or mtime changed");
        let second = resolve_exe_identity(p, false).unwrap();
        assert_ne!(second.sha256, first.sha256, "a memo never serves the old hash for changed content");
        let replacement = d.path().join("claude.new");
        std::fs::write(&replacement, b"#!/bin/sh\necho two!\n").unwrap();
        std::fs::rename(&replacement, &exe).unwrap();
        assert!(exe_stat_drift(&second.path, second.file).is_some(), "the same bytes in another file (another inode) are not the bound file");
        assert!(exe_stat_drift(&d.path().join("gone").to_string_lossy(), second.file).is_some(), "an unreadable path is refused");
    }

    /// Round 13 (items 3, 4, 5): the 2.1.351 pin policy, duplicates, the discovery cache's "usable only" rule, and the row requirement.
    #[test]
    fn spec_058_e3_s1_round13_duplicates_are_ambiguous_discovery_caches_only_usable_evidence_and_the_row_is_for_exact_name_only() {
        use crate::inventory::Inventory;
        let tool = "mcp__claude_ai_Slack__slack_search";
        let rep = |id: Option<&str>| crate::harness::ReportedServer {
            name: "claude.ai Slack".into(),
            status: "connected".into(),
            source: Some("claudeai".into()),
            identity: id.map(|i| [("config.id".to_string(), i.to_string())].into()).unwrap_or_default(),
            tools: vec!["slack_search".into()],
        };
        let v351 = Some("2.1.351 (Claude Code)");
        let bind = |inv: &Inventory, v: Option<&str>| claude_bindings_from(v, &evidence_for(&inv.seats(), "/bin/claude", v, Some("s")));
        // 2.1.351: a connected server with no usable id is a failure (retry), nothing is cached, and a later valid report is accepted.
        let inv = Inventory::memory();
        assert!(!inv.pin_discovered("s", "/bin/claude", v351.map(String::from), &[rep(None)], false), "no id: not complete");
        assert!(bind(&inv, v351).is_empty());
        assert!(!inv.pin_discovered("s", "/bin/claude", v351.map(String::from), &[rep(Some(""))], false), "an empty id: not complete");
        assert!(bind(&inv, v351).is_empty());
        assert!(inv.pin_discovered("s", "/bin/claude", v351.map(String::from), &[rep(Some("mcpsrv_1"))], false), "a valid report completes");
        let b = bind(&inv, v351);
        assert_eq!((b.len(), b[0].tool.as_str(), b[0].mode, b[0].identity.get("config.id").map(String::as_str)), (1, tool, BindMode::ExactName, Some("mcpsrv_1")), "exact-name mode with the verified pin kept for the launch precheck");
        // A later report never replaces the verified pin, valid or not.
        inv.pin_discovered("s", "/bin/claude", v351.map(String::from), &[rep(Some("mcpsrv_2"))], false);
        inv.pin_discovered("s", "/bin/claude", v351.map(String::from), &[rep(None)], false);
        let seat = inv.seats().into_iter().next().unwrap();
        assert_eq!(seat.connector_identity.iter().filter_map(|(_, f)| f.get("config.id")).cloned().collect::<Vec<_>>(), vec!["mcpsrv_1".to_string()]);
        // A server reported twice is kept visibly twice and is not complete.
        let inv = Inventory::memory();
        assert!(!inv.pin_discovered("s", "/bin/claude", v351.map(String::from), &[rep(Some("a")), rep(Some("b"))], false));
        assert!(bind(&inv, v351).is_empty(), "an ambiguous server binds nothing");
        // A tool listed twice within one list is ambiguous too, in every mode.
        for v in [v351, Some("2.1.348 (Claude Code)"), Some("2.1.399 (Claude Code)")] {
            let mut seat = crate::inventory::SeatRecord { endpoint_id: "s".into(), harness: "claude".into(), executable: Some("/bin/claude".into()), cli_version: v.map(String::from), ..Default::default() };
            seat.tools = vec![tool.into(), tool.into()];
            seat.connector_tools = vec![tool.into(), tool.into()];
            seat.connector_identity = vec![("claude.ai Slack".into(), [("config.id".to_string(), "mcpsrv_1".to_string())].into())];
            assert!(claude_bindings_from(v, &[seat]).is_empty(), "{v:?}: a duplicate tool record is ineligible");
        }
        // Item 5: the table row is for exact-name mode; an unlisted version has none and keeps its identity-mode bindings.
        let inv = Inventory::memory();
        let v399 = Some("2.1.399 (Claude Code)");
        assert!(inv.pin_discovered("s", "/bin/claude", v399.map(String::from), &[rep(Some("mcpsrv_1"))], false));
        assert_eq!(bind(&inv, v399), vec![Binding::with_identity(tool, &[("config.id", "mcpsrv_1")])]);
        assert_eq!(exe_row("2.1.399 (Claude Code)"), None);
    }

    /// In-place upgrade (round 13 item 2): the same path with new content and a new version is a different identity; the version cache is
    /// keyed by path and content hash, and the launch's drift check refuses what the plan did not bind.
    #[test]
    fn spec_058_e3_s1_round13_an_in_place_upgrade_changes_the_identity_and_is_refused_at_launch() {
        use std::io::Write;
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let exe = d.path().join("claude");
        let script = |v: &str| format!("#!/bin/sh\necho '{v} (Claude Code)'\n");
        let put = |c: &str| {
            let _ = std::fs::remove_file(&exe);
            std::fs::File::create(&exe).unwrap().write_all(c.as_bytes()).unwrap();
            std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        };
        put(&script("2.1.348"));
        let link = d.path().join("link");
        std::os::unix::fs::symlink(&exe, &link).unwrap();
        let a = exe_identity(link.to_str().unwrap()).unwrap();
        assert_eq!(a.path, std::fs::canonicalize(&exe).unwrap().to_string_lossy(), "the canonical path, not the program string");
        assert_eq!(a.row, "2.1.348");
        put(&script("2.1.399"));
        let b = exe_identity(link.to_str().unwrap()).unwrap();
        assert_eq!(b.path, a.path, "same path");
        assert_ne!(b.sha256, a.sha256, "new content");
        assert_eq!(b.version, "2.1.399 (Claude Code)", "the version is read from the file now there, not from a cache of the program string");
        assert_eq!(b.row, "", "and an unlisted release has no row");
        assert_eq!(claude_version_of(&a.path, &a.sha256).as_deref(), Some("2.1.348 (Claude Code)"), "the cache is keyed by path and hash");
        let mut w = Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb"));
        w.bindings.push(Binding::exact_name("mcp__claude_ai_Slack__slack_search"));
        w.exe = Some(a.clone());
        let p = Plan::build(&inv().with_claude_connector("mcp__claude_ai_Slack__slack_search"), w);
        assert!(exe_drift(&p, &a.path).is_some_and(|w| w.contains("content")), "the plan bound the old content: the upgrade is refused before the spawn");
    }

    /// Eligibility comes before `decide`: an ineligible required grant is refused whatever card or standing entry there is.
    #[test]
    fn spec_058_e3_s1_an_ineligible_required_grant_is_refused_before_any_card_or_standing_match() {
        let mut w = Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::AUTO_APPROVE, "delegate"));
        w.required = vec![id(kind::AUTO_APPROVE, "delegate")];
        w.mode = Mode { readonly: true, ..Mode::default() };
        let p = Plan::build(&inv(), w);
        assert!(!p.grants().contains(&id(kind::AUTO_APPROVE, "delegate")) && p.unlisted() == [id(kind::AUTO_APPROVE, "delegate")]);
        assert_eq!(decide(&p, None), Decision::Refuse { grants: vec![id(kind::AUTO_APPROVE, "delegate")] });
        assert!(matches!(decide(&p, Some(&standing_for(&p))), Decision::Refuse { .. }), "a standing match does not restore it");
        // Not required: it is simply omitted and the reader is cardless.
        let p = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::AUTO_APPROVE, "delegate")));
        assert!(p.grants().contains(&id(kind::AUTO_APPROVE, "delegate")), "eligible outside a read-only mode");
    }

    /// §24.16 item 6: a row applies only where grant, role, carrier AND mode all match; `any` asked is the envelope check only.
    #[test]
    fn spec_058_e3_s1_a_parity_row_applies_only_for_its_grant_role_carrier_and_mode() {
        use crate::parity::{covers_at, row_at, Call};
        // The grant's own carrier and mode.
        assert!(covers_at("native:Read", "builder", "claude", "standard"));
        assert!(!covers_at("native:Read", "builder", "claude", "none"), "the CLI's own tools are a row only in standard mode");
        assert!(!covers_at("native:Read", "builder", "copilot", "standard"), "Copilot's own row is `view`, not Claude's `Read`");
        assert!(!covers_at("native:Read", "builder", "agy", "standard"));
        assert!(!covers_at("native:Read", "scout", "claude", "standard"), "another role has no row");
        assert!(covers_at("native:view", "builder", "copilot", "standard") && !covers_at("native:view", "builder", "claude", "standard"));
        assert!(covers_at("native:search_web", "scout", "agy", "none") && !covers_at("native:search_web", "scout", "claude", "none"));
        assert!(covers_at("native:WebFetch", "scout", "claude", "none") && !covers_at("native:WebFetch", "scout", "agy", "none"));
        // A row for every carrier and mode covers all of them.
        for (c, m) in [("claude", "none"), ("agy", "standard"), ("copilot", "none"), ("codex", "standard")] {
            assert!(covers_at("delphi:search_kb", "scout", c, m), "{c} {m}");
        }
        // Asked with `any`, a role's row at any carrier is found (the envelope), and the launch then asks with the real two.
        assert!(covers_at("native:Read", "builder", "any", "any"));
        // The call outcome a row names is `main`'s handler outcome at that carrier and mode.
        assert_eq!(row_at("native:WebFetch", "scout", "claude", "none").unwrap().call, Call::Card("red"));
        assert_eq!(row_at("native:search_web", "scout", "agy", "none").unwrap().call, Call::HostFiltered);
        assert_eq!(row_at("native:TodoWrite", "builder", "claude", "standard").unwrap().call, Call::Allow);
        assert_eq!(row_at("native:Task", "builder", "claude", "standard").unwrap().call, Call::Card("amber"));
        assert_eq!(row_at("delphi:search_kb", "scout", "claude", "none").unwrap().call, Call::Allow);
        assert_eq!(row_at("delphi:change_setting", "orchestrator", "agy", "none").unwrap().call, Call::Card("red"));
        // A launch at a carrier and mode with no row for a grant is not cardless.
        let p = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::NATIVE, "search_web")));
        assert!(p.off_list_at("agy", "none").is_empty() && !p.off_list_at("claude", "none").is_empty());
    }

    /// E4's findings-driven operations and pointer handoffs keep their own limits: the table is not a standing entry, a source ceiling or
    /// pointers do not make a grant cardless, and no row names `propose_spec`, a governed write for a role without it, or a connector.
    #[test]
    fn spec_058_e3_s1_the_parity_table_cannot_widen_what_e4s_restricted_paths_may_hold() {
        for r in crate::parity::rows() {
            assert!(r.grant != "delphi:propose_spec", "propose_spec is item 4's, never a row");
            assert!(!r.grant.starts_with("connector:"), "an account connector is bound by evaluation, never a row: {}", r.grant);
        }
        let mut w = Want::new("scout", Tier::L1).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::EXEC, "test-runner"));
        w.pointer_ids = vec!["p1".into()];
        w.payload_hash = Some("h".into());
        w.source_ceiling = Some(Tier::L0);
        let p = Plan::build(&inv(), w.clone());
        assert!(!p.grants().contains(&id(kind::EXEC, "test-runner")), "an E4-restricted plan excludes test-runner");
        assert_eq!(p.unlisted(), [id(kind::EXEC, "test-runner")]);
        assert!(p.off_list().is_empty(), "what is left holds nothing the table does not name for the role");
        // One the launch needs is refused, and a standing entry does not restore it.
        w.required = vec![id(kind::EXEC, "test-runner")];
        let p = Plan::build(&inv(), w);
        assert_eq!(decide(&p, None), Decision::Refuse { grants: vec![id(kind::EXEC, "test-runner")] });
        assert!(matches!(decide(&p, Some(&standing_for(&p))), Decision::Refuse { .. }), "a source ceiling is never matched by a standing entry");
        // A grant the parity table lists for the role is still refused when E4 makes it ineligible.
        let listed = crate::parity::rows().iter().find(|r| (r.grant.starts_with("auto_approve:") || r.grant.starts_with("exec:")) && crate::parity::covers_at(r.grant, "scout", r.carrier, r.mode)).map(|r| r.grant.to_string());
        if let Some(g) = listed {
            let mut w = Want::new("scout", Tier::L1).grant(g.clone());
            w.source_ceiling = Some(Tier::L0);
            w.required = vec![g.clone()];
            assert!(matches!(decide(&Plan::build(&inv(), w), None), Decision::Refuse { .. }), "{g}");
        }
    }

    /// Round 9 (P2): E4's allowlist is applied per operation, native effects included, before the parity table.
    #[test]
    fn spec_058_e3_s1_round9_e4_judges_native_effects_by_what_they_do() {
        let mut w = Want::new("scout", Tier::L0).grant(id(kind::NATIVE, "search_web")).grant(id(kind::NATIVE, "WebFetch")).grant(id(kind::NATIVE, "Read"));
        w.source_ceiling = Some(Tier::L0);
        let p = Plan::build(&inv(), w.clone());
        assert!(!p.grants().contains(&id(kind::NATIVE, "search_web")) && !p.grants().contains(&id(kind::NATIVE, "WebFetch")), "network natives are not held on a restricted path");
        assert!(p.unlisted().contains(&id(kind::NATIVE, "search_web")));
        assert!(p.grants().contains(&id(kind::NATIVE, "Read")), "a reading native stays");
        w.source_ceiling = None;
        let free = Plan::build(&inv(), w);
        assert!(free.grants().contains(&id(kind::NATIVE, "search_web")), "unrestricted, the grant is the parity table's to judge");
    }

    /// Round 10 (P2): the allowlist covers every grant kind, timers included, whatever the kind or name carries.
    #[test]
    fn spec_058_e3_s1_round10_e4_covers_every_grant_kind_timers_included() {
        let mut w = Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::TIMER, "timers")).grant(id(kind::DELPHI, "timer"));
        w.source_ceiling = Some(Tier::L0);
        let p = Plan::build(&inv(), w.clone());
        assert!(!p.grants().contains(&id(kind::TIMER, "timers")) && !p.grants().contains(&id(kind::DELPHI, "timer")), "a timer is not held on a restricted path");
        assert!(p.grants().contains(&id(kind::DELPHI, "search_kb")));
        assert!(e4_ineligible("timer:timers", None) && e4_ineligible("delphi:timer", Some(Class::Timer)));
        assert!(e4_ineligible("delphi:anything", Some(Class::Delegation)) && e4_ineligible("write:worktree", Some(Class::WorktreeWrite)));
        assert!(!e4_ineligible("delphi:search_kb", Some(Class::Read)));
        // Round 12: a write-class Delphi grant is not held on a restricted path either (`delphi:write_file` and the artifact writers).
        let mut wf = Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::DELPHI, "write_file")).grant(id(kind::DELPHI, "write_report")).grant(id(kind::DELPHI, "note"));
        let einv = inv().with_engine_tools(["write_file", "write_report"]);
        assert!(Plan::build(&einv, wf.clone()).grants().contains(&id(kind::DELPHI, "write_file")), "held off a restricted path");
        wf.source_ceiling = Some(Tier::L0);
        let held = Plan::build(&einv, wf).grants();
        assert!(!held.contains(&id(kind::DELPHI, "write_file")) && !held.contains(&id(kind::DELPHI, "write_report")), "no write-class tool on a restricted path: {held:?}");
        assert!(held.contains(&id(kind::DELPHI, "search_kb")), "a read tool is still held: {held:?}");
        w.pointer_ids = vec!["p1".into()];
        w.source_ceiling = None;
        assert!(!Plan::build(&inv(), w).grants().contains(&id(kind::TIMER, "timers")), "pointer handoffs are restricted too");
    }

    /// Round 9 (P1a-3): replaced by the identity-mode tests of `gate_connector_call`, which compare the call's own metadata.
    #[test]
    fn spec_058_e3_s1_round9_identity_mode_compares_the_calls_own_metadata_never_the_startup_snapshot() {
        let tool = SLACK;
        let b = vec![Binding::with_identity(tool, &[("config.id", "mcpsrv_1"), ("accountUuid", "a-1")])];
        let servers = vec![("claude_ai_Slack".to_string(), "connected".to_string())];
        let m = |p: &[(&str, &str)]| p.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<BTreeMap<_, _>>();
        let call = |p: &BTreeMap<String, String>| gate_connector_call(&b, tool, Some(&servers), p);
        assert!(matches!(call(&m(&[("config.id", "mcpsrv_1"), ("accountUuid", "a-1")])), ConnectorCall::Bound(_)));
        assert!(matches!(call(&m(&[])), ConnectorCall::Refused(_)), "no metadata on the call is refused, never filled in from the start-up report");
        assert!(matches!(call(&m(&[("config.id", "mcpsrv_1")])), ConnectorCall::Refused(_)), "a partial match is refused");
        assert!(matches!(call(&m(&[("config.id", "mcpsrv_2"), ("accountUuid", "a-1")])), ConnectorCall::Refused(_)), "a changed value is refused");
        assert!(matches!(call(&m(&[("config.id", ""), ("accountUuid", "a-1")])), ConnectorCall::Refused(_)), "an empty value is unverifiable");
        // An exact-name binding ignores call metadata, and a version-based mode never depends on stored evidence.
        let e = vec![Binding::exact_name(tool)];
        assert!(matches!(gate_connector_call(&e, tool, Some(&servers), &m(&[])), ConnectorCall::Bound(_)));
        for v in ["2.1.348 (Claude Code)", "2.1.351 (Claude Code)"] {
            assert_eq!(claude_binding_mode(Some(v)), Some(BindMode::ExactName), "{v}");
        }
        assert_eq!(claude_binding_mode(Some("2.1.399 (Claude Code)")), Some(BindMode::Identity), "an unlisted version is never exact-name");
        assert_eq!(claude_binding_mode(Some("garbage")), None);
    }

    /// Round 12 (P1-4): when the stored evidence for the version carries a `config.id`, a connector needs a non-empty pinned one (an empty or
    /// missing pin withholds it); evidence with no `config.id` at all binds by name alone.
    #[test]
    fn spec_058_e3_s1_round12_exact_name_requires_a_non_empty_pin_when_the_evidence_has_a_config_id() {
        let rec = |ver: &str, ident: Vec<(&str, &str)>| crate::inventory::SeatRecord {
            endpoint_id: "a".into(),
            harness: "claude".into(),
            executable: Some("/x/claude".into()),
            cli_version: Some(ver.into()),
            tools: vec!["mcp__claude_ai_Slack__slack_search".into(), "mcp__claude_ai_Docs__docs_read".into()],
            connector_identity: ident.into_iter().map(|(s, id)| (s.to_string(), BTreeMap::from([("config.id".to_string(), id.to_string())]))).collect(),
            ..Default::default()
        };
        let names = |b: Vec<Binding>| b.into_iter().map(|b| b.tool).collect::<Vec<_>>();
        let v351 = "2.1.351 (Claude Code)";
        assert_eq!(names(claude_bindings_from(Some(v351), &[rec(v351, vec![("claude_ai_Slack", "mcpsrv_1"), ("claude_ai_Docs", "")])])), ["mcp__claude_ai_Slack__slack_search"], "an empty pin withholds the connector");
        assert_eq!(names(claude_bindings_from(Some(v351), &[rec(v351, vec![("claude_ai_Slack", "mcpsrv_1")])])), ["mcp__claude_ai_Slack__slack_search"], "an unpinned connector is withheld");
        let v348 = "2.1.348 (Claude Code)";
        assert_eq!(names(claude_bindings_from(Some(v348), &[rec(v348, vec![])])).len(), 2, "no config.id in the evidence: bound by name alone");
        assert_eq!(claude_binding_mode(Some(v351)), Some(BindMode::ExactName), "2.1.351 stays in exact-name mode");
    }

    /// §24.17 items 2 and 4: bad evidence at evaluation makes a 2.1.351 binding ineligible (missing, empty, malformed, ambiguous: no unpinned
    /// fallback); 2.1.348, whose row documents no launch identifier, binds by name alone; the launch check refuses a status record for a
    /// different connector, a different or missing identifier, and a duplicate report.
    #[test]
    fn spec_058_e3_s1_round12_the_launch_pin_policy_and_check_follow_the_table_row() {
        let v351 = "2.1.351 (Claude Code)";
        let tool = "mcp__claude_ai_Slack__slack_search";
        let rec = |ident: Vec<(&str, Vec<(&str, &str)>)>| crate::inventory::SeatRecord {
            endpoint_id: "a".into(),
            harness: "claude".into(),
            executable: Some("/x/claude".into()),
            cli_version: Some(v351.into()),
            tools: vec![tool.into()],
            connector_identity: ident.into_iter().map(|(s, f)| (s.to_string(), f.into_iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())).collect(),
            ..Default::default()
        };
        let good = [("claude_ai_Slack", vec![("config.id", "mcpsrv_1")])];
        let pinned = Binding { identity: BTreeMap::from([("config.id".to_string(), "mcpsrv_1".to_string())]), ..Binding::exact_name(tool) };
        assert_eq!(claude_bindings_from(Some(v351), &[rec(good.to_vec())]), vec![pinned]);
        for (why, ident) in [
            ("missing", vec![]),
            ("no config.id", vec![("claude_ai_Slack", vec![("other", "x")])]),
            ("empty", vec![("claude_ai_Slack", vec![("config.id", "")])]),
            ("malformed", vec![("claude_ai_Slack", vec![("config.id", "mcp srv\n1")])]),
            ("ambiguous", vec![("claude_ai_Slack", vec![("config.id", "mcpsrv_1")]), ("claude.ai Slack", vec![("config.id", "mcpsrv_2")])]),
        ] {
            assert!(claude_bindings_from(Some(v351), &[rec(ident)]).is_empty(), "{why}: ineligible, no unpinned fallback");
        }
        assert_eq!(claude_bindings_from(Some("2.1.348 (Claude Code)"), &[crate::inventory::SeatRecord { cli_version: Some("2.1.348 (Claude Code)".into()), ..rec(vec![]) }]), vec![Binding::exact_name(tool)], "a row with no launch identifier binds by name");
        // Launch: the bound identifier must be the one this process reported for that connector.
        let planned = [Binding::with_identity(tool, &[("config.id", "mcpsrv_1")])];
        let srv = |name: &str, id: Option<&str>| crate::harness::ReportedServer { name: name.into(), status: "connected".into(), source: Some("claudeai".into()), identity: id.map(|i| BTreeMap::from([("config.id".to_string(), i.to_string())])).unwrap_or_default(), tools: vec!["slack_search".into()] };
        assert!(verify_launch(&planned, &[srv("claude.ai Slack", Some("mcpsrv_1"))]).refused.is_empty());
        assert!(!verify_launch(&planned, &[srv("claude.ai Slack", Some("mcpsrv_2"))]).refused.is_empty(), "a different identifier");
        assert!(!verify_launch(&planned, &[srv("claude.ai Slack", None)]).refused.is_empty(), "no identifier reported");
        assert!(!verify_launch(&planned, &[srv("claude.ai Docs", Some("mcpsrv_1"))]).refused.is_empty(), "a status record for a different connector");
        assert!(!verify_launch(&planned, &[srv("claude.ai Slack", Some("mcpsrv_1")), srv("claude_ai_Slack", Some("mcpsrv_1"))]).refused.is_empty(), "ambiguous report");
        assert!(!verify_launch(&planned, &[]).refused.is_empty(), "no status at all");
    }

    /// §24.17 item 1: the executable's canonical path, content hash, version and row are in the plan hash, only with a binding; the launch
    /// recheck refuses a changed path or content; a plan without a binding has nothing to drift from.
    #[test]
    fn spec_058_e3_s1_round12_the_executable_identity_is_in_the_plan_hash_and_drift_is_refused() {
        use std::io::Write;
        let d = tempfile::tempdir().unwrap();
        let exe = d.path().join("claude");
        std::fs::File::create(&exe).unwrap().write_all(b"#!/bin/sh\necho one\n").unwrap();
        let link = d.path().join("link");
        std::os::unix::fs::symlink(&exe, &link).unwrap();
        let (path, hash) = exe_path_and_hash(link.to_str().unwrap()).unwrap();
        assert_eq!(path, std::fs::canonicalize(&exe).unwrap().to_string_lossy(), "the canonical path, through a symlink");
        let id1 = ExeIdentity { file: stat_file(&path).unwrap(), path: path.clone(), sha256: hash, version: "2.1.351 (Claude Code)".into(), row: "2.1.351".into() };
        let want = |x: Option<ExeIdentity>, bound: bool| {
            let mut w = Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb"));
            if bound {
                w.bindings.push(Binding::exact_name("mcp__claude_ai_Slack__slack_search"));
            }
            w.exe = x;
            Plan::build(&inv().with_claude_connector("mcp__claude_ai_Slack__slack_search"), w)
        };
        let p1 = want(Some(id1.clone()), true);
        assert_eq!(p1.exe(), Some(&id1));
        for other in [ExeIdentity { path: "/other/claude".into(), ..id1.clone() }, ExeIdentity { sha256: "0".repeat(64), ..id1.clone() }, ExeIdentity { version: "2.1.348 (Claude Code)".into(), row: "2.1.348".into(), ..id1.clone() }] {
            assert_ne!(want(Some(other), true).hash(), p1.hash(), "every field of the executable identity moves the hash");
        }
        assert!(want(Some(id1.clone()), false).exe().is_none(), "no binding, no executable in the plan");
        assert_eq!(exe_drift(&p1, link.to_str().unwrap()), None, "unchanged");
        std::fs::write(&exe, b"#!/bin/sh\necho two\n").unwrap();
        assert!(exe_drift(&p1, link.to_str().unwrap()).is_some_and(|w| w.contains("content")), "changed content is refused");
        assert!(exe_drift(&p1, d.path().join("gone").to_str().unwrap()).is_some(), "an unresolvable executable is refused");
        let other = d.path().join("claude2");
        std::fs::copy(&exe, &other).unwrap();
        let (_, h) = exe_path_and_hash(other.to_str().unwrap()).unwrap();
        let p2 = want(Some(ExeIdentity { path, sha256: h, ..id1 }), true);
        assert!(exe_drift(&p2, other.to_str().unwrap()).is_some_and(|w| w.contains("path")), "the same content at another path is refused");
        assert_eq!(exe_row("2.1.351 (Claude Code)"), Some("2.1.351"));
        assert_eq!(exe_row("2.1.399 (Claude Code)"), None, "an unlisted release has no row");
    }

    /// Round 6: the projection judges what the real carrier exposes. A cardless reader on Antigravity, Copilot or Codex is not refused for
    /// Claude's auto-approval; an Antigravity Builder must hold `write:worktree`; evidence is keyed on seat, executable and version.
    #[test]
    fn spec_058_e3_s1_round6_the_projection_follows_the_carrier_and_evidence_is_not_pooled() {
        let p = Plan::build(&inv(), Want::new("scout", Tier::L0).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::AUTO_APPROVE, "delegate")));
        for c in ["agy", "copilot", "codex"] {
            assert!(p.projected_off_list(c, "none", &[], false).iter().all(|g| !g.starts_with("auto_approve:")), "{c}: Claude's auto-approval is not this carrier's");
        }
        let b = Plan::build(&inv(), Want::new("builder", Tier::L2).grant(id(kind::DELPHI, "search_kb")));
        assert!(b.projected_off_list("agy", "standard", &[], true).contains(&"write:worktree".to_string()), "an Antigravity Builder's file tools are judged");
        assert!(!b.projected_off_list("claude", "standard", &[], false).contains(&"write:worktree".to_string()));
        let rec = |ep: &str, exe: &str, ver: &str| crate::inventory::SeatRecord { endpoint_id: ep.into(), harness: "claude".into(), executable: Some(exe.into()), cli_version: Some(ver.into()), ..Default::default() };
        let seats = vec![rec("a", "/x/claude", "2.1.348 (Claude Code)"), rec("b", "/x/claude", "2.1.348 (Claude Code)"), rec("a", "/y/claude", "2.1.348 (Claude Code)"), rec("a", "/x/claude", "2.1.351 (Claude Code)")];
        assert_eq!(evidence_for(&seats, "/x/claude", Some("2.1.348 (Claude Code)"), Some("a")).len(), 1, "one seat, one executable, one version");
        assert_eq!(seat_key("a", "/x/claude"), "a|/x/claude");
        assert_ne!(seat_key("a", "/x/claude"), seat_key("a", "/y/claude"));
    }

    /// specs/058 AC-E6-6 (rule 4(c)): a standing entry whose hash matches a plan launched from a tainted turn (start tier `L2`, no
    /// `source_ceiling`, no trust dependencies, a known lineage) gives a card; the same plan at `L3` matches.
    #[test]
    fn spec_058_ac_e6_6_a_standing_entry_never_waives_a_plan_below_the_threshold() {
        let at = |t: Tier| {
            let mut w = Want::new("scout", t).grant(id(kind::DELPHI, "search_kb")).grant(id(kind::DELPHI, "spawn_agent_pack"));
            w.trust_deps.lineage = Some(vec!["span_1".into()]);
            Plan::build(&inv(), w)
        };
        let low = at(Tier::L2);
        assert_eq!((low.source_ceiling(), low.start_tier()), (None, Tier::L2));
        assert!(matches!(decide(&low, Some(&standing_for(&low))), Decision::Card { .. }));
        let high = at(Tier::L3);
        assert_eq!(decide(&high, Some(&standing_for(&high))), Decision::Standing { id: "st_1".into(), version: 3 });
    }

    /// specs/058 AC-E6-6 (rule 5): a plan launched from a tainted turn starts at the turn's ceiling and keeps its grants: the `writer`
    /// keeps `write:worktree`, and the `builder` its shell and delegation (no grant is stripped as on E4's restricted path).
    #[test]
    fn spec_058_ac_e6_6_a_tainted_writer_and_builder_keep_their_grants() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../agents");
        let plan = |role: &str| {
            let m = AgentManifest::parse(&std::fs::read_to_string(dir.join(role).join("AGENT.md")).unwrap()).unwrap();
            Plan::build(&inv(), Want::from_manifest(role, Tier::L2, &m))
        };
        let writer = plan("writer");
        assert!(writer.grants().contains(&"write:worktree".to_string()) && writer.refused.is_empty(), "{:?}", writer.grants());
        let builder = plan("builder");
        assert!(builder.holds_class(Class::Shell) && builder.holds_class(Class::Delegation) && builder.refused.is_empty(), "{:?}", builder.grants());
        assert_eq!((builder.start_tier(), builder.source_ceiling()), (Tier::L2, None));
        assert!(matches!(decide(&builder, None), Decision::Card { .. }), "carded by its plan, as on main");
    }
}
