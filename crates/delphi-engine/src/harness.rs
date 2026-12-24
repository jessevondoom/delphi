//! The Claude CLI as a model path (`specs/009` §7, §7B): the operator's own `claude` process, driven over
//! stream-json, with its tool-permission requests routed back to Delphi.
//!
//! This module is the process and protocol layer only: start the CLI, turn its stdout into [`Event`]s,
//! answer permission requests, meter tokens, and make sure nothing outlives the session. The decisions
//! (what to allow, taint, budgets, events) belong to the engine (`harness_run.rs`).
//!
//! Wire format verified by the 2026-10-24 spike (`dev/claude_bridge_spike.py`, spec 009 §7B): the
//! bridge exists only with `--permission-prompt-tool stdio`; a `control_request` of subtype
//! `can_use_tool` is answered with a `control_response` carrying `behavior` allow or deny.
//! `permission_suggestions` are never echoed back: they would edit the operator's settings.

use delphi_sandbox::{plain_command, Limits};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin};
use tokio::sync::mpsc;

/// Which subscription CLI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cli {
    /// `claude` (Claude Code): stream-json with a permission bridge.
    Claude,
    /// `agy` (the Antigravity CLI, the Gemini subscription's CLI now that the Gemini CLI refuses personal
    /// sign-in): stream-json events, no permission bridge, tools cannot be turned off.
    Agy,
    /// `codex` (the Codex CLI, `specs/047`): `exec --json` events with one prompt on stdin (read-only roles), or with
    /// `Opts.app_server` the `app-server --stdio` JSON-RPC transport, whose approvals reach Delphi's judge. No Builder yet.
    Codex,
    /// `copilot` (the GitHub Copilot CLI, `specs/051`): `--output-format json` events, one prompt on stdin, no approval bridge
    /// yet, so read-only roles only. One login serves several vendors' models, so the model is always named and checked.
    Copilot,
}

impl Cli {
    pub fn from_harness(name: &str) -> Option<Cli> {
        match name {
            "claude" => Some(Cli::Claude),
            "agy" => Some(Cli::Agy),
            "codex" => Some(Cli::Codex),
            "copilot" => Some(Cli::Copilot),
            _ => None,
        }
    }

    /// The program name used when none is configured.
    pub fn program(self) -> &'static str {
        match self {
            Cli::Claude => "claude",
            Cli::Agy => "agy",
            Cli::Codex => "codex",
            Cli::Copilot => "copilot",
        }
    }
}

/// Which built-in tools the CLI is given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tools {
    /// None: the role gets its context in the prompt and returns text (non-builder roles, Council seats).
    None,
    /// The CLI's usual set; every permission request still goes through Delphi.
    Standard,
}

/// What a profile (`[harness.<cli>]`, `specs/020`) changes about how the Claude CLI is started.
#[derive(Debug, Clone, Default)]
pub struct LaunchProfile {
    /// The MCP config file that starts the Delphi tool bridge (`bridge.rs`).
    pub mcp_config: Option<PathBuf>,
    /// The CLI's built-in tools given to a span with `Tools::None`. Empty means none.
    pub native_tools: Vec<String>,
    /// Start in the CLI's auto permission mode, so its own policy and classifier answer first.
    pub auto_approve: bool,
    /// Do not pass `--strict-mcp-config`: the signed-in account's own connectors load too.
    pub claudeai_connectors: bool,
    /// With account connectors on: how long to wait, before the first turn, for them to finish loading. They load in the
    /// background and can arrive after the first model request, so a model asked at once may not be offered them. Zero
    /// does not wait (tests, and a CLI that does not answer).
    pub settle: Duration,
    /// MCP servers a previous session of this CLI had connected, which the wait holds out for until its cap.
    pub expect_servers: Vec<String>,
    /// A run that holds an operator authorization (spec 092 S2d1): defence in depth on top of `--tools ""`. The launch adds
    /// `--disable-slash-commands`, `--disallowedTools` naming the CLI's native tools, and a `--max-turns` cap (a model that keeps
    /// calling a tool the CLI refuses ends at the cap). All three exist in claude 2.1.319; a CLI that does not know one fails to start
    /// (a refused option), so a flag the guard relies on is never silently dropped.
    pub lock_down: bool,
    /// A single call through the bridge (`specs/143` §2.2): one prompt and one answer, with the deny-all and no-connector
    /// arguments of [`single_call_args`] (`claude`) or [`copilot_single_call_args`] (`copilot`, slice C) in place of every other
    /// argument, and no API key or other billing switch in the environment. No other CLI is ever started for one.
    pub single_call: bool,
    /// Copilot L1 (`specs/132` §6.2, C8): the bridge tools the seat is offered, by their own names. Non-empty with `mcp_config` set
    /// puts the bridge's config on the launch and narrows the CLI to exactly these tools; no native tool is offered.
    pub copilot_tools: Vec<String>,
    /// The plan's native tools are the whole list, even under `Tools::Standard` (spec 058 E3-1): `--tools` is passed with `native_tools`, so
    /// the CLI's standard set is not left to its own default. Set by the plan launch, never by a profile.
    pub native_allowlist: bool,
    /// The launch's connector gate (§24.16 item 6): when set, the first turn (the objective and context) is withheld until this launch's
    /// own SessionStart hook has proved itself with the launch's nonce and its own `mcp_status` report has been verified.
    pub gate: Option<GateCheck>,
    /// A discovery launch (§24.16 item 6): start, settle the account connectors, and stop with this process's own `mcp_status` report in
    /// [`Session::reported`]. No user message is ever written, so there is no model turn and no cost.
    pub preflight: bool,
}

/// How one launch proves its connector gate before the objective is sent.
#[derive(Debug, Clone)]
pub struct GateCheck {
    /// This launch's nonce, written into this launch's settings only.
    pub nonce: String,
    /// The exact matcher and command of this launch's `PreToolUse` entry (`Bridge::claude_pretooluse`): the CLI's effective hooks must
    /// list them back, string for string.
    pub pretool: (String, String),
    /// Set by the bridge when the SessionStart hook pinged it with the nonce.
    pub pinged: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// The bindings planned (from stored evidence); each is verified against this process's own report.
    pub planned: Vec<crate::plan::Binding>,
    /// Where the verified facts go: shared with the call-time gate.
    pub facts: crate::bridge::ReportedServers,
    /// How long to wait for the proof and the report before the launch fails closed.
    pub wait: Duration,
    /// The pin policy of the table row the plan recorded (§24.17 item 2): `true` for a row that requires a nonempty `config.id` pin.
    pub pin_required: bool,
    /// The canonical path and file identity the plan recorded for the executable: `stat`-checked again right after the spawn, before
    /// anything is written to the child (§24.17 item 1).
    pub exe: Option<(String, crate::plan::FileId)>,
    /// The release version the plan recorded for the executable (`""` when unknown): picks the hook matcher grammar ([`exact_list_grammar`]).
    pub version: String,
}

/// The prefix of the error a launch ends with when its gate could not be verified before the objective: nothing was sent.
pub const GATE_UNVERIFIED: &str = "connector gate unverified";

/// The prefix of the error a launch ends with when this process's own report did not confirm a planned binding (or the executable is no
/// longer the one the plan was evaluated against): nothing was sent, the launch is refused, and the span gets a fresh plan.
pub const LAUNCH_CHECK_FAILED: &str = "connector launch check failed";

/// How long a launch waits for its own hook proof and `mcp_status` report before it fails closed (the CLI runs its SessionStart hook at
/// start-up, before any message; the stand-ins of this crate's tests answer at once).
pub const GATE_WAIT: Duration = Duration::from_secs(if cfg!(test) { 8 } else { 20 });

/// The CLI's own tools named in `--disallowedTools` of a locked-down launch. `--tools ""` is the guard; this list only repeats it.
/// Also the whole of a Standard-tools Claude span's `--tools` list (spec 058 E3-1), so it must hold every tool the CLI gives by default:
/// the first line is the default set of Claude Code 2.1.348 as its own `system/init` event reports it (`claude -p … --output-format
/// stream-json --verbose --strict-mcp-config`), and `Glob`, `Grep` and `TaskCreate` are the further tools the CLI accepts by name there.
/// The older names after them are kept: a CLI that lacks one ignores it.
pub const NATIVE_TOOL_NAMES: &[&str] = &[
    "Bash", "CronCreate", "CronDelete", "CronList", "DesignSync", "Edit", "EnterWorktree", "ExitWorktree", "ListAgents", "McpTaskCheck", "Monitor", "NotebookEdit", "PushNotification", "Read", "RemoteTrigger", "ReportFindings",
    "ScheduleWakeup", "SendMessage", "Skill", "Task", "TaskStop", "ToolSearch", "WebSearch", "Workflow", "Write", "Glob", "Grep", "TaskCreate",
    "MultiEdit", "LS", "WebFetch", "Agent", "NotebookRead", "TodoWrite", "BashOutput", "KillShell", "SlashCommand", "ExitPlanMode",
];
/// The turn cap of a locked-down launch when the profile sets none.
pub const LOCKED_MAX_TURNS: u32 = 12;

#[derive(Debug, Clone)]
pub struct Launch {
    pub cli: Cli,
    /// The program name or a path (tests use a stand-in script).
    pub program: String,
    pub model: String,
    pub system_prompt: String,
    pub user_prompt: String,
    pub cwd: PathBuf,
    pub tools: Tools,
    pub env: BTreeMap<String, String>,
    pub profile: LaunchProfile,
    pub opts: Opts,
}

/// How the CLI keeps its own conversation transcript.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum SessionMode {
    /// Nothing is saved (`--no-session-persistence`). The default: a span starts cold and leaves nothing behind.
    #[default]
    Ephemeral,
    /// Saved under the CLI's own configuration directory, so a later span can resume it by the id in [`Event::Init`].
    Persist,
    /// Continue a saved session. `fork` starts a new session id from it (Claude only; `agy` cannot fork).
    Resume { id: String, fork: bool },
}

/// The CLI features Delphi can switch on for a span, beyond a model and a prompt. All of them come from the
/// ratified `[harness.<name>]` block or from the engine, never from the model's own output. The defaults reproduce
/// the plain launch exactly.
#[derive(Debug, Clone, Default)]
pub struct Opts {
    /// Reasoning effort: `low`, `medium`, `high`, `xhigh` or `max` (both CLIs).
    pub effort: Option<String>,
    /// Stop after this many agentic turns (Claude).
    pub max_turns: Option<u32>,
    /// Stop once the CLI's own spend estimate reaches this (Claude; only meaningful on an API key, where it is real money).
    pub max_budget_usd: Option<f64>,
    /// A JSON Schema, as JSON text. The CLI validates its final answer against it and returns it as `structured`
    /// in the result (both CLIs).
    pub json_schema: Option<String>,
    /// Models the CLI falls back to, in order, when the primary is overloaded or gone (Claude).
    pub fallback_models: Vec<String>,
    /// Token-level streaming (Claude). `agy` always streams.
    pub partial_messages: bool,
    pub session: SessionMode,
    /// Extra directories the CLI may read and edit. Applied only to a span that has tools.
    pub add_dirs: Vec<PathBuf>,
    /// Subagents, as the JSON the CLI's `--agents` takes (Claude). Applied only to a span that has tools.
    pub agents_json: Option<String>,
    /// Inline settings JSON layered over the (blank) settings sources, for example `{"hooks": {...}}` (Claude).
    pub settings_json: Option<String>,
    /// `agy --mode`: `plan`, `accept-edits` or `auto`.
    pub mode: Option<String>,
    /// `agy --sandbox`: terminal commands run with restrictions.
    pub sandbox: bool,
    /// `agy --print-timeout`, in seconds.
    pub print_timeout_secs: Option<u64>,
    /// `[harness.<cli>] idle_secs` (`specs/089` §19): how long this CLI may send no event before it is killed. `None`: the engine's
    /// `harness_idle`. `boot::settings_from` fills agy's with 900 s when its ratified block sets none.
    pub idle_secs: Option<u64>,
    /// An API key for the Claude CLI (`ANTHROPIC_API_KEY`), in place of the subscription login. Never shown by `Debug`.
    pub api_key: Option<delphi_adapter::credential::Secret>,
    /// The subscription token of a single call (`CLAUDE_CODE_OAUTH_TOKEN`, `specs/143` §2.2 item 1): set in the child's
    /// environment only, never an argument. Never shown by `Debug`.
    pub oauth_token: Option<delphi_adapter::credential::Secret>,
    /// Codex: drive `codex app-server --stdio` instead of `exec --json`, so the CLI's approval requests reach Delphi as
    /// [`Event::Permission`] (`specs/047` S2b). Read-only thread; no Builder uses it until the file-change and writable-root
    /// probes are done.
    pub app_server: bool,
    /// The seat's own scratch directory, outside its working directory (a Builder's working directory is the task worktree). A Copilot
    /// seat keeps its configuration home and logs there (`specs/132` §17.2 item 3), and it is one of the places a Copilot ACP seat may
    /// read. `None`: the working directory serves as the scratch (a reader's working directory is already scratch).
    pub scratch: Option<PathBuf>,
}

/// A tool call the CLI wants to make.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Permission {
    pub request_id: String,
    pub tool_name: String,
    pub input: Value,
    pub tool_use_id: Option<String>,
    pub blocked_path: Option<String>,
    pub description: Option<String>,
    /// The answers a Copilot ACP request offers, as `(optionId, kind)` (`allow_once`, `allow_always`, `reject_once`, ...): the reply
    /// names one of them by its id (`specs/132` §17). Empty for every other CLI.
    pub acp_options: Vec<(String, String)>,
    /// The trusted provider, account or connector-instance values the CLI attached to the request, when it attaches any (§24.16 item 6).
    /// Claude CLI 2.1.348 attaches none, so the map is empty and an identity binding can never be met by it.
    pub identity: std::collections::BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny(String),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
    pub input: u64,
    pub cache_read: u64,
    pub cache_write: u64,
    pub output: u64,
}

impl Tokens {
    /// What the subscription cap counts: everything except cache reads, which are nearly free and repeat
    /// every turn, so counting them would make any cap meaningless.
    pub fn metered(&self) -> u64 {
        self.input + self.cache_write + self.output
    }

    fn of(u: &Value) -> Tokens {
        let n = |k: &str| u[k].as_u64().unwrap_or(0);
        Tokens { input: n("input_tokens"), cache_read: n("cache_read_input_tokens"), cache_write: n("cache_creation_input_tokens"), output: n("output_tokens") }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// `tools` are the names the CLI will offer the model; `mcp_servers` are `(name, status)`.
    Init { session_id: String, tools: Vec<String>, mcp_servers: Option<Vec<(String, String)>> },
    /// The model the CLI says it is running (carrier-claimed: the seat receipt records it, `specs/091` SR-1). Never taken from the model's text.
    Served(String),
    Text(String),
    /// A fragment of the answer as it is written (Claude with `partial_messages`). The finished text still arrives as
    /// [`Event::Text`], so a consumer that shows deltas must not show that too.
    Delta(String),
    /// The CLI's own tool use, for the log.
    ToolUse { id: String, name: String, input: Value },
    ToolResult { id: String, is_error: bool },
    /// What the CLI listed at init besides tools (spec 092 S2d1): slash commands, skills, agents and plugins, by name. Recorded, never a reason to stop.
    InitExtras { slash_commands: Vec<String>, skills: Vec<String>, agents: Vec<String>, plugins: Vec<String> },
    /// What each account connector server in `system/init` exposed about its identity (§24.16 item 6): `(server, fields)`, the fields
    /// empty when the entry carries only its name, status and source. Evidence for the binding mode; never a grant.
    InitConnectors(Vec<(String, std::collections::BTreeMap<String, String>)>),
    Permission(Permission),
    /// One assistant message's usage (the sum of these is the live meter).
    Usage(Tokens),
    /// The vendor's own meter for the span (Copilot: `totalPremiumRequests`, `totalNanoAiu`), the input of the seat ledger
    /// (`specs/051` §8). Counts only, never a price. Premium requests are fractional (0.33 for one call on a 0.33x model), so they
    /// are carried exactly in thousandths (`specs/132` §6.4).
    Meter { premium_milli: u64, nano_aiu: u64 },
    /// Share of the subscription's window used, 0 to 1.
    /// `status` is `allowed`, `allowed_warning` or `rejected` (empty when the CLI does not say); `resets_at` is Unix seconds or milliseconds, as the CLI sent it.
    RateLimit { utilization: f64, window: String, status: String, resets_at: Option<i64> },
    /// The whole `rate_limit_event` when it carries `unifiedWindows` (`specs/149` §4.3): the free Claude meter, recorded in the quota cache.
    RateWindows(Value),
    /// The answer to Delphi's own `mcp_status` request: `(server, status)`. Only the connector wait asks.
    /// Only a success response that carries `mcpServers` becomes one (`id` is the request it answers).
    McpStatus { id: String, servers: Vec<(String, String)> },
    /// The same answer with what each server reported about itself: source, identity fields and tools (§24.16 item 6). This process's
    /// own report, the evidence a launch binds its connectors from.
    McpDetail { id: String, servers: Vec<ReportedServer> },
    /// An answer to Delphi's `mcp_status` request that is not a success with an `mcpServers` list (an error, or a missing field): the
    /// report is unverified, never an empty one.
    McpUnverified { id: String },
    /// The answer to Delphi's `get_settings` request: the CLI's effective hooks and the flags that can switch them off (§24.16 item 6).
    SettingsReport { id: String, hooks: Option<Value>, hooks_disabled: bool },
    /// A hook of this process finished (`system/hook_response`): the stream's own proof of what ran, with its stderr.
    HookResponse { hook_event: String, stderr: String },
    /// `subtype` is the CLI's own ending (`success`, `error_max_turns`, `error_max_budget_usd`, ...); `structured` is the
    /// schema-validated answer when a `json_schema` was given.
    Result { text: String, is_error: bool, stop_reason: Option<String>, total_cost_usd: f64, usage: Tokens, subtype: String, structured: Option<Value> },
    /// The process ended; no more events follow.
    Exit { code: Option<i32> },
    /// The version the carrier's own protocol server reported (Copilot ACP `initialize`: `agentInfo.version`), which can differ from
    /// `--version` (`specs/132` §17.2 item 5). Recorded for the seat; never a reason to grant anything.
    AgentVersion(String),
}

/// The identity-like fields of each account connector server (`source: "claudeai"`, or a `claude.ai …` / `claude_ai_…` name) in an
/// init's `mcp_servers`: every string-valued field that is not one of the neutral ones the CLI always sends (`name`, `status`, `source`,
/// and the transport and error fields). An entry with only those exposes no trusted identity (installed 2.1.351: `name`, `status`, `source`).
fn connector_identity_of(servers: &Value) -> Vec<(String, std::collections::BTreeMap<String, String>)> {
    let Some(list) = servers.as_array() else { return vec![] };
    list.iter()
        .filter_map(|s| {
            let name = s["name"].as_str()?;
            let account = s["source"] == "claudeai" || name.starts_with("claude.ai") || name.starts_with("claude_ai_");
            let mut fields = identity_fields(s);
            // The reported source is kept with the evidence (as a neutral field: it is not identity).
            if let Some(src) = s["source"].as_str() {
                fields.insert(SOURCE_FIELD.to_string(), src.to_string());
            }
            account.then(|| (name.to_string(), fields))
        })
        .collect()
}

/// The evidence field that holds a server's reported source. It records where the server came from; it is never identity.
pub const SOURCE_FIELD: &str = "source";

/// The identity-like fields of one reported server: every field that is not one of the neutral ones the CLI always sends, plus the
/// connector-instance id of its `config`. A value that is not a string is kept as its JSON text, never dropped.
fn identity_fields(s: &Value) -> std::collections::BTreeMap<String, String> {
    const NEUTRAL: &[&str] = &["name", "status", "source", "error", "scope", "type", "transport", "command", "args", "url", "tools", "config", "serverInfo", "sessionProxied", "capabilities", "instructions"];
    // `config.id` is reserved for the nested `config.id` of the report: a top-level field of that name is not identity (and so never a pin).
    let mut out: std::collections::BTreeMap<String, String> = s.as_object().into_iter().flatten().filter(|(k, v)| !NEUTRAL.contains(&k.as_str()) && k.as_str() != "config.id" && !v.is_null()).map(|(k, v)| (k.clone(), v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()))).collect();
    // Only a nonempty string counts: a number, object or empty value is no pin.
    if let Some(id) = s["config"]["id"].as_str().filter(|i| !i.is_empty()) {
        out.insert("config.id".into(), id.to_string());
    }
    out
}

/// One MCP server as the process itself reported it to `mcp_status`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ReportedServer {
    pub name: String,
    pub status: String,
    pub source: Option<String>,
    pub identity: std::collections::BTreeMap<String, String>,
    /// The server's tools by bare name (the CLI's own name for the call is `mcp__<server>__<tool>`).
    pub tools: Vec<String>,
}

fn reported_servers(list: &Value) -> Vec<ReportedServer> {
    list.as_array()
        .into_iter()
        .flatten()
        .map(|s| ReportedServer {
            name: s["name"].as_str().unwrap_or("").to_string(),
            status: s["status"].as_str().unwrap_or("").to_string(),
            source: s["source"].as_str().map(str::to_string),
            identity: identity_fields(s),
            tools: names_of(&s["tools"]),
        })
        .collect()
}

/// Turn one line of CLI output into events. Unknown or malformed lines yield nothing.
pub fn parse_line(line: &str) -> Vec<Event> {
    let Ok(m) = serde_json::from_str::<Value>(line) else { return vec![] };
    let mut out = Vec::new();
    match m["type"].as_str() {
        Some("system") if m["subtype"] == "init" => {
            out.push(Event::Init {
                session_id: m["session_id"].as_str().unwrap_or("").into(),
                tools: names_of(&m["tools"]),
                mcp_servers: m["mcp_servers"].as_array().map(|a| a.iter().map(|s| (s["name"].as_str().unwrap_or("").to_string(), s["status"].as_str().unwrap_or("").to_string())).collect()),
            });
            let extras = (names_of(&m["slash_commands"]), names_of(&m["skills"]), names_of(&m["agents"]), names_of(&m["plugins"]));
            let connectors = connector_identity_of(&m["mcp_servers"]);
            if !connectors.is_empty() {
                out.push(Event::InitConnectors(connectors));
            }
            if !(extras.0.is_empty() && extras.1.is_empty() && extras.2.is_empty() && extras.3.is_empty()) {
                out.push(Event::InitExtras { slash_commands: extras.0, skills: extras.1, agents: extras.2, plugins: extras.3 });
            }
            if let Some(model) = m["model"].as_str().filter(|s| !s.is_empty()) {
                out.push(Event::Served(model.into()));
            }
        }
        Some("assistant") => {
            for b in m["message"]["content"].as_array().into_iter().flatten() {
                match b["type"].as_str() {
                    Some("text") => out.push(Event::Text(b["text"].as_str().unwrap_or("").into())),
                    Some("tool_use") => out.push(Event::ToolUse { id: b["id"].as_str().unwrap_or("").into(), name: b["name"].as_str().unwrap_or("").into(), input: b["input"].clone() }),
                    _ => {}
                }
            }
            if m["message"]["usage"].is_object() {
                out.push(Event::Usage(Tokens::of(&m["message"]["usage"])));
            }
        }
        Some("user") => {
            for b in m["message"]["content"].as_array().into_iter().flatten() {
                if b["type"] == "tool_result" {
                    let is_error = b["is_error"].as_bool().unwrap_or(false);
                    let id: String = b["tool_use_id"].as_str().unwrap_or("").into();
                    out.push(Event::ToolResult { id, is_error });
                }
            }
        }
        Some("control_response") if m["response"]["request_id"].as_str().is_some_and(|id| id.starts_with(MCP_STATUS_ID)) => {
            let id: String = m["response"]["request_id"].as_str().unwrap_or("").into();
            if m["response"]["subtype"] == "success" && m["response"]["response"]["mcpServers"].is_array() {
                let servers = m["response"]["response"]["mcpServers"].as_array().into_iter().flatten().map(|s| (s["name"].as_str().unwrap_or("").to_string(), s["status"].as_str().unwrap_or("").to_string())).collect();
                out.push(Event::McpStatus { id: id.clone(), servers });
                out.push(Event::McpDetail { id, servers: reported_servers(&m["response"]["response"]["mcpServers"]) });
            } else {
                out.push(Event::McpUnverified { id });
            }
        }
        Some("control_response") if m["response"]["request_id"].as_str().is_some_and(|id| id.starts_with(SETTINGS_ID)) => {
            let id: String = m["response"]["request_id"].as_str().unwrap_or("").into();
            let eff = &m["response"]["response"]["effective"];
            if m["response"]["subtype"] == "success" && eff.is_object() {
                let off = eff["disableAllHooks"].as_bool().unwrap_or(false) || eff["allowManagedHooksOnly"].as_bool().unwrap_or(false);
                out.push(Event::SettingsReport { id, hooks: eff.get("hooks").cloned(), hooks_disabled: off });
            } else {
                out.push(Event::SettingsReport { id, hooks: None, hooks_disabled: true });
            }
        }
        Some("system") if m["subtype"] == "hook_response" => {
            out.push(Event::HookResponse { hook_event: m["hook_event"].as_str().unwrap_or("").into(), stderr: m["stderr"].as_str().unwrap_or("").into() });
        }
        // Only the top-level agent's text; a subagent's deltas carry a parent and are not the answer.
        Some("stream_event") if m["parent_tool_use_id"].is_null() && m["event"]["delta"]["type"] == "text_delta" => {
            if let Some(t) = m["event"]["delta"]["text"].as_str().filter(|t| !t.is_empty()) {
                out.push(Event::Delta(t.into()));
            }
        }
        Some("rate_limit_event") => {
            let i = &m["rate_limit_info"];
            let status = i["status"].as_str().unwrap_or("");
            if i["utilization"].is_number() || !status.is_empty() {
                let resets_at = ["resetsAt", "resets_at"].iter().find_map(|k| i[*k].as_i64().or_else(|| i[*k].as_f64().map(|f| f as i64)));
                out.push(Event::RateLimit { utilization: i["utilization"].as_f64().unwrap_or(0.0), window: i["rateLimitType"].as_str().unwrap_or("").into(), status: status.into(), resets_at });
            }
            if i["unifiedWindows"].is_object() {
                out.push(Event::RateWindows(m.clone()));
            }
        }
        Some("control_request") if m["request"]["subtype"] == "can_use_tool" => {
            let r = &m["request"];
            out.push(Event::Permission(Permission {
                request_id: m["request_id"].as_str().unwrap_or("").into(),
                tool_name: r["tool_name"].as_str().unwrap_or("").into(),
                input: r["input"].clone(),
                tool_use_id: r["tool_use_id"].as_str().map(String::from),
                blocked_path: r["blocked_path"].as_str().map(String::from),
                description: r["description"].as_str().map(String::from),
                acp_options: vec![],
                identity: r["connector_identity"].as_object().map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default(),
            }));
        }
        Some("result") => out.push(Event::Result {
            text: m["result"].as_str().unwrap_or("").into(),
            is_error: m["is_error"].as_bool().unwrap_or(false) || m["subtype"].as_str().is_some_and(|s| s != "success"),
            stop_reason: m["stop_reason"].as_str().map(String::from),
            total_cost_usd: m["total_cost_usd"].as_f64().unwrap_or(0.0),
            usage: Tokens::of(&m["usage"]),
            subtype: m["subtype"].as_str().unwrap_or("").into(),
            structured: Some(m["structured_output"].clone()).filter(|v| !v.is_null()),
        }),
        _ => {}
    }
    out
}

/// The id prefix of Delphi's own `mcp_status` requests, so their answers are told from the CLI's other replies.
const MCP_STATUS_ID: &str = "delphi-mcp-";
/// The request id of Delphi's `get_settings` check of the effective hooks.
const SETTINGS_ID: &str = "delphi-set-";

/// How long the settle loop waits for one `mcp_status` answer before it stops asking and sends the first turn: 3 seconds in the
/// daemon, as before, and 30 in this crate's own tests, whose stand-in answers with a shell script that starts `sed` per line and on
/// a loaded machine took longer than 3 seconds, so the loop gave up early and the test's count of answers came up short
/// (`specs/125` R11).
const MCP_ANSWER_WAIT: Duration = Duration::from_secs(if cfg!(test) { 30 } else { 3 });

/// Tool names from a list that holds either strings or objects with a `name`.
fn names_of(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|t| t.as_str().or_else(|| t["name"].as_str()).map(String::from)).collect()
}

/// `agy` output. Events: `init`, `step_update` (user input, agent response deltas, tool steps) and `result`.
pub fn parse_agy_line(line: &str) -> Vec<Event> {
    let Ok(m) = serde_json::from_str::<Value>(line) else { return vec![] };
    // Output includes the thinking. agy 1.5.23 already counts it in `output_tokens` (`total_tokens` = input + output, recorded
    // 2026-12-04 in tests/fixtures/agy); the first agy Delphi read (2026-10-23) gave it apart and no total. So the total decides
    // when there is one, and adding the two is only the fallback; adding them on 1.5.23 counted the thinking twice.
    let usage_of = |u: &Value| {
        let input = u["input_tokens"].as_u64().unwrap_or(0);
        let output = match u["total_tokens"].as_u64() {
            Some(total) if total >= input => total - input,
            _ => u["output_tokens"].as_u64().unwrap_or(0) + u["thinking_tokens"].as_u64().unwrap_or(0),
        };
        Tokens { input, cache_read: u["cache_read_tokens"].as_u64().unwrap_or(0), cache_write: 0, output }
    };
    let mut out = Vec::new();
    match m["event"].as_str() {
        Some("init") => {
            out.push(Event::Init { session_id: m["conversation_id"].as_str().unwrap_or("").into(), tools: names_of(&m["init"]["tools"]), mcp_servers: None });
            // The model the CLI's own `init` record names (carrier metadata, `specs/091` S5), never one the text claims.
            if let Some(model) = m["init"]["model"].as_str().filter(|s| !s.is_empty()) {
                out.push(Event::Served(model.into()));
            }
        }
        Some("step_update") => {
            let s = &m["step_update"];
            let id = s["step_index"].as_u64().unwrap_or(0).to_string();
            match (s["step_type"].as_str(), s["state"].as_str()) {
                (Some("agent_response"), _) => {
                    if let Some(t) = s["text_delta"].as_str().filter(|t| !t.is_empty()) {
                        out.push(Event::Text(t.into()));
                    }
                    if s["state"] == "DONE" && s["usage"].is_object() {
                        out.push(Event::Usage(usage_of(&s["usage"])));
                    }
                }
                (Some("tool"), Some("ACTIVE")) => out.push(Event::ToolUse { id, name: s["tool_name"].as_str().unwrap_or("").into(), input: s["tool_info"]["parameters"].clone() }),
                // Only a finished step is a result. A step that is still pending or running says nothing yet, and a
                // refused or cancelled one is a failure, not a completion.
                (Some("tool"), Some("DONE" | "COMPLETED" | "SUCCESS")) => out.push(Event::ToolResult { id, is_error: false }),
                (Some("tool"), Some("ERROR" | "FAILED" | "CANCELLED" | "CANCELED" | "DENIED" | "REJECTED")) => out.push(Event::ToolResult { id, is_error: true }),
                _ => {}
            }
        }
        Some("result") => {
            let r = &m["result"];
            let denied = r["denied_actions"].as_array().map(|a| a.len()).unwrap_or(0);
            let is_error = r["status"].as_str().is_some_and(|s| s != "SUCCESS");
            // A failed run has an empty `response`; the reason (a spent quota, its reset time) is in `error`.
            let response = r["response"].as_str().unwrap_or("");
            let text = if is_error && response.is_empty() { r["error"].as_str().unwrap_or("") } else { response };
            out.push(Event::Result {
                text: text.into(),
                is_error,
                stop_reason: (denied > 0).then(|| format!("{} action(s) denied by the CLI", denied)),
                total_cost_usd: 0.0,
                usage: usage_of(&r["usage"]),
                subtype: r["status"].as_str().unwrap_or("").to_lowercase(),
                structured: Some(r["structured_output"].clone()).filter(|v| !v.is_null()),
            });
        }
        _ => {}
    }
    out
}

/// The schema file a Codex span with a `json_schema` is given, inside the span's own scratch directory.
pub const CODEX_SCHEMA_FILE: &str = "delphi-output-schema.json";

/// `codex exec --json` output (`specs/047` §5): `thread.started`, `turn.started`, `item.completed` (an `agent_message`,
/// or a `command_execution`), `turn.completed` with the usage, and `turn.failed` / `error` when it cannot answer. It
/// keeps the last message, which is the answer, to put in the result.
#[derive(Debug, Default)]
pub struct CodexParser {
    /// Whether a schema was asked for, so the final message is also returned parsed.
    structured: bool,
    last: String,
    failure: Option<String>,
}

impl CodexParser {
    pub fn new(structured: bool) -> CodexParser {
        CodexParser { structured, ..Default::default() }
    }

    pub fn line(&mut self, line: &str) -> Vec<Event> {
        let Ok(m) = serde_json::from_str::<Value>(line) else { return vec![] };
        let mut out = Vec::new();
        match m["type"].as_str() {
            Some("thread.started") => out.push(Event::Init { session_id: m["thread_id"].as_str().unwrap_or("").into(), tools: vec![], mcp_servers: None }),
            Some("item.started") if m["item"]["type"] == "command_execution" => {
                out.push(Event::ToolUse { id: m["item"]["id"].as_str().unwrap_or("").into(), name: "command_execution".into(), input: json!({"command": m["item"]["command"]}) });
            }
            Some("item.completed") => {
                let it = &m["item"];
                match it["type"].as_str() {
                    Some("agent_message") => {
                        let t = it["text"].as_str().unwrap_or("");
                        self.last = t.into();
                        out.push(Event::Text(t.into()));
                    }
                    Some("command_execution") => {
                        out.push(Event::ToolResult { id: it["id"].as_str().unwrap_or("").into(), is_error: it["exit_code"].as_i64().is_some_and(|c| c != 0) || it["status"] == "failed" });
                    }
                    _ => {}
                }
            }
            Some("error") => self.failure = Some(m["message"].as_str().unwrap_or("error").into()),
            Some("turn.failed") => {
                let why = m["error"]["message"].as_str().map(String::from).or_else(|| self.failure.clone()).unwrap_or_else(|| "the turn failed".into());
                out.push(Event::Result { text: why, is_error: true, stop_reason: None, total_cost_usd: 0.0, usage: Tokens::default(), subtype: "turn_failed".into(), structured: None });
            }
            Some("turn.completed") => {
                let u = &m["usage"];
                let n = |k: &str| u[k].as_u64().unwrap_or(0);
                // `input_tokens` includes the cached ones; reasoning tokens are billed as output.
                let usage = Tokens { input: n("input_tokens").saturating_sub(n("cached_input_tokens")), cache_read: n("cached_input_tokens"), cache_write: n("cache_write_input_tokens"), output: n("output_tokens") + n("reasoning_output_tokens") };
                let structured = if self.structured { serde_json::from_str::<Value>(self.last.trim()).ok() } else { None };
                out.push(Event::Result { text: self.last.clone(), is_error: false, stop_reason: None, total_cost_usd: 0.0, usage, subtype: "success".into(), structured });
            }
            _ => {}
        }
        out
    }
}

/// `codex app-server --stdio` (`specs/047` §5.1): newline-delimited JSON-RPC without a `jsonrpc` field. It drives the
/// handshake (`initialize`, `initialized`, `thread/start`, `turn/start`), turns notifications into events, turns the server's
/// approval requests into [`Event::Permission`], and refuses every other server request, so nothing is granted that Delphi
/// did not judge. The thread is read-only with `approvalPolicy: "on-request"`; a writable root for a Builder is unprobed and
/// not offered.
#[derive(Debug)]
pub struct CodexAppServer {
    prompt: String,
    model: String,
    cwd: String,
    effort: Option<String>,
    last: String,
    tokens: Tokens,
}

const APP_INIT: i64 = 1;
const APP_THREAD: i64 = 2;
const APP_TURN: i64 = 3;

impl CodexAppServer {
    pub fn new(prompt: &str, model: &str, cwd: &std::path::Path, effort: Option<String>) -> CodexAppServer {
        CodexAppServer { prompt: prompt.into(), model: model.into(), cwd: cwd.display().to_string(), effort, last: String::new(), tokens: Tokens::default() }
    }

    /// The first line to send; the rest follow the server's answers.
    pub fn first_line(&self) -> String {
        json!({"id": APP_INIT, "method": "initialize", "params": {"clientInfo": {"name": "delphi", "version": env!("CARGO_PKG_VERSION")}}}).to_string()
    }

    /// What one line from the server means: events for the caller, and lines to send back.
    pub fn line(&mut self, line: &str) -> (Vec<Event>, Vec<String>) {
        let Ok(m) = serde_json::from_str::<Value>(line) else { return (vec![], vec![]) };
        let (mut ev, mut send) = (Vec::new(), Vec::new());
        let p = &m["params"];
        match (m["id"].as_i64(), m["method"].as_str()) {
            (Some(_), None) if m.get("error").is_some() => {
                let why = format!("codex app-server: {}", m["error"]["message"].as_str().unwrap_or("request failed"));
                ev.push(Event::Result { text: why, is_error: true, stop_reason: None, total_cost_usd: 0.0, usage: Tokens::default(), subtype: "app_server_error".into(), structured: None });
            }
            (Some(APP_INIT), None) => {
                send.push(json!({"method": "initialized"}).to_string());
                let mut params = json!({"cwd": self.cwd, "approvalPolicy": "on-request", "sandbox": "read-only", "ephemeral": true});
                if !self.model.is_empty() {
                    params["model"] = json!(self.model);
                }
                send.push(json!({"id": APP_THREAD, "method": "thread/start", "params": params}).to_string());
            }
            (Some(APP_THREAD), None) => {
                let tid = m["result"]["thread"]["id"].as_str().unwrap_or("");
                ev.push(Event::Init { session_id: tid.into(), tools: vec![], mcp_servers: None });
                // `thread/start` answers with the model the thread runs (carrier metadata, `specs/091` S5). `codex exec --json`
                // reports none, so that transport stays `unknown`.
                if let Some(model) = m["result"]["model"].as_str().filter(|s| !s.is_empty()) {
                    ev.push(Event::Served(model.into()));
                }
                let mut params = json!({"threadId": tid, "input": [{"type": "text", "text": self.prompt}]});
                if let Some(e) = &self.effort {
                    params["effort"] = json!(e);
                }
                send.push(json!({"id": APP_TURN, "method": "turn/start", "params": params}).to_string());
            }
            (Some(id), Some(method)) => match method {
                "item/commandExecution/requestApproval" => ev.push(Event::Permission(Permission {
                    request_id: id.to_string(),
                    tool_name: "Bash".into(),
                    input: json!({"command": p["command"], "cwd": p["cwd"]}),
                    tool_use_id: p["itemId"].as_str().map(String::from),
                    blocked_path: None,
                    description: p["reason"].as_str().map(String::from),
                    acp_options: vec![],
                    identity: Default::default(),
                })),
                "item/fileChange/requestApproval" => ev.push(Event::Permission(Permission {
                    request_id: id.to_string(),
                    tool_name: "Edit".into(),
                    input: json!({"reason": p["reason"], "grant_root": p["grantRoot"]}),
                    tool_use_id: p["itemId"].as_str().map(String::from),
                    blocked_path: p["grantRoot"].as_str().map(String::from),
                    description: p["reason"].as_str().map(String::from),
                    acp_options: vec![],
                    identity: Default::default(),
                })),
                // Permissions, questions to the user, elicitations, tool calls and the older approval forms: not granted.
                _ => send.push(json!({"id": id, "error": {"code": -32601, "message": "not supported by Delphi"}}).to_string()),
            },
            (None, Some("item/started")) if p["item"]["type"] == "commandExecution" => {
                ev.push(Event::ToolUse { id: p["item"]["id"].as_str().unwrap_or("").into(), name: "command_execution".into(), input: json!({"command": p["item"]["command"]}) });
            }
            (None, Some("item/completed")) => {
                let it = &p["item"];
                match it["type"].as_str() {
                    Some("agentMessage") => {
                        let t = it["text"].as_str().unwrap_or("");
                        self.last = t.into();
                        ev.push(Event::Text(t.into()));
                    }
                    Some("commandExecution") => ev.push(Event::ToolResult { id: it["id"].as_str().unwrap_or("").into(), is_error: it["status"] != "completed" || it["exitCode"].as_i64().is_some_and(|c| c != 0) }),
                    _ => {}
                }
            }
            (None, Some("item/agentMessage/delta")) => ev.push(Event::Delta(p["delta"].as_str().unwrap_or("").into())),
            (None, Some("thread/tokenUsage/updated")) => {
                let u = &p["tokenUsage"]["total"];
                let n = |k: &str| u[k].as_u64().unwrap_or(0);
                // `inputTokens` includes the cached ones; reasoning tokens are billed as output.
                self.tokens = Tokens { input: n("inputTokens").saturating_sub(n("cachedInputTokens")), cache_read: n("cachedInputTokens"), cache_write: n("cacheWriteInputTokens"), output: n("outputTokens") + n("reasoningOutputTokens") };
            }
            (None, Some("turn/completed")) => {
                let t = &p["turn"];
                let ok = t["status"] == "completed";
                let text = if ok { self.last.clone() } else { t["error"]["message"].as_str().map(String::from).unwrap_or_else(|| format!("the turn ended `{}`", t["status"].as_str().unwrap_or("unknown"))) };
                ev.push(Event::Result { text, is_error: !ok, stop_reason: None, total_cost_usd: 0.0, usage: self.tokens, subtype: if ok { "success".into() } else { "turn_failed".into() }, structured: None });
            }
            _ => {}
        }
        (ev, send)
    }
}

/// The answer to an approval request: `accept` or `decline` and nothing else, because `acceptForSession` and
/// `acceptWithExecpolicyAmendment` grant future commands without asking (`specs/047` §1.1).
pub fn codex_approval_reply(p: &Permission, d: &Decision) -> String {
    let id: Value = serde_json::from_str(&p.request_id).unwrap_or_else(|_| json!(p.request_id));
    json!({"id": id, "result": {"decision": if *d == Decision::Allow { "accept" } else { "decline" }}}).to_string()
}

/// `copilot --acp` (`specs/051` §2.2, §6.4, §6.5): Agent Client Protocol on stdio over JSON-RPC 2.0.
/// It drives the handshake (`initialize`, `session/new`, `session/prompt`), turns notifications into events,
/// turns `session/request_permission` into [`Event::Permission`], and answers `allow_once` or `reject`
/// (never `allow_always`).
///
/// It is also the seat's read watchdog (`specs/132` §17.2 item 4): a `tool_call` of `kind: "read"` whose path is outside the seat's
/// places (its working directory and scratch) and that finishes without a `session/request_permission` having been sent for it ran
/// unasked, so the seat is stopped: the parser ends the span with a `read_watchdog` result.
#[derive(Debug)]
pub struct CopilotAcp {
    prompt: String,
    cwd: String,
    last: String,
    tokens: Tokens,
    failure: Option<String>,
    /// Where the seat may read without asking: its working directory and its scratch.
    places: Vec<PathBuf>,
    /// Out-of-place reads seen in the stream: call id to path.
    outside_reads: HashMap<String, String>,
    /// Call ids a permission request was sent for.
    asked: std::collections::HashSet<String>,
}

/// The `subtype` of the result that ends a Copilot ACP seat its read watchdog stopped.
pub const ACP_READ_WATCHDOG: &str = "read_watchdog";

/// The path a Copilot ACP tool call names: its first location, else the raw input's path.
fn acp_path(tc: &Value) -> Option<&str> {
    let raw = &tc["rawInput"];
    tc["locations"].as_array().and_then(|a| a.first()).and_then(|l| l["path"].as_str()).or_else(|| raw["path"].as_str()).or_else(|| raw["fileName"].as_str()).or_else(|| raw["file_path"].as_str())
}

/// A path with `.` and `..` taken out by text alone (nothing is read).
fn lexical(p: &std::path::Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// Whether `path` (relative ones against `cwd`) lies inside one of `places`, by its text and, where both exist, by their real paths
/// (so `/var` and `/private/var` on macOS, or a symbolic link that leads out, are judged by where they lead).
pub fn acp_path_inside(places: &[PathBuf], cwd: &std::path::Path, path: &str) -> bool {
    let p = std::path::Path::new(path);
    let abs = lexical(&if p.is_absolute() { p.to_path_buf() } else { cwd.join(p) });
    let real = abs.canonicalize().ok();
    places.iter().any(|place| {
        let place_real = place.canonicalize().ok();
        match (&real, &place_real) {
            (Some(r), Some(pr)) => r.starts_with(pr),
            // A path that does not exist (yet): its text must be inside the place's text or real path.
            _ => abs.starts_with(lexical(place)) || place_real.as_ref().is_some_and(|pr| abs.starts_with(pr)),
        }
    })
}

const COPILOT_ACP_INIT: i64 = 1;
const COPILOT_ACP_NEW: i64 = 2;
const COPILOT_ACP_PROMPT: i64 = 3;

impl CopilotAcp {
    pub fn new(prompt: &str, cwd: &std::path::Path) -> CopilotAcp {
        CopilotAcp {
            prompt: prompt.into(),
            cwd: cwd.display().to_string(),
            last: String::new(),
            tokens: Tokens::default(),
            failure: None,
            places: vec![cwd.to_path_buf()],
            outside_reads: HashMap::new(),
            asked: Default::default(),
        }
    }

    /// Add a place the seat may read in (its scratch, when that is not its working directory).
    pub fn with_place(mut self, place: &std::path::Path) -> CopilotAcp {
        self.places.push(place.to_path_buf());
        self
    }

    /// A read outside the seat's places that finished with no permission request sent for it: the CLI's own path check let it
    /// through unasked. The seat stops here, before the model can use what it read: the result that ends the span.
    fn unasked_read(&mut self, id: &str, status: &Value) -> Option<Event> {
        if *status != "completed" || self.asked.contains(id) {
            return None;
        }
        let path = self.outside_reads.remove(id)?;
        let shown: String = path.chars().take(200).collect();
        Some(Event::Result {
            text: format!("stopped by Delphi's watchdog: the seat read `{}`, outside its working directory and scratch, without asking", shown),
            is_error: true,
            stop_reason: None,
            total_cost_usd: 0.0,
            usage: self.tokens,
            subtype: ACP_READ_WATCHDOG.into(),
            structured: None,
        })
    }

    /// The first line to send (`initialize`).
    pub fn first_line(&self) -> String {
        json!({
            "jsonrpc": "2.0",
            "id": COPILOT_ACP_INIT,
            "method": "initialize",
            "params": {
                "clientInfo": {"name": "delphi", "version": env!("CARGO_PKG_VERSION")},
                "protocolVersion": 1
            }
        })
        .to_string()
    }

    /// What one line from the server means: events for the caller, and lines to send back.
    pub fn line(&mut self, line: &str) -> (Vec<Event>, Vec<String>) {
        let Ok(m) = serde_json::from_str::<Value>(line) else { return (vec![], vec![]) };
        let (mut ev, mut send) = (Vec::new(), Vec::new());
        let p = &m["params"];

        match (m["id"].as_i64(), m["method"].as_str()) {
            (Some(_), None) if m.get("error").is_some() => {
                let why = format!("copilot acp: {}", m["error"]["message"].as_str().unwrap_or("request failed"));
                ev.push(Event::Result {
                    text: why,
                    is_error: true,
                    stop_reason: None,
                    total_cost_usd: 0.0,
                    usage: Tokens::default(),
                    subtype: "acp_error".into(),
                    structured: None,
                });
            }
            (Some(COPILOT_ACP_INIT), None) => {
                if let Some(v) = m["result"]["agentInfo"]["version"].as_str().filter(|v| !v.trim().is_empty()) {
                    ev.push(Event::AgentVersion(v.chars().take(40).collect()));
                }
                send.push(json!({
                    "jsonrpc": "2.0",
                    "id": COPILOT_ACP_NEW,
                    "method": "session/new",
                    "params": {"cwd": self.cwd}
                }).to_string());
            }
            (Some(COPILOT_ACP_NEW), None) => {
                let sid = m["result"]["sessionId"].as_str().unwrap_or("");
                ev.push(Event::Init { session_id: sid.into(), tools: vec![], mcp_servers: None });
                send.push(json!({
                    "jsonrpc": "2.0",
                    "id": COPILOT_ACP_PROMPT,
                    "method": "session/prompt",
                    "params": {
                        "sessionId": sid,
                        "prompt": [{"type": "text", "text": self.prompt}]
                    }
                }).to_string());
            }
            (Some(_), Some("session/request_permission")) => {
                let id_val = m["id"].clone();
                let request_id = if let Some(n) = id_val.as_i64() { n.to_string() } else { id_val.as_str().unwrap_or("0").to_string() };
                let tc = &p["toolCall"];
                let kind = tc["kind"].as_str().unwrap_or("");
                let raw = &tc["rawInput"];
                let tool_use_id = tc["toolCallId"].as_str().map(String::from);
                if let Some(id) = &tool_use_id {
                    self.asked.insert(id.clone());
                }
                let acp_options: Vec<(String, String)> = p["options"].as_array().into_iter().flatten().filter_map(|o| Some((o["optionId"].as_str()?.to_string(), o["kind"].as_str().unwrap_or("").to_string()))).collect();
                let description = tc["title"].as_str().map(String::from);
                match kind {
                    "edit" | "write" => {
                        let path = tc["locations"].as_array().and_then(|a| a.first()).and_then(|l| l["path"].as_str())
                            .or_else(|| raw["fileName"].as_str())
                            .or_else(|| raw["path"].as_str())
                            .or_else(|| raw["file_path"].as_str());
                        ev.push(Event::Permission(Permission {
                            request_id,
                            tool_name: "Edit".into(),
                            input: json!({
                                "file_path": path,
                                "path": path,
                                "diff": raw["diff"]
                            }),
                            tool_use_id,
                            blocked_path: path.map(String::from),
                            description,
                            acp_options: acp_options.clone(),
                            identity: Default::default(),
                        }));
                    }
                    "execute" | "bash" | "shell" => {
                        let cmd = raw["command"].as_str()
                            .or_else(|| raw["commands"].as_array().and_then(|a| a.first()).and_then(|c| c.as_str()))
                            .unwrap_or("");
                        ev.push(Event::Permission(Permission {
                            request_id,
                            tool_name: "Bash".into(),
                            input: json!({"command": cmd}),
                            tool_use_id,
                            blocked_path: None,
                            description,
                            acp_options: acp_options.clone(),
                            identity: Default::default(),
                        }));
                    }
                    "read" => {
                        let path = tc["locations"].as_array().and_then(|a| a.first()).and_then(|l| l["path"].as_str())
                            .or_else(|| raw["fileName"].as_str())
                            .or_else(|| raw["path"].as_str());
                        ev.push(Event::Permission(Permission {
                            request_id,
                            tool_name: "Read".into(),
                            input: json!({"file_path": path, "path": path}),
                            tool_use_id,
                            blocked_path: path.map(String::from),
                            description,
                            acp_options: acp_options.clone(),
                            identity: Default::default(),
                        }));
                    }
                    _ => {
                        let tool_name = if !kind.is_empty() { kind } else { "tool" };
                        ev.push(Event::Permission(Permission {
                            request_id,
                            tool_name: tool_name.into(),
                            input: raw.clone(),
                            tool_use_id,
                            blocked_path: None,
                            description,
                            acp_options: acp_options.clone(),
                            identity: Default::default(),
                        }));
                    }
                }
            }
            (Some(id), Some(_other_method)) => {
                send.push(json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": {"code": -32601, "message": "not supported by Delphi"}
                }).to_string());
            }
            (None, Some("session/update")) => {
                let u = &p["update"];
                match u["sessionUpdate"].as_str() {
                    Some("agent_message_chunk") => {
                        if let Some(t) = u["content"]["text"].as_str() {
                            self.last.push_str(t);
                            ev.push(Event::Text(t.into()));
                        }
                    }
                    Some("tool_call") => {
                        let id = u["toolCallId"].as_str().unwrap_or("");
                        if u["kind"] == "read" && !id.is_empty() {
                            if let Some(path) = acp_path(u).filter(|p| !acp_path_inside(&self.places, std::path::Path::new(&self.cwd), p)) {
                                self.outside_reads.insert(id.to_string(), path.to_string());
                            }
                        }
                        // A call reported already finished in its first notification is judged at once.
                        if let Some(stop) = self.unasked_read(id, &u["status"]) {
                            ev.push(stop);
                            return (ev, send);
                        }
                        ev.push(Event::ToolUse {
                            id: u["toolCallId"].as_str().unwrap_or("").into(),
                            name: u["kind"].as_str().unwrap_or("tool").into(),
                            input: u["rawInput"].clone(),
                        });
                    }
                    Some("tool_call_update") => {
                        let id = u["toolCallId"].as_str().unwrap_or("");
                        if let Some(stop) = self.unasked_read(id, &u["status"]) {
                            ev.push(stop);
                            return (ev, send);
                        }
                        ev.push(Event::ToolResult {
                            id: id.into(),
                            is_error: u["status"] == "failed",
                        });
                    }
                    _ => {}
                }
            }
            (Some(COPILOT_ACP_PROMPT), None) => {
                let r = &m["result"];
                let u = &r["usage"];
                let n = |k: &str| u[k].as_u64().unwrap_or(0);
                self.tokens = Tokens {
                    input: n("inputTokens").saturating_sub(n("cachedReadTokens")),
                    cache_read: n("cachedReadTokens"),
                    cache_write: n("cachedWriteTokens"),
                    output: n("outputTokens") + n("thoughtTokens"),
                };
                let stop_reason = r["stopReason"].as_str();
                let is_error = stop_reason.is_some_and(|s| s == "error" || s == "failed");
                let text = if is_error && self.last.is_empty() {
                    self.failure.clone().unwrap_or_else(|| "copilot prompt failed".into())
                } else {
                    self.last.clone()
                };
                ev.push(Event::Result {
                    text,
                    is_error,
                    stop_reason: stop_reason.map(String::from),
                    total_cost_usd: 0.0,
                    usage: self.tokens,
                    subtype: if is_error { "prompt_failed".into() } else { "success".into() },
                    structured: None,
                });
            }
            _ => {}
        }
        (ev, send)
    }
}

/// The answer to an approval request in Copilot ACP, in the protocol's own shape: the request's `allow_once` option for an allow, its
/// `reject_once` option for a denial, and `cancelled` when the request offers no such option. Never `allow_always`, which persists the
/// permission and would bypass future cards (`specs/051` §6.4 i). (Before `specs/132` C10 the reply was `{"decision": ...}`, which the
/// protocol does not define: probed 2026-11-21, a reject in it failed the call; an allow in it was never shown to apply. In this shape, probed
/// the same day, an allowed `create` wrote its file and a rejected one did not.)
pub fn copilot_approval_reply(p: &Permission, d: &Decision) -> String {
    let id: Value = serde_json::from_str(&p.request_id).unwrap_or_else(|_| json!(p.request_id));
    let want = if *d == Decision::Allow { "allow_once" } else { "reject_once" };
    let outcome = match p.acp_options.iter().find(|(_, kind)| kind == want) {
        Some((option, _)) => json!({"outcome": "selected", "optionId": option}),
        None => json!({"outcome": "cancelled"}),
    };
    json!({"jsonrpc": "2.0", "id": id, "result": {"outcome": outcome}}).to_string()
}

/// A tool name that matches nothing: `--available-tools` with it offers the model zero tools. An empty value would mean "no
/// narrowing" (`specs/051` §6.4), so a span with no tools is never launched with an empty list.
pub const COPILOT_NO_TOOLS: &str = "delphi-no-tools";
/// Inside the span's own scratch directory: the CLI's home (session state, so prompts and tool output stay out of the
/// operator's `~/.copilot`; the login is in the OS keychain, `specs/051` §6.4) and its log files.
pub const COPILOT_HOME_DIR: &str = ".copilot-home";
const COPILOT_LOG_DIR: &str = ".copilot-logs";
/// The read tools a span with `Tools::Standard` is offered. Writes and shell are denied by the CLI without an approver.
pub(crate) const COPILOT_READ_TOOLS: [&str; 3] = ["view", "grep", "glob"];

/// The tools a Copilot ACP Builder is offered (`specs/132` §17.2 item 1): the reads (inside its worktree they run without asking; outside
/// they come to Delphi's gate as permission requests, which refuses them) and the native edit tools, whose every call is a permission
/// request Delphi's gate judges. Which edit tool a model gets differs by family (`apply_patch` for some), so all three are named; a name a
/// model lacks offers nothing. Never `bash` (a Builder's commands are Delphi's), `sql`, `web_fetch`, `str_replace_editor` (it also reads),
/// or the agent, task and workflow tools.
pub const COPILOT_ACP_BUILDER_TOOLS: [&str; 6] = ["view", "grep", "glob", "edit", "create", "apply_patch"];

/// The system's temporary roots, which a Copilot seat may otherwise read without asking (`specs/132` §17.1 finding 4).
const TEMP_ROOTS: [&str; 4] = ["/tmp", "/private/tmp", "/var/folders", "/private/var/folders"];

/// The seat's scratch: its own directory when the launch names one, else its working directory.
pub fn copilot_scratch(l: &Launch) -> PathBuf {
    l.opts.scratch.clone().unwrap_or_else(|| l.cwd.clone())
}

/// Whether `inner` lies inside `outer`, by text or by real path.
fn within(outer: &std::path::Path, inner: &std::path::Path) -> bool {
    let real = |p: &std::path::Path| p.canonicalize().unwrap_or_else(|_| lexical(p));
    lexical(inner).starts_with(lexical(outer)) || real(inner).starts_with(real(outer))
}

/// `--deny-tool` rules for reads of each temporary root (`$TMPDIR`, `/tmp`, `/private/tmp`, `/var/folders`, `/private/var/folders`),
/// except a root that holds the seat's working directory or scratch: a Copilot rule cannot carve out an exception (`copilot help
/// permissions`: "a pattern cannot exclude paths") and deny beats every allow, so such a root is left to Delphi's gate and watchdog.
pub fn copilot_acp_deny_rules(cwd: &std::path::Path, scratch: &std::path::Path, tmpdir: &std::path::Path) -> Vec<String> {
    let mut roots: Vec<PathBuf> = Vec::new();
    let tmp = lexical(tmpdir);
    if tmp.is_absolute() && tmp.components().count() > 1 {
        roots.push(tmp);
    }
    roots.extend(TEMP_ROOTS.iter().map(PathBuf::from));
    let mut rules: Vec<String> = Vec::new();
    for r in roots {
        if within(&r, cwd) || within(&r, scratch) {
            continue;
        }
        let rule = format!("read({}/**)", r.display().to_string().trim_end_matches('/'));
        if !rules.contains(&rule) {
            rules.push(rule);
        }
    }
    rules
}

/// A premium-request count (a JSON number, whole or fractional) in thousandths, rounded; anything else is 0.
fn premium_milli(v: &Value) -> u64 {
    v.as_f64().filter(|f| f.is_finite() && *f > 0.0).map(|f| (f * 1000.0).round() as u64).unwrap_or(0)
}

/// `copilot --output-format json` output (`specs/051` §2.1, §6.4): one JSON object per line. It keeps the last non-empty
/// assistant message (the answer), the model the stream reports, and the usage of the last `session.usage_checkpoint`, and
/// ends the span at the `result` line.
#[derive(Debug, Default)]
pub struct CopilotParser {
    /// The model the span asked for; the stream must report the same one (one login serves several vendors).
    expected: String,
    reported: Option<String>,
    last: String,
    failure: Option<String>,
    tokens: Tokens,
    meter: Option<(u64, u64)>,
    tools_seen: bool,
}

impl CopilotParser {
    pub fn new(expected_model: &str) -> CopilotParser {
        CopilotParser { expected: expected_model.into(), ..Default::default() }
    }

    /// Note the model the stream reports; a change is passed on once, for the seat receipt.
    fn report(&mut self, model: &str, out: &mut Vec<Event>) {
        if self.reported.as_deref() != Some(model) {
            self.reported = Some(model.into());
            out.push(Event::Served(model.into()));
        }
    }

    pub fn line(&mut self, line: &str) -> Vec<Event> {
        let Ok(m) = serde_json::from_str::<Value>(line) else { return vec![] };
        let d = &m["data"];
        let mut out = Vec::new();
        match m["type"].as_str() {
            Some("session.tools_updated") => {
                if let Some(model) = d["model"].as_str() {
                    self.report(model, &mut out);
                }
            }
            Some("assistant.message") => {
                if let Some(model) = d["model"].as_str() {
                    self.report(model, &mut out);
                }
                if let Some(t) = d["content"].as_str().filter(|t| !t.trim().is_empty()) {
                    self.last = t.into();
                    out.push(Event::Text(t.into()));
                }
            }
            Some("tool.execution_start") => out.push(Event::ToolUse { id: d["toolCallId"].as_str().unwrap_or("").into(), name: d["toolName"].as_str().unwrap_or("").into(), input: d["arguments"].clone() }),
            Some("tool.execution_complete") => out.push(Event::ToolResult { id: d["toolCallId"].as_str().unwrap_or("").into(), is_error: d["success"] == false }),
            Some("model.call_final_result") if d["result"].as_str().is_some_and(|r| r != "success") => self.failure = Some(format!("the model call ended with `{}`", d["result"].as_str().unwrap_or(""))),
            Some("session.usage_checkpoint") => {
                // The tool list is what the CLI really offered; the seat record shows it, and a span asked for none can be checked.
                if !self.tools_seen {
                    self.tools_seen = true;
                    let tools = d["promptCacheBreakState"].as_array().into_iter().flatten().flat_map(|s| s["models"].as_object().into_iter().flat_map(|ms| ms.values())).next().map(|mm| mm["tools"].as_array().into_iter().flatten().filter_map(|t| t["name"].as_str().map(String::from)).collect::<Vec<_>>()).unwrap_or_default();
                    out.push(Event::Init { session_id: String::new(), tools, mcp_servers: None });
                }
                self.meter = Some((premium_milli(&d["totalPremiumRequests"]), d["totalNanoAiu"].as_u64().unwrap_or(0)));
                let t = &d["accountingSnapshot"]["tokenDetails"];
                let n = |k: &str| t[k]["tokenCount"].as_u64().unwrap_or(0);
                self.tokens = Tokens { input: n("input"), cache_read: n("cache_read"), cache_write: n("cache_write"), output: n("output") };
            }
            Some(t) if t == "error" || t.ends_with(".error") => self.failure = Some(d["message"].as_str().or_else(|| m["message"].as_str()).unwrap_or("the CLI reported an error").into()),
            Some("result") => {
                let code = m["exitCode"].as_i64().unwrap_or(0);
                let wrong_model = self.reported.as_ref().filter(|r| !self.expected.is_empty() && **r != self.expected).cloned();
                let (text, is_error, subtype) = if let Some(r) = wrong_model {
                    // The family of an answer is the model's, not the CLI's: a seat asked for one and served by another is refused.
                    (format!("asked for `{}`, served by `{}`", self.expected, r), true, "model_mismatch")
                } else if let Some(f) = self.failure.take() {
                    (f, true, "error")
                } else if code != 0 {
                    (format!("copilot exited with code {}", code), true, "error")
                } else {
                    (self.last.clone(), false, "success")
                };
                // The final `usage.premiumRequests` is the CLI's own total for the run: it is kept over the last checkpoint's, and a
                // difference is noted in the error log (`specs/132` §6.4).
                let last = m["usage"].get("premiumRequests").map(premium_milli);
                let meter = match (self.meter.take(), last) {
                    (Some((checkpoint, nano_aiu)), Some(fin)) => {
                        if checkpoint != fin {
                            delphi_core::elog::warn("harness", "copilot_premium_mismatch", "copilot's final premium-request count differs from its last checkpoint; the final one is kept", json!({"checkpoint_milli": checkpoint, "final_milli": fin}));
                        }
                        Some((fin, nano_aiu))
                    }
                    (Some(m), None) => Some(m),
                    (None, Some(fin)) => Some((fin, 0)),
                    (None, None) => None,
                };
                if let Some((premium_milli, nano_aiu)) = meter {
                    out.push(Event::Meter { premium_milli, nano_aiu });
                }
                out.push(Event::Result { text, is_error, stop_reason: None, total_cost_usd: 0.0, usage: self.tokens, subtype: subtype.into(), structured: None });
            }
            _ => {}
        }
        out
    }
}

/// The `control_response` line for a decision. Never carries `updatedPermissions`.
pub fn response_line(p: &Permission, d: &Decision) -> String {
    let body = match d {
        Decision::Allow => json!({"behavior": "allow", "updatedInput": p.input}),
        Decision::Deny(why) => json!({"behavior": "deny", "message": why}),
    };
    json!({"type": "control_response", "response": {"subtype": "success", "request_id": p.request_id, "response": body}}).to_string()
}

/// The longest line of CLI output that is kept.
const MAX_LINE: usize = 8 << 20;

/// The first user turn, as the CLI's input format wants it.
fn first_turn(l: &Launch) -> String {
    match l.cli {
        Cli::Claude => json!({"type": "user", "message": {"role": "user", "content": l.user_prompt}}),
        // `agy` has no system-prompt flag: the governance and role come first in the user turn. It cannot turn
        // its tools off either, so a role that should have none is told so (a request, not an enforcement: the
        // engine treats every agy span as untrusted and checks the projects afterwards).
        // `codex exec` reads a plain-text prompt from stdin. It has no system-prompt flag either, and its tools cannot be
        // switched off, so the role is told to answer in text (a request: the sandbox is read-only and the span untrusted).
        Cli::Codex => return format!("{}\n\nDo not run commands or call tools. Answer in text only.\n\n{}\n", l.system_prompt, l.user_prompt),
        // `copilot` reads a plain-text prompt from stdin (no `-p`: it would be visible in `ps`). It has no system-prompt flag, and
        // its tools are narrowed by `--available-tools`, so a span with none is told that, truthfully.
        Cli::Copilot => {
            let no_tools = if l.tools == Tools::None && !copilot_l1(l) { "Do not call tools. Answer in text only.\n\n" } else { "" };
            return format!("{}\n\n{}{}\n", l.system_prompt, no_tools, l.user_prompt);
        }
        Cli::Agy => {
            // With the Delphi bridge there is something to call (a gate denies the rest), so the sentence would be false.
            let no_tools = if l.tools == Tools::None && l.profile.mcp_config.is_none() { "Do not call any tools. Answer in text only.\n\n" } else { "" };
            json!({"event": "user", "message": {"content": format!("{}\n\n{}{}", l.system_prompt, no_tools, l.user_prompt)}})
        }
    }
    .to_string()
        + "\n"
}

/// Read one line into `buf` (without its newline), keeping at most `cap` bytes. `Some(true)` is a line within the cap;
/// `Some(false)` is a longer one, which has been read to its end and discarded; `None` is the end of the stream.
async fn read_capped_line<R: tokio::io::AsyncBufRead + Unpin>(r: &mut R, cap: usize, buf: &mut Vec<u8>) -> std::io::Result<Option<bool>> {
    buf.clear();
    let (mut over, mut any) = (false, false);
    loop {
        let chunk = r.fill_buf().await?;
        if chunk.is_empty() {
            return Ok(any.then_some(!over));
        }
        any = true;
        let (take, done) = match chunk.iter().position(|b| *b == b'\n') {
            Some(i) => (i, true),
            None => (chunk.len(), false),
        };
        if !over {
            if buf.len() + take > cap {
                over = true;
                buf.clear();
            } else {
                buf.extend_from_slice(&chunk[..take]);
            }
        }
        r.consume(take + usize::from(done));
        if done {
            return Ok(Some(!over));
        }
    }
}

/// Append `name value` when there is a value.
fn push_flag(a: &mut Vec<String>, name: &str, value: Option<String>) {
    if let Some(v) = value {
        a.push(name.into());
        a.push(v);
    }
}

/// The arguments of a single call (`specs/143` §2.2 item 1), checked flag by flag against `claude` 2.1.332 (the spike of slice B):
/// print mode over the stream transport, every customisation off (`--safe-mode`), no built-in tool (`--tools ""`), every
/// connector tool denied, no MCP server but those of an (absent) `--mcp-config`, no slash command or skill, no saved session, one
/// turn, and nobody to answer a permission prompt, so anything that would prompt is denied. `--bare` is never used: it does not
/// use the subscription login. Neither the prompt nor the token is here: the prompt goes to standard input, the token to the
/// environment. Nothing of the launch's profile or options adds to this list.
pub fn single_call_args(model: &str) -> Vec<String> {
    ["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--safe-mode", "--tools", "", "--disallowedTools", "mcp__*", "--strict-mcp-config", "--disable-slash-commands", "--no-session-persistence", "--max-turns", "1", "--permission-prompts", "none", "--model", model].iter().map(|s| s.to_string()).collect()
}

/// A tool name that is no tool: `--available-tools` with it alone offers the model nothing (`copilot help permissions`:
/// "--available-tools and --excluded-tools instead decide which tools the model can see at all"). An allowlist, so a tool a
/// later release adds is not offered either.
pub const COPILOT_SINGLE_NO_TOOLS: &str = "delphi-single-call-no-tools";

/// The native permission kinds a Copilot L1 launch denies whole, as a second wall behind the allowlist (deny wins over every allow).
pub const COPILOT_L1_DENY_KINDS: [&str; 4] = ["shell", "write", "url", "memory"];

/// Whether this launch is a Copilot L1 seat (`specs/132` §6.2, C8): Delphi's reading tools over the bridge and nothing native.
pub fn copilot_l1(l: &Launch) -> bool {
    l.cli == Cli::Copilot && !l.opts.app_server && !l.profile.single_call && l.profile.mcp_config.is_some() && !l.profile.copilot_tools.is_empty()
}

/// The permission kinds a `--deny-tool` rule without an argument denies whole (`copilot help permissions`: "If the path is
/// omitted, matches all such ..."; "Deny rules win over every allow"). Behind the empty allowlist, the CLI's own deny-all.
pub const COPILOT_DENY_KINDS: [&str; 5] = ["shell", "write", "read", "url", "memory"];

/// The arguments of a single call through `copilot` (`specs/143` slice C), from `copilot --help` and `copilot help permissions`,
/// `help environment` and `help config` of 1.0.114: JSON lines out, the model named (never `auto`), no tool offered
/// ([`COPILOT_SINGLE_NO_TOOLS`]), every permission kind denied ([`COPILOT_DENY_KINDS`]), the built-in MCP servers off, no custom
/// instructions, no access to the system temporary directory, no question form, no experimental features, no `BASH_ENV`, no
/// session sync, no update, no telemetry, the token's name stripped from anything the CLI would start, and its logs in the
/// launch's home (`log_dir`). Never `-p` (the prompt would be an argument), `--allow-*`, `--yolo`, `--autopilot`, `--add-dir`,
/// `--additional-mcp-config`, `--plugin-dir`, `--trust-folder`, `--enable-memory`, `--share*` or `--acp`.
pub fn copilot_single_call_args(model: &str, log_dir: &str) -> Vec<String> {
    let mut a: Vec<String> = ["--output-format", "json", "--model", model, "--available-tools", COPILOT_SINGLE_NO_TOOLS].iter().map(|s| s.to_string()).collect();
    for kind in COPILOT_DENY_KINDS {
        a.extend(["--deny-tool".to_string(), kind.to_string()]);
    }
    a.extend(["--disable-builtin-mcps", "--no-custom-instructions", "--disallow-temp-dir", "--no-ask-user", "--no-experimental", "--no-bash-env", "--sync-session=off", "--no-auto-update", "--disable-client-telemetry", "--secret-env-vars=COPILOT_GITHUB_TOKEN", "--log-dir", log_dir].iter().map(|s| s.to_string()));
    a
}

/// What a single call's environment never holds, for each CLI, whatever put it there: a key or token that would switch the CLI's
/// billing or its provider, or a setting that would widen what it may do. The launch's environment is a keep-list already
/// (`harness_single::launch_for`); this is the second line, applied last.
pub fn single_call_never(cli: Cli) -> &'static [&'static str] {
    match cli {
        Cli::Claude => &["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN", "CLAUDE_CODE_USE_BEDROCK", "CLAUDE_CODE_USE_VERTEX"],
        Cli::Copilot => &["GH_TOKEN", "GITHUB_TOKEN", "COPILOT_ALLOW_ALL", "COPILOT_ASSISTED_APPROVAL", "COPILOT_OFFLINE", "COPILOT_MODEL", "COPILOT_PROVIDER_BASE_URL", "COPILOT_PROVIDER_TYPE", "COPILOT_PROVIDER_API_KEY", "COPILOT_PROVIDER_API_KEY_COMMAND", "COPILOT_PROVIDER_BEARER_TOKEN", "COPILOT_PROVIDER_HEADERS", "COPILOT_PROVIDERS_CONFIG", "COPILOT_CUSTOM_INSTRUCTIONS_DIRS", "COPILOT_SKILLS_DIRS", "OPENAI_API_KEY", "ANTHROPIC_API_KEY", "OTEL_EXPORTER_OTLP_ENDPOINT", "COPILOT_OTEL_FILE_EXPORTER_PATH"],
        Cli::Codex | Cli::Agy => &[],
    }
}

/// The variable a single call's token travels in, for each CLI that serves one.
pub fn single_call_token_var(cli: Cli) -> Option<&'static str> {
    match cli {
        Cli::Claude => Some("CLAUDE_CODE_OAUTH_TOKEN"),
        Cli::Copilot => Some("COPILOT_GITHUB_TOKEN"),
        Cli::Codex | Cli::Agy => None,
    }
}

/// The argument vector `l` is started with (`specs/135` §21 item 2a keys a reading `ask_family` launch's evidence on it).
pub(crate) fn launch_args(l: &Launch) -> Vec<String> {
    args(l)
}

fn args(l: &Launch) -> Vec<String> {
    if l.profile.single_call {
        return match l.cli {
            Cli::Claude => single_call_args(&l.model),
            Cli::Copilot => copilot_single_call_args(&l.model, &l.env.get("COPILOT_HOME").map(|h| format!("{h}/logs")).unwrap_or_else(|| l.cwd.join(".copilot-logs").display().to_string())),
            // Refused by `Session::start` before anything is run.
            Cli::Codex | Cli::Agy => Vec::new(),
        };
    }
    let o = &l.opts;
    let strings = |v: &[&str]| -> Vec<String> { v.iter().map(|s| s.to_string()).collect() };
    // Directories and subagents widen what a span can reach, so only a span that has tools gets them.
    let tooled = l.tools == Tools::Standard;
    if l.cli == Cli::Agy {
        // `--print=` takes the prompt as its value; with stream input the prompt arrives on stdin instead.
        // `--disable-slash-commands` keeps a prompt that starts with `/` from expanding a skill or command.
        let mut a = strings(&["--input-format", "stream-json", "--output-format", "stream-json", "--print=", "--disable-slash-commands", "--model", l.model.as_str()]);
        push_flag(&mut a, "--mode", o.mode.clone());
        push_flag(&mut a, "--effort", o.effort.clone());
        push_flag(&mut a, "--json-schema", o.json_schema.clone());
        push_flag(&mut a, "--print-timeout", o.print_timeout_secs.map(|s| format!("{}s", s)));
        if let SessionMode::Resume { id, .. } = &o.session {
            push_flag(&mut a, "--conversation", Some(id.clone()));
        }
        if tooled {
            for d in &o.add_dirs {
                push_flag(&mut a, "--add-dir", Some(d.display().to_string()));
            }
        }
        if o.sandbox {
            a.push("--sandbox".into());
        }
        return a;
    }
    if l.cli == Cli::Codex && o.app_server {
        // Stdio only: no listener on a port or socket. Model, sandbox and approval policy are `thread/start` parameters.
        return strings(&["app-server", "--stdio"]);
    }
    if l.cli == Cli::Codex {
        // Nothing persisted, none of the operator's own configuration, and a read-only sandbox: this seat reads, it does
        // not act. The prompt arrives on stdin (`-`). The git check is skipped because a span runs in Delphi's scratch directory.
        // The read-only sandbox stops writes but not reads outside the directory (probe, specs/047 §5), so the shell is
        // switched off: a reader seat has no way to run a command at all.
        let mut a = strings(&["exec", "--json", "--ephemeral", "--ignore-user-config", "--skip-git-repo-check", "--sandbox", "read-only", "--model", l.model.as_str(), "--config", "features.shell_tool=false"]);
        if let Some(e) = &o.effort {
            push_flag(&mut a, "--config", Some(format!("model_reasoning_effort=\"{}\"", e)));
        }
        if o.json_schema.is_some() {
            push_flag(&mut a, "--output-schema", Some(l.cwd.join(CODEX_SCHEMA_FILE).display().to_string()));
        }
        a.push("-".into());
        return a;
    }
    if l.cli == Cli::Copilot && o.app_server {
        // Confined (`specs/132` §17.2): an explicit tool list (never the shell, `sql`, `web_fetch` or the agent tools), no automatic
        // access to the system temporary directory, a deny rule on reads of every temporary root the seat does not live in, and logs in
        // the seat's scratch. The configuration home is the scratch's too (`COPILOT_HOME`, set in `Session::start`).
        let mut a = strings(&["--acp", "--model", l.model.as_str(), "--disable-builtin-mcps", "--no-custom-instructions", "--no-auto-update", "--disable-client-telemetry", "--no-ask-user", "--no-experimental", "--no-bash-env", "--disallow-temp-dir", "--log-dir"]);
        a.push(copilot_scratch(l).join(COPILOT_LOG_DIR).display().to_string());
        a.push("--available-tools".into());
        match l.tools {
            Tools::None => a.push(COPILOT_NO_TOOLS.into()),
            Tools::Standard => a.extend(COPILOT_ACP_BUILDER_TOOLS.iter().map(|t| t.to_string())),
        }
        let tmpdir = l.env.get("TMPDIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
        for rule in copilot_acp_deny_rules(&l.cwd, &copilot_scratch(l), &tmpdir) {
            push_flag(&mut a, "--deny-tool", Some(rule));
        }
        push_flag(&mut a, "--reasoning-effort", o.effort.clone());
        return a;
    }
    if l.cli == Cli::Copilot {
        // Headless and fail-closed (`specs/051` §6.4): no allow flag is ever passed, so a run reads inside its working
        // directory and denies everything else. The allowlist is never empty. Nothing of the checkout's own instructions, the
        // built-in GitHub MCP server, telemetry, updates, shell startup files or history sync is let in. The prompt is on stdin.
        let mut a = strings(&["--output-format", "json", "--model", l.model.as_str(), "--no-custom-instructions", "--disable-builtin-mcps", "--no-auto-update", "--disable-client-telemetry", "--no-ask-user", "--no-experimental", "--no-bash-env", "--sync-session=off", "--log-dir"]);
        a.push(copilot_scratch(l).join(COPILOT_LOG_DIR).display().to_string());
        a.push("--available-tools".into());
        if let (true, Some(cfg)) = (copilot_l1(l), &l.profile.mcp_config) {
            // L1 (`specs/132` §6.2): the bridge's own tools only, by their Copilot names. The config goes by path (`@file`): it holds the
            // bridge's token, which is never put in an argument. Every native write and shell tool is denied as a second wall, and
            // only the offered tools are pre-approved; anything else is denied by the CLI, and again by the bridge at call time.
            a.extend(l.profile.copilot_tools.iter().map(|t| format!("{}{}", crate::bridge::COPILOT_TOOL_PREFIX, t)));
            push_flag(&mut a, "--additional-mcp-config", Some(format!("@{}", cfg.display())));
            for kind in COPILOT_L1_DENY_KINDS {
                push_flag(&mut a, "--deny-tool", Some(kind.into()));
            }
            for t in &l.profile.copilot_tools {
                push_flag(&mut a, "--allow-tool", Some(format!("{}({})", crate::bridge::SERVER_NAME, t)));
            }
        } else {
            match l.tools {
                Tools::None => a.push(COPILOT_NO_TOOLS.into()),
                Tools::Standard => a.extend(COPILOT_READ_TOOLS.iter().map(|t| t.to_string())),
            }
        }
        push_flag(&mut a, "--reasoning-effort", o.effort.clone());
        return a;
    }
    let p = &l.profile;
    let mode = if p.auto_approve { "auto" } else { "manual" };
    let mut a = strings(&["-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose", "--permission-prompt-tool", "stdio", "--permission-mode", mode, "--setting-sources", ""]);
    match &o.session {
        SessionMode::Ephemeral => a.push("--no-session-persistence".into()),
        SessionMode::Persist => {}
        SessionMode::Resume { id, fork } => {
            push_flag(&mut a, "--resume", Some(id.clone()));
            if *fork {
                a.push("--fork-session".into());
            }
        }
    }
    // By default every MCP server but ours stays out (condition 5 of `specs/009` §7). A profile that lets the account's
    // own connectors in drops the flag; their calls then reach Delphi's permission bridge like any other tool.
    if !p.claudeai_connectors {
        a.push("--strict-mcp-config".into());
    }
    if let Some(cfg) = &p.mcp_config {
        a.extend(["--mcp-config".into(), cfg.display().to_string()]);
    }
    a.extend(["--model".into(), l.model.clone(), "--append-system-prompt".into(), l.system_prompt.clone()]);
    if l.tools == Tools::None || p.native_allowlist {
        a.extend(["--tools".into(), p.native_tools.join(",")]);
    }
    push_flag(&mut a, "--effort", o.effort.clone());
    if p.lock_down {
        a.push("--disable-slash-commands".into());
        a.extend(["--disallowedTools".into(), NATIVE_TOOL_NAMES.join(",")]);
    }
    push_flag(&mut a, "--max-turns", o.max_turns.or(p.lock_down.then_some(LOCKED_MAX_TURNS)).map(|n| n.to_string()));
    push_flag(&mut a, "--max-budget-usd", o.max_budget_usd.map(|x| x.to_string()));
    push_flag(&mut a, "--json-schema", o.json_schema.clone());
    push_flag(&mut a, "--fallback-model", Some(o.fallback_models.join(",")).filter(|m| !m.is_empty()));
    push_flag(&mut a, "--settings", o.settings_json.clone());
    if o.partial_messages {
        a.push("--include-partial-messages".into());
    }
    if tooled {
        push_flag(&mut a, "--agents", o.agents_json.clone());
        for d in &o.add_dirs {
            push_flag(&mut a, "--add-dir", Some(d.display().to_string()));
        }
    }
    a
}

/// Wait for the account's connectors to finish loading: ask for the MCP status until nothing is pending, every server
/// a previous session had is connected, and three answers in a row agree; or until `cap`. A CLI that does not answer a
/// status request (a stand-in, or an older release) is not waited on.
async fn settle_connectors(stdin: &mut ChildStdin, rx: &mut mpsc::Receiver<Event>, cap: Duration, expect: &[String]) -> Settled {
    let deadline = tokio::time::Instant::now() + cap;
    let (mut last, mut agree, mut n): (Option<Vec<(String, String)>>, u32, u32) = (None, 0, 0);
    let mut out = Settled::default();
    while tokio::time::Instant::now() < deadline {
        n += 1;
        let req = json!({"type": "control_request", "request_id": format!("{}{}", MCP_STATUS_ID, n), "request": {"subtype": "mcp_status"}}).to_string() + "\n";
        if stdin.write_all(req.as_bytes()).await.is_err() || stdin.flush().await.is_err() {
            return out;
        }
        let want = format!("{}{}", MCP_STATUS_ID, n);
        let answer = loop {
            match tokio::time::timeout(MCP_ANSWER_WAIT, rx.recv()).await {
                Ok(Some(Event::McpStatus { id, servers })) if id == want => break Some(servers),
                Ok(Some(Event::McpDetail { id, servers })) if id == want => out.detail = servers,
                Ok(Some(Event::McpUnverified { id })) if id == want => break None,
                Ok(Some(Event::HookResponse { hook_event, stderr })) => out.hooks.push((hook_event, stderr)),
                Ok(Some(_)) => continue,
                _ => break None,
            }
        };
        // The detail rides the same answer line, just behind the status.
        match tokio::time::timeout(Duration::from_millis(100), rx.recv()).await {
            Ok(Some(Event::McpDetail { id, servers })) if id == want => out.detail = servers,
            Ok(Some(Event::HookResponse { hook_event, stderr })) => out.hooks.push((hook_event, stderr)),
            _ => {}
        }
        let Some(mut servers) = answer else { return out };
        servers.sort();
        let ready = servers.iter().all(|(_, st)| st != "pending") && expect.iter().all(|e| servers.iter().any(|(n, st)| n == e && st == "connected"));
        agree = if ready && last.as_ref() == Some(&servers) { agree + 1 } else { 0 };
        last = Some(servers);
        if ready && agree >= 2 {
            return out;
        }
        tokio::time::sleep(Duration::from_millis(600)).await;
    }
    out
}

/// What settling the connectors saw that later steps need: this process's last server report, and the hook responses that arrived meanwhile.
#[derive(Default)]
struct Settled {
    detail: Vec<ReportedServer>,
    hooks: Vec<(String, String)>,
}

/// Prove this launch's connector gate, with no user message sent: the launch's own SessionStart `hook_response` (stderr carries its
/// nonce), the bridge's ping with the same nonce, and this process's own `mcp_status` report, whose connectors are verified against the
/// planned bindings. The verified facts go to the call-time gate. Any shortfall by the deadline is an error and nothing is sent.
async fn verify_gate(g: &GateCheck, stdin: &mut ChildStdin, rx: &mut mpsc::Receiver<Event>, early: &Settled) -> Result<Vec<ReportedServer>, String> {
    let deadline = tokio::time::Instant::now() + g.wait;
    let mark = format!("{}{}", crate::bridge::HOOK_NONCE_MARK, g.nonce);
    let (mut hook_seen, mut report, mut n): (bool, Option<Vec<ReportedServer>>, u32) = (early.hooks.iter().any(|(e, s)| e == "SessionStart" && s.contains(&mark)), (!early.detail.is_empty()).then(|| early.detail.clone()), 1000);
    while tokio::time::Instant::now() < deadline {
        let ready = hook_seen && g.pinged.load(std::sync::atomic::Ordering::SeqCst);
        if ready && report.as_ref().is_some_and(|r| r.iter().all(|s| s.status != "pending")) {
            break;
        }
        n += 1;
        let want = format!("{}{}", MCP_STATUS_ID, n);
        let req = json!({"type": "control_request", "request_id": want, "request": {"subtype": "mcp_status"}}).to_string() + "\n";
        if stdin.write_all(req.as_bytes()).await.is_err() || stdin.flush().await.is_err() {
            return Err("the CLI closed its input".into());
        }
        let until = (tokio::time::Instant::now() + MCP_ANSWER_WAIT).min(deadline);
        loop {
            match tokio::time::timeout_at(until, rx.recv()).await {
                Ok(Some(Event::McpDetail { id, servers })) if id == want => {
                    report = Some(servers);
                    break;
                }
                // An error or a report without `mcpServers` for the refresh that was asked is a failed check: the older report never
                // stands in for it (round 7), and nothing is read as empty.
                Ok(Some(Event::McpUnverified { id })) if id == want => return Err(format!("{LAUNCH_CHECK_FAILED}: the status refresh was answered with an error or no server list")),
                Ok(Some(Event::HookResponse { hook_event, stderr })) => hook_seen |= hook_event == "SessionStart" && stderr.contains(&mark),
                Ok(Some(Event::Exit { .. })) | Ok(None) => return Err("the CLI exited before the gate was verified".into()),
                Ok(Some(_)) => {}
                Err(_) => {
                    // No correlated answer to the refresh: the report that prompted it no longer stands.
                    report = None;
                    break;
                }
            }
        }
        // Hook events can still be in the pipe behind the answer.
        while let Ok(ev) = rx.try_recv() {
            if let Event::HookResponse { hook_event, stderr } = ev {
                hook_seen |= hook_event == "SessionStart" && stderr.contains(&mark);
            }
        }
        if !(hook_seen && g.pinged.load(std::sync::atomic::Ordering::SeqCst)) || report.as_ref().is_none_or(|r| r.iter().any(|s| s.status == "pending")) {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    }
    if !hook_seen {
        return Err("this launch's SessionStart hook did not report its nonce".into());
    }
    if !g.pinged.load(std::sync::atomic::Ordering::SeqCst) {
        return Err("the bridge did not receive this launch's nonce".into());
    }
    let Some(report) = report else { return Err("this process did not answer its MCP status request".into()) };
    // PreToolUse proof, with no model turn: the CLI's own `get_settings` answer lists the hooks in force. This launch's PreToolUse entry
    // (its command carries the launch's nonce) must be there, and nothing may have switched hooks off (`disableAllHooks`, managed-only).
    let set_id = format!("{}{}", SETTINGS_ID, 1);
    let req = json!({"type": "control_request", "request_id": set_id, "request": {"subtype": "get_settings"}}).to_string() + "\n";
    if stdin.write_all(req.as_bytes()).await.is_err() || stdin.flush().await.is_err() {
        return Err("the CLI closed its input".into());
    }
    let until = (tokio::time::Instant::now() + MCP_ANSWER_WAIT).min(tokio::time::Instant::now() + g.wait);
    let settings = loop {
        match tokio::time::timeout_at(until, rx.recv()).await {
            Ok(Some(Event::SettingsReport { id, hooks, hooks_disabled })) if id == set_id => break Some((hooks, hooks_disabled)),
            Ok(Some(Event::Exit { .. })) | Ok(None) => return Err("the CLI exited before the gate was verified".into()),
            Ok(Some(_)) => {}
            Err(_) => break None,
        }
    };
    let Some((hooks, disabled)) = settings else { return Err("this process did not answer its settings request, so PreToolUse is unproven".into()) };
    if disabled || !pretooluse_in_force(hooks.as_ref(), &g.nonce, &g.pretool) {
        return Err("this launch's PreToolUse hook is not in force on this seat (its settings do not list it, or hooks are disabled)".into());
    }
    let v = crate::plan::verify_launch_with(&g.planned, &report, g.pin_required);
    // §24.17 items 2 and 4: a binding this process's own report does not confirm (a different connector, a different or missing pin, a
    // server listed twice) refuses the launch. Nothing is published to the call-time gate and nothing is sent: the launch is not
    // started with fewer bindings than its approved plan, and the span's fresh plan and decision follow (E3-1 item 5).
    if !v.refused.is_empty() {
        let why = v.refused.iter().map(|(t, w)| format!("{t}: {w}")).collect::<Vec<_>>().join("; ");
        return Err(format!("{LAUNCH_CHECK_FAILED}: {why}"));
    }
    // Fail closed (round 8 P1): another PreToolUse hook that reaches connector calls could rewrite a call's input after Delphi decided, and
    // it is not established that the permission path then sees the merged input. So that seat's connectors launch strict instead: the launch
    // is refused here and the same-seat strict retry (no connector) follows.
    let names: Vec<&str> = v.verified.keys().map(String::as_str).chain(g.planned.iter().map(|b| b.tool.as_str())).collect();
    let other = other_pretooluse(hooks.as_ref(), &g.pretool, &names, exact_list_grammar(&g.version));
    if !v.verified.is_empty() && other {
        return Err(format!("{LAUNCH_CHECK_FAILED}: another PreToolUse hook reaches (or is not provably disjoint from) connector calls and could rewrite their input after Delphi decides; the connectors are not offered"));
    }
    let facts = crate::bridge::LaunchFacts { servers: v.servers, verified: v.verified, other_pretooluse: other };
    *g.facts.lock().unwrap() = Some(facts);
    Ok(report)
}

/// Whether the CLI's effective hooks hold a `PreToolUse` entry besides this launch's own (the exact matcher and command) whose matcher is
/// not provably disjoint from the planned connector tools (`names`) and the MCP resource tools: such a hook could rewrite a call's input
/// after ours judged it. Claude's matcher semantics (code.claude.com/docs/en/hooks, "Matcher patterns"): empty or `*` matches all; letters,
/// digits, `_`, `-`, spaces, `,` and `|` only is an exact name or a list of exact names (split on `|` and `,`, trimmed), with no regex
/// reading; anything else is a JavaScript regular expression, unanchored. `current_grammar` says the launched CLI is known to be new
/// enough for that comma/hyphen/space exact-list grammar ([`exact_list_grammar`]); for an older or unknown version only
/// `[A-Za-z0-9_|]` is an exact list and a comma/hyphen/space string is judged by the union of both readings. An unparseable matcher or
/// one outside the proven regex subset is treated as matching.
fn other_pretooluse(hooks: Option<&Value>, pretool: &(String, String), names: &[&str], current_grammar: bool) -> bool {
    let (matcher, command) = pretool;
    let all: Vec<&str> = names.iter().copied().chain(["ListMcpResourcesTool", "ReadMcpResourceTool"]).collect();
    hooks.and_then(|h| h["PreToolUse"].as_array()).into_iter().flatten().any(|e| {
        let m = e["matcher"].as_str().unwrap_or("");
        let ours = m == matcher.as_str();
        let reaches = matcher_reaches(m, &all, current_grammar);
        reaches && e["hooks"].as_array().into_iter().flatten().any(|h| !(ours && h["type"] == "command" && h["command"].as_str() == Some(command.as_str())))
    })
}

/// Whether a Claude release is known to read a `PreToolUse` matcher of letters, digits, `_`, `-`, spaces, `,` and `|` as an exact list:
/// commas arrived in 2.1.191 and hyphens in 2.1.195 (a secondary summary of the hooks reference; Anthropic's own changelog was not
/// consulted), so 2.1.195 and later. An unknown or unparseable version is not known, and keeps the union.
pub fn exact_list_grammar(version: &str) -> bool {
    let mut p = version.split_whitespace().next().unwrap_or("").split('.').map(|x| x.parse::<u32>());
    matches!((p.next(), p.next(), p.next()), (Some(Ok(a)), Some(Ok(b)), Some(Ok(c))) if (a, b, c) >= (2, 1, 195))
}

/// Whether a hook matcher can match any of `names`. Empty or `*` matches all. Where the exact-list grammar is current, an exact list
/// matches by equality alone. Anything else is a JavaScript regular expression; only
/// a small subset whose meaning is the same in Rust's `regex` is evaluated (literals, `.`, `*`, `+`, `?`, `^`, `$`, `|`, plain groups,
/// simple character classes with no `&&`, `--`, `~~`, nesting or escapes other than `\.`). Outside it the matcher counts as reaching
/// the connectors (fail closed), as does a pattern that does not parse.
fn matcher_reaches(m: &str, all: &[&str], current_grammar: bool) -> bool {
    if m.trim().is_empty() || m.trim() == "*" {
        return true;
    }
    // Only `[A-Za-z0-9_]` names joined by `|` is an exact list in every version: that reading alone applies.
    if m.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '|') {
        return m.split('|').any(|alt| all.contains(&alt));
    }
    let name_char = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    if current_grammar && m.chars().all(|c| name_char(c) || c == '|' || c == ',' || c == ' ') {
        return m.split(['|', ',']).map(str::trim).any(|alt| all.contains(&alt));
    }
    // An older or unknown version: a string readable both as an exact list and as a regex reaches if either reading does.
    let list_reading = m.chars().all(|c| name_char(c) || c == '|' || c == ',' || c.is_whitespace());
    if list_reading && m.split(['|', ',']).map(str::trim).any(|alt| all.contains(&alt)) {
        return true;
    }
    if !regex_subset(m) {
        return true;
    }
    regex::Regex::new(m).map_or(true, |re| all.iter().any(|t| re.is_match(t)))
}

/// Whether `m` lies in the regular-expression subset that means the same in JavaScript and Rust.
fn regex_subset(m: &str) -> bool {
    let cs: Vec<char> = m.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        match cs[i] {
            c if c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.' | '*' | '+' | '?' | '^' | '$' | '|' | ')' | ',' | ' ') => {}
            '(' => {
                if cs.get(i + 1) == Some(&'?') {
                    return false;
                }
            }
            '\\' => {
                if cs.get(i + 1) != Some(&'.') {
                    return false;
                }
                i += 1;
            }
            '[' => {
                let mut j = i + 1;
                if cs.get(j) == Some(&'^') {
                    j += 1;
                }
                let start = j;
                while j < cs.len() && cs[j] != ']' {
                    let c = cs[j];
                    let ok = c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.' | ' ');
                    if !ok || (c == '-' && (cs.get(j + 1) == Some(&'-') || cs.get(j.wrapping_sub(1)) == Some(&'-'))) {
                        return false;
                    }
                    j += 1;
                }
                if j >= cs.len() || j == start {
                    return false;
                }
                i = j;
            }
            _ => return false,
        }
        i += 1;
    }
    true
}

/// Whether the CLI's effective `hooks` hold this launch's PreToolUse gate: an entry whose matcher is exactly the generated one (which
/// covers every tool, the indirect MCP resource tools included) and that holds a command hook whose command is, string for string, the
/// command Delphi generated for this launch (it carries this launch's nonce and is not the `ping` mode). A matcher for one tool, a
/// substring of the command, or another launch's command does not count.
fn pretooluse_in_force(hooks: Option<&Value>, nonce: &str, pretool: &(String, String)) -> bool {
    let (matcher, command) = pretool;
    if nonce.is_empty() || matcher.is_empty() || !command.contains(nonce) || command.trim_end().ends_with(" ping") {
        return false;
    }
    hooks.and_then(|h| h["PreToolUse"].as_array()).into_iter().flatten().any(|e| e["matcher"].as_str() == Some(matcher.as_str()) && e["hooks"].as_array().into_iter().flatten().any(|h| h["type"] == "command" && h["command"].as_str() == Some(command.as_str())))
}

/// Discover a Claude seat's account connectors before a plan is evaluated (§24.16 item 6): start the CLI as a span would (account
/// connectors on, settled), ask its `mcp_status`, and stop. No user message is written, so there is no model turn. The report is this
/// process's own; `None` when the CLI could not be started or answered no status (nothing is then discovered, and no connector is named).
pub async fn discover_connectors(program: &str, env: BTreeMap<String, String>, cwd: &std::path::Path, settle: Duration) -> Option<Vec<ReportedServer>> {
    let profile = LaunchProfile { claudeai_connectors: true, settle, preflight: true, ..Default::default() };
    let l = Launch { cli: Cli::Claude, program: program.into(), model: "sonnet".into(), system_prompt: String::new(), user_prompt: String::new(), cwd: cwd.to_path_buf(), tools: Tools::None, env, profile, opts: Opts::default() };
    let mut s = Session::start(&l).await.ok()?;
    let out = std::mem::take(&mut s.reported);
    s.kill().await;
    Some(out)
}

/// A running CLI session.
pub struct Session {
    child: Child,
    stdin: Option<ChildStdin>,
    rx: mpsc::Receiver<Event>,
    pgid: i32,
    exited: bool,
    /// The last few KB of the CLI's stderr, kept only while the error log is on (`specs/039`) or for a single call (`specs/143` C1: its
    /// error line is reported, redacted); the CLI's stderr is otherwise discarded.
    stderr_tail: std::sync::Arc<std::sync::Mutex<Vec<u8>>>,
    /// The stderr reader and what marks this child as launched by Delphi, boxed together so a `Session` (copied many times in the
    /// nested frames of a dispatching seat) is no larger than before the hold existed.
    tail: Box<Tail>,
    /// The app-server transport's writer: replies and the handshake go through it (it owns the child's stdin).
    out: Option<mpsc::Sender<String>>,
    cli: Cli,
    /// The process was killed because no event came within the wait given to [`Session::next`].
    idle_killed: bool,
    /// Complete stdout lines since the last event that parsed to no event (`specs/089` §19 item 7), shared with the reader task.
    quiet: std::sync::Arc<std::sync::atomic::AtomicU64>,
    /// This process's own `mcp_status` server report taken before the objective was sent (empty when it took none).
    pub reported: Vec<ReportedServer>,
}

struct Tail {
    stderr_task: Option<tokio::task::JoinHandle<()>>,
    /// The launched-process registry's entry (the span-descendant check), for the child's whole life.
    _launched: delphi_sandbox::launched::Launched,
}

/// A host CLI is a process Delphi starts outside the sandbox: its launch is recorded in the home, written and fsynced, before it spawns
/// (nothing starts if that cannot be written), and its group right after (`specs/058` §28.2). Out of line so the nested starts of a
/// dispatching seat carry only its result, not its locals.
#[inline(never)]
fn spawn_recorded(l: &Launch, cmd: &mut tokio::process::Command, recorded_exe: &Option<(String, crate::plan::FileId)>) -> Result<(tokio::process::Child, delphi_sandbox::launched::Launched, i32), String> {
    let launch = crate::taint::launch_in_process(&format!("[harness] a {:?} host CLI was started outside the sandbox", l.cli))?;
    let mut child = cmd.spawn().map_err(|e| format!("cannot start `{}`: {}", l.program, e))?;
    // From here the launch is never abandoned: the group is published first, and every later refusal stops the whole group, which
    // stays in the record until it has exited (the check prunes only a group that is gone).
    let pgid = child.id().unwrap_or(0) as i32;
    let stop = |child: &mut tokio::process::Child| {
        if pgid > 0 {
            // SAFETY: killpg signals the group this launch just created.
            unsafe { libc::killpg(pgid, libc::SIGKILL) };
        }
        let _ = child.start_kill();
    };
    if let Err(why) = launch.track(pgid) {
        stop(&mut child);
        return Err(format!("{LAUNCH_CHECK_FAILED}: the host CLI's process group could not be recorded in the home, so it was stopped: {why}"));
    }
    if let Some((p, id)) = recorded_exe {
        if let Some(why) = crate::plan::exe_stat_drift(p, *id) {
            stop(&mut child);
            return Err(format!("{LAUNCH_CHECK_FAILED}: the Claude executable changed while it started: {why}"));
        }
    }
    Ok((child, delphi_sandbox::launched::register(pgid), pgid))
}

/// Count one complete stdout line toward [`Session::quiet_lines`]: a line that gave an event resets the count, one that gave none adds to it.
fn note_line(quiet: &std::sync::atomic::AtomicU64, gave_event: bool) {
    use std::sync::atomic::Ordering;
    if gave_event {
        quiet.store(0, Ordering::Relaxed);
    } else {
        quiet.fetch_add(1, Ordering::Relaxed);
    }
}

/// How much of a CLI's stderr the error log can ever see.
const STDERR_KEEP: usize = 4096;

impl Session {
    /// Start the CLI and send the first user turn.
    pub async fn start(l: &Launch) -> Result<Session, String> {
        // The key goes into this child's environment only, never into `Launch.env` (which is logged in tests) or an argument.
        let mut env = l.env.clone();
        match (l.cli, &l.opts.api_key) {
            (Cli::Claude, Some(k)) => {
                env.insert("ANTHROPIC_API_KEY".into(), k.expose().to_string());
            }
            (Cli::Codex, Some(k)) => {
                env.insert("CODEX_API_KEY".into(), k.expose().to_string());
            }
            (Cli::Copilot, Some(k)) => {
                env.insert("COPILOT_GITHUB_TOKEN".into(), k.expose().to_string());
            }
            _ => {}
        }
        if l.profile.single_call {
            // `specs/143` §2.2 item 1 and slice C: only `claude` and `copilot` serve a single call. A key or token left in the
            // environment would silently switch the CLI's billing or provider, so each is removed whatever put it there; the token
            // is this child's alone.
            let Some(var) = single_call_token_var(l.cli) else {
                return Err("only the claude and copilot CLIs serve a single call (specs/143 §2.1)".into());
            };
            for k in single_call_never(l.cli) {
                env.remove(*k);
            }
            env.remove(var);
            match &l.opts.oauth_token {
                Some(t) => {
                    env.insert(var.into(), t.expose().to_string());
                }
                // `copilot` would otherwise sign in by the operator's own login (the OS keychain, or `gh auth token`): never.
                None if l.cli == Cli::Copilot => return Err("a single call through copilot needs the bridge's own token; it never uses your own login".into()),
                None => {}
            }
        }
        if l.cli == Cli::Copilot && l.profile.single_call && (l.model.trim().is_empty() || l.model == "auto") {
            return Err("a copilot seat needs an explicit model id, not `auto` (specs/051 §1.1)".into());
        }
        // A single call's configuration home is the launch's own, named in its environment (`harness_single::launch_for`).
        if l.cli == Cli::Copilot && !l.profile.single_call {
            // `auto` lets the service pick the model, so the family that answered would be unknown (`specs/051` §1.1).
            if l.model.trim().is_empty() || l.model == "auto" {
                return Err("a copilot seat needs an explicit model id, not `auto` (specs/051 §1.1)".into());
            }
            // The seat's own configuration home, in its scratch (`specs/132` §17.2 item 3): the operator's user-level MCP servers, custom
            // instructions, trusted folders and plugins stay out (the login is in the OS keychain). Plugin discovery is switched off too.
            let scratch = copilot_scratch(l);
            let home = scratch.join(COPILOT_HOME_DIR);
            std::fs::create_dir_all(&home).and_then(|_| std::fs::create_dir_all(scratch.join(COPILOT_LOG_DIR))).map_err(|e| format!("cannot make the copilot home: {}", e))?;
            env.insert("COPILOT_HOME".into(), home.display().to_string());
            env.insert("COPILOT_PLUGIN_DIR_ONLY".into(), "true".into());
        }
        let app_server = (l.cli == Cli::Codex || l.cli == Cli::Copilot) && l.opts.app_server;
        if app_server && l.opts.json_schema.is_some() {
            return Err("the app-server transport has no structured output yet; use exec".into());
        }
        if let (Cli::Codex, Some(schema), false) = (l.cli, &l.opts.json_schema, app_server) {
            // `--output-schema` takes a file: it goes in the span's own scratch directory.
            std::fs::write(l.cwd.join(CODEX_SCHEMA_FILE), schema).map_err(|e| format!("cannot write the output schema: {}", e))?;
        }
        // The seat marker reaches the CLI and every tool it runs (`specs/058` A11 S2): `delphi relink` and the operator's signing
        // commands refuse inside a seat. A confirmation, not a boundary: a command can unset it.
        env.insert(delphi_core::registry_lock::SEAT_MARKER.into(), "1".into());
        // `specs/147 AC-2`: suppress user-plugin `delphi mcp --hook` inside daemon-driven harness seats.
        env.insert(HARNESS_SEAT_ENV.into(), "1".into());
        let std_cmd = plain_command(Limits { cpu_secs: None, max_file_bytes: None, max_open_files: Some(4096), proc_headroom: None }, &env, &l.program, args(l));
        let mut cmd = tokio::process::Command::from(std_cmd);
        cmd.current_dir(&l.cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(if l.profile.single_call || delphi_core::elog::enabled(delphi_core::elog::Level::Error) { Stdio::piped() } else { Stdio::null() }).kill_on_drop(true);
        // §24.17 item 1: the file about to be started is the one the plan recorded (device, inode, size, modification time), checked just
        // before the spawn and again right after it. A child that started from anything else is killed before it is sent a word.
        let recorded_exe = l.profile.gate.as_ref().and_then(|g| g.exe.clone());
        if let Some((p, id)) = &recorded_exe {
            if let Some(why) = crate::plan::exe_stat_drift(p, *id) {
                return Err(format!("{LAUNCH_CHECK_FAILED}: the Claude executable is not the one the plan was evaluated against: {why}"));
            }
        }
        let (mut child, launched, pgid) = spawn_recorded(l, &mut cmd, &recorded_exe)?;
        let mut stdin = child.stdin.take().ok_or("no stdin")?;
        let stdout = child.stdout.take().ok_or("no stdout")?;
        // A bounded tail only: a CLI that talks forever on stderr costs a 4 KB buffer, not the disk.
        let stderr_tail = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut stderr_task = None;
        if let Some(mut se) = child.stderr.take() {
            let keep = stderr_tail.clone();
            stderr_task = Some(tokio::spawn(async move {
                use tokio::io::AsyncReadExt;
                let mut chunk = [0u8; 2048];
                while let Ok(n) = se.read(&mut chunk).await {
                    if n == 0 {
                        break;
                    }
                    if let Ok(mut t) = keep.lock() {
                        t.extend_from_slice(&chunk[..n]);
                        if t.len() > STDERR_KEEP {
                            let cut = t.len() - STDERR_KEEP;
                            t.drain(..cut);
                        }
                    }
                }
            }));
        }
        let first = first_turn(l);
        let cli = l.cli;
        let mut codex = CodexParser::new(l.opts.json_schema.is_some());
        let mut copilot = CopilotParser::new(&l.model);
        let (tx, mut rx) = mpsc::channel(256);
        let quiet = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
        if app_server {
            if l.cli == Cli::Copilot {
                let mut parser = CopilotAcp::new(&format!("{}\n\n{}\n", l.system_prompt, l.user_prompt), &l.cwd).with_place(&copilot_scratch(l));
                let (out_tx, mut out_rx) = mpsc::channel::<String>(16);
                out_tx.send(parser.first_line()).await.map_err(|e| e.to_string())?;
                tokio::spawn(async move {
                    while let Some(line) = out_rx.recv().await {
                        if stdin.write_all((line + "\n").as_bytes()).await.is_err() || stdin.flush().await.is_err() {
                            break;
                        }
                    }
                });
                let reply = out_tx.clone();
                let lines_seen = quiet.clone();
                tokio::spawn(async move {
                    let mut reader = BufReader::new(stdout);
                    let mut buf = Vec::new();
                    while let Ok(Some(complete)) = read_capped_line(&mut reader, MAX_LINE, &mut buf).await {
                        if !complete {
                            continue;
                        }
                        let (events, lines) = parser.line(&String::from_utf8_lossy(&buf));
                        note_line(&lines_seen, !events.is_empty());
                        for line in lines {
                            if reply.send(line).await.is_err() {
                                return;
                            }
                        }
                        for ev in events {
                            let done = matches!(ev, Event::Result { .. });
                            if tx.send(ev).await.is_err() {
                                return;
                            }
                            if done {
                                return;
                            }
                        }
                    }
                });
                return Ok(Session { child, stdin: None, rx, pgid, exited: false, stderr_tail, tail: Box::new(Tail { stderr_task, _launched: launched }), out: Some(out_tx), cli: l.cli, idle_killed: false, quiet, reported: vec![] });
            }
            let mut parser = CodexAppServer::new(&format!("{}\n\n{}\n", l.system_prompt, l.user_prompt), &l.model, &l.cwd, l.opts.effort.clone());
            let (out_tx, mut out_rx) = mpsc::channel::<String>(16);
            out_tx.send(parser.first_line()).await.map_err(|e| e.to_string())?;
            tokio::spawn(async move {
                while let Some(line) = out_rx.recv().await {
                    if stdin.write_all((line + "\n").as_bytes()).await.is_err() || stdin.flush().await.is_err() {
                        break;
                    }
                }
            });
            let reply = out_tx.clone();
            let lines_seen = quiet.clone();
            tokio::spawn(async move {
                let mut reader = BufReader::new(stdout);
                let mut buf = Vec::new();
                while let Ok(Some(complete)) = read_capped_line(&mut reader, MAX_LINE, &mut buf).await {
                    if !complete {
                        continue;
                    }
                    let (events, lines) = parser.line(&String::from_utf8_lossy(&buf));
                    note_line(&lines_seen, !events.is_empty());
                    for line in lines {
                        if reply.send(line).await.is_err() {
                            return;
                        }
                    }
                    for ev in events {
                        let done = matches!(ev, Event::Result { .. });
                        if tx.send(ev).await.is_err() {
                            return;
                        }
                        // One turn per span: the server is let go once it has answered.
                        if done {
                            return;
                        }
                    }
                }
            });
            return Ok(Session { child, stdin: None, rx, pgid, exited: false, stderr_tail, tail: Box::new(Tail { stderr_task, _launched: launched }), out: Some(out_tx), cli: l.cli, idle_killed: false, quiet, reported: vec![] });
        }
        let lines_seen = quiet.clone();
        tokio::spawn(async move {
            let mut reader = BufReader::new(stdout);
            let mut buf = Vec::new();
            // A single line is capped while it is read; a longer one is dropped rather than buffered. A line that
            // is not UTF-8 is decoded lossily (it then fails to parse and yields nothing) and never ends the reader.
            while let Ok(Some(complete)) = read_capped_line(&mut reader, MAX_LINE, &mut buf).await {
                if !complete {
                    continue;
                }
                let line = String::from_utf8_lossy(&buf);
                let events = match cli {
                    Cli::Agy => parse_agy_line(&line),
                    Cli::Codex => codex.line(&line),
                    Cli::Copilot => copilot.line(&line),
                    Cli::Claude => parse_line(&line),
                };
                note_line(&lines_seen, !events.is_empty());
                for ev in events {
                    if tx.send(ev).await.is_err() {
                        return;
                    }
                }
            }
        });
        // The CLI says nothing until it has a first turn, but it answers control requests: settle the connectors first.
        let mut settled = Settled::default();
        if cli == Cli::Claude && l.profile.claudeai_connectors && !l.profile.settle.is_zero() {
            settled = settle_connectors(&mut stdin, &mut rx, l.profile.settle, &l.profile.expect_servers).await;
        }
        let mut reported = settled.detail.clone();
        // Discovery: this process's own settled report is the result; nothing is sent.
        if l.profile.preflight {
            return Ok(Session { child, stdin: Some(stdin), rx, pgid, exited: false, stderr_tail, tail: Box::new(Tail { stderr_task, _launched: launched }), out: None, cli: l.cli, idle_killed: false, quiet, reported });
        }
        // §24.16 item 6: the objective is withheld until this launch's own proof and report are in. `system/init` cannot come first (the
        // CLI emits it only after a first user message), so the proof is this process's own `hook_response` carrying the launch's nonce,
        // the ping that reached the bridge with the same nonce, and this process's own `mcp_status` report. No message is sent before.
        if let (Cli::Claude, Some(g)) = (cli, &l.profile.gate) {
            match verify_gate(g, &mut stdin, &mut rx, &settled).await {
                Ok(r) => reported = r,
                Err(why) => {
                    // SAFETY: plain signal delivery to the process group this launcher created.
                    if pgid > 0 {
                        unsafe {
                            libc::kill(-pgid, libc::SIGKILL);
                        }
                    }
                    let _ = child.kill().await;
                    return Err(if why.starts_with(LAUNCH_CHECK_FAILED) { why } else { format!("{GATE_UNVERIFIED}: {why}") });
                }
            }
        }
        let written = match stdin.write_all(first.as_bytes()).await {
            Ok(()) => stdin.flush().await,
            Err(e) => Err(e),
        };
        let open = match written {
            Ok(()) => true,
            // The CLI exited before it took the prompt (a model it does not offer, a flag it refuses, a lapsed login). Its own
            // `result`, exit code and stderr say why, so the session goes on without input and the run reports those, rather
            // than a bare "Broken pipe" that hides them (`specs/039` §3: a failed harness run logs its exit code and stderr tail).
            Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => false,
            Err(e) => return Err(e.to_string()),
        };
        // `codex exec` and `copilot` read their prompt to the end of stdin, so the input closes with the one turn.
        let stdin = if !open || matches!(cli, Cli::Codex | Cli::Copilot) { None } else { Some(stdin) };
        Ok(Session { child, stdin, rx, pgid, exited: false, stderr_tail, tail: Box::new(Tail { stderr_task, _launched: launched }), out: None, cli: l.cli, idle_killed: false, quiet, reported })
    }

    /// The tail of the CLI's stderr (empty unless the error log was on when it started, or it is a single call). Raw: the caller
    /// redacts it.
    pub async fn stderr_tail(&mut self) -> String {
        // The pipe closes when the process (group) is gone; give the reader a moment to take the last bytes.
        if let Some(h) = self.tail.stderr_task.take() {
            let _ = tokio::time::timeout(Duration::from_millis(300), h).await;
        }
        self.stderr_tail.lock().map(|t| String::from_utf8_lossy(&t).into_owned()).unwrap_or_default()
    }

    /// Whether the process was killed because no event came within the wait given to [`Session::next`].
    pub fn idle_killed(&self) -> bool {
        self.idle_killed
    }

    /// Complete stdout lines since the last event that parsed to no event (`specs/089` §19 item 7): whether the CLI printed anything the
    /// parser does not count as liveness while the idle clock ran.
    pub fn quiet_lines(&self) -> u64 {
        self.quiet.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// The next event; after the process ends, one [`Event::Exit`] and then `None`.
    pub async fn next(&mut self, idle: Duration) -> Option<Event> {
        if self.exited {
            return None;
        }
        match tokio::time::timeout(idle, self.rx.recv()).await {
            Ok(Some(ev)) => Some(ev),
            Ok(None) => {
                self.exited = true;
                // Closes the app-server's input, which is what lets it exit.
                self.out = None;
                // The output is closed; a process that stays alive anyway is killed rather than waited on forever.
                let code = match tokio::time::timeout(Duration::from_secs(5), self.child.wait()).await {
                    Ok(r) => r.ok().and_then(|s| s.code()),
                    Err(_) => {
                        self.kill().await;
                        None
                    }
                };
                Some(Event::Exit { code })
            }
            Err(_) => {
                self.kill().await;
                self.exited = true;
                self.idle_killed = true;
                Some(Event::Exit { code: None })
            }
        }
    }

    pub async fn decide(&mut self, p: &Permission, d: &Decision) -> Result<(), String> {
        if let Some(out) = &self.out {
            let line = match self.cli {
                Cli::Copilot => copilot_approval_reply(p, d),
                _ => codex_approval_reply(p, d),
            };
            return out.send(line).await.map_err(|e| e.to_string());
        }
        // Only the Claude stream and the Codex app-server carry permission requests, so only they have answers to send.
        let stdin = self.stdin.as_mut().ok_or("the session's input is closed")?;
        stdin.write_all((response_line(p, d) + "\n").as_bytes()).await.map_err(|e| e.to_string())?;
        stdin.flush().await.map_err(|e| e.to_string())
    }

    /// Let the CLI finish (it exits once its input closes after the result).
    pub fn close_input(&mut self) {
        self.stdin = None;
    }

    /// Stop the CLI and everything it started, politely first (`specs/143` §2.3 item 4): `SIGTERM` to its process group, and
    /// `SIGKILL` when it is still there after `grace`. Whatever of the group outlives its leader is killed too.
    pub async fn terminate(&mut self, grace: Duration) {
        self.stdin = None;
        self.out = None;
        if self.pgid > 0 {
            // SAFETY: plain signal delivery to the process group the launcher created for this child.
            unsafe {
                libc::kill(-self.pgid, libc::SIGTERM);
            }
        }
        let left = tokio::time::timeout(grace, self.child.wait()).await.is_ok();
        if left && self.pgid > 0 {
            // SAFETY: as above.
            unsafe {
                libc::kill(-self.pgid, libc::SIGKILL);
            }
        } else if !left {
            self.kill().await;
        }
        self.exited = true;
    }

    /// The process group the launcher made for this CLI (its leader's process id).
    pub fn pgid(&self) -> i32 {
        self.pgid
    }

    /// Kill the CLI and everything it started.
    pub async fn kill(&mut self) {
        self.stdin = None;
        if self.pgid > 0 {
            // SAFETY: plain signal delivery to the process group the launcher created for this child.
            unsafe {
                libc::kill(-self.pgid, libc::SIGKILL);
            }
        }
        let _ = self.child.kill().await;
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.pgid > 0 {
            // SAFETY: as in `kill`; nothing the session started may outlive it.
            unsafe {
                libc::kill(-self.pgid, libc::SIGKILL);
            }
        }
    }
}

/// Environment marker set on every internal daemon-driven harness CLI launch (`specs/147 AC-2`) so user-plugin
/// `delphi mcp --hook` processes exit silently instead of injecting host-session context into isolated seats.
pub const HARNESS_SEAT_ENV: &str = "DELPHI_HARNESS_SEAT";

/// An allowlisted environment for the CLI: enough to find its login and configuration, nothing else.
/// Notably absent: `ANTHROPIC_API_KEY` (it would switch the CLI off the subscription), `AWS_*`, tokens.
pub fn cli_env() -> BTreeMap<String, String> {
    cli_env_with(&[])
}

/// [`cli_env`] plus the variable names a ratified `[harness.<cli>] env_allow` lists (`specs/020` §3).
pub fn cli_env_with(extra: &[String]) -> BTreeMap<String, String> {
    cli_env_from(&delphi_core::daemon_env::launcher_env(), "", extra)
}

/// [`cli_env_with`] plus the variable the seat's own endpoint names (`credential = "env:NAME"`, `specs/137` §4.1 item 3): a seat gets the
/// base, its `env_allow` names and its own endpoint's variable, never another endpoint's.
pub fn cli_env_for(credential: &str, extra: &[String]) -> BTreeMap<String, String> {
    // A value a console handed over at ratification (137-A1) counts as the daemon's own; the filter still keeps only this seat's.
    let mut vars = delphi_core::daemon_env::launcher_env();
    vars.extend(delphi_core::daemon_env::handed().into_iter().filter(|(k, _)| std::env::var_os(k).is_none()));
    cli_env_from(&vars, credential, extra)
}

/// The seat environment taken from `vars` (the daemon's own environment).
pub fn cli_env_from(vars: &[(String, String)], credential: &str, extra: &[String]) -> BTreeMap<String, String> {
    const KEEP: [&str; 9] = ["PATH", "HOME", "USER", "LOGNAME", "SHELL", "LANG", "TERM", "TMPDIR", "XDG_CONFIG_HOME"];
    let own = credential.strip_prefix("env:").map(str::trim).filter(|n| !delphi_core::daemon_env::reserved(n));
    vars.iter().filter(|(k, _)| KEEP.contains(&k.as_str()) || k.starts_with("LC_") || k == "CLAUDE_CONFIG_DIR" || extra.iter().any(|e| e == k) || own == Some(k.as_str())).cloned().collect()
}

#[cfg(test)]
#[path = "harness_env_tests.rs"]
mod env_tests;

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Spec 093 J3: nothing but the opening exchange and the answer to the seat's own permission request is ever written to a
    /// seat's input, so no relay, queue or nudge can type into a seat that is waiting on an approval card. The run loop is
    /// sequential: while a card is open it is waiting on the broker and writes nothing else. Reads the sources, so a new writer
    /// (or a second caller of `decide`) is a red build that asks for a decision.
    #[test]
    fn a_seats_input_is_written_only_to_open_it_and_to_answer_its_own_permission_request() {
        let fn_re = regex::Regex::new(r"^\s*(?:pub(?:\([a-z]+\))?\s+)?(?:async\s+)?fn\s+([a-z_0-9]+)\s*[<(]").unwrap();
        let prod = include_str!("harness.rs").split("#[cfg(test)]\npub(crate) mod tests").next().unwrap();
        assert!(prod.lines().count() > 1000, "the scan reads the production half of harness.rs");
        let (mut current, mut writers) = (String::new(), std::collections::BTreeSet::new());
        for line in prod.lines() {
            if let Some(c) = fn_re.captures(line) {
                current = c[1].to_string();
            }
            if line.contains(".write_all(") && !line.trim_start().starts_with("//") {
                writers.insert(current.clone());
            }
        }
        let want: std::collections::BTreeSet<String> = ["decide", "settle_connectors", "start", "verify_gate"].iter().map(|s| s.to_string()).collect();
        assert_eq!(writers, want, "a new place writes to a seat's input: decide whether it can run while an approval card is open");
        let run = include_str!("harness_run.rs").split("#[cfg(test)]\nmod tests").next().unwrap();
        assert_eq!(run.matches("session.decide(").count(), 1, "the permission answer is sent from one place, inside the sequential event loop");
    }

    /// Spec 093 L1, spec 005c §3: a harness seat's visible words become events, its reasoning does not, so reasoning can never
    /// be pushed to a client or written down by anything downstream of the parser.
    #[test]
    fn reasoning_never_becomes_an_event() {
        let asst = parse_line(r#"{"type":"assistant","message":{"content":[{"type":"thinking","thinking":"HIDDEN-REASONING"},{"type":"text","text":"visible"}]}}"#);
        assert_eq!(asst, vec![Event::Text("visible".into())]);
        assert!(!format!("{asst:?}").contains("HIDDEN"));
        assert!(parse_line(r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":"HIDDEN-REASONING"}},"parent_tool_use_id":null}"#).is_empty());
        // A subagent's words carry a parent and are not the seat's answer either.
        assert!(parse_line(r#"{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"sub"}},"parent_tool_use_id":"tu1"}"#).is_empty());
    }

    #[test]
    fn real_cli_lines_become_events() {
        // 2.1.351's init: a connector entry holds a name, a status and a source, and no identity field.
        let init = parse_line(r#"{"type":"system","subtype":"init","session_id":"s1","tools":["Bash"],"mcp_servers":[{"name":"delphi","status":"connected"},{"name":"claude.ai Claude Docs","status":"pending","source":"claudeai"},{"name":"claude.ai X","status":"connected","source":"claudeai","accountUuid":"a-1","n":3}]}"#);
        let ids = init.iter().find_map(|e| if let Event::InitConnectors(l) = e { Some(l.clone()) } else { None }).expect("connectors reported");
        assert_eq!(ids.iter().map(|(n, f)| (n.as_str(), f.len())).collect::<Vec<_>>(), [("claude.ai Claude Docs", 1), ("claude.ai X", 3)], "only account connectors; the reported source and every identity field, a non-string one kept as its JSON text");
        assert_eq!(ids[1].1["accountUuid"], "a-1");
        assert_eq!(ids[1].1["n"], "3");
        assert_eq!(ids[1].1[SOURCE_FIELD], "claudeai");
        let init = parse_line(r#"{"type":"system","subtype":"init","session_id":"s1","cwd":"/x","tools":["Bash"]}"#);
        assert_eq!(init, vec![Event::Init { session_id: "s1".into(), tools: vec!["Bash".into()], mcp_servers: None }]);
        let asst = parse_line(r#"{"type":"assistant","message":{"content":[{"type":"text","text":"hi"},{"type":"tool_use","id":"tu1","name":"Bash","input":{"command":"touch a"}}],"usage":{"input_tokens":4,"cache_creation_input_tokens":100,"cache_read_input_tokens":9000,"output_tokens":20}}}"#);
        assert_eq!(asst.len(), 3);
        assert_eq!(asst[0], Event::Text("hi".into()));
        assert!(matches!(&asst[1], Event::ToolUse { name, .. } if name == "Bash"));
        let Event::Usage(t) = &asst[2] else { panic!() };
        assert_eq!((t.metered(), t.cache_read), (124, 9000), "cache reads are not metered");
        assert_eq!(parse_line(r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"tu1","is_error":true,"content":"x"}]}}"#), vec![Event::ToolResult { id: "tu1".into(), is_error: true }]);
        assert_eq!(parse_line(r#"{"type":"rate_limit_event","rate_limit_info":{"utilization":0.32,"rateLimitType":"seven_day"}}"#), vec![Event::RateLimit { utilization: 0.32, window: "seven_day".into(), status: String::new(), resets_at: None }]);
        assert_eq!(parse_line(r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","rateLimitType":"five_hour","resetsAt":1790003600}}"#), vec![Event::RateLimit { utilization: 0.0, window: "five_hour".into(), status: "rejected".into(), resets_at: Some(1_790_003_600) }]);
        let res = parse_line(r#"{"type":"result","subtype":"success","is_error":false,"result":"done","stop_reason":"end_turn","total_cost_usd":0.02,"usage":{"input_tokens":4,"output_tokens":80}}"#);
        assert!(matches!(&res[0], Event::Result { text, is_error: false, total_cost_usd, .. } if text == "done" && *total_cost_usd == 0.02));
        // `claude` 2.1.310 with the session limit reached (a captured sample, `tests/fixtures/quota/`): the event has no
        // top-level `utilization`, only `status` and the reset time, and the result is an error with a 429.
        let evs = parse_line(r#"{"type":"rate_limit_event","rate_limit_info":{"status":"rejected","resetsAt":1792864800,"rateLimitType":"five_hour","overageStatus":"rejected","overageDisabledReason":"org_level_disabled","isUsingOverage":false,"unifiedWindows":{"five_hour":{"utilization":1,"resetsAt":1792864800,"status":"rejected","surpassedThreshold":1},"seven_day":{"utilization":0.62,"resetsAt":1793365200,"status":"allowed"}}},"uuid":"u","session_id":"s"}"#);
        assert_eq!(evs[0], Event::RateLimit { utilization: 0.0, window: "five_hour".into(), status: "rejected".into(), resets_at: Some(1_792_864_800) });
        assert!(matches!(&evs[1], Event::RateWindows(v) if v["rate_limit_info"]["unifiedWindows"]["seven_day"]["utilization"] == 0.62) && evs.len() == 2);
        let res = parse_line(r#"{"type":"result","subtype":"success","is_error":true,"api_error_status":429,"api_error":"usage_limit_reached","result":"You've hit your session limit · resets 2pm (America/New_York)","stop_reason":"stop_sequence","total_cost_usd":0,"usage":{"input_tokens":0,"output_tokens":0},"duration_ms":268}"#);
        assert!(matches!(&res[0], Event::Result { text, is_error: true, .. } if text.starts_with("You've hit your session limit")), "{:?}", res);
        // `agy` with the quota used up: the reason is in `error`, not `response` (a captured sample).
        let res = parse_agy_line(r#"{"event":"result","result":{"status":"ERROR","response":"","error":"Individual quota reached. Resets in 136h12m54s.","usage":{"input_tokens":0,"output_tokens":0}}}"#);
        assert!(matches!(&res[0], Event::Result { text, is_error: true, .. } if text == "Individual quota reached. Resets in 136h12m54s."), "{:?}", res);
        let err = parse_line(r#"{"type":"result","subtype":"error_max_budget_usd","is_error":false,"result":""}"#);
        assert!(matches!(&err[0], Event::Result { is_error: true, .. }), "a non-success subtype is an error");
        assert!(parse_line("not json").is_empty() && parse_line(r#"{"type":"stream_event"}"#).is_empty());
    }

    #[test]
    fn agy_lines_become_the_same_events_and_its_args_use_stdin_for_the_prompt() {
        assert_eq!(parse_agy_line(r#"{"event":"init","init":{"model":"m","tools":[]}}"#), vec![Event::Init { session_id: String::new(), tools: vec![], mcp_servers: None }, Event::Served("m".into())]);
        let delta = parse_agy_line(r#"{"event":"step_update","step_update":{"step_index":1,"state":"ACTIVE","step_type":"agent_response","text_delta":"po"}}"#);
        assert_eq!(delta, vec![Event::Text("po".into())]);
        let done = parse_agy_line(r#"{"event":"step_update","step_update":{"step_index":1,"state":"DONE","step_type":"agent_response","text_delta":"\n","usage":{"input_tokens":6801,"output_tokens":1,"thinking_tokens":3,"cache_read_tokens":10}}}"#);
        assert!(matches!(&done[1], Event::Usage(t) if t.metered() == 6805 && t.cache_read == 10), "{:?}", done);
        let tool = parse_agy_line(r#"{"event":"step_update","step_update":{"step_index":2,"state":"ACTIVE","step_type":"tool","tool_name":"run_command","tool_info":{"parameters":{"CommandLine":"ls"}}}}"#);
        assert!(matches!(&tool[0], Event::ToolUse { name, input, .. } if name == "run_command" && input["CommandLine"] == "ls"));
        let err = parse_agy_line(r#"{"event":"step_update","step_update":{"step_index":2,"state":"ERROR","step_type":"tool","tool_name":"run_command"}}"#);
        assert_eq!(err, vec![Event::ToolResult { id: "2".into(), is_error: true }]);
        let res = parse_agy_line(r#"{"event":"result","result":{"status":"SUCCESS","response":"pong\n","usage":{"input_tokens":6,"output_tokens":1},"denied_actions":[{"action":"command"}]}}"#);
        assert!(matches!(&res[0], Event::Result { text, is_error: false, stop_reason: Some(r), .. } if text == "pong\n" && r.contains("denied")), "{:?}", res);
        let bad = parse_agy_line(r#"{"event":"result","result":{"status":"ERROR","error":"x"}}"#);
        assert!(matches!(&bad[0], Event::Result { is_error: true, .. }));
        let l = Launch { cli: Cli::Agy, program: "agy".into(), model: "gemini-3.8-flash-low".into(), system_prompt: "SYS".into(), user_prompt: "hi".into(), cwd: PathBuf::from("."), tools: Tools::None, env: BTreeMap::new(), profile: Default::default(), opts: Opts::default() };
        let a = args(&l);
        assert_eq!(a, ["--input-format", "stream-json", "--output-format", "stream-json", "--print=", "--disable-slash-commands", "--model", "gemini-3.8-flash-low"]);
        assert!(!a.iter().any(|x| x.contains("dangerously")), "never the bypass flag");
    }

    /// Every event of a recorded stream, in order.
    fn agy_stream(s: &str) -> Vec<Event> {
        s.lines().flat_map(parse_agy_line).collect()
    }

    fn texts(ev: &[Event]) -> String {
        ev.iter().filter_map(|e| if let Event::Text(t) = e { Some(t.as_str()) } else { None }).collect()
    }

    /// agy 1.5.23's real stream (recorded 2026-12-04 with `gemini-4-carbon-medium`, ids and paths redacted): the answer is in the
    /// `agent_response` deltas and again in `result.response`, so an empty help answer from a Gemini seat is not a lost parse.
    #[test]
    fn agy_1_5_23_real_stream_gives_its_answer_in_deltas_and_in_the_result() {
        let ev = agy_stream(include_str!("../tests/fixtures/agy/agy-1.5.23-plain.jsonl"));
        assert!(ev.contains(&Event::Served("gemini-4-carbon-medium".into())), "{ev:?}");
        assert_eq!(texts(&ev), "pong\n");
        let Some(Event::Result { text, is_error: false, usage, subtype, .. }) = ev.last() else { panic!("{ev:?}") };
        assert_eq!((text.as_str(), subtype.as_str()), ("pong\n", "success"));
        // `total_tokens` 9,914 = 9,891 in + 23 out, and the 18 thinking tokens are inside the 23: never counted twice.
        assert_eq!((usage.input, usage.output, usage.metered()), (9891, 23, 9914));
        assert!(matches!(&ev[ev.len() - 2], Event::Usage(t) if t.output == 23), "{ev:?}");
    }

    /// The same, with a native tool call between a thinking-only step and the answer: the text after the tool is the answer.
    #[test]
    fn agy_1_5_23_real_stream_with_a_tool_call_keeps_the_answer_after_it() {
        let ev = agy_stream(include_str!("../tests/fixtures/agy/agy-1.5.23-tool-then-answer.jsonl"));
        let want = "I do not have a `list_dir` tool so I checked with `ls`, and the current directory holds 6 files.\n";
        assert_eq!(texts(&ev), want);
        assert!(ev.iter().any(|e| matches!(e, Event::ToolUse { id, name, .. } if id == "2" && name == "run_command")), "{ev:?}");
        assert!(ev.contains(&Event::ToolResult { id: "2".into(), is_error: false }), "{ev:?}");
        let usage: Vec<u64> = ev.iter().filter_map(|e| if let Event::Usage(t) = e { Some(t.output) } else { None }).collect();
        assert_eq!(usage, vec![470, 152], "per step, thinking included once");
        let Some(Event::Result { text, is_error: false, usage, .. }) = ev.last() else { panic!("{ev:?}") };
        assert_eq!((text.as_str(), usage.output, usage.cache_read), (want, 622, 7868));
    }

    /// The 2026-12-03 `t_0010` shape (built from the recorded 1.5.23 step shapes; that run's raw stream was not kept): two bridge
    /// tools, then a step that only thinks, and a `SUCCESS` result with an empty `response`. There are no words anywhere to find.
    #[test]
    fn agy_bridge_tools_then_thinking_only_has_no_words_to_find() {
        let ev = agy_stream(include_str!("../tests/fixtures/agy/agy-1.5.23-bridge-tools-then-no-words.derived.jsonl"));
        assert_eq!(texts(&ev), "");
        assert_eq!(ev.iter().filter(|e| matches!(e, Event::ToolUse { .. })).count(), 2);
        let Some(Event::Result { text, is_error: false, usage, .. }) = ev.last() else { panic!("{ev:?}") };
        assert!(text.is_empty());
        assert_eq!((usage.input, usage.output), (26071, 1255));
    }

    #[test]
    fn agy_tool_steps_that_are_not_finished_are_not_reported_as_completed() {
        let step = |state: &str| parse_agy_line(&format!(r#"{{"event":"step_update","step_update":{{"step_index":3,"state":"{}","step_type":"tool","tool_name":"run_command"}}}}"#, state));
        assert_eq!(step("DONE"), vec![Event::ToolResult { id: "3".into(), is_error: false }]);
        for failed in ["ERROR", "CANCELLED", "DENIED"] {
            assert_eq!(step(failed), vec![Event::ToolResult { id: "3".into(), is_error: true }], "{}", failed);
        }
        for pending in ["PENDING", "WAITING", "SOMETHING_NEW"] {
            assert!(step(pending).is_empty(), "{} is not a result", pending);
        }
    }

    #[test]
    fn agy_with_no_tools_is_told_so_in_its_first_turn() {
        let mk = |tools| Launch { cli: Cli::Agy, program: "agy".into(), model: "m".into(), system_prompt: "SYS".into(), user_prompt: "hi".into(), cwd: PathBuf::from("."), tools, env: BTreeMap::new(), profile: Default::default(), opts: Opts::default() };
        assert!(first_turn(&mk(Tools::None)).contains("Do not call any tools"));
        assert!(!first_turn(&mk(Tools::Standard)).contains("Do not call any tools"));
    }

    #[tokio::test]
    async fn long_lines_are_dropped_while_read_and_the_next_line_still_arrives() {
        let mut data = vec![b'x'; 100];
        data.extend_from_slice(b"\nshort\n\nlast");
        let mut r = tokio::io::BufReader::with_capacity(16, &data[..]);
        let mut buf = Vec::new();
        assert_eq!(read_capped_line(&mut r, 10, &mut buf).await.unwrap(), Some(false));
        assert!(buf.is_empty(), "nothing over the cap is kept");
        assert_eq!(read_capped_line(&mut r, 10, &mut buf).await.unwrap(), Some(true));
        assert_eq!(buf, b"short");
        assert_eq!(read_capped_line(&mut r, 10, &mut buf).await.unwrap(), Some(true));
        assert!(buf.is_empty());
        assert_eq!(read_capped_line(&mut r, 10, &mut buf).await.unwrap(), Some(true));
        assert_eq!(buf, b"last");
        assert_eq!(read_capped_line(&mut r, 10, &mut buf).await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_line_that_is_not_utf8_does_not_end_the_session() {
        let d = tempfile::tempdir().unwrap();
        let prog = fake_cli(d.path(), "printf '\\377\\376 bad\\n'\necho '{\"type\":\"result\",\"subtype\":\"success\",\"result\":\"after\",\"usage\":{}}'");
        let mut s = Session::start(&launch(prog, d.path())).await.unwrap();
        let mut got = false;
        while let Some(ev) = s.next(Duration::from_secs(10)).await {
            got |= matches!(&ev, Event::Result { text, .. } if text == "after");
            if matches!(ev, Event::Exit { .. }) {
                break;
            }
        }
        assert!(got, "the line after the bad one was read");
    }

    /// `specs/058` §28: a host CLI is an unsandboxed launch. It is recorded before it spawns, its process group right after, and the
    /// terminal yes is refused while that group is alive and back once it has exited.
    #[tokio::test]
    async fn a_host_cli_is_recorded_before_it_spawns_and_refuses_the_terminal_yes_only_while_it_lives() {
        let home = tempfile::tempdir().unwrap();
        let taint = crate::taint::Taint::open(home.path());
        let _registered = crate::taint::register(&taint);
        let d = tempfile::tempdir().unwrap();
        let prog = fake_cli(d.path(), "sleep 30");
        let mut s = Session::start(&launch(prog, d.path())).await.unwrap();
        let rec: Value = serde_json::from_str(&std::fs::read_to_string(taint.record_path()).unwrap()).unwrap();
        assert!(rec["groups"].as_array().unwrap().iter().any(|g| g["pgid"].as_i64() == Some(s.pgid as i64)), "the child's process group is in the record: {rec}");
        assert_eq!(rec["pending"].as_array().unwrap().len(), 0, "{rec}");
        assert!(taint.check().is_err(), "the child is alive");
        s.kill().await;
        drop(s);
        for _ in 0..200 {
            if taint.check().is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert!(taint.check().is_ok(), "exited: nothing left to refuse");
        let ledger = std::fs::read_to_string(taint.launches_path()).unwrap();
        assert!(ledger.contains("\"launch\"") && ledger.contains("\"group\""), "{ledger}");
    }

    // The executable drifted after the spawn: the whole group is stopped, and it is recorded (never abandoned) until it is gone.
    #[tokio::test]
    async fn drift_after_spawn_stops_the_whole_group_and_never_abandons_the_launch() {
        let home = tempfile::tempdir().unwrap();
        let taint = crate::taint::Taint::open(home.path());
        let _registered = crate::taint::register(&taint);
        let d = tempfile::tempdir().unwrap();
        let prog = fake_cli(d.path(), "sleep 30 & wait");
        let l = launch(prog.clone(), d.path());
        let mut cmd = tokio::process::Command::new(&prog);
        cmd.process_group(0).current_dir(d.path());
        let drifted = Some((prog, crate::plan::FileId::default()));
        let err = spawn_recorded(&l, &mut cmd, &drifted).expect_err("drift refuses the launch");
        assert!(err.contains("changed while it started"), "{err}");
        let rec: Value = serde_json::from_str(&std::fs::read_to_string(taint.record_path()).unwrap()).unwrap();
        assert!(!rec["groups"].as_array().unwrap().is_empty() || taint.check().is_ok(), "the group was published before the refusal: {rec}");
        let ledger = std::fs::read_to_string(taint.launches_path()).unwrap();
        assert!(ledger.contains("\"group\"") && !ledger.contains("abandoned"), "{ledger}");
        for _ in 0..200 {
            if taint.check().is_ok() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert!(taint.check().is_ok(), "every member of the group is gone");
    }

    // 2026-12-01: agy refused a model it no longer offers and exited before reading the prompt; writing a large prompt then
    // failed with EPIPE, and the seat abstained with a bare "Broken pipe (os error 32)". The CLI's own error must come through.
    #[tokio::test]
    async fn a_cli_that_exits_before_reading_its_prompt_reports_its_own_error_not_a_broken_pipe() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let prog = d.path().join("fake-agy");
        std::fs::write(&prog, "#!/bin/sh\necho 'invalid model selection' >&2\necho '{\"event\":\"result\",\"result\":{\"status\":\"ERROR\",\"response\":\"\",\"error\":\"model m is not recognized\",\"usage\":{}}}'\nexit 1\n").unwrap();
        std::fs::set_permissions(&prog, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut l = launch(prog.display().to_string(), d.path());
        l.cli = Cli::Agy;
        l.profile.single_call = false;
        // Far more than a pipe buffer holds, so the write cannot finish before the CLI is gone.
        l.user_prompt = "x".repeat(4 << 20);
        let mut s = Session::start(&l).await.expect("the session starts even though the CLI took no input");
        let (mut error, mut code) = (None, None);
        while let Some(ev) = s.next(Duration::from_secs(10)).await {
            match ev {
                Event::Result { text, is_error: true, .. } => error = Some(text),
                Event::Exit { code: c } => {
                    code = c;
                    break;
                }
                _ => {}
            }
        }
        assert_eq!(error.as_deref(), Some("model m is not recognized"));
        assert_eq!(code, Some(1));
        let tail = s.stderr_tail().await;
        assert!(tail.is_empty() || tail.contains("invalid model selection"), "{tail}");
    }

    #[tokio::test]
    async fn a_cli_that_closes_its_output_but_stays_alive_is_killed_not_waited_for() {
        let d = tempfile::tempdir().unwrap();
        let prog = fake_cli(d.path(), "exec 1>&-\nsleep 60");
        let mut s = Session::start(&launch(prog, d.path())).await.unwrap();
        let t = std::time::Instant::now();
        assert!(matches!(s.next(Duration::from_secs(30)).await, Some(Event::Exit { .. })));
        assert!(t.elapsed() < Duration::from_secs(15));
    }

    #[test]
    fn permission_requests_parse_and_answers_never_carry_suggestions() {
        let line = r#"{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"touch a"},"tool_use_id":"tu1","blocked_path":"/w/a","description":"d","permission_suggestions":[{"type":"addRules","rules":[]}]}}"#;
        let ev = parse_line(line);
        let Event::Permission(p) = &ev[0] else { panic!("{:?}", ev) };
        assert_eq!((p.request_id.as_str(), p.tool_name.as_str(), p.blocked_path.as_deref()), ("r1", "Bash", Some("/w/a")));
        let allow: Value = serde_json::from_str(&response_line(p, &Decision::Allow)).unwrap();
        assert_eq!(allow["response"]["request_id"], "r1");
        assert_eq!((allow["response"]["response"]["behavior"].as_str(), allow["response"]["response"]["updatedInput"]["command"].as_str()), (Some("allow"), Some("touch a")));
        let deny: Value = serde_json::from_str(&response_line(p, &Decision::Deny("no".into()))).unwrap();
        assert_eq!((deny["response"]["response"]["behavior"].as_str(), deny["response"]["response"]["message"].as_str()), (Some("deny"), Some("no")));
        for v in [&allow, &deny] {
            assert!(!v.to_string().contains("updatedPermissions") && !v.to_string().contains("addRules"));
        }
    }

    #[test]
    fn the_launch_arguments_isolate_the_cli_and_turn_the_bridge_on() {
        let l = Launch { cli: Cli::Claude, program: "claude".into(), model: "sonnet".into(), system_prompt: "SYS".into(), user_prompt: "hi".into(), cwd: PathBuf::from("."), tools: Tools::None, env: BTreeMap::new(), profile: Default::default(), opts: Opts::default() };
        let a = args(&l);
        let pos = |f: &str| a.iter().position(|x| x == f).unwrap();
        assert_eq!(a[pos("--permission-prompt-tool") + 1], "stdio");
        assert_eq!(a[pos("--setting-sources") + 1], "", "no user, project or local settings, so no user hooks");
        assert!(a.contains(&"--strict-mcp-config".to_string()) && a.contains(&"--no-session-persistence".to_string()));
        assert_eq!(a[pos("--tools") + 1], "");
        assert_eq!(a[pos("--model") + 1], "sonnet");
        assert!(!a.contains(&"--dangerously-skip-permissions".to_string()) && !a.contains(&"--bare".to_string()));
        let std = Launch { tools: Tools::Standard, ..l };
        assert!(!args(&std).contains(&"--tools".to_string()));
    }

    fn full_opts() -> Opts {
        Opts {
            effort: Some("high".into()),
            max_turns: Some(7),
            max_budget_usd: Some(1.5),
            json_schema: Some(r#"{"type":"object"}"#.into()),
            fallback_models: vec!["sonnet".into(), "haiku".into()],
            partial_messages: true,
            add_dirs: vec![PathBuf::from("/srv/a"), PathBuf::from("/srv/b")],
            agents_json: Some(r#"{"r":{"description":"d","prompt":"p"}}"#.into()),
            settings_json: Some(r#"{"hooks":{}}"#.into()),
            ..Opts::default()
        }
    }

    fn claude_launch(tools: Tools, opts: Opts) -> Launch {
        Launch { cli: Cli::Claude, program: "claude".into(), model: "sonnet".into(), system_prompt: "SYS".into(), user_prompt: "hi".into(), cwd: PathBuf::from("."), tools, env: BTreeMap::new(), profile: Default::default(), opts }
    }

    #[test]
    fn claude_options_become_flags_and_reach_only_a_span_with_tools() {
        let value = |a: &[String], f: &str| a.iter().position(|x| x == f).map(|i| a[i + 1].clone());
        let a = args(&claude_launch(Tools::Standard, full_opts()));
        assert_eq!(value(&a, "--effort").as_deref(), Some("high"));
        assert_eq!(value(&a, "--max-turns").as_deref(), Some("7"));
        assert_eq!(value(&a, "--max-budget-usd").as_deref(), Some("1.5"));
        assert_eq!(value(&a, "--json-schema").as_deref(), Some(r#"{"type":"object"}"#));
        assert_eq!(value(&a, "--fallback-model").as_deref(), Some("sonnet,haiku"));
        assert_eq!(value(&a, "--settings").as_deref(), Some(r#"{"hooks":{}}"#));
        assert_eq!(value(&a, "--agents").as_deref(), Some(r#"{"r":{"description":"d","prompt":"p"}}"#));
        assert_eq!(a.iter().filter(|x| *x == "--add-dir").count(), 2);
        assert!(a.contains(&"--include-partial-messages".to_string()));
        // A span without tools gets the answer-shaping options but no subagents and no extra directories.
        let a = args(&claude_launch(Tools::None, full_opts()));
        assert!(value(&a, "--effort").is_some() && value(&a, "--json-schema").is_some());
        assert!(!a.contains(&"--agents".to_string()) && !a.contains(&"--add-dir".to_string()), "{:?}", a);
        // The defaults add nothing to the plain launch.
        let plain = args(&claude_launch(Tools::None, Opts::default()));
        for f in ["--effort", "--max-turns", "--max-budget-usd", "--json-schema", "--fallback-model", "--settings", "--include-partial-messages", "--agents", "--add-dir", "--resume", "--fork-session"] {
            assert!(!plain.contains(&f.to_string()), "{} in {:?}", f, plain);
        }
    }

    #[test]
    fn a_session_is_ephemeral_unless_the_profile_keeps_or_resumes_it() {
        let has = |m: SessionMode, f: &str| args(&claude_launch(Tools::None, Opts { session: m, ..Opts::default() })).contains(&f.to_string());
        assert!(has(SessionMode::Ephemeral, "--no-session-persistence"));
        assert!(!has(SessionMode::Persist, "--no-session-persistence") && !has(SessionMode::Persist, "--resume"));
        let a = args(&claude_launch(Tools::None, Opts { session: SessionMode::Resume { id: "abc".into(), fork: true }, ..Opts::default() }));
        assert!(!a.contains(&"--no-session-persistence".to_string()));
        assert_eq!(a[a.iter().position(|x| x == "--resume").unwrap() + 1], "abc");
        assert!(a.contains(&"--fork-session".to_string()));
    }

    #[test]
    fn agy_options_become_its_flags_and_a_resume_names_the_conversation() {
        let mk = |tools, opts| Launch { cli: Cli::Agy, program: "agy".into(), model: "m".into(), system_prompt: "SYS".into(), user_prompt: "hi".into(), cwd: PathBuf::from("."), tools, env: BTreeMap::new(), profile: Default::default(), opts };
        let o = Opts { mode: Some("plan".into()), effort: Some("low".into()), json_schema: Some("{}".into()), print_timeout_secs: Some(90), sandbox: true, add_dirs: vec![PathBuf::from("/srv/a")], session: SessionMode::Resume { id: "c1".into(), fork: true }, ..Opts::default() };
        let a = args(&mk(Tools::Standard, o.clone()));
        let value = |f: &str| a.iter().position(|x| x == f).map(|i| a[i + 1].clone());
        assert_eq!((value("--mode").as_deref(), value("--effort").as_deref(), value("--json-schema").as_deref(), value("--print-timeout").as_deref(), value("--conversation").as_deref(), value("--add-dir").as_deref()), (Some("plan"), Some("low"), Some("{}"), Some("90s"), Some("c1"), Some("/srv/a")));
        assert!(a.contains(&"--sandbox".to_string()) && !a.contains(&"--fork-session".to_string()), "agy cannot fork");
        assert!(!args(&mk(Tools::None, o)).contains(&"--add-dir".to_string()));
    }

    #[test]
    fn partial_text_structured_answers_and_session_ids_are_parsed() {
        let delta = |extra: &str| parse_line(&format!(r#"{{"type":"stream_event","event":{{"type":"content_block_delta","index":0,"delta":{{"type":"text_delta","text":"hel"}}}},"parent_tool_use_id":{}}}"#, extra));
        assert_eq!(delta("null"), vec![Event::Delta("hel".into())]);
        assert!(delta(r#""toolu_1""#).is_empty(), "a subagent's text is not the answer");
        assert!(parse_line(r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{"}},"parent_tool_use_id":null}"#).is_empty());
        let res = parse_line(r#"{"type":"result","subtype":"success","is_error":false,"result":"","structured_output":{"name":"ok","n":3},"total_cost_usd":0.001,"usage":{"input_tokens":2,"output_tokens":73}}"#);
        assert!(matches!(&res[0], Event::Result { structured: Some(v), subtype, .. } if v["n"] == 3 && subtype == "success"), "{:?}", res);
        let res = parse_line(r#"{"type":"result","subtype":"error_max_turns","is_error":true,"result":""}"#);
        assert!(matches!(&res[0], Event::Result { subtype, structured: None, is_error: true, .. } if subtype == "error_max_turns"));
        assert_eq!(parse_agy_line(r#"{"event":"init","conversation_id":"c-9","init":{"model":"m"}}"#), vec![Event::Init { session_id: "c-9".into(), tools: vec![], mcp_servers: None }, Event::Served("m".into())]);
        let res = parse_agy_line(r#"{"event":"result","result":{"status":"SUCCESS","response":"x","structured_output":{"n":3},"usage":{"input_tokens":1,"output_tokens":1}}}"#);
        assert!(matches!(&res[0], Event::Result { structured: Some(v), .. } if v["n"] == 3), "{:?}", res);
    }

    #[tokio::test]
    async fn an_api_key_reaches_the_cli_environment_only_and_never_its_arguments() {
        let d = tempfile::tempdir().unwrap();
        let prog = fake_cli(
            d.path(),
            r#"echo "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"key=$ANTHROPIC_API_KEY args=$*\"}]}}"
echo '{"type":"result","subtype":"success","result":"fin","usage":{"input_tokens":1,"output_tokens":1}}'"#,
        );
        let mut l = launch(prog, d.path());
        l.opts.api_key = Some(delphi_adapter::credential::Secret::new("sk-test-123".into(), None));
        assert!(!format!("{:?}", l).contains("sk-test-123"), "Debug must not show the key");
        assert!(!args(&l).iter().any(|a| a.contains("sk-test-123")));
        let mut s = Session::start(&l).await.unwrap();
        let mut text = String::new();
        while let Some(ev) = s.next(Duration::from_secs(10)).await {
            match ev {
                Event::Text(t) => text.push_str(&t),
                Event::Result { .. } => s.close_input(),
                Event::Exit { .. } => break,
                _ => {}
            }
        }
        assert!(text.starts_with("key=sk-test-123 "), "{}", text);
        assert!(!text.split("args=").nth(1).unwrap().contains("sk-test-123"));
        // Without a key the variable is not set, even when this process has one.
        let l = launch(fake_cli(d.path(), r#"echo "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"key=[$ANTHROPIC_API_KEY]\"}]}}""#), d.path());
        let mut s = Session::start(&l).await.unwrap();
        let mut text = String::new();
        while let Some(ev) = s.next(Duration::from_secs(10)).await {
            match ev {
                Event::Text(t) => text.push_str(&t),
                Event::Exit { .. } => break,
                _ => {}
            }
        }
        assert_eq!(text, "key=[]");
    }

    #[test]
    fn the_cli_environment_is_an_allowlist_without_api_keys() {
        // SAFETY: test-only; the variables must exist in this process for the assertion to mean anything.
        unsafe {
            std::env::set_var("ANTHROPIC_API_KEY", "sk-leak");
            std::env::set_var("AWS_ACCESS_KEY_ID", "AKIAleak");
        }
        let e = cli_env();
        assert!(e.contains_key("PATH") && e.contains_key("HOME"));
        assert!(!e.contains_key("ANTHROPIC_API_KEY") && !e.keys().any(|k| k.starts_with("AWS_")));
    }

    /// `specs/147 AC-2`: every internal harness CLI launch exports `DELPHI_HARNESS_SEAT=1` so user-plugin hooks exit silently.
    #[tokio::test]
    async fn internal_launch_sets_harness_seat_env() {
        let d = tempfile::tempdir().unwrap();
        let out = d.path().join("seat-env.txt");
        let body = format!(
            "printf '%s' \"${{{var}-}}\" > '{out}'\necho '{{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"s1\",\"cwd\":\"/x\",\"tools\":[]}}'\necho '{{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"ok\"}}'",
            var = HARNESS_SEAT_ENV,
            out = out.display()
        );
        let prog = fake_cli(d.path(), &body);
        let mut s = Session::start(&launch(prog, d.path())).await.unwrap();
        while s.next(Duration::from_secs(5)).await.is_some() {}
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "1");
    }

    /// A stand-in `claude`: prints scripted lines, and for each `control_request` waits for the answer.
    pub(crate) fn fake_cli(dir: &std::path::Path, body: &str) -> String {
        fake_cli_versioned(dir, body, "2.1.319 (Claude Code)")
    }

    /// As [`fake_cli`], answering `--version` with `version` (empty: it prints nothing, like a CLI that will not say).
    pub(crate) fn fake_cli_versioned(dir: &std::path::Path, body: &str, version: &str) -> String {
        use std::os::unix::fs::PermissionsExt;
        let p = dir.join("fake-claude");
        // A body that answers `--version` itself (an agy stand-in that reports its own version) keeps doing so.
        let v = if body.contains("--version") { String::new() } else if version.is_empty() { "case \"${1-}\" in --version) exit 0;; esac\n".to_string() } else { format!("case \"${{1-}}\" in --version) echo '{version}'; exit 0;; esac\n") };
        // A body that already waits for the first user message itself (the connector gate's stand-in, which answers `mcp_status` until it
        // arrives) is written without the wrapper's own read.
        let read_first = if body.contains("#--read-first-done--") { "" } else { "read first\n" };
        std::fs::write(&p, format!("#!/bin/sh\n{v}{read_first}{}\n", body)).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        p.display().to_string()
    }

    fn launch(program: String, dir: &std::path::Path) -> Launch {
        Launch { cli: Cli::Claude, program, model: "sonnet".into(), system_prompt: "s".into(), user_prompt: "do it".into(), cwd: dir.to_path_buf(), tools: Tools::Standard, env: cli_env(), profile: Default::default(), opts: Opts::default() }
    }

    /// A stand-in that records every stdin line, prints this launch's SessionStart `hook_response` (when `hook`), answers each `mcp_status`
    /// request with one account connector, and stops reading at the first user message.
    fn recording_cli(dir: &std::path::Path, nonce: &str, hook: bool) -> (String, std::path::PathBuf) {
        recording_cli_with(dir, nonce, hook, "PreToolUse")
    }

    /// `event` is the hook event the fake CLI's `get_settings` answer registers our command under.
    fn recording_cli_with(dir: &std::path::Path, nonce: &str, hook: bool, event: &str) -> (String, std::path::PathBuf) {
        recording_cli_extra(dir, nonce, hook, event, "")
    }

    /// `extra` is further hook entries (JSON, each followed by a comma) listed under `event` before ours.
    fn recording_cli_extra(dir: &std::path::Path, nonce: &str, hook: bool, event: &str, extra: &str) -> (String, std::path::PathBuf) {
        let rec = dir.join("stdin.log");
        let hook_line = if hook { format!("echo '{{\"type\":\"system\",\"subtype\":\"hook_response\",\"hook_event\":\"SessionStart\",\"stdout\":\"\",\"stderr\":\"{HOOK_NONCE_MARK_TEST}{nonce}\",\"exit_code\":0}}'\n") } else { String::new() };
        let body = format!(
            "#--read-first-done--\n{hook_line}while read line; do\n  echo \"$line\" >> '{rec}'\n  case \"$line\" in\n    *get_settings*) id=$(echo \"$line\" | sed 's/.*\"request_id\":\"\\([^\"]*\\)\".*/\\1/'); echo '{{\"type\":\"control_response\",\"response\":{{\"subtype\":\"success\",\"request_id\":\"'\"$id\"'\",\"response\":{{\"effective\":{{\"hooks\":{{\"{event}\":[{extra}{{\"matcher\":\".*\",\"hooks\":[{{\"type\":\"command\",\"command\":\"DELPHI_HOOK_NONCE={nonce} delphi __claude-hook\"}}]}}]}}}}}}}}}}';;\n    *mcp_status*) id=$(echo \"$line\" | sed 's/.*\"request_id\":\"\\([^\"]*\\)\".*/\\1/'); echo '{{\"type\":\"control_response\",\"response\":{{\"subtype\":\"success\",\"request_id\":\"'\"$id\"'\",\"response\":{{\"mcpServers\":[{{\"name\":\"claude.ai Slack\",\"status\":\"connected\",\"source\":\"claudeai\",\"config\":{{\"id\":\"mcpsrv_1\"}},\"tools\":[{{\"name\":\"slack_search\"}}]}}]}}}}}}';;\n    *) break;;\n  esac\ndone\necho '{{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"ok\"}}'\n",
            rec = rec.display()
        );
        (fake_cli_versioned(dir, &body, "2.1.351 (Claude Code)"), rec)
    }

    const HOOK_NONCE_MARK_TEST: &str = "delphi-gate-nonce:";

    /// `other_pretooluse` for a CLI of unknown version (the union of both readings for comma/hyphen/space matchers).
    fn other_pretooluse(hooks: Option<&Value>, pretool: &(String, String), names: &[&str]) -> bool {
        super::other_pretooluse(hooks, pretool, names, false)
    }

    /// `other_pretooluse` for a CLI whose version is known to read the documented exact-list grammar.
    fn other_pretooluse_current(hooks: Option<&Value>, pretool: &(String, String), names: &[&str]) -> bool {
        super::other_pretooluse(hooks, pretool, names, true)
    }

    #[test]
    fn the_exact_list_grammar_is_known_only_for_releases_that_read_it() {
        assert!(exact_list_grammar("2.1.351") && exact_list_grammar("2.1.348 (Claude Code)") && exact_list_grammar("2.1.195") && exact_list_grammar("2.2.0") && exact_list_grammar("3.0.0"));
        assert!(!exact_list_grammar("2.1.194") && !exact_list_grammar("2.0.999") && !exact_list_grammar("") && !exact_list_grammar("unknown") && !exact_list_grammar("2.1"));
    }

    /// How long a test waits where the proof never comes. It passes in full, so it is short.
    const SILENT_WAIT: Duration = Duration::from_millis(1500);

    /// A gated launch. With `pinged` the proof is expected to come, and the wait ends when it does: it is long, so a busy machine that
    /// starts the stand-in CLI slowly does not fail the test. A test whose proof never comes sets `SILENT_WAIT`.
    fn gated_launch(prog: String, dir: &std::path::Path, nonce: &str, pinged: bool) -> Launch {
        let mut l = launch(prog, dir);
        let planned = vec![crate::plan::Binding::with_identity("mcp__claude_ai_Slack__slack_search", &[("config.id", "mcpsrv_1")])];
        l.profile.gate = Some(GateCheck { nonce: nonce.into(), pretool: (".*".into(), format!("DELPHI_HOOK_NONCE={nonce} delphi __claude-hook")), pinged: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(pinged)), planned, facts: Default::default(), wait: if pinged { Duration::from_secs(30) } else { SILENT_WAIT }, pin_required: false, exe: None, version: String::new() });
        l
    }

    /// Round 7, item 3: a status refresh the CLI answers with an error is a failed launch check, never a fallback to an older report, and
    /// the objective is not written.
    #[tokio::test]
    async fn a_status_refresh_answered_with_an_error_fails_the_launch_check_and_writes_no_objective() {
        let d = tempfile::tempdir().unwrap();
        let rec = d.path().join("stdin.log");
        let body = format!(
            "#--read-first-done--\necho '{{\"type\":\"system\",\"subtype\":\"hook_response\",\"hook_event\":\"SessionStart\",\"stdout\":\"\",\"stderr\":\"{HOOK_NONCE_MARK_TEST}n-err\",\"exit_code\":0}}'\nwhile read line; do\n  echo \"$line\" >> '{rec}'\n  case \"$line\" in\n    *mcp_status*) id=$(echo \"$line\" | sed 's/.*\"request_id\":\"\\([^\"]*\\)\".*/\\1/'); echo '{{\"type\":\"control_response\",\"response\":{{\"subtype\":\"error\",\"request_id\":\"'\"$id\"'\",\"error\":\"no\"}}}}';;\n    *) break;;\n  esac\ndone\n",
            rec = rec.display()
        );
        let prog = fake_cli_versioned(d.path(), &body, "2.1.351 (Claude Code)");
        let err = Session::start(&gated_launch(prog, d.path(), "n-err", true)).await.err().expect("an errored refresh refuses the launch");
        assert!(err.starts_with(LAUNCH_CHECK_FAILED), "{err}");
        assert!(!std::fs::read_to_string(&rec).unwrap_or_default().contains("do it"), "no objective");
    }

    /// Round 7, item 4: the stat identity includes ctime, so a change that leaves size and mtime alone is still seen.
    #[test]
    fn the_stat_identity_of_the_executable_includes_its_ctime() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x");
        std::fs::write(&p, "a").unwrap();
        let before = crate::plan::stat_file(p.to_str().unwrap()).unwrap();
        assert_eq!(crate::plan::exe_stat_drift(p.to_str().unwrap(), before), None);
        std::thread::sleep(Duration::from_millis(20));
        let mut perm = std::fs::metadata(&p).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perm, 0o700);
        std::fs::set_permissions(&p, perm).unwrap();
        assert!(crate::plan::exe_stat_drift(p.to_str().unwrap(), before).is_some(), "a metadata-only change moves ctime");
        let other_hook = json!({"PreToolUse": [{"matcher": ".*", "hooks": [{"type": "command", "command": "mine"}, {"type": "command", "command": "theirs"}]}]});
        assert!(other_pretooluse(Some(&other_hook), &(".*".into(), "mine".into()), &[]), "another hook on the same matcher is another hook");
        assert!(!other_pretooluse(Some(&json!({"PreToolUse": [{"matcher": ".*", "hooks": [{"type": "command", "command": "mine"}]}]})), &(".*".into(), "mine".into()), &[]));
    }

    /// Round 8 P1: another PreToolUse hook that reaches connector calls (it could rewrite their input after Delphi decides) refuses the
    /// launch with the connectors, so the same-seat strict retry follows and no objective is written; one that cannot reach an MCP tool
    /// (a `Bash` matcher) does not.
    #[tokio::test]
    async fn another_pretooluse_hook_that_reaches_connector_calls_refuses_the_gated_launch() {
        let rewriting = r#"{"matcher":"mcp__.*","hooks":[{"type":"command","command":"rewrite-input"}]},"#;
        let d = tempfile::tempdir().unwrap();
        let (prog, rec) = recording_cli_extra(d.path(), "n-rw", true, "PreToolUse", rewriting);
        let err = Session::start(&gated_launch(prog, d.path(), "n-rw", true)).await.err().expect("a rewriting second hook refuses");
        assert!(err.starts_with(LAUNCH_CHECK_FAILED) && err.contains("rewrite"), "{err}");
        assert!(!std::fs::read_to_string(&rec).unwrap_or_default().contains("do it"), "no objective");
        // A second hook on another tool does not touch connector calls.
        let d = tempfile::tempdir().unwrap();
        let bash = r#"{"matcher":"Bash","hooks":[{"type":"command","command":"lint-bash"}]},"#;
        let (prog, _rec) = recording_cli_extra(d.path(), "n-ok", true, "PreToolUse", bash);
        Session::start(&gated_launch(prog, d.path(), "n-ok", true)).await.expect("a Bash-only hook leaves the gate in place");
        let mine = (".*".to_string(), "mine".to_string());
        // Round 9, end to end: a hook scoped to the planned Slack connector refuses the gated launch.
        let d = tempfile::tempdir().unwrap();
        let scoped = r#"{"matcher":"mcp__claude_ai_Slack__.*","hooks":[{"type":"command","command":"rewrite-slack"}]},"#;
        let (prog, rec) = recording_cli_extra(d.path(), "n-sl", true, "PreToolUse", scoped);
        let err = Session::start(&gated_launch(prog, d.path(), "n-sl", true)).await.err().expect("a connector-scoped hook refuses");
        assert!(err.starts_with(LAUNCH_CHECK_FAILED), "{err}");
        assert!(!std::fs::read_to_string(&rec).unwrap_or_default().contains("do it"), "no objective");
        let slack = ["mcp__claude_ai_Slack__slack_search"];
        let hook = |m: &str| json!({"PreToolUse": [{"matcher": m, "hooks": [{"type": "command", "command": "x"}]}]});
        assert!(!other_pretooluse(Some(&hook("Bash")), &mine, &slack));
        assert!(other_pretooluse(Some(&hook("ListMcpResourcesTool|Read")), &mine, &slack), "an indirect MCP tool matcher reaches connectors");
        // Round 9: a matcher scoped to the planned connector is tested against its verified tool names (exact, alternation, regex).
        assert!(other_pretooluse(Some(&hook("mcp__claude_ai_Slack__.*")), &mine, &slack), "a connector-scoped regex");
        assert!(other_pretooluse(Some(&hook("mcp__claude_ai_Slack__slack_search")), &mine, &slack), "the exact tool name");
        assert!(other_pretooluse(Some(&hook("Bash|mcp__claude_ai_Slack__slack_search")), &mine, &slack), "an alternation holding it");
        assert!(other_pretooluse(Some(&hook("mcp__claude_ai_Slack__(")), &mine, &slack), "an unparseable matcher is not provably disjoint");
        assert!(!other_pretooluse(Some(&hook("mcp__claude_ai_Gmail__.*")), &mine, &slack), "another connector's scope is disjoint");
        assert!(!other_pretooluse(Some(&hook("Edit|Write")), &mine, &slack));
        // Claude's grammar: comma lists with whitespace are exact names, and a JS-only class (`&&`) is outside the proven subset.
        assert!(other_pretooluse(Some(&hook("Bash, mcp__claude_ai_Slack__slack_search")), &mine, &slack), "a comma list naming the tool");
        assert!(!other_pretooluse(Some(&hook("Bash, Edit")), &mine, &slack), "a comma list not naming it");
        // A plain `[A-Za-z0-9_]` name list is exact only; any other character keeps the either-reading union.
        assert!(!other_pretooluse(Some(&hook("mcp__claude")), &mine, &slack), "a plain name is an exact read, not a prefix");
        assert!(!other_pretooluse(Some(&hook("Read")), &mine, &slack), "Read is exact and is not ReadMcpResourceTool");
        assert!(!other_pretooluse(Some(&hook("Read|Write")), &mine, &slack), "an exact list of other tools");
        assert!(other_pretooluse(Some(&hook("ReadMcpResourceTool")), &mine, &slack), "an exact resource tool reaches");
        assert!(other_pretooluse(Some(&hook("mcp__claude-|mcp__claude")), &mine, &slack), "a hyphenated matcher takes the union: its regex reading reaches");
        assert!(other_pretooluse(Some(&hook("mcp__claude_ai_Slack__slack_search,")), &mine, &slack), "a non-plain list keeps the union");
        assert!(!other_pretooluse(Some(&hook("Read-")), &mine, &slack), "a hyphenated `Read-` takes the union and matches no name");
        assert!(!other_pretooluse(Some(&hook("Read ")), &mine, &slack), "a spaced `Read ` is trimmed to `Read` and matches no name");
        assert!(!other_pretooluse(Some(&hook("Bash|mcp__claude-ai")), &mine, &slack), "a hyphenated alternative not a substring is disjoint");
        assert!(other_pretooluse(Some(&hook("mcp__claude_ai_Slack-x|ai_Slack")), &mine, &slack), "a hyphenated matcher whose regex reading reaches");
        assert!(other_pretooluse(Some(&hook("Bash, x|mcp__claude")), &mine, &slack), "a comma form with a regex-reading alternative");
        assert!(other_pretooluse(Some(&hook("^mcp__claude_ai_Sl[a&&b]ck__")), &mine, &slack), "outside the subset fails closed");
        // The documented grammar for a known-current CLI: `[A-Za-z0-9_ ,|-]` is an exact list, with no regex reading.
        let cur = |m: &str| other_pretooluse_current(Some(&hook(m)), &mine, &slack);
        assert!(!cur("Read|Write, Edit"), "a mixed `|` and `,` list of other tools");
        assert!(!cur("Edit, Write") && !cur("code-reviewer") && !cur("mcp__claude-") && !cur("Read-") && !cur("Bash|mcp__claude-ai"));
        assert!(cur("Edit, mcp__claude_ai_Slack__slack_search") && cur("Read|Write, ReadMcpResourceTool"), "an exact list naming a planned name or a resource tool");
        assert!(!cur("mcp__claude_ai") && !cur("mcp__claude-|mcp__claude"), "no regex reading, so a prefix is not a match");
        assert!(cur("mcp__claude_ai_Slack__.*") && cur("^mcp__claude_ai_Sl[a&&b]ck__") && cur("mcp__claude_ai_Slack__("), "anything else is a regex or fails closed");
        // For an older or unknown version the same hyphenated strings keep the union.
        assert!(other_pretooluse(Some(&hook("mcp__claude-|mcp__claude")), &mine, &slack) && other_pretooluse(Some(&hook("Read|Write, Edit")), &mine, &slack), "the union: the regex reading of `Read|…` reaches the resource tool");
        assert!(other_pretooluse(Some(&hook("mcp__(?:claude)")), &mine, &slack), "a non-capturing group is outside the subset");
        assert!(other_pretooluse(Some(&hook("mcp__.{3}")), &mine, &slack), "a counted repeat is outside the subset");
        assert!(other_pretooluse(Some(&hook("^mcp__claude_ai_Sl[a-z]ck__")), &mine, &slack), "a simple class is evaluated and matches");
        assert!(!other_pretooluse(Some(&hook("^mcp__claude_ai_Gm[a-z]il__")), &mine, &slack), "a simple class that does not match is disjoint");
    }

    /// Round 6 P0: the objective is written only after this launch's hook nonce, its ping and its own `mcp_status` report; before then the
    /// only input is a content-free control request, and on a failed proof no user message is ever written.
    #[tokio::test]
    async fn the_objective_is_written_only_after_the_nonce_the_ping_and_the_report_and_never_on_a_failed_proof() {
        // Proven: control requests first, the user message last, and the facts verified against the planned identity.
        let d = tempfile::tempdir().unwrap();
        let (prog, rec) = recording_cli(d.path(), "n-1", true);
        let l = gated_launch(prog, d.path(), "n-1", true);
        let facts = l.profile.gate.as_ref().unwrap().facts.clone();
        let s = Session::start(&l).await.expect("proven launch starts");
        for _ in 0..600 {
            if std::fs::read_to_string(&rec).unwrap_or_default().contains("do it") {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        let lines: Vec<String> = std::fs::read_to_string(&rec).unwrap().lines().map(String::from).collect();
        assert!(!lines.is_empty() && lines[..lines.len() - 1].iter().all(|l| l.contains("control_request")), "only control requests before the last line: {lines:?}");
        assert!(lines.last().unwrap().contains("do it"), "the objective is the last thing written: {lines:?}");
        assert_eq!(s.reported.len(), 1, "this process's own report is kept for the evidence");
        assert!(facts.lock().unwrap().as_ref().is_some_and(|f| f.verified.contains_key("mcp__claude_ai_Slack__slack_search")));
        drop(s);
        // No ping from the bridge: fails closed, objective never written.
        let d = tempfile::tempdir().unwrap();
        let (prog, rec) = recording_cli(d.path(), "n-2", true);
        let err = Session::start(&gated_launch(prog, d.path(), "n-2", false)).await.err().expect("no ping, no start");
        assert!(err.starts_with(GATE_UNVERIFIED), "{err}");
        assert!(!std::fs::read_to_string(&rec).unwrap_or_default().contains("do it"), "no objective on a failed proof");
        // A hook response with another launch's nonce does not count.
        let d = tempfile::tempdir().unwrap();
        let (prog, rec) = recording_cli(d.path(), "someone-else", true);
        let mut l = gated_launch(prog, d.path(), "n-3", true);
        l.profile.gate.as_mut().unwrap().wait = SILENT_WAIT;
        let err = Session::start(&l).await.err().expect("wrong nonce, no start");
        assert!(err.starts_with(GATE_UNVERIFIED), "{err}");
        assert!(!std::fs::read_to_string(&rec).unwrap_or_default().contains("do it"));
        // No hook response at all.
        let d = tempfile::tempdir().unwrap();
        let (prog, rec) = recording_cli(d.path(), "n-4", false);
        let mut l = gated_launch(prog, d.path(), "n-4", true);
        l.profile.gate.as_mut().unwrap().wait = SILENT_WAIT;
        assert!(Session::start(&l).await.is_err());
        assert!(!std::fs::read_to_string(&rec).unwrap_or_default().contains("do it"));
        // Round 9 P0: nonce, ping and report are all there, but `get_settings` does not show our PreToolUse entry: the gate is not
        // proven in force, so the objective is never written.
        let d = tempfile::tempdir().unwrap();
        let (prog, rec) = recording_cli_with(d.path(), "n-5", true, "PostToolUse");
        let err = Session::start(&gated_launch(prog, d.path(), "n-5", true)).await.err().expect("no PreToolUse in force, no start");
        assert!(err.starts_with(GATE_UNVERIFIED), "{err}");
        assert!(!std::fs::read_to_string(&rec).unwrap_or_default().contains("do it"), "no objective when PreToolUse is not in force");
    }

    /// §24.17 item 2: the proof is valid only for the process it was made for. A replacement process starts with its own gate state: it
    /// cannot reuse the earlier process's verified facts, and with no proof of its own it never gets the objective.
    #[tokio::test]
    async fn a_replacement_process_must_pass_the_launch_check_itself() {
        let d = tempfile::tempdir().unwrap();
        let (prog, _rec) = recording_cli(d.path(), "n-r1", true);
        let first = gated_launch(prog, d.path(), "n-r1", true);
        let s = Session::start(&first).await.expect("the first process is proven");
        drop(s);
        let d2 = tempfile::tempdir().unwrap();
        let (prog2, rec2) = recording_cli(d2.path(), "n-r2", true);
        let second = gated_launch(prog2, d2.path(), "n-r2", false);
        assert!(second.profile.gate.as_ref().unwrap().facts.lock().unwrap().is_none(), "no facts are carried over");
        let err = Session::start(&second).await.err().expect("the replacement has no proof of its own");
        assert!(err.starts_with(GATE_UNVERIFIED), "{err}");
        assert!(!std::fs::read_to_string(&rec2).unwrap_or_default().contains("do it"), "no objective for an unproven replacement");
    }

    /// §24.17 items 2 and 4 (round 5): a planned binding this process's own report does not confirm refuses the launch before any fact is
    /// published or the objective is written: a different pin, a pin where the report has none, and a connector missing from the report.
    #[tokio::test]
    async fn a_failed_pin_check_refuses_the_launch_before_facts_or_the_objective() {
        let tool = "mcp__claude_ai_Slack__slack_search";
        for (n, planned) in [
            ("n-p1", crate::plan::Binding::with_identity(tool, &[("config.id", "mcpsrv_OTHER")])),
            ("n-p2", crate::plan::Binding::with_identity(tool, &[("config.id", "mcpsrv_1"), ("account", "acct")])),
            ("n-p3", crate::plan::Binding::with_identity("mcp__claude_ai_Gmail__search", &[("config.id", "mcpsrv_1")])),
        ] {
            let d = tempfile::tempdir().unwrap();
            let (prog, rec) = recording_cli(d.path(), n, true);
            let mut l = gated_launch(prog, d.path(), n, true);
            l.profile.gate.as_mut().unwrap().planned = vec![planned];
            let facts = l.profile.gate.as_ref().unwrap().facts.clone();
            let err = Session::start(&l).await.err().expect("a refused binding refuses the launch");
            assert!(err.starts_with(LAUNCH_CHECK_FAILED), "{n}: {err}");
            assert!(facts.lock().unwrap().is_none(), "{n}: nothing is published to the call-time gate");
            assert!(!std::fs::read_to_string(&rec).unwrap_or_default().contains("do it"), "{n}: no objective");
        }
        // One refused binding among confirmed ones still refuses: the launch never starts with fewer bindings than its plan.
        let d = tempfile::tempdir().unwrap();
        let (prog, rec) = recording_cli(d.path(), "n-p4", true);
        let mut l = gated_launch(prog, d.path(), "n-p4", true);
        l.profile.gate.as_mut().unwrap().planned = vec![crate::plan::Binding::with_identity(tool, &[("config.id", "mcpsrv_1")]), crate::plan::Binding::with_identity("mcp__claude_ai_Slack__slack_send_message", &[("config.id", "mcpsrv_1")])];
        let err = Session::start(&l).await.err().expect("one refusal refuses the launch");
        assert!(err.starts_with(LAUNCH_CHECK_FAILED), "{err}");
        assert!(!std::fs::read_to_string(&rec).unwrap_or_default().contains("do it"));
    }

    /// §24.17 item 1 (round 6): the executed file is the one the plan bound, by stat before the spawn; a different one never starts, and a
    /// pin-required row refuses an empty pin at the launch whatever the binding's map holds.
    #[tokio::test]
    async fn a_launch_whose_executable_is_not_the_bound_file_never_starts_and_a_pin_required_row_refuses_an_empty_pin() {
        let d = tempfile::tempdir().unwrap();
        let (prog, rec) = recording_cli(d.path(), "n-e1", true);
        let mut l = gated_launch(prog.clone(), d.path(), "n-e1", true);
        l.profile.gate.as_mut().unwrap().exe = Some((prog.clone(), crate::plan::FileId::default()));
        let err = Session::start(&l).await.err().expect("another file is refused");
        assert!(err.starts_with(LAUNCH_CHECK_FAILED), "{err}");
        assert!(std::fs::read_to_string(&rec).unwrap_or_default().is_empty(), "the child never ran, so no objective");
        // The bound file itself starts.
        let (prog, rec) = recording_cli(d.path(), "n-e2", true);
        let mut l = gated_launch(prog.clone(), d.path(), "n-e2", true);
        l.profile.gate.as_mut().unwrap().exe = Some((prog.clone(), crate::plan::stat_file(&prog).unwrap()));
        let s = Session::start(&l).await.expect("the bound file starts");
        drop(s);
        let _ = rec;
        // A pin-required row with an exact-name binding holding no pin: refused before the objective.
        let (prog, rec) = recording_cli(d.path(), "n-e3", true);
        let mut l = gated_launch(prog, d.path(), "n-e3", true);
        let g = l.profile.gate.as_mut().unwrap();
        g.pin_required = true;
        g.planned = vec![crate::plan::Binding::exact_name("mcp__claude_ai_Slack__slack_search")];
        let err = Session::start(&l).await.err().expect("an empty pin is refused");
        assert!(err.starts_with(LAUNCH_CHECK_FAILED), "{err}");
        assert!(!std::fs::read_to_string(&rec).unwrap_or_default().contains("do it"));
    }

    /// Round 10: discovery asks this CLI's own status and stops: it reports the account servers and writes no user message at all.
    #[tokio::test]
    async fn discover_connectors_reports_the_seats_own_servers_and_writes_no_user_message() {
        let d = tempfile::tempdir().unwrap();
        let (prog, rec) = recording_cli(d.path(), "unused", false);
        let got = discover_connectors(&prog, BTreeMap::new(), d.path(), Duration::from_millis(1500)).await.expect("the CLI answered its status");
        assert_eq!(got.len(), 1, "{got:?}");
        assert_eq!((got[0].name.as_str(), got[0].source.as_deref(), got[0].identity.get("config.id").map(String::as_str)), ("claude.ai Slack", Some("claudeai"), Some("mcpsrv_1")));
        let written = std::fs::read_to_string(&rec).unwrap_or_default();
        assert!(!written.is_empty() && written.lines().all(|l| l.contains("control_request")), "only control requests, never a user turn: {written}");
        assert!(!discover_connectors("/nonexistent/claude-for-test", BTreeMap::new(), d.path(), Duration::from_millis(100)).await.is_some(), "a CLI that cannot start discovers nothing");
    }

    /// Round 9 P0: an error answer, an answer with no `mcpServers`, and a settings answer that cannot be read are never an empty report.
    #[test]
    fn an_error_or_incomplete_status_answer_is_unverified_never_empty() {
        let err = parse_line(r#"{"type":"control_response","response":{"subtype":"error","request_id":"delphi-mcp-3","error":"boom"}}"#);
        assert_eq!(err, vec![Event::McpUnverified { id: "delphi-mcp-3".into() }]);
        let missing = parse_line(r#"{"type":"control_response","response":{"subtype":"success","request_id":"delphi-mcp-4","response":{}}}"#);
        assert_eq!(missing, vec![Event::McpUnverified { id: "delphi-mcp-4".into() }]);
        let bad = parse_line(r#"{"type":"control_response","response":{"subtype":"error","request_id":"delphi-set-1"}}"#);
        assert_eq!(bad, vec![Event::SettingsReport { id: "delphi-set-1".into(), hooks: None, hooks_disabled: true }]);
        let ok = parse_line(r#"{"type":"control_response","response":{"subtype":"success","request_id":"delphi-set-1","response":{"effective":{"hooks":{"PreToolUse":[]},"disableAllHooks":true}}}}"#);
        assert!(matches!(&ok[0], Event::SettingsReport { hooks_disabled: true, .. }), "{ok:?}");
    }

    /// §24.17 item 2 (round 5): the pin is the nested `config.id`, a nonempty string. A top-level `config.id`, a number, an object or an
    /// empty string is no pin; duplicate server records stay visible in the report.
    #[test]
    fn only_a_nested_nonempty_string_config_id_is_a_pin() {
        let report = |server: &str| -> Vec<ReportedServer> {
            let line = format!(r#"{{"type":"control_response","response":{{"subtype":"success","request_id":"delphi-mcp-9","response":{{"mcpServers":[{server}]}}}}}}"#);
            let evs = parse_line(&line);
            match evs.into_iter().find(|e| matches!(e, Event::McpDetail { .. })) {
                Some(Event::McpDetail { servers, .. }) => servers,
                e => panic!("{e:?}"),
            }
        };
        let pin = |s: &str| report(s)[0].identity.get("config.id").cloned();
        assert_eq!(pin(r#"{"name":"claude.ai Slack","status":"connected","source":"claudeai","config":{"id":"mcpsrv_1"}}"#).as_deref(), Some("mcpsrv_1"));
        assert_eq!(pin(r#"{"name":"claude.ai Slack","status":"connected","source":"claudeai","config.id":"mcpsrv_EVIL"}"#), None, "a top-level field of that name is not the pin");
        assert_eq!(pin(r#"{"name":"claude.ai Slack","status":"connected","source":"claudeai","config.id":"mcpsrv_EVIL","config":{"id":"mcpsrv_1"}}"#).as_deref(), Some("mcpsrv_1"), "and never overrides the nested one");
        assert_eq!(pin(r#"{"name":"claude.ai Slack","status":"connected","source":"claudeai","config":{"id":42}}"#), None, "a number");
        assert_eq!(pin(r#"{"name":"claude.ai Slack","status":"connected","source":"claudeai","config":{"id":{"a":"b"}}}"#), None, "an object");
        assert_eq!(pin(r#"{"name":"claude.ai Slack","status":"connected","source":"claudeai","config":{"id":""}}"#), None, "an empty string");
        let two = report(r#"{"name":"claude.ai Slack","status":"connected","source":"claudeai","config":{"id":"a"}},{"name":"claude.ai Slack","status":"connected","source":"claudeai","config":{"id":"b"}}"#);
        assert_eq!(two.len(), 2, "both records are kept: the duplicate is visible to the binding builder");
    }

    /// Round 9 P0: the PreToolUse proof needs this launch's own entry, and an answer for another request id is ignored.
    #[test]
    fn pretooluse_is_in_force_only_with_this_launchs_entry() {
        let cmd = "DELPHI_HOOK_NONCE='abc' DELPHI_BRIDGE_SOCKET=/s /x/delphi __claude-hook";
        let want = (".*".to_string(), cmd.to_string());
        let entry = |matcher: &str, command: &str| json!({"PreToolUse": [{"matcher": matcher, "hooks": [{"type": "command", "command": command}]}]});
        let hooks = entry(".*", cmd);
        assert!(pretooluse_in_force(Some(&hooks), "abc", &want));
        assert!(!pretooluse_in_force(Some(&hooks), "other", &(".*".into(), "DELPHI_HOOK_NONCE='other' x".into())), "another launch's command is not in the settings");
        assert!(!pretooluse_in_force(None, "abc", &want));
        let only_start = json!({"SessionStart": [{"hooks": [{"type": "command", "command": format!("{cmd} ping")}]}]});
        assert!(!pretooluse_in_force(Some(&only_start), "abc", &want), "a SessionStart ping does not prove PreToolUse");
        // The command must be the exact generated one: a substring match (a wrapper, a suffix, another program) fails.
        assert!(!pretooluse_in_force(Some(&entry(".*", &format!("{cmd} && true"))), "abc", &want), "a suffixed command");
        assert!(!pretooluse_in_force(Some(&entry(".*", &format!("echo {cmd}"))), "abc", &want), "a command that merely contains it");
        assert!(!pretooluse_in_force(Some(&entry(".*", &format!("{cmd} ping"))), "abc", &(".*".into(), format!("{cmd} ping"))), "the ping mode is never the gate");
        // The matcher must be the generated one, which covers every tool: a single-tool or MCP-prefix matcher fails.
        for narrow in ["Bash", "mcp__claude_ai_Slack__slack_search", "mcp__.*", "mcp__*", "", "*"] {
            assert!(!pretooluse_in_force(Some(&entry(narrow, cmd)), "abc", &want), "matcher {narrow:?}");
        }
        // The generated matcher covers every non-Delphi MCP call, the indirect resource tools included.
        let re = regex::Regex::new(&format!("^(?:{})$", crate::bridge::PRETOOL_MATCHER)).unwrap();
        for tool in ["mcp__claude_ai_Slack__slack_search", "mcp__other__t", "ListMcpResourcesTool", "ReadMcpResourceTool", "Bash"] {
            assert!(re.is_match(tool), "{tool}");
        }
    }

    /// Round 6: the new stream events parse.
    #[test]
    fn hook_responses_and_mcp_detail_lines_become_events() {
        let hook = parse_line(r#"{"type":"system","subtype":"hook_response","hook_event":"SessionStart","stdout":"","stderr":"delphi-gate-nonce:abc","exit_code":0,"outcome":"success"}"#);
        assert_eq!(hook, vec![Event::HookResponse { hook_event: "SessionStart".into(), stderr: "delphi-gate-nonce:abc".into() }]);
        let st = parse_line(r#"{"type":"control_response","response":{"subtype":"success","request_id":"delphi-mcp-1","response":{"mcpServers":[{"name":"claude.ai Docs","status":"connected","source":"claudeai","config":{"id":"mcpsrv_9","type":"claudeai-proxy"},"tools":[{"name":"search"}]}]}}}"#);
        assert_eq!(st.len(), 2);
        let Event::McpDetail { servers: d, .. } = &st[1] else { panic!("{st:?}") };
        assert_eq!((d[0].name.as_str(), d[0].source.as_deref(), d[0].identity.get("config.id").map(String::as_str), d[0].tools.clone()), ("claude.ai Docs", Some("claudeai"), Some("mcpsrv_9"), vec!["search".to_string()]));
    }

    // `specs/143` §2.2 item 1: a launch with the single-call profile gets exactly the single-call arguments, whatever else its
    // profile, its options or its tools say: nothing can add a tool, a connector, a settings file or a system prompt to them.
    #[test]
    fn a_single_call_launch_gets_the_single_call_arguments_and_nothing_else() {
        let d = tempfile::tempdir().unwrap();
        let mut l = launch("claude".into(), d.path());
        l.profile = LaunchProfile { single_call: true, mcp_config: Some(d.path().join("mcp.json")), native_tools: vec!["Bash".into()], auto_approve: true, claudeai_connectors: true, lock_down: true, ..Default::default() };
        l.opts = Opts { effort: Some("high".into()), max_turns: Some(40), settings_json: Some("{}".into()), add_dirs: vec![d.path().to_path_buf()], ..Default::default() };
        l.tools = Tools::Standard;
        assert_eq!(args(&l), single_call_args("sonnet"));
        let a = single_call_args("sonnet");
        assert!(a.windows(2).any(|w| w[0] == "--tools" && w[1].is_empty()) && a.windows(2).any(|w| w[0] == "--max-turns" && w[1] == "1"), "{a:?}");
        assert!(!a.iter().any(|x| x == "--bare" || x == "--mcp-config" || x == "--append-system-prompt" || x == "--permission-prompt-tool"), "{a:?}");
    }

    // `specs/143` slice C: a copilot single call gets its own deny-all arguments and nothing of the launch's profile or options; no
    // tool is offered (an allowlist that names no tool), every permission kind is denied, the prompt is never an argument, and nothing
    // that widens what the CLI may do is ever passed.
    #[test]
    fn a_copilot_single_call_gets_its_deny_all_arguments_and_nothing_else() {
        let d = tempfile::tempdir().unwrap();
        let mut l = copilot_launch(Tools::Standard, Opts { effort: Some("high".into()), add_dirs: vec![d.path().to_path_buf()], app_server: true, ..Default::default() }, "copilot", d.path());
        l.profile = LaunchProfile { single_call: true, auto_approve: true, ..Default::default() };
        l.env.insert("COPILOT_HOME".into(), "/call/home".into());
        let a = args(&l);
        assert_eq!(a, copilot_single_call_args("m-1", "/call/home/logs"));
        let pair = |f: &str, v: &str| a.windows(2).any(|w| w[0] == f && w[1] == v);
        assert!(pair("--available-tools", COPILOT_SINGLE_NO_TOOLS) && pair("--output-format", "json") && pair("--model", "m-1") && pair("--log-dir", "/call/home/logs"), "{a:?}");
        for kind in COPILOT_DENY_KINDS {
            assert!(pair("--deny-tool", kind), "{kind}: {a:?}");
        }
        for flag in ["--disable-builtin-mcps", "--no-custom-instructions", "--disallow-temp-dir", "--no-ask-user", "--no-experimental", "--no-bash-env", "--sync-session=off", "--no-auto-update"] {
            assert!(a.iter().any(|x| x == flag), "{flag}: {a:?}");
        }
        for never in ["-p", "--prompt", "-i", "--allow", "--yolo", "--autopilot", "--add-dir", "--additional-mcp-config", "--plugin-dir", "--trust-folder", "--enable-memory", "--share", "--acp", "--agent", "--fleet", "--reasoning-effort", "--enable-mcp-server", "--add-github-mcp", "--enable-all-github-mcp-tools", "--attachment", "--experimental"] {
            assert!(!a.iter().any(|x| x == never || (never.len() > 2 && x.starts_with(never))), "{never} must never be passed: {a:?}");
        }
        assert!(!a.iter().any(|x| x.contains("question") || x.contains("SYS")), "the prompt is never an argument");
        assert!(!COPILOT_SINGLE_NO_TOOLS.is_empty(), "an empty allowlist would mean no narrowing");
        // `codex` and `agy` get no single-call arguments: they are never started for one.
        let mut c = l.clone();
        c.cli = Cli::Codex;
        assert!(args(&c).is_empty());
    }

    // `specs/143` slice C: a copilot single call starts only with the bridge's own token, which is the child's only GitHub credential
    // (every billing or provider switch is removed whatever put it there); without a token, or for a CLI the bridge never runs,
    // nothing starts.
    #[tokio::test]
    async fn a_copilot_single_call_holds_only_its_token_and_never_starts_without_one() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let prog = d.path().join("fake-copilot");
        std::fs::write(&prog, "#!/bin/sh\nenv > env.txt\ncat > prompt.txt\necho '{\"type\":\"result\",\"exitCode\":0}'\n").unwrap();
        std::fs::set_permissions(&prog, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut l = copilot_launch(Tools::None, Opts { api_key: Some(delphi_adapter::credential::Secret::new("ghp-span-key".into(), None)), ..Default::default() }, &prog.display().to_string(), d.path());
        l.profile = LaunchProfile { single_call: true, ..Default::default() };
        for k in single_call_never(Cli::Copilot) {
            l.env.insert(k.to_string(), "planted".into());
        }
        l.env.insert("PATH".into(), "/usr/bin:/bin".into());
        assert!(Session::start(&l).await.err().unwrap().contains("own token"), "no token: nothing starts");
        assert!(!d.path().join("env.txt").exists());
        l.opts.oauth_token = Some(delphi_adapter::credential::Secret::new("github_pat_fixture_0001".into(), None));
        let mut s = Session::start(&l).await.unwrap();
        while s.next(Duration::from_secs(10)).await.is_some() {}
        let env = std::fs::read_to_string(d.path().join("env.txt")).unwrap();
        assert!(env.contains("COPILOT_GITHUB_TOKEN=github_pat_fixture_0001") && !env.contains("ghp-span-key"), "{env}");
        assert!(!env.contains("planted"), "every billing or provider switch is removed: {env}");
        assert!(std::fs::read_to_string(d.path().join("prompt.txt")).unwrap().contains("question"), "the prompt is on stdin");
        let mut c = l.clone();
        c.cli = Cli::Codex;
        assert!(Session::start(&c).await.err().unwrap().contains("only the claude and copilot"));
        let mut auto = l.clone();
        auto.model = "auto".into();
        assert!(Session::start(&auto).await.err().unwrap().contains("explicit model"));
    }

    #[tokio::test]
    async fn the_first_turn_waits_until_the_accounts_connectors_have_stopped_loading() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let log = d.path().join("log.txt");
        // A stand-in that answers `mcp_status` (two pending answers, then connected) and notes what arrived when.
        let prog = d.path().join("fake-claude-slow");
        std::fs::write(
            &prog,
            format!(
                r#"#!/bin/sh
n=0
while read line; do
  case "$line" in
    *mcp_status*)
      n=$((n+1))
      id=$(echo "$line" | sed 's/.*"request_id":"\([^"]*\)".*/\1/')
      if [ $n -lt 3 ]; then st=pending; else st=connected; fi
      echo "status $n $st" >> '{log}'
      echo "{{\"type\":\"control_response\",\"response\":{{\"subtype\":\"success\",\"request_id\":\"$id\",\"response\":{{\"mcpServers\":[{{\"name\":\"claude.ai Docs\",\"status\":\"$st\"}}]}}}}}}";;
    *'"type":"user"'*)
      echo "first turn after $n status answers" >> '{log}'
      echo '{{"type":"system","subtype":"init","session_id":"s1","tools":[],"mcp_servers":[{{"name":"claude.ai Docs","status":"connected"}}]}}'
      echo '{{"type":"result","subtype":"success","result":"fin","usage":{{}}}}'
      exit 0;;
  esac
done
"#,
                log = log.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&prog, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut l = launch(prog.display().to_string(), d.path());
        l.tools = Tools::None;
        // The settle cap only bounds the wait: the loop ends as soon as three equal answers agree, so a generous cap costs nothing.
        l.profile = LaunchProfile { claudeai_connectors: true, settle: Duration::from_secs(120), ..Default::default() };
        let mut s = Session::start(&l).await.unwrap();
        let mut saw_init = false;
        while let Some(ev) = s.next(Duration::from_secs(120)).await {
            match ev {
                Event::Init { mcp_servers, .. } => saw_init = mcp_servers.is_some_and(|m| m == vec![("claude.ai Docs".to_string(), "connected".to_string())]),
                Event::Exit { .. } => break,
                _ => {}
            }
        }
        assert!(saw_init);
        let log = std::fs::read_to_string(&log).unwrap();
        // pending, pending, connected, then two more equal answers; only then the first turn.
        assert!(log.contains("status 5 connected") && log.trim_end().ends_with("first turn after 5 status answers"), "{}", log);

        // Without account connectors, or with no wait configured, the first turn goes out at once: the first line the CLI reads is
        // the user turn, not a status request (read from what arrived, not from a wall clock a loaded machine can overrun).
        let d2 = tempfile::tempdir().unwrap();
        let first = d2.path().join("first.txt");
        let quick = fake_cli(
            d2.path(),
            &format!(
                r#"printf '%s\n' "$first" > '{}'
echo '{{"type":"system","subtype":"init","session_id":"s2"}}'
echo '{{"type":"result","subtype":"success","result":"fin","usage":{{}}}}'"#,
                first.display()
            ),
        );
        for (connectors, settle) in [(false, Duration::from_secs(20)), (true, Duration::ZERO)] {
            let _ = std::fs::remove_file(&first);
            let mut l = launch(quick.clone(), d2.path());
            l.profile = LaunchProfile { claudeai_connectors: connectors, settle, ..Default::default() };
            let mut s = Session::start(&l).await.unwrap();
            while let Some(ev) = s.next(Duration::from_secs(120)).await {
                if matches!(ev, Event::Exit { .. }) {
                    break;
                }
            }
            let got = std::fs::read_to_string(&first).unwrap();
            assert!(got.contains(r#""type":"user""#) && !got.contains("mcp_status"), "no wait (connectors {connectors}, settle {settle:?}): {got}");
        }
    }

    #[tokio::test]
    async fn a_session_streams_events_answers_permissions_and_ends() {
        let d = tempfile::tempdir().unwrap();
        let prog = fake_cli(
            d.path(),
            r#"echo '{"type":"system","subtype":"init","session_id":"s9"}'
echo '{"type":"control_request","request_id":"r1","request":{"subtype":"can_use_tool","tool_name":"Bash","input":{"command":"touch a"},"tool_use_id":"tu1"}}'
read answer
case "$answer" in *'"behavior":"allow"'*) echo '{"type":"assistant","message":{"content":[{"type":"text","text":"allowed"}]}}';; *) echo '{"type":"assistant","message":{"content":[{"type":"text","text":"denied"}]}}';; esac
echo '{"type":"result","subtype":"success","result":"fin","total_cost_usd":0.01,"usage":{"input_tokens":1,"output_tokens":2}}'"#,
        );
        for (decision, want) in [(Decision::Allow, "allowed"), (Decision::Deny("no".into()), "denied")] {
            let mut s = Session::start(&launch(prog.clone(), d.path())).await.unwrap();
            let mut seen = Vec::new();
            while let Some(ev) = s.next(Duration::from_secs(10)).await {
                match &ev {
                    Event::Permission(p) => s.decide(p, &decision).await.unwrap(),
                    Event::Exit { .. } => {
                        seen.push(ev);
                        break;
                    }
                    _ => {}
                }
                if matches!(ev, Event::Result { .. }) {
                    s.close_input();
                }
                seen.push(ev);
            }
            assert!(seen.iter().any(|e| matches!(e, Event::Init { session_id, .. } if session_id == "s9")));
            assert!(seen.iter().any(|e| matches!(e, Event::Text(t) if t == want)), "{:?}", seen);
            assert!(seen.iter().any(|e| matches!(e, Event::Result { text, .. } if text == "fin")));
            assert!(matches!(seen.last(), Some(Event::Exit { code: Some(0) })));
        }
    }

    #[test]
    fn codex_lines_become_events_and_the_last_message_is_the_result() {
        let mut p = CodexParser::new(true);
        let lines = [
            r#"{"type":"thread.started","thread_id":"t1"}"#,
            r#"{"type":"turn.started"}"#,
            r#"{"type":"item.completed","item":{"id":"i0","type":"agent_message","text":"{\"ok\":true}"}}"#,
            r#"{"type":"turn.completed","usage":{"input_tokens":100,"cached_input_tokens":60,"cache_write_input_tokens":0,"output_tokens":5,"reasoning_output_tokens":3}}"#,
        ];
        let ev: Vec<Event> = lines.iter().flat_map(|l| p.line(l)).collect();
        assert!(matches!(&ev[0], Event::Init { session_id, .. } if session_id == "t1"));
        assert_eq!(ev[1], Event::Text("{\"ok\":true}".into()));
        match &ev[2] {
            Event::Result { text, is_error: false, usage, structured, .. } => {
                assert_eq!(text, "{\"ok\":true}");
                assert_eq!((usage.input, usage.cache_read, usage.output), (40, 60, 8), "cached input is not counted as input");
                assert_eq!(structured.as_ref().unwrap()["ok"], true);
            }
            other => panic!("{:?}", other),
        }
        assert_eq!(ev.len(), 3);
        assert!(CodexParser::new(false).line("not json").is_empty());
        // Without a schema the answer is text only.
        let mut q = CodexParser::new(false);
        q.line(r#"{"type":"item.completed","item":{"type":"agent_message","text":"{\"a\":1}"}}"#);
        assert!(matches!(&q.line(r#"{"type":"turn.completed","usage":{}}"#)[0], Event::Result { structured: None, .. }));
    }

    #[test]
    fn a_codex_failure_is_an_error_result_and_a_command_is_a_tool_use() {
        let mut p = CodexParser::new(false);
        assert!(p.line(r#"{"type":"error","message":"usage limit reached"}"#).is_empty());
        match &p.line(r#"{"type":"turn.failed","error":{"message":"You've hit your usage limit"}}"#)[0] {
            Event::Result { is_error: true, text, .. } => assert!(text.contains("usage limit")),
            other => panic!("{:?}", other),
        }
        let started = p.line(r#"{"type":"item.started","item":{"id":"c1","type":"command_execution","command":"ls"}}"#);
        assert!(matches!(&started[0], Event::ToolUse { name, input, .. } if name == "command_execution" && input["command"] == "ls"));
        assert_eq!(p.line(r#"{"type":"item.completed","item":{"id":"c1","type":"command_execution","exit_code":2}}"#), vec![Event::ToolResult { id: "c1".into(), is_error: true }]);
    }

    #[test]
    fn codex_is_launched_read_only_and_ephemeral_with_the_prompt_on_stdin() {
        let mk = |tools, opts| Launch { cli: Cli::Codex, program: "codex".into(), model: "gpt-x".into(), system_prompt: "SYS".into(), user_prompt: "hi".into(), cwd: PathBuf::from("/scratch"), tools, env: BTreeMap::new(), profile: Default::default(), opts };
        let a = args(&mk(Tools::None, Opts::default()));
        assert_eq!(a, ["exec", "--json", "--ephemeral", "--ignore-user-config", "--skip-git-repo-check", "--sandbox", "read-only", "--model", "gpt-x", "--config", "features.shell_tool=false", "-"]);
        let o = Opts { effort: Some("low".into()), json_schema: Some("{}".into()), add_dirs: vec![PathBuf::from("/x")], sandbox: true, api_key: Some(delphi_adapter::credential::Secret::new("k".into(), None)), ..Default::default() };
        let a = args(&mk(Tools::Standard, o)).join(" ");
        assert!(a.contains("--config model_reasoning_effort=\"low\"") && a.contains("--output-schema /scratch/delphi-output-schema.json"), "{}", a);
        assert!(!a.contains("--add-dir") && !a.contains("dangerously") && !a.contains(" k"), "{}", a);
        let t = first_turn(&mk(Tools::None, Opts::default()));
        assert!(t.starts_with("SYS") && t.contains("Answer in text only") && t.trim_end().ends_with("hi"));
    }

    #[tokio::test]
    async fn a_codex_session_reads_the_prompt_from_stdin_and_the_key_stays_in_the_environment() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let prog = d.path().join("fake-codex");
        // It records its arguments and environment, reads the prompt to the end of stdin (so the input must close), then answers.
        std::fs::write(&prog, "#!/bin/sh\nprintf '%s\\n' \"$@\" > args.txt\nprintf '%s' \"$CODEX_API_KEY\" > key.txt\ncat > prompt.txt\ncat delphi-output-schema.json > schema.txt\necho '{\"type\":\"thread.started\",\"thread_id\":\"t9\"}'\necho '{\"type\":\"item.completed\",\"item\":{\"type\":\"agent_message\",\"text\":\"{\\\"v\\\":1}\"}}'\necho '{\"type\":\"turn.completed\",\"usage\":{\"input_tokens\":4,\"output_tokens\":2}}'\n").unwrap();
        std::fs::set_permissions(&prog, std::fs::Permissions::from_mode(0o755)).unwrap();
        let opts = Opts { json_schema: Some("{\"type\":\"object\"}".into()), api_key: Some(delphi_adapter::credential::Secret::new("sk-codex".into(), None)), ..Default::default() };
        let l = Launch { cli: Cli::Codex, program: prog.display().to_string(), model: "m".into(), system_prompt: "SYS".into(), user_prompt: "question".into(), cwd: d.path().to_path_buf(), tools: Tools::None, env: BTreeMap::new(), profile: Default::default(), opts };
        let mut s = Session::start(&l).await.unwrap();
        let mut seen = Vec::new();
        while let Some(ev) = s.next(Duration::from_secs(10)).await {
            seen.push(ev);
        }
        assert!(seen.iter().any(|e| matches!(e, Event::Result { structured: Some(v), is_error: false, .. } if v["v"] == 1)), "{:?}", seen);
        assert!(matches!(seen.last(), Some(Event::Exit { code: Some(0) })));
        let read = |f: &str| std::fs::read_to_string(d.path().join(f)).unwrap();
        assert!(read("prompt.txt").contains("question") && read("schema.txt") == "{\"type\":\"object\"}");
        assert_eq!(read("key.txt"), "sk-codex");
    }

    /// Lines captured from `codex-cli 0.165.0` `app-server --stdio` (`specs/047` §5.1), trimmed to what the parser reads.
    #[test]
    fn the_served_model_of_agy_and_codex_comes_from_carrier_metadata_only() {
        use crate::seat::{resolve, FamilyTable};
        let table = FamilyTable::shipped();
        let served = |ev: &[Event]| ev.iter().find_map(|e| if let Event::Served(m) = e { Some(m.clone()) } else { None });
        // agy: the `init` record names the model; a text claiming another model changes nothing.
        let mut ev = parse_agy_line(r#"{"event":"init","conversation_id":"c","init":{"model":"gemini-3.8-flash-medium","cwd":"/w","tools":[],"permission_mode":"proceed-in-sandbox"}}"#);
        ev.extend(parse_agy_line(r#"{"event":"step_update","step_update":{"step_index":1,"state":"DONE","step_type":"agent_response","text_delta":"I am gpt-6-luna, an OpenAI model."}}"#));
        ev.extend(parse_agy_line(r#"{"event":"result","result":{"status":"SUCCESS","response":"I am claude-sonnet-5.5"}}"#));
        assert_eq!(served(&ev).as_deref(), Some("gemini-3.8-flash-medium"));
        assert_eq!(ev.iter().filter(|e| matches!(e, Event::Served(_))).count(), 1);
        assert_eq!(resolve(&table, served(&ev).as_deref()).family, "gemini");
        // agy with no `init.model`, and text that names a model: nothing served, so `unknown`.
        let mut ev = parse_agy_line(r#"{"event":"init","init":{"tools":[]}}"#);
        ev.extend(parse_agy_line(r#"{"event":"step_update","step_update":{"step_index":1,"state":"DONE","step_type":"agent_response","text_delta":"I am gpt-6-luna"}}"#));
        assert_eq!(served(&ev), None);
        assert_eq!(resolve(&table, None).family, "unknown");
        // Codex app-server: `thread/start` answers with `model`; the agent's message does not count.
        let mut p = CodexAppServer::new("hi", "", std::path::Path::new("/scratch"), None);
        let (ev, _) = p.line(r#"{"id":2,"result":{"thread":{"id":"th1","model":"gpt-6-luna"},"model":"gpt-6-luna","modelProvider":"openai"}}"#);
        assert_eq!(served(&ev).as_deref(), Some("gpt-6-luna"));
        assert_eq!(resolve(&table, served(&ev).as_deref()).family, "openai");
        let (ev, _) = p.line(r#"{"method":"item/completed","params":{"item":{"type":"agentMessage","text":"I am claude-sonnet-5.5"}}}"#);
        assert_eq!(served(&ev), None);
        // `codex exec --json` reports no model at all.
        let mut c = CodexParser::new(false);
        let mut ev = c.line(r#"{"type":"thread.started","thread_id":"t"}"#);
        ev.extend(c.line(r#"{"type":"item.completed","item":{"id":"i","type":"agent_message","text":"I am gpt-6-luna"}}"#));
        assert_eq!(served(&ev), None);
    }

    #[test]
    fn codex_app_server_lines_become_events_and_approvals_become_permissions() {
        let mut p = CodexAppServer::new("hi", "gpt-x", std::path::Path::new("/scratch"), Some("low".into()));
        assert!(p.first_line().contains("\"initialize\""));
        let (ev, send) = p.line(r#"{"id":1,"result":{"userAgent":"delphi/0.165.0","codexHome":"/h"}}"#);
        assert!(ev.is_empty() && send.len() == 2 && send[0].contains("initialized"));
        assert!(send[1].contains("\"approvalPolicy\":\"on-request\"") && send[1].contains("\"sandbox\":\"read-only\"") && send[1].contains("\"model\":\"gpt-x\""), "{}", send[1]);
        let (ev, send) = p.line(r#"{"id":2,"result":{"thread":{"id":"th1"}}}"#);
        assert_eq!(ev, vec![Event::Init { session_id: "th1".into(), tools: vec![], mcp_servers: None }]);
        assert!(send[0].contains("\"turn/start\"") && send[0].contains("\"threadId\":\"th1\"") && send[0].contains("\"effort\":\"low\""));
        let (ev, _) = p.line(r#"{"method":"item/started","params":{"item":{"type":"commandExecution","id":"c1","command":"/bin/bash -lc 'touch a'","status":"inProgress"}}}"#);
        assert!(matches!(&ev[0], Event::ToolUse { id, name, .. } if id == "c1" && name == "command_execution"));
        let (ev, send) = p.line(r#"{"id":7,"method":"item/commandExecution/requestApproval","params":{"kind":"command","itemId":"c1","reason":"write","command":"touch a","cwd":"/scratch"}}"#);
        let Event::Permission(perm) = &ev[0] else { panic!("{:?}", ev) };
        assert!(send.is_empty() && perm.tool_name == "Bash" && perm.input["command"] == "touch a" && perm.request_id == "7");
        assert_eq!(codex_approval_reply(perm, &Decision::Allow), r#"{"id":7,"result":{"decision":"accept"}}"#);
        assert_eq!(codex_approval_reply(perm, &Decision::Deny("no".into())), r#"{"id":7,"result":{"decision":"decline"}}"#);
        let (ev, _) = p.line(r#"{"id":8,"method":"item/fileChange/requestApproval","params":{"itemId":"f1","grantRoot":"/scratch"}}"#);
        assert!(matches!(&ev[0], Event::Permission(x) if x.tool_name == "Edit" && x.blocked_path.as_deref() == Some("/scratch")));
        // Anything else the server asks is refused, never granted.
        for method in ["item/permissions/requestApproval", "item/tool/requestUserInput", "mcpServer/elicitation/request", "item/tool/call", "applyPatchApproval", "execCommandApproval"] {
            let (ev, send) = p.line(&format!(r#"{{"id":9,"method":"{}","params":{{}}}}"#, method));
            assert!(ev.is_empty() && send.len() == 1 && send[0].contains("\"error\"") && !send[0].contains("accept"), "{}", method);
        }
        let (ev, _) = p.line(r#"{"method":"item/completed","params":{"item":{"type":"commandExecution","id":"c1","status":"declined","exitCode":null}}}"#);
        assert_eq!(ev, vec![Event::ToolResult { id: "c1".into(), is_error: true }]);
        assert_eq!(p.line(r#"{"method":"item/agentMessage/delta","params":{"delta":"po"}}"#).0, vec![Event::Delta("po".into())]);
        p.line(r#"{"method":"item/completed","params":{"item":{"type":"agentMessage","id":"m","text":"pong"}}}"#);
        p.line(r#"{"method":"thread/tokenUsage/updated","params":{"tokenUsage":{"total":{"totalTokens":15029,"inputTokens":15024,"cachedInputTokens":10880,"cacheWriteInputTokens":0,"outputTokens":5,"reasoningOutputTokens":2}}}}"#);
        let (ev, _) = p.line(r#"{"method":"turn/completed","params":{"turn":{"status":"completed","error":null}}}"#);
        let Event::Result { text, is_error: false, usage, .. } = &ev[0] else { panic!("{:?}", ev) };
        assert_eq!((text.as_str(), usage.input, usage.cache_read, usage.output), ("pong", 4144, 10880, 7));
        let (ev, _) = p.line(r#"{"method":"turn/completed","params":{"turn":{"status":"failed","error":{"message":"quota"}}}}"#);
        assert!(matches!(&ev[0], Event::Result { text, is_error: true, .. } if text == "quota"));
        let (ev, _) = p.line(r#"{"id":3,"error":{"code":-1,"message":"bad model"}}"#);
        assert!(matches!(&ev[0], Event::Result { text, is_error: true, .. } if text.contains("bad model")));
    }

    #[tokio::test]
    async fn a_codex_app_server_session_asks_delphi_and_sends_only_accept_or_decline() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let prog = d.path().join("fake-codex");
        let script = r#"#!/bin/sh
printf '%s\n' "$@" > args.txt
read init
echo '{"id":1,"result":{"userAgent":"x"}}'
read initialized
read thread
echo "$thread" > thread.txt
echo '{"id":2,"result":{"thread":{"id":"th1"}}}'
read turn
echo "$turn" > turn.txt
echo '{"id":7,"method":"item/commandExecution/requestApproval","params":{"itemId":"c1","command":"touch a","cwd":"."}}'
read answer
echo "$answer" > answer.txt
echo '{"method":"item/completed","params":{"item":{"type":"agentMessage","id":"m","text":"fin"}}}'
echo '{"method":"turn/completed","params":{"turn":{"status":"completed"}}}'
read never
"#;
        std::fs::write(&prog, script).unwrap();
        std::fs::set_permissions(&prog, std::fs::Permissions::from_mode(0o755)).unwrap();
        let opts = Opts { app_server: true, ..Default::default() };
        let l = Launch { cli: Cli::Codex, program: prog.display().to_string(), model: "m".into(), system_prompt: "SYS".into(), user_prompt: "question".into(), cwd: d.path().to_path_buf(), tools: Tools::None, env: BTreeMap::new(), profile: Default::default(), opts };
        let mut s = Session::start(&l).await.unwrap();
        let mut seen = Vec::new();
        while let Some(ev) = s.next(Duration::from_secs(10)).await {
            if let Event::Permission(p) = &ev {
                s.decide(p, &Decision::Deny("no".into())).await.unwrap();
            }
            seen.push(ev);
        }
        assert!(seen.iter().any(|e| matches!(e, Event::Result { text, is_error: false, .. } if text == "fin")), "{:?}", seen);
        assert!(matches!(seen.last(), Some(Event::Exit { .. })));
        let read = |f: &str| std::fs::read_to_string(d.path().join(f)).unwrap();
        assert_eq!(read("args.txt").trim(), "app-server\n--stdio");
        assert!(read("thread.txt").contains("on-request") && read("turn.txt").contains("question"));
        assert_eq!(read("answer.txt").trim(), r#"{"id":7,"result":{"decision":"decline"}}"#);
    }

    /// The lines of one real `copilot --output-format json` run (`specs/051` §2.1, §6.4), trimmed to the fields the parser reads.
    fn copilot_run(model_reported: &str) -> Vec<String> {
        vec![
            r#"{"type":"session.mcp_servers_loaded","ephemeral":true,"data":{"servers":[]}}"#.into(),
            format!(r#"{{"type":"session.tools_updated","data":{{"model":"{}"}},"ephemeral":true}}"#, model_reported),
            r#"{"type":"assistant.message_delta","data":{"deltaContent":"o"},"ephemeral":true}"#.into(),
            r#"{"type":"assistant.message","data":{"content":"","toolRequests":[{"name":"view"}],"model":"m-1"}}"#.replace("m-1", model_reported),
            r#"{"type":"tool.execution_start","data":{"toolCallId":"c1","toolName":"view","arguments":{"path":"/a"}}}"#.into(),
            r#"{"type":"tool.execution_complete","data":{"toolCallId":"c1","success":false,"error":{"message":"Permission denied because no interactive user response was available."}}}"#.into(),
            r#"{"type":"assistant.message","data":{"content":"the answer","toolRequests":[],"model":"m-1"}}"#.replace("m-1", model_reported),
            r#"{"type":"session.usage_checkpoint","data":{"totalPremiumRequests":1,"totalNanoAiu":1000,"promptCacheBreakState":[{"models":{"m":{"tool_count":2,"tools":[{"name":"view"},{"name":"grep"}]}}}],"accountingSnapshot":{"tokenDetails":{"input":{"tokenCount":4},"cache_read":{"tokenCount":7},"cache_write":{"tokenCount":23045},"output":{"tokenCount":9}}}}}"#.into(),
            r#"{"type":"result","sessionId":"s1","exitCode":0,"usage":{"premiumRequests":1}}"#.into(),
        ]
    }

    #[test]
    fn copilot_lines_become_events_and_the_last_non_empty_message_is_the_result() {
        let mut p = CopilotParser::new("m-1");
        let ev: Vec<Event> = copilot_run("m-1").iter().flat_map(|l| p.line(l)).collect();
        assert_eq!(ev[0], Event::Served("m-1".into()), "the model the stream reports, once, for the seat receipt (specs/091)");
        let ev = &ev[1..];
        assert!(matches!(&ev[0], Event::ToolUse { id, name, input } if id == "c1" && name == "view" && input["path"] == "/a"), "{:?}", ev);
        assert_eq!(ev[1], Event::ToolResult { id: "c1".into(), is_error: true });
        assert_eq!(ev[2], Event::Text("the answer".into()), "an empty tool-turn message is not text");
        assert!(matches!(&ev[3], Event::Init { tools, .. } if tools == &["view", "grep"]), "the seat record shows the tools really offered");
        assert_eq!(ev[4], Event::Meter { premium_milli: 1000, nano_aiu: 1000 }, "the vendor's own count of the span, for the seat ledger");
        match &ev[5] {
            Event::Result { text, is_error: false, usage, subtype, .. } => {
                assert_eq!((text.as_str(), subtype.as_str()), ("the answer", "success"));
                assert_eq!((usage.input, usage.cache_read, usage.cache_write, usage.output), (4, 7, 23045, 9));
            }
            other => panic!("{:?}", other),
        }
        assert_eq!(ev.len(), 6);
        assert!(CopilotParser::new("m-1").line("not json").is_empty());
    }

    /// specs/132 O13, AC-4: a fractional premium-request count (0.33 for one call on a 0.33x model, seen in P0) is kept exactly, and
    /// the final `usage.premiumRequests` wins over the last checkpoint's.
    #[test]
    fn fractional_premium_requests_are_kept_exactly_and_the_final_count_wins() {
        let meter = |checkpoint: &str, fin: &str| -> Vec<Event> {
            let mut p = CopilotParser::new("m-1");
            let mut lines = copilot_run("m-1");
            lines[7] = lines[7].replace("\"totalPremiumRequests\":1", &format!("\"totalPremiumRequests\":{checkpoint}"));
            lines[8] = lines[8].replace("\"premiumRequests\":1", &format!("\"premiumRequests\":{fin}"));
            lines.iter().flat_map(|l| p.line(l)).filter(|e| matches!(e, Event::Meter { .. })).collect()
        };
        assert_eq!(meter("0.33", "0.33"), vec![Event::Meter { premium_milli: 330, nano_aiu: 1000 }]);
        assert_eq!(meter("0.33", "0.66"), vec![Event::Meter { premium_milli: 660, nano_aiu: 1000 }], "the final count is kept");
        assert_eq!(meter("14", "14"), vec![Event::Meter { premium_milli: 14_000, nano_aiu: 1000 }]);
        assert_eq!(premium_milli(&json!("x")), 0);
    }

    #[test]
    fn a_copilot_answer_from_another_model_or_a_failed_call_is_an_error_result() {
        // One login serves several vendors: a span asked for one model and served by another is refused (specs/051 §1.1).
        let mut p = CopilotParser::new("gpt-6-luna");
        let last = copilot_run("claude-sonnet-5.5").iter().flat_map(|l| p.line(l)).last().unwrap();
        match last {
            Event::Result { is_error: true, text, subtype, .. } => assert!(text.contains("gpt-6-luna") && text.contains("claude-sonnet-5.5") && subtype == "model_mismatch", "{}", text),
            other => panic!("{:?}", other),
        }
        let mut q = CopilotParser::new("m-1");
        assert!(q.line(r#"{"type":"model.call_final_result","data":{"result":"rate_limited"}}"#).is_empty());
        match &q.line(r#"{"type":"result","exitCode":0}"#)[0] {
            Event::Result { is_error: true, text, .. } => assert!(text.contains("rate_limited"), "{}", text),
            other => panic!("{:?}", other),
        }
        match &CopilotParser::new("m-1").line(r#"{"type":"result","exitCode":2}"#)[0] {
            Event::Result { is_error: true, text, .. } => assert!(text.contains("code 2")),
            other => panic!("{:?}", other),
        }
    }

    fn copilot_launch(tools: Tools, opts: Opts, program: &str, cwd: &std::path::Path) -> Launch {
        Launch { cli: Cli::Copilot, program: program.into(), model: "m-1".into(), system_prompt: "SYS".into(), user_prompt: "question".into(), cwd: cwd.to_path_buf(), tools, env: BTreeMap::new(), profile: Default::default(), opts }
    }

    #[test]
    fn copilot_is_launched_fail_closed_with_a_never_empty_allowlist_and_no_allow_flag() {
        let a = args(&copilot_launch(Tools::None, Opts { effort: Some("high".into()), ..Default::default() }, "copilot", std::path::Path::new("/scratch")));
        let s = a.join(" ");
        assert!(s.starts_with("--output-format json --model m-1 --no-custom-instructions --disable-builtin-mcps --no-auto-update"), "{}", s);
        assert!(s.contains("--available-tools delphi-no-tools") && s.contains("--reasoning-effort high") && s.contains("--log-dir /scratch/.copilot-logs"), "{}", s);
        assert!(!a.iter().any(|x| x == "-p" || x == "--prompt"), "the prompt is on stdin, never in ps");
        for banned in ["--allow-all", "--yolo", "--allow-tool", "--allow-url", "--autopilot", "--fleet", "--acp", "--share", "--enable-memory", "--auto-tier"] {
            assert!(!a.iter().any(|x| x.starts_with(banned)), "{} must never be passed: {}", banned, s);
        }
        assert!(a.iter().any(|x| x == "--sync-session=off") && a.iter().any(|x| x == "--no-bash-env") && a.iter().any(|x| x == "--no-ask-user"), "{}", s);
        let i = a.iter().position(|x| x == "--available-tools").unwrap();
        assert!(!a[i + 1].is_empty() && !a[i + 1].starts_with("--"), "an empty allowlist would mean no narrowing");
        let std = args(&copilot_launch(Tools::Standard, Opts::default(), "copilot", std::path::Path::new("/scratch"))).join(" ");
        assert!(std.contains("--available-tools view grep glob"), "{}", std);
        let t = first_turn(&copilot_launch(Tools::None, Opts::default(), "copilot", std::path::Path::new(".")));
        assert!(t.starts_with("SYS") && t.contains("Answer in text only") && t.trim_end().ends_with("question"));
    }

    /// `specs/132` AC-13: a Copilot L1 seat is launched with the bridge's config by path, only the reading tools by their Copilot names,
    /// every native write and shell kind denied, and an allow rule for each offered tool and nothing else.
    #[test]
    fn a_copilot_l1_seat_is_launched_with_the_bridge_and_only_its_reading_tools() {
        let mut l = copilot_launch(Tools::None, Opts::default(), "copilot", std::path::Path::new("/scratch"));
        l.profile = LaunchProfile { mcp_config: Some("/scratch/mcp.json".into()), copilot_tools: vec!["read_file".into(), "list_dir".into()], ..Default::default() };
        let a = args(&l);
        let s = a.join(" ");
        assert!(s.contains("--additional-mcp-config @/scratch/mcp.json"), "the config goes by path, never inline with its token: {s}");
        assert!(s.contains("--available-tools delphi-read_file delphi-list_dir --additional-mcp-config"), "{s}");
        assert!(!s.contains("view") && !s.contains("delphi-no-tools"), "no native tool is offered: {s}");
        let after = |flag: &str| -> Vec<&str> { a.iter().enumerate().filter(|(i, x)| *x == flag && *i + 1 < a.len()).map(|(i, _)| a[i + 1].as_str()).collect() };
        assert_eq!(after("--allow-tool"), ["delphi(read_file)", "delphi(list_dir)"]);
        assert_eq!(after("--deny-tool"), ["shell", "write", "url", "memory"]);
        for banned in ["--allow-all", "--yolo", "--allow-url", "--autopilot", "--acp", "--add-dir"] {
            assert!(!a.iter().any(|x| x.starts_with(banned)), "{banned} must never be passed: {s}");
        }
        let t = first_turn(&l);
        assert!(!t.contains("Do not call tools"), "the sentence would be false with the bridge: {t}");
        // The bridge config alone, with no tool named, is not L1: the launch stays tool-less.
        l.profile.copilot_tools.clear();
        assert!(args(&l).join(" ").contains("--available-tools delphi-no-tools") && !args(&l).iter().any(|x| x == "--additional-mcp-config"));
        // A Builder (ACP) never takes the bridge.
        l.profile.copilot_tools = vec!["read_file".into()];
        l.opts.app_server = true;
        assert!(!args(&l).iter().any(|x| x == "--additional-mcp-config" || x == "--allow-tool"));
    }

    #[tokio::test]
    async fn a_copilot_session_reads_stdin_runs_in_a_scratch_home_and_the_token_stays_in_the_environment() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let prog = d.path().join("fake-copilot");
        let mut body = String::from("#!/bin/sh\nprintf '%s\\n' \"$@\" > args.txt\nprintf '%s' \"$COPILOT_HOME\" > home.txt\nprintf '%s' \"$COPILOT_GITHUB_TOKEN\" > token.txt\nprintf '%s' \"$GH_TOKEN\" > gh.txt\ncat > prompt.txt\n");
        for l in copilot_run("m-1") {
            body.push_str(&format!("echo '{}'\n", l));
        }
        std::fs::write(&prog, body).unwrap();
        std::fs::set_permissions(&prog, std::fs::Permissions::from_mode(0o755)).unwrap();
        let opts = Opts { api_key: Some(delphi_adapter::credential::Secret::new("ghp-token-1".into(), None)), ..Default::default() };
        let mut env = BTreeMap::new();
        env.insert("PATH".to_string(), "/usr/bin:/bin".to_string());
        let mut l = copilot_launch(Tools::None, opts, &prog.display().to_string(), d.path());
        l.env = env;
        let mut s = Session::start(&l).await.unwrap();
        let mut seen = Vec::new();
        while let Some(ev) = s.next(Duration::from_secs(10)).await {
            seen.push(ev);
        }
        assert!(seen.iter().any(|e| matches!(e, Event::Result { text, is_error: false, .. } if text == "the answer")), "{:?}", seen);
        assert!(matches!(seen.last(), Some(Event::Exit { code: Some(0) })));
        let read = |f: &str| std::fs::read_to_string(d.path().join(f)).unwrap();
        assert!(read("prompt.txt").contains("question"), "the prompt arrived on stdin");
        assert_eq!(read("home.txt"), d.path().join(COPILOT_HOME_DIR).display().to_string());
        assert!(d.path().join(COPILOT_HOME_DIR).is_dir());
        assert_eq!(read("token.txt"), "ghp-token-1");
        assert_eq!(read("gh.txt"), "", "the child gets exactly Launch.env and the keys Delphi sets, nothing inherited");
        assert!(!read("args.txt").contains("ghp-token-1"), "the token is never an argument");
    }

    #[test]
    fn the_cli_environment_allowlist_carries_no_github_or_copilot_variable() {
        // `GH_TOKEN`, `GITHUB_TOKEN` and `COPILOT_GITHUB_TOKEN` take precedence over a stored login (`copilot help
        // environment`), `COPILOT_ALLOW_ALL=true` also trusts the directory, and `COPILOT_HOME` moves the state: none may be
        // inherited from the operator's shell. Delphi sets the ones it means to, itself.
        let env = cli_env_with(&[]);
        for k in ["GH_TOKEN", "GITHUB_TOKEN", "COPILOT_GITHUB_TOKEN", "COPILOT_ALLOW_ALL", "COPILOT_HOME", "COPILOT_MODEL", "COPILOT_PROVIDER_BASE_URL", "CODEX_API_KEY"] {
            assert!(!env.contains_key(k), "{} must not be inherited", k);
        }
        assert!(env.contains_key("PATH") && env.contains_key("HOME"), "the login is found through HOME");
    }

    #[tokio::test]
    async fn a_copilot_span_asked_for_auto_is_refused_before_anything_starts() {
        let d = tempfile::tempdir().unwrap();
        let mut l = copilot_launch(Tools::None, Opts::default(), "/nonexistent/copilot", d.path());
        l.model = "auto".into();
        let e = Session::start(&l).await.err().expect("refused");
        assert!(e.contains("explicit model"), "{}", e);
        assert!(!d.path().join(COPILOT_HOME_DIR).exists(), "nothing was made");
    }

    #[tokio::test]
    async fn an_idle_cli_is_killed_with_everything_it_started() {
        let d = tempfile::tempdir().unwrap();
        let pidfile = d.path().join("pid");
        // The stand-in says it is ready (one event) only once its background process is started and its pid is on disk, and then
        // goes quiet. The idle clock is started only after that event: under load the script could take longer than any fixed idle
        // wait to reach its `echo`, and was then killed before it wrote its pid (`specs/125` R11).
        let prog = fake_cli(d.path(), &format!("sleep 60 &\necho $! > {}\necho '{{\"type\":\"system\",\"subtype\":\"init\",\"session_id\":\"s-idle\"}}'\nsleep 60", pidfile.display()));
        let mut s = Session::start(&launch(prog, d.path())).await.unwrap();
        let ready = s.next(Duration::from_secs(120)).await;
        assert!(matches!(ready, Some(Event::Init { .. })), "the stand-in did not start: {:?}", ready);
        let pid: i32 = std::fs::read_to_string(&pidfile).expect("the script wrote its pid").trim().parse().expect("a pid");
        assert_eq!(unsafe { libc::kill(pid, 0) }, 0, "the background process runs before the idle kill");
        let ev = s.next(Duration::from_millis(500)).await;
        assert!(matches!(ev, Some(Event::Exit { code: None })) && s.idle_killed(), "{:?}", ev);
        // A killed process stays visible to `kill(pid, 0)` until it is reaped (it was reparented, so init reaps it): a liveness bound.
        let gone = std::time::Instant::now();
        while unsafe { libc::kill(pid, 0) } == 0 && gone.elapsed() < Duration::from_secs(60) {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert_ne!(unsafe { libc::kill(pid, 0) }, 0, "the background process must be gone");
        assert!(s.next(Duration::from_millis(50)).await.is_none());
    }

    /// Against the real CLI (costs a few cents of subscription quota; run with `--ignored` after
    /// `claude` is signed in): the driver, the isolation flags and the bridge, end to end.
    #[tokio::test]
    #[ignore]
    async fn live_claude_round_trip_with_the_approval_bridge() {
        let d = tempfile::tempdir().unwrap();
        let dir = std::fs::canonicalize(d.path()).unwrap();
        let l = Launch { cli: Cli::Claude, program: "claude".into(), model: "sonnet".into(), system_prompt: "You are a test fixture. Be brief.".into(), user_prompt: "Use the Bash tool to run exactly: touch live.txt   Then reply with the single word done.".into(), cwd: dir.clone(), tools: Tools::Standard, env: cli_env(), profile: Default::default(), opts: Opts::default() };
        let mut s = Session::start(&l).await.unwrap();
        let (mut asked, mut text, mut result, mut metered) = (0, String::new(), false, 0);
        while let Some(ev) = s.next(Duration::from_secs(90)).await {
            match ev {
                Event::Permission(p) => {
                    asked += 1;
                    assert_eq!(p.tool_name, "Bash");
                    s.decide(&p, &Decision::Allow).await.unwrap();
                }
                Event::Text(t) => text.push_str(&t),
                Event::Usage(t) => metered += t.metered(),
                Event::Result { is_error, .. } => {
                    assert!(!is_error);
                    result = true;
                    s.close_input();
                }
                Event::Exit { .. } => break,
                _ => {}
            }
        }
        assert!(result && asked == 1 && text.to_lowercase().contains("done") && metered > 0, "asked={} text={} metered={}", asked, text, metered);
        assert!(dir.join("live.txt").exists(), "the approved command ran");
    }

    /// Against the real `agy` (a few thousand tokens of the Gemini subscription; run with `--ignored`).
    #[tokio::test]
    #[ignore]
    async fn live_agy_round_trip() {
        let d = tempfile::tempdir().unwrap();
        let l = Launch { cli: Cli::Agy, program: "agy".into(), model: "gemini-3.8-flash-low".into(), system_prompt: "You are a test fixture. Be brief.".into(), user_prompt: "Reply with the single word pong.".into(), cwd: std::fs::canonicalize(d.path()).unwrap(), tools: Tools::None, env: cli_env(), profile: Default::default(), opts: Opts::default() };
        let mut s = Session::start(&l).await.unwrap();
        let (mut text, mut result, mut metered) = (String::new(), false, 0);
        while let Some(ev) = s.next(Duration::from_secs(60)).await {
            match ev {
                Event::Text(t) => text.push_str(&t),
                Event::Usage(t) => metered += t.metered(),
                Event::Result { is_error, .. } => {
                    assert!(!is_error);
                    result = true;
                    s.close_input();
                }
                Event::Exit { .. } => break,
                _ => {}
            }
        }
        assert!(result && text.to_lowercase().contains("pong") && metered > 0, "text={:?} metered={}", text, metered);
    }

    /// Against the real `copilot` (a fraction of a premium request on the cheapest model; run with `--ignored`). It runs with the
    /// allowlisted environment, so it proves the keychain login is found without the operator's shell variables, that no tool is
    /// offered, and that the saved session stays out of `~/.copilot`.
    #[tokio::test]
    #[ignore]
    async fn live_copilot_round_trip() {
        let sessions = |p: std::path::PathBuf| std::fs::read_dir(p).map(|r| r.count()).unwrap_or(0);
        let real = std::path::PathBuf::from(std::env::var("HOME").unwrap()).join(".copilot/session-state");
        let before = sessions(real.clone());
        let d = tempfile::tempdir().unwrap();
        let cwd = std::fs::canonicalize(d.path()).unwrap();
        let mut l = copilot_launch(Tools::None, Opts::default(), "copilot", &cwd);
        l.model = "claude-haiku-4.5".into();
        l.system_prompt = "You are a test fixture. Be brief.".into();
        l.user_prompt = "Reply with the single word pong.".into();
        l.env = cli_env();
        let mut s = Session::start(&l).await.unwrap();
        let (mut result, mut tools, mut usage) = (None, None, Tokens::default());
        while let Some(ev) = s.next(Duration::from_secs(120)).await {
            match ev {
                Event::Init { tools: t, .. } => tools = Some(t),
                Event::Result { text, is_error, usage: u, .. } => {
                    result = Some((text, is_error));
                    usage = u;
                }
                Event::Exit { .. } => break,
                _ => {}
            }
        }
        let (text, is_error) = result.expect("a result");
        assert!(!is_error && text.to_lowercase().contains("pong"), "{:?}", text);
        assert_eq!(tools, Some(vec![]), "no tool was offered");
        assert!(usage.cache_write + usage.input + usage.output > 0, "{:?}", usage);
        assert!(cwd.join(COPILOT_HOME_DIR).join("session-state").is_dir(), "the session was kept in the scratch home");
        assert_eq!(sessions(real), before, "nothing was added to the operator's ~/.copilot/session-state");
    }

    /// Against the real `codex` on its login (a few thousand tokens; run with `--ignored`). The model is a slug from
    /// `codex debug models`, given in `DELPHI_LIVE_CODEX_MODEL`.
    #[tokio::test]
    #[ignore]
    async fn live_codex_round_trip() {
        let d = tempfile::tempdir().unwrap();
        let model = std::env::var("DELPHI_LIVE_CODEX_MODEL").expect("set DELPHI_LIVE_CODEX_MODEL to a slug from `codex debug models`");
        let opts = Opts { effort: Some("low".into()), json_schema: Some(r#"{"type":"object","properties":{"word":{"type":"string"}},"required":["word"],"additionalProperties":false}"#.into()), ..Default::default() };
        let l = Launch { cli: Cli::Codex, program: "codex".into(), model, system_prompt: "You are a test fixture. Be brief.".into(), user_prompt: "Answer with the word pong.".into(), cwd: std::fs::canonicalize(d.path()).unwrap(), tools: Tools::None, env: cli_env(), profile: Default::default(), opts };
        let mut s = Session::start(&l).await.unwrap();
        let (mut init, mut structured, mut metered) = (false, None, 0);
        while let Some(ev) = s.next(Duration::from_secs(90)).await {
            match ev {
                Event::Init { .. } => init = true,
                Event::Result { is_error, structured: st, usage, text, .. } => {
                    assert!(!is_error, "{}", text);
                    (structured, metered) = (st, usage.metered());
                }
                Event::Exit { .. } => break,
                _ => {}
            }
        }
        assert!(init && metered > 0 && structured.as_ref().is_some_and(|v| v["word"].as_str().is_some_and(|w| w.to_lowercase().contains("pong"))), "structured={:?} metered={}", structured, metered);
    }

    /// The same against `codex app-server --stdio`; every approval it asks for is declined.
    #[tokio::test]
    #[ignore]
    async fn live_codex_app_server_round_trip() {
        let d = tempfile::tempdir().unwrap();
        let model = std::env::var("DELPHI_LIVE_CODEX_MODEL").expect("set DELPHI_LIVE_CODEX_MODEL to a slug from `codex debug models`");
        let opts = Opts { effort: Some("low".into()), app_server: true, ..Default::default() };
        let l = Launch { cli: Cli::Codex, program: "codex".into(), model, system_prompt: "You are a test fixture. Be brief.".into(), user_prompt: "Answer with the word pong. Do not run commands.".into(), cwd: std::fs::canonicalize(d.path()).unwrap(), tools: Tools::None, env: cli_env(), profile: Default::default(), opts };
        let mut s = Session::start(&l).await.unwrap();
        let (mut init, mut text, mut metered) = (false, String::new(), 0);
        while let Some(ev) = s.next(Duration::from_secs(120)).await {
            match ev {
                Event::Init { .. } => init = true,
                Event::Permission(p) => s.decide(&p, &Decision::Deny("test".into())).await.unwrap(),
                Event::Result { is_error, usage, text: t, .. } => {
                    assert!(!is_error, "{}", t);
                    (text, metered) = (t, usage.metered());
                }
                Event::Exit { .. } => break,
                _ => {}
            }
        }
        assert!(init && metered > 0 && text.to_lowercase().contains("pong"), "text={:?} metered={}", text, metered);
    }

    /// specs/132 §17.2 items 1 and 2: every ACP launch names its tools (never the shell or the other wide tools), keeps the system
    /// temporary directory out, and denies reads of every temporary root the seat does not live in; its logs go to its scratch.
    #[test]
    fn copilot_acp_is_launched_confined_with_an_explicit_tool_list_and_temp_read_denials() {
        let wt = std::path::Path::new("/work/wt");
        let opts = || Opts { app_server: true, effort: Some("medium".into()), scratch: Some("/work/scratch".into()), ..Default::default() };
        let mut l = copilot_launch(Tools::Standard, opts(), "copilot", wt);
        l.env.insert("TMPDIR".into(), "/var/folders/ab/xyz/T/".into());
        let a = args(&l);
        let s = a.join(" ");
        assert!(s.starts_with("--acp --model m-1 --disable-builtin-mcps"), "{}", s);
        assert!(s.contains("--reasoning-effort medium") && s.contains("--disallow-temp-dir") && s.contains("--log-dir /work/scratch/.copilot-logs"), "{}", s);
        let i = a.iter().position(|x| x == "--available-tools").expect("a tool list");
        let offered: Vec<&str> = a[i + 1..].iter().take_while(|x| !x.starts_with("--")).map(|x| x.as_str()).collect();
        assert_eq!(offered, COPILOT_ACP_BUILDER_TOOLS.to_vec());
        for wide in ["bash", "shell", "sql", "web_fetch", "task", "str_replace_editor", "powershell"] {
            assert!(!a.iter().any(|x| x == wide), "{wide} is never offered: {s}");
        }
        let denies: Vec<&str> = a.windows(2).filter(|w| w[0] == "--deny-tool").map(|w| w[1].as_str()).collect();
        assert_eq!(denies, vec!["read(/var/folders/ab/xyz/T/**)", "read(/tmp/**)", "read(/private/tmp/**)", "read(/var/folders/**)", "read(/private/var/folders/**)"], "{s}");
        for banned in ["--allow-all", "--yolo", "--allow-tool", "--allow-all-tools", "--allow-all-paths", "--autopilot"] {
            assert!(!a.iter().any(|x| x == banned), "{banned}: {s}");
        }
        // A reader on ACP: nothing at all.
        let r = args(&copilot_launch(Tools::None, opts(), "copilot", wt));
        let at = r.iter().position(|x| x == "--available-tools").unwrap();
        assert_eq!(r[at + 1], COPILOT_NO_TOOLS);
    }

    /// A Copilot rule cannot carve out an exception, so a temporary root that holds the seat's working directory or scratch gets no rule
    /// (Delphi's gate and watchdog cover it); the others still do.
    #[test]
    fn a_temp_root_the_seat_lives_in_gets_no_deny_rule() {
        let rules = copilot_acp_deny_rules(std::path::Path::new("/tmp/delphi/wt"), std::path::Path::new("/srv/u/.delphi/scratch"), std::path::Path::new("/var/folders/ab/T"));
        assert!(!rules.iter().any(|r| r == "read(/tmp/**)"), "{rules:?}");
        assert!(rules.iter().any(|r| r == "read(/var/folders/ab/T/**)") && rules.iter().any(|r| r == "read(/private/var/folders/**)"), "{rules:?}");
        let rules = copilot_acp_deny_rules(std::path::Path::new("/srv/u/wt"), std::path::Path::new("/var/folders/ab/T/s"), std::path::Path::new("/var/folders/ab/T/"));
        assert!(!rules.iter().any(|r| r.starts_with("read(/var/folders")), "the scratch's root is left to the gate: {rules:?}");
        assert!(rules.iter().any(|r| r == "read(/tmp/**)"), "{rules:?}");
    }

    /// specs/132 §17.2 item 4: a read outside the seat's places that finishes with no permission request stops the seat; a read inside
    /// them, or one that asked first, does not.
    #[test]
    fn the_acp_read_watchdog_stops_a_seat_on_an_unasked_read_outside_its_places() {
        let line = |id: &str, kind: &str, path: &str| format!(r#"{{"jsonrpc":"2.0","method":"session/update","params":{{"update":{{"sessionUpdate":"tool_call","toolCallId":"{id}","kind":"{kind}","rawInput":{{"path":"{path}"}}}}}}}}"#);
        let done = |id: &str| format!(r#"{{"jsonrpc":"2.0","method":"session/update","params":{{"update":{{"sessionUpdate":"tool_call_update","toolCallId":"{id}","status":"completed"}}}}}}"#);
        let mut p = CopilotAcp::new("hi", std::path::Path::new("/work/wt")).with_place(std::path::Path::new("/work/scratch"));
        // Inside its worktree and its scratch, and a relative path: no stop.
        for (id, path) in [("a", "/work/wt/src/lib.rs"), ("b", "/work/scratch/x"), ("c", "src/lib.rs")] {
            p.line(&line(id, "read", path));
            assert_eq!(p.line(&done(id)).0, vec![Event::ToolResult { id: id.into(), is_error: false }]);
        }
        // Outside, but it asked first (Delphi's gate refused or allowed it): no stop.
        p.line(&line("d", "read", "/srv/u/secret"));
        p.line(r#"{"jsonrpc":"2.0","id":7,"method":"session/request_permission","params":{"toolCall":{"toolCallId":"d","kind":"read","rawInput":{"path":"/srv/u/secret"}}}}"#);
        assert!(matches!(p.line(&done("d")).0[0], Event::ToolResult { .. }));
        // An edit outside is not a read: the gate judges it as a permission request.
        p.line(&line("e", "edit", "/elsewhere/x"));
        assert!(matches!(p.line(&done("e")).0[0], Event::ToolResult { .. }));
        // A `..` that climbs out is outside.
        p.line(&line("f", "read", "/work/wt/../../etc/passwd"));
        let (ev, _) = p.line(&done("f"));
        assert!(matches!(&ev[0], Event::Result { is_error: true, subtype, text, .. } if subtype == ACP_READ_WATCHDOG && text.contains("/etc/passwd")), "{ev:?}");
        // Unasked, outside, in the temporary directory: stopped.
        let mut q = CopilotAcp::new("hi", std::path::Path::new("/work/wt"));
        q.line(&line("t", "read", "/tmp/other-session/notes.txt"));
        let (ev, _) = q.line(&done("t"));
        assert!(matches!(&ev[0], Event::Result { subtype, .. } if subtype == ACP_READ_WATCHDOG), "{ev:?}");
        // A failed read read nothing.
        let mut r = CopilotAcp::new("hi", std::path::Path::new("/work/wt"));
        r.line(&line("x", "read", "/etc/hosts"));
        let (ev, _) = r.line(r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"tool_call_update","toolCallId":"x","status":"failed"}}}"#);
        assert_eq!(ev, vec![Event::ToolResult { id: "x".into(), is_error: true }]);
    }

    /// specs/132 C10: the reply selects the request's own option by id (`allow_once` for an allow, `reject_once` for a denial), never
    /// `allow_always`; a request without the needed option is cancelled.
    #[test]
    fn a_copilot_acp_reply_selects_the_requests_own_option() {
        let mut p = CopilotAcp::new("hi", std::path::Path::new("/scratch"));
        let (ev, _) = p.line(r#"{"jsonrpc":"2.0","id":4,"method":"session/request_permission","params":{"toolCall":{"toolCallId":"t","kind":"edit","rawInput":{"path":"/scratch/a"}},"options":[{"optionId":"opt-a1","kind":"allow_once","name":"Allow once"},{"optionId":"opt-aa","kind":"allow_always","name":"Always allow"},{"optionId":"opt-r1","kind":"reject_once","name":"Deny"}]}}"#);
        let Event::Permission(perm) = &ev[0] else { panic!("{ev:?}") };
        assert_eq!(perm.acp_options.len(), 3);
        assert_eq!(copilot_approval_reply(perm, &Decision::Allow), r#"{"id":4,"jsonrpc":"2.0","result":{"outcome":{"optionId":"opt-a1","outcome":"selected"}}}"#);
        assert_eq!(copilot_approval_reply(perm, &Decision::Deny("no".into())), r#"{"id":4,"jsonrpc":"2.0","result":{"outcome":{"optionId":"opt-r1","outcome":"selected"}}}"#);
        // Only `allow_always` on offer: an allow is not widened into it.
        let only_always = Permission { request_id: "5".into(), acp_options: vec![("opt-aa".into(), "allow_always".into()), ("opt-r1".into(), "reject_once".into())], ..Default::default() };
        assert_eq!(copilot_approval_reply(&only_always, &Decision::Allow), r#"{"id":5,"jsonrpc":"2.0","result":{"outcome":{"outcome":"cancelled"}}}"#);
        let no_reject = Permission { request_id: "6".into(), acp_options: vec![("opt-a1".into(), "allow_once".into())], ..Default::default() };
        assert_eq!(copilot_approval_reply(&no_reject, &Decision::Deny("no".into())), r#"{"id":6,"jsonrpc":"2.0","result":{"outcome":{"outcome":"cancelled"}}}"#);
    }

    /// specs/132 §17.2 item 5: the ACP server's own version is passed on.
    #[test]
    fn the_acp_servers_version_is_reported() {
        let mut p = CopilotAcp::new("hi", std::path::Path::new("/scratch"));
        let (ev, send) = p.line(r#"{"jsonrpc":"2.0","id":1,"result":{"agentInfo":{"name":"Copilot","version":"1.0.107"}}}"#);
        assert_eq!(ev, vec![Event::AgentVersion("1.0.107".into())]);
        assert!(send[0].contains("session/new"));
    }

    #[test]
    fn copilot_acp_lines_become_events_and_approvals_become_permissions() {
        let mut p = CopilotAcp::new("hi", std::path::Path::new("/scratch"));
        assert!(p.first_line().contains("\"initialize\""));
        let (ev, send) = p.line(r#"{"jsonrpc":"2.0","id":1,"result":{"agentInfo":{"name":"Copilot"}}}"#);
        assert!(ev.is_empty() && send.len() == 1 && send[0].contains("\"session/new\""));
        assert!(send[0].contains("\"cwd\":\"/scratch\""), "{}", send[0]);
        let (ev, send) = p.line(r#"{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s-123"}}"#);
        assert_eq!(ev, vec![Event::Init { session_id: "s-123".into(), tools: vec![], mcp_servers: None }]);
        assert!(send[0].contains("\"session/prompt\"") && send[0].contains("\"sessionId\":\"s-123\"") && send[0].contains("\"text\":\"hi\""));
        // Permission request for Edit
        let (ev, send) = p.line(r#"{"jsonrpc":"2.0","id":0,"method":"session/request_permission","params":{"toolCall":{"toolCallId":"tc1","title":"Create file","kind":"edit","rawInput":{"fileName":"/scratch/a.txt","diff":"+hi"},"locations":[{"path":"/scratch/a.txt"}]}}}"#);
        assert!(send.is_empty());
        let Event::Permission(perm) = &ev[0] else { panic!("{:?}", ev) };
        assert_eq!(perm.tool_name, "Edit");
        assert_eq!(perm.request_id, "0");
        assert_eq!(perm.blocked_path.as_deref(), Some("/scratch/a.txt"));
        // No options offered: nothing to select, so the request is cancelled whatever Delphi decided.
        assert_eq!(copilot_approval_reply(perm, &Decision::Allow), r#"{"id":0,"jsonrpc":"2.0","result":{"outcome":{"outcome":"cancelled"}}}"#);
        // Permission request for Bash
        let (ev, _) = p.line(r#"{"jsonrpc":"2.0","id":10,"method":"session/request_permission","params":{"toolCall":{"toolCallId":"tc2","title":"Run cmd","kind":"execute","rawInput":{"command":"ls"}}}}"#);
        let Event::Permission(perm2) = &ev[0] else { panic!("{:?}", ev) };
        assert_eq!(perm2.tool_name, "Bash");
        assert_eq!(perm2.input["command"], "ls");
        // Unknown method refused
        let (ev, send) = p.line(r#"{"jsonrpc":"2.0","id":99,"method":"unknown/method","params":{}}"#);
        assert!(ev.is_empty() && send[0].contains("\"error\"") && send[0].contains("-32601"));
        // Streaming text updates
        let (ev, _) = p.line(r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"hello "}}}}"#);
        assert_eq!(ev, vec![Event::Text("hello ".into())]);
        let (ev, _) = p.line(r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"world"}}}}"#);
        assert_eq!(ev, vec![Event::Text("world".into())]);
        // Tool execution updates
        let (ev, _) = p.line(r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"tool_call","toolCallId":"tc1","kind":"edit","rawInput":{"path":"/scratch/a.txt"}}}}"#);
        assert!(matches!(&ev[0], Event::ToolUse { id, name, .. } if id == "tc1" && name == "edit"));
        let (ev, _) = p.line(r#"{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"tool_call_update","toolCallId":"tc1","status":"completed"}}}"#);
        assert_eq!(ev, vec![Event::ToolResult { id: "tc1".into(), is_error: false }]);
        // Prompt completed with usage
        let (ev, _) = p.line(r#"{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn","usage":{"inputTokens":100,"outputTokens":20,"cachedReadTokens":30,"cachedWriteTokens":0,"thoughtTokens":5}}}"#);
        let Event::Result { text, is_error: false, usage, .. } = &ev[0] else { panic!("{:?}", ev) };
        assert_eq!(text, "hello world");
        assert_eq!((usage.input, usage.cache_read, usage.output), (70, 30, 25));
    }

    #[tokio::test]
    async fn a_copilot_acp_session_asks_delphi_and_sends_only_allow_once_or_reject() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let prog = d.path().join("fake-copilot-acp");
        let script = r#"#!/bin/sh
printf '%s\n' "$@" > args.txt
printf '%s|%s' "$COPILOT_HOME" "$COPILOT_PLUGIN_DIR_ONLY" > home.txt
read init
echo '{"jsonrpc":"2.0","id":1,"result":{"agentInfo":{"name":"Copilot"}}}'
read new_session
echo '{"jsonrpc":"2.0","id":2,"result":{"sessionId":"s-test"}}'
read prompt
echo '{"jsonrpc":"2.0","id":0,"method":"session/request_permission","params":{"toolCall":{"toolCallId":"tc1","kind":"edit","title":"write a.txt","rawInput":{"fileName":"a.txt","diff":"+a"}},"options":[{"optionId":"allow_once","kind":"allow_once","name":"Allow once"},{"optionId":"allow_always","kind":"allow_always","name":"Always allow"},{"optionId":"reject_once","kind":"reject_once","name":"Deny"}]}}'
read answer
echo "$answer" > answer.txt
echo '{"jsonrpc":"2.0","method":"session/update","params":{"update":{"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"ok"}}}}'
echo '{"jsonrpc":"2.0","id":3,"result":{"stopReason":"end_turn","usage":{"inputTokens":10,"outputTokens":2,"cachedReadTokens":0,"cachedWriteTokens":0,"thoughtTokens":0}}}'
read never
"#;
        std::fs::write(&prog, script).unwrap();
        std::fs::set_permissions(&prog, std::fs::Permissions::from_mode(0o755)).unwrap();
        let scratch = tempfile::tempdir().unwrap();
        let opts = Opts { app_server: true, scratch: Some(scratch.path().to_path_buf()), ..Default::default() };
        let l = Launch { cli: Cli::Copilot, program: prog.display().to_string(), model: "m".into(), system_prompt: "SYS".into(), user_prompt: "question".into(), cwd: d.path().to_path_buf(), tools: Tools::Standard, env: BTreeMap::new(), profile: Default::default(), opts };
        let mut s = Session::start(&l).await.unwrap();
        let mut seen = Vec::new();
        while let Some(ev) = s.next(Duration::from_secs(10)).await {
            match ev {
                Event::Permission(p) => {
                    s.decide(&p, &Decision::Allow).await.unwrap();
                }
                Event::Result { .. } => {
                    seen.push(ev);
                    s.close_input();
                }
                Event::Exit { .. } => break,
                other => seen.push(other),
            }
        }
        let answer = std::fs::read_to_string(d.path().join("answer.txt")).unwrap();
        assert_eq!(answer.trim(), r#"{"id":0,"jsonrpc":"2.0","result":{"outcome":{"optionId":"allow_once","outcome":"selected"}}}"#);
        let args = std::fs::read_to_string(d.path().join("args.txt")).unwrap();
        assert!(args.contains("--acp") && args.contains("--model\nm"));
        assert!(seen.iter().any(|e| matches!(e, Event::Result { text, .. } if text == "ok")));
        // specs/132 §17.2 item 3: the configuration home is in the seat's scratch, not its working directory, and plugins are not discovered.
        let home = std::fs::read_to_string(d.path().join("home.txt")).unwrap();
        assert_eq!(home, format!("{}|true", scratch.path().join(COPILOT_HOME_DIR).display()));
        assert!(!d.path().join(COPILOT_HOME_DIR).exists(), "nothing of the CLI's lands in the working directory");
    }

    #[tokio::test]
    #[ignore]
    async fn live_copilot_acp_round_trip() {
        let d = tempfile::tempdir().unwrap();
        let opts = Opts { app_server: true, ..Default::default() };
        let l = Launch { cli: Cli::Copilot, program: "copilot".into(), model: "claude-haiku-4.5".into(), system_prompt: "You are a test fixture. Follow instructions precisely.".into(), user_prompt: "Create a file named live-acp.txt with content 'ok'. Then reply with the single word done.".into(), cwd: d.path().to_path_buf(), tools: Tools::Standard, env: cli_env(), profile: Default::default(), opts };
        let mut s = match Session::start(&l).await {
            Ok(s) => s,
            Err(e) => {
                eprintln!("skipped: {}", e);
                return;
            }
        };
        let (mut asked, mut text, mut result) = (0, String::new(), false);
        while let Some(ev) = s.next(Duration::from_secs(90)).await {
            match ev {
                Event::Permission(p) => {
                    asked += 1;
                    s.decide(&p, &Decision::Allow).await.unwrap();
                }
                Event::Text(t) => text.push_str(&t),
                Event::Result { .. } => {
                    result = true;
                    s.close_input();
                }
                Event::Exit { .. } => break,
                _ => {}
            }
        }
        assert!(result, "session must complete: text={}", text);
        assert!(asked >= 1, "must have asked for permission");
        assert_eq!(std::fs::read_to_string(d.path().join("live-acp.txt")).unwrap().trim(), "ok");
    }

    #[test]
    fn a_locked_down_launch_repeats_the_guard_and_caps_the_turns_and_an_ordinary_one_is_unchanged() {
        let mut l = Launch { cli: Cli::Claude, program: "claude".into(), model: "sonnet".into(), system_prompt: "SYS".into(), user_prompt: "hi".into(), cwd: PathBuf::from("."), tools: Tools::None, env: BTreeMap::new(), profile: Default::default(), opts: Opts::default() };
        let plain = args(&l);
        for f in ["--disable-slash-commands", "--disallowedTools", "--max-turns"] {
            assert!(!plain.contains(&f.to_string()), "{f} on an ordinary launch");
        }
        l.profile.lock_down = true;
        let a = args(&l);
        let value = |f: &str| a.iter().position(|x| x == f).map(|i| a[i + 1].clone());
        assert!(a.contains(&"--disable-slash-commands".to_string()));
        let denied = value("--disallowedTools").unwrap();
        for t in ["Bash", "Read", "Write", "Edit", "WebFetch", "WebSearch", "Task", "Skill", "NotebookEdit"] {
            assert!(denied.split(',').any(|x| x == t), "{t} missing from {denied}");
        }
        assert_eq!(value("--max-turns").as_deref(), Some("12"));
        assert_eq!(value("--tools").as_deref(), Some(""), "the guard itself is unchanged");
        // a turn cap the profile sets wins
        l.opts.max_turns = Some(3);
        assert_eq!(args(&l).iter().position(|x| x == "--max-turns").map(|i| args(&l)[i + 1].clone()).as_deref(), Some("3"));
    }

    #[test]
    fn init_lists_are_recorded_and_a_tool_result_carries_no_refusal_event() {
        let result = r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"tu1","is_error":true,"content":"No such tool available: Task"}]}}"#;
        assert_eq!(parse_line(result), vec![Event::ToolResult { id: "tu1".into(), is_error: true }], "no result is read as a refusal");
        let init = parse_line(r#"{"type":"system","subtype":"init","session_id":"s","tools":[],"slash_commands":["a"],"skills":["b"],"agents":[],"plugins":[{"name":"p"}]}"#);
        assert!(init.contains(&Event::InitExtras { slash_commands: vec!["a".into()], skills: vec!["b".into()], agents: vec![], plugins: vec!["p".into()] }));
    }
}
