//! The Delphi tool bridge (`specs/020` §2): Delphi's own tools, offered to a subscription CLI as one MCP server.
//!
//! A harness span used to be text-only: the CLI ran its own loop and could not reach `timer`, `dispatch_agent`,
//! the scoped file tools or the connectors. For each span the daemon now listens on a unix socket in a private
//! directory, and the CLI starts `delphi __mcp-bridge` (a relay, [`run_relay`]) as its MCP server. The relay only
//! forwards lines: it holds no policy. Every `tools/call` becomes a [`BridgeCall`] handed to the span's own loop
//! (`harness_run.rs`), which runs it through the same `exec_tool` an API span uses, so classification, taint gates,
//! approvals and the log are one code path. The reply goes back to the CLI as the tool result.
//!
//! Why the call is run when it arrives, not when the CLI asks permission: in the CLI's auto permission mode a
//! tool call raises no permission request at all (verified 2026-10-25, CLI 2.1.310), so a design that waited for
//! the request would never run. Delphi's own approvals happen inside `exec_tool`, whatever the CLI's mode is.
//!
//! The socket directory is mode 0700 and the first line on every connection must carry the span's 256-bit token
//! (passed to the relay in its environment, never on a command line). A call for a tool the span was not offered
//! is refused here as well as in `exec_tool`.
//!
//! The Antigravity CLI (`agy`) gets the same bridge through a workspace-local `.agents/` directory instead of a flag
//! ([`Bridge::write_agy_workspace`], `specs/020` §8): a plugin (`delphibridge`, server `b`) that starts the relay, and a
//! `PreToolUse` hook (`delphi __agy-hook`, [`run_agy_hook`]) that asks this server, over the same socket, whether each tool
//! call may run. The answer comes from a [`HookPolicy`]: Delphi's own tools (`mcp_delphibridge_b_*`) and the few CLI tools
//! a profile names are allowed, everything else is denied. Because `agy 1.5.27` fails open when a workspace `PreToolUse`
//! hook exits non-zero or exceeds its timeout (`specs/147` §9 P8), [`run_agy_hook`] bounds its entire execution below AGY's
//! timeout and always emits an explicit `{"decision":"deny"}` with exit code 0 on any error, panic, or deadline; unattended
//! containment additionally relies on OS `--sandbox` (`specs/137` S3).

use crate::tools::ToolResult;
use delphi_adapter::claude::ToolDef;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::{mpsc, oneshot, Mutex};

/// The server name the CLI shows, and so the prefix of every tool name it uses: `mcp__delphi__<tool>`.
pub const SERVER_NAME: &str = "delphi";
pub const TOOL_PREFIX: &str = "mcp__delphi__";
/// The protocol revision offered when the client names none.
const DEFAULT_PROTOCOL: &str = "2025-11-25";
/// The longest request line the bridge reads.
const MAX_LINE: usize = 4 << 20;
/// A reply longer than this is cut, with a note, so one tool result cannot fill the CLI's context.
const MAX_REPLY_CHARS: usize = 400_000;

/// One tool call from the CLI, waiting for the span's loop to run it.
#[derive(Debug)]
pub struct BridgeCall {
    pub name: String,
    pub args: Value,
    /// The CLI's own id for the call (`_meta["claudecode/toolUseId"]`), for the log.
    pub call_id: String,
    pub reply: oneshot::Sender<ToolResult>,
}

/// A tool call of the CLI's own that the span's loop must judge (a Builder's file and shell tools), waiting for its answer.
/// The gate holds the CLI's hook open until the loop replies, which may be after an approval card has been answered.
#[derive(Debug)]
pub struct HookAsk {
    pub tool: String,
    pub args: Value,
    /// `(allowed, reason shown to the model when it is not)`
    pub reply: oneshot::Sender<(bool, String)>,
}

/// A connector call that passed the fail-closed gate and now waits, in the carrier's `PreToolUse` hook, for the span's own policy (the
/// `connector_reads` taint update and the `harness_connector` decision). The hook is held open until the loop replies.
#[derive(Debug)]
pub struct ConnectorAsk {
    pub tool: String,
    pub input: Value,
    pub tool_use_id: Option<String>,
    pub identity: std::collections::BTreeMap<String, String>,
    /// `(allowed, reason shown to the model when it is not)`
    pub reply: oneshot::Sender<(bool, String)>,
}

/// The CLI's own tools a Builder's gate hands to the span's loop instead of denying. Its shell is not among them: the CLI
/// cannot ask anyone to approve a command when it runs headless, so a Builder runs commands through Delphi's own
/// `run_command` tool (sandboxed, classified, approved by the operator), and the gate says so when the shell is tried.
pub const AGY_BUILDER_TOOLS: [&str; 3] = ["read_file", "write_file", "edit_file"];

/// The internal bridge plugin and server names for Antigravity (`specs/147 AC-2`), disjoint from user plugin `delphi`.
pub const AGY_PLUGIN_NAME: &str = "delphibridge";
pub const AGY_SERVER_NAME: &str = "b";
/// The tool-name prefix of Delphi's internal bridge tools as the Antigravity CLI shows them: `mcp_<plugin>_<server>_<tool>`.
pub const AGY_TOOL_PREFIX: &str = "mcp_delphibridge_b_";

/// The tool-name prefix of Delphi's tools as the Copilot CLI shows them: `<server>-<tool>` (`specs/132` §6.2).
pub const COPILOT_TOOL_PREFIX: &str = "delphi-";

/// What a `PreToolUse` hook may let through (`specs/020` §8.3).
#[derive(Debug, Clone, Default)]
pub struct HookPolicy {
    /// A tool whose name starts with one of these is Delphi's own.
    pub allow_prefixes: Vec<String>,
    /// Exact names of the CLI's own tools a profile allows (`search_web`, `read_url_content`).
    pub allow_names: Vec<String>,
    /// Set the moment the gate lets one of `allow_names` through. What such a tool brings back is text nobody vetted, so
    /// the span's loop checks this before it runs any Delphi call and marks the span untrusted (L0). The gate sets it
    /// before the CLI runs the tool, so a later call cannot beat it.
    pub tainted: Arc<std::sync::atomic::AtomicBool>,
    /// The home whose operator list judges the seat's web reads; `None` for the process's ([`crate::operator_sources::installed`]).
    pub sources_home: Option<PathBuf>,
    /// A Builder's gate: the file and shell tools in [`AGY_BUILDER_TOOLS`] are asked of the span's loop, which applies the
    /// same rules as for a Claude Builder. Without it they are denied.
    pub ask: Option<mpsc::Sender<HookAsk>>,
    /// A forge reader (`specs/135` §14.7): the CLI's own read tools on this list may run when every path they name is inside this
    /// directory (`forge_tools::gate`). Anything else of the CLI's own stays denied.
    pub forge: Option<(PathBuf, Vec<String>)>,
    /// A Builder's file tools are asked of the loop only when the span's plan holds `write:worktree` (§24.16 item 6, the projected set that
    /// drives the hook); without it they are denied, whatever the carrier could do.
    pub builder_files: bool,
}

impl HookPolicy {
    pub fn new(allow_prefixes: Vec<String>, allow_names: Vec<String>) -> HookPolicy {
        HookPolicy { allow_prefixes, allow_names, tainted: Arc::default(), sources_home: None, ask: None, forge: None, builder_files: true }
    }

    /// This policy for a forge reader of `root` with the read tools `read`.
    pub fn with_forge(mut self, root: PathBuf, read: Vec<String>) -> HookPolicy {
        self.forge = Some((root, read));
        self
    }

    /// [`Self::decide`], with the call's arguments: a forge reader's read tool is judged by its paths.
    pub fn decide_call(&self, tool: &str, args: &Value) -> (bool, String) {
        // `specs/098` §20.3 R6, §20.11 F2: the seat's own web read is a fetch path; a host the operator rejected is refused before it.
        if tool == "read_url_content" && self.allow_names.iter().any(|n| n == tool) {
            let home = self.sources_home.clone().or_else(crate::operator_sources::installed);
            let url = args["Url"].as_str().or_else(|| args["url"].as_str()).unwrap_or("");
            if let Some(why) = home.and_then(|h| crate::operator_sources::url_refusal_reason(&h, url)) {
                return (false, why);
            }
        }
        if let Some((root, read)) = &self.forge {
            if !tool.is_empty() && !self.allow_prefixes.iter().any(|p| tool.starts_with(p)) && read.iter().any(|r| r == tool) {
                return match crate::forge_tools::gate(read, root, tool, args) {
                    Ok(()) => (true, String::new()),
                    Err(why) => (false, format!("denied by Delphi: {}", why)),
                };
            }
        }
        self.decide(tool)
    }

    /// This policy with a Builder's file tools allowed (`true`) or denied (`false`), as the plan's projected `write:worktree` says.
    pub fn with_builder_files(mut self, held: bool) -> HookPolicy {
        self.builder_files = held;
        self
    }

    /// This policy for a Builder, with the channel its asks go to.
    pub fn for_builder(mut self, ask: mpsc::Sender<HookAsk>) -> HookPolicy {
        self.ask = Some(ask);
        self
    }

    /// Has the gate let a tool through that reads from outside Delphi?
    pub fn has_read_outside(&self) -> bool {
        self.tainted.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// Allow or deny a tool by name, with the reason the model is told when it is denied.
    pub fn decide(&self, tool: &str) -> (bool, String) {
        if !tool.is_empty() && self.allow_prefixes.iter().any(|p| tool.starts_with(p)) {
            return (true, String::new());
        }
        if !tool.is_empty() && self.allow_names.iter().any(|n| n == tool) {
            self.tainted.store(true, std::sync::atomic::Ordering::SeqCst);
            return (true, String::new());
        }
        let own = self.allow_prefixes.first().map(String::as_str).unwrap_or(AGY_TOOL_PREFIX);
        let web = if self.allow_names.is_empty() { String::new() } else { format!(" and {}", self.allow_names.join(", ")) };
        let why = match tool {
            "call_mcp_tool" => format!("call the Delphi tools directly by their names (they start with `{}`)", own),
            "run_command" if self.ask.is_some() => format!("your own shell is switched off in this task; run commands with the Delphi tool `{}shell` (a shell line, when it is offered) or `{}run_command` (a program and its arguments, no shell)", own, own),
            "" => "the tool call named no tool".to_string(),
            t => format!("`{}` is not available in this task; the Delphi tools (names starting `{}`){} are", t, own, web),
        };
        (false, format!("denied by Delphi: {}", why))
    }
}

/// How long the hook waits for the gate when the span is not a Builder: a decision is instant. (The CLI's own limit on the hook is five seconds more.)
pub const DEFAULT_HOOK_WAIT_SECS: u64 = 10;

/// The matcher of the `PreToolUse` gate entry. It matches every tool name, so every non-Delphi MCP call and the indirect resource tools
/// (`ListMcpResourcesTool`, `ReadMcpResourceTool`) reach the gate; the hook itself decides which names fall under it.
pub const PRETOOL_MATCHER: &str = ".*";

/// The Antigravity CLI's names for the CLI tools a `[harness.agy]` profile lists. The profile uses the Claude CLI's names
/// for the web tools (`WebSearch`, `WebFetch`); an entry that is already an `agy` tool name (lower case, underscores) is
/// kept; any other Claude-only name (`Read`, `Bash`, ...) means nothing to `agy` and is dropped, so it cannot widen the
/// gate by accident. No duplicates.
pub fn agy_native_tools(names: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for n in names {
        let mapped = match n.as_str() {
            "WebSearch" => Some("search_web".to_string()),
            "WebFetch" => Some("read_url_content".to_string()),
            x if !x.is_empty() && x.chars().all(|c| c.is_ascii_lowercase() || c == '_') => Some(x.to_string()),
            _ => None,
        };
        if let Some(m) = mapped.filter(|m| !out.contains(m)) {
            out.push(m);
        }
    }
    out
}

/// One decision the gate made, for the span's log.
#[derive(Debug, Clone, PartialEq)]
pub struct HookNote {
    pub tool: String,
    pub allowed: bool,
    /// The first useful argument (a path, a command, a query), shortened, for the log. Never a secret the model was not already given.
    pub summary: String,
    /// The gate's reason for a refusal (empty when allowed), for a forge probe's record (`specs/135` §14.9 item 2).
    pub reason: String,
    /// The call's argument names (never their values), at most [`MAX_NOTE_KEYS`], each cut to 40 characters.
    pub arg_keys: Vec<String>,
    /// The call's exact arguments, kept in memory only and never logged: an executed call the stream reports is matched to this
    /// decision by tool name and exact arguments when the carrier gives no call id (`specs/089` §20 rule 2).
    pub args: Value,
}

/// The most argument names a [`HookNote`] keeps.
pub const MAX_NOTE_KEYS: usize = 16;

/// A call's argument names, never their values: at most [`MAX_NOTE_KEYS`], each cut to 40 characters.
pub fn arg_keys(args: &Value) -> Vec<String> {
    args.as_object().map(|o| o.keys().take(MAX_NOTE_KEYS).map(|k| k.chars().take(40).collect()).collect()).unwrap_or_default()
}

/// A short, printable stand-in for a tool call's arguments.
fn summarize_args(args: &Value) -> String {
    let pick = ["CommandLine", "Path", "path", "query", "Query", "Url", "url", "TargetFile", "Prompt"].iter().find_map(|k| args[*k].as_str());
    pick.unwrap_or("").chars().take(200).collect()
}

/// What the bridge turned away on its own, before anything reached the span: calls for a tool the span was not offered
/// (a model that guessed a name, or a forged call) and connections that did not open with the span's token. Counts and
/// tool names only, never arguments; the span logs it once at its end (`harness.bridge_refused`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Refusals {
    pub not_offered: u32,
    /// The first few distinct tool names asked for, cut to 60 characters each.
    pub tools: Vec<String>,
    pub bad_connections: u32,
}

const MAX_REFUSED_NAMES: usize = 10;

impl Refusals {
    pub fn is_empty(&self) -> bool {
        self.not_offered == 0 && self.bad_connections == 0
    }
}

/// A running bridge. Dropping it stops the server and removes its directory.
pub struct Bridge {
    refusals: Arc<std::sync::Mutex<Refusals>>,
    dir: PathBuf,
    config_path: PathBuf,
    token: String,
    accept: tokio::task::JoinHandle<()>,
    program: PathBuf,
    connector_gate: Arc<std::sync::Mutex<Option<Arc<ConnectorGate>>>>,
}

fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(path)?;
    f.write_all(bytes)
}

/// `s` as one word for `sh -c`.
fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

pub fn random_hex(bytes: usize) -> std::io::Result<String> {
    let mut b = vec![0u8; bytes];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b.iter().map(|x| format!("{:02x}", x)).collect())
}

/// Gemini's function-calling validation rejects the whole request, and so the whole span, if any array in any tool's
/// schema has no `items` key; `items: {}` is accepted and claims nothing about the elements. Claude does not mind either way, so
/// this is applied only to `agy` spans and `agy` host `tools/list` (`specs/147 AC-6`).
pub(crate) fn with_array_items(schema: &mut Value) {
    match schema {
        Value::Object(map) => {
            if map.get("type").is_some_and(|t| t == "array" || t.as_array().is_some_and(|a| a.iter().any(|x| x == "array"))) && !map.contains_key("items") {
                map.insert("items".into(), json!({}));
            }
            for v in map.values_mut() {
                with_array_items(v);
            }
        }
        Value::Array(list) => list.iter_mut().for_each(with_array_items),
        _ => {}
    }
}

/// Map a Delphi tool to MCP's shape.
fn mcp_tool(d: &ToolDef, gemini: bool) -> Value {
    let mut schema = d.input_schema.clone();
    if gemini {
        with_array_items(&mut schema);
    }
    // `antigravity/alwaysLoad`: the Antigravity CLI loads a server's tools on demand, behind its generic `call_mcp_tool`,
    // unless the server marks them. Delphi's tools are the point of the seat, so they are offered directly by their own
    // names (which also lets a gate see which tool is being called). Other clients ignore the key.
    json!({"name": d.name, "description": d.description, "inputSchema": schema, "_meta": {"antigravity/alwaysLoad": true}})
}

impl Bridge {
    /// Listen for one span. `tools` are the only names `tools/call` will accept; `instructions` is shown to the model
    /// by the CLI as the server's own usage notes. `program` is what the CLI runs as the relay (the `delphi` executable).
    pub async fn start(tools: Vec<ToolDef>, instructions: String, program: &Path) -> std::io::Result<(Bridge, mpsc::Receiver<BridgeCall>)> {
        let (b, rx, _) = Bridge::start_gated(tools, instructions, program, None).await?;
        Ok((b, rx))
    }

    /// [`Bridge::start`], and with a [`HookPolicy`] the server also answers the `agy` gate hook and sends a [`HookNote`]
    /// for every decision.
    pub async fn start_gated(tools: Vec<ToolDef>, instructions: String, program: &Path, hook: Option<HookPolicy>) -> std::io::Result<(Bridge, mpsc::Receiver<BridgeCall>, mpsc::UnboundedReceiver<HookNote>)> {
        Bridge::start_with_reminder(tools, instructions, program, hook, None).await
    }

    /// [`Bridge::start_gated`], and with a `reminder` (`specs/085` §4) the reply to every call that ran carries it as a
    /// second content block, after the tool's own result.
    pub async fn start_with_reminder(tools: Vec<ToolDef>, instructions: String, program: &Path, hook: Option<HookPolicy>, reminder: Option<String>) -> std::io::Result<(Bridge, mpsc::Receiver<BridgeCall>, mpsc::UnboundedReceiver<HookNote>)> {
        // A unix socket path must fit in about 100 bytes, so the directory is short and sits in the temp dir.
        let mut base = std::env::temp_dir();
        if base.as_os_str().len() > 60 {
            base = PathBuf::from("/tmp");
        }
        let dir = base.join(format!("dlb-{}", random_hex(6)?));
        {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o700).create(&dir)?;
        }
        let socket = dir.join("b.sock");
        let listener = UnixListener::bind(&socket)?;
        let token = random_hex(32)?;
        let config_path = dir.join("mcp.json");
        let config = json!({"mcpServers": {SERVER_NAME: {"command": program.display().to_string(), "args": ["__mcp-bridge"], "env": {"DELPHI_BRIDGE_SOCKET": socket.display().to_string(), "DELPHI_BRIDGE_TOKEN": token}}}});
        {
            use std::os::unix::fs::OpenOptionsExt;
            let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&config_path)?;
            f.write_all(config.to_string().as_bytes())?;
        }
        let (tx, rx) = mpsc::channel::<BridgeCall>(16);
        let (notes, notes_rx) = mpsc::unbounded_channel::<HookNote>();
        let refusals = Arc::new(std::sync::Mutex::new(Refusals::default()));
        let connector_gate: Arc<std::sync::Mutex<Option<Arc<ConnectorGate>>>> = Arc::default();
        let shared = Arc::new(Shared { tools: tools.iter().map(|t| mcp_tool(t, hook.is_some())).collect(), names: tools.iter().map(|t| t.name.clone()).collect(), instructions, token: token.clone(), tx, hook, notes, refusals: refusals.clone(), reminder, connector_gate: connector_gate.clone() });
        let accept = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let shared = shared.clone();
                tokio::spawn(async move { serve(stream, shared).await });
            }
        });
        Ok((Bridge { refusals, dir, config_path, token, accept, program: program.to_path_buf(), connector_gate }, rx, notes_rx))
    }

    /// What the bridge turned away since the last call (see [`Refusals`]); the count starts again from nothing.
    pub fn take_refusals(&self) -> Refusals {
        std::mem::take(&mut *self.refusals.lock().unwrap())
    }

    /// Arm the Claude carrier's connector gate with the plan's evaluated bindings (§24.16 item 6).
    pub fn set_connector_gate(&self, gate: Arc<ConnectorGate>) {
        *self.connector_gate.lock().unwrap() = Some(gate);
    }

    /// The `PreToolUse` entry this bridge's settings carry: its matcher and its exact command. [`Self::claude_hook_settings`] writes it and
    /// the launch's proof (`pretooluse_in_force`) requires it back, by string equality, in the CLI's effective hooks.
    pub fn claude_pretooluse(&self, wait_secs: u64) -> (String, String) {
        let nonce = self.connector_gate.lock().unwrap().as_ref().map(|g| g.nonce.clone()).unwrap_or_default();
        (PRETOOL_MATCHER.to_string(), format!("DELPHI_HOOK_NONCE={} {}", sh_quote(&nonce), self.claude_hook_base(wait_secs)))
    }

    fn claude_hook_base(&self, wait_secs: u64) -> String {
        format!("DELPHI_BRIDGE_SOCKET={} DELPHI_BRIDGE_TOKEN={} DELPHI_HOOK_WAIT={} {} __claude-hook", sh_quote(&self.socket().display().to_string()), sh_quote(&self.token), wait_secs, sh_quote(&self.program.display().to_string()))
    }

    /// The `--settings` JSON that installs the Claude carrier's gate, merged into the operator's own settings (theirs are kept; this
    /// span's `PreToolUse` and `SessionStart` entries are added to any they have). `PreToolUse` fires in every permission mode, so the
    /// gate does not depend on the mode the launch runs in. `SessionStart` runs the same command in `ping` mode: its arrival is the
    /// proof, before any connector call, that the carrier loaded this settings object.
    pub fn claude_hook_settings(&self, existing: Option<&str>, wait_secs: u64) -> String {
        let mut root = existing.and_then(|s| serde_json::from_str::<Value>(s).ok()).filter(Value::is_object).unwrap_or_else(|| json!({}));
        let base = self.claude_hook_base(wait_secs);
        let timeout = wait_secs.saturating_add(10).max(15);
        if !root["hooks"].is_object() {
            root["hooks"] = json!({});
        }
        let nonce = self.connector_gate.lock().unwrap().as_ref().map(|g| g.nonce.clone()).unwrap_or_default();
        for (event, matcher, command) in [("PreToolUse", PRETOOL_MATCHER, self.claude_pretooluse(wait_secs).1), ("SessionStart", "", format!("DELPHI_HOOK_NONCE={} {base} ping", sh_quote(&nonce)))] {
            let list = &mut root["hooks"][event];
            if !list.is_array() {
                *list = json!([]);
            }
            let mut entry = json!({"hooks": [{"type": "command", "command": command, "timeout": timeout}]});
            if !matcher.is_empty() {
                entry["matcher"] = json!(matcher);
            }
            list.as_array_mut().expect("an array").push(entry);
        }
        root.to_string()
    }

    /// For the Antigravity CLI: write this span's `.agents/` into `dir`, a directory Delphi made for the span and the CLI
    /// will use as its working directory. `.agents/plugins/delphibridge/` is a plugin whose MCP server (`b`) is this bridge's
    /// relay (disjoint from any user-installed `delphi` plugin, `specs/147 AC-2`), and `.agents/hooks.json` has one
    /// `PreToolUse` hook, for every tool, that runs `delphi __agy-hook`. Nothing outside `dir` is touched, and an earlier
    /// span's `.agents/` (a dead socket and token) is replaced. Files are mode 0600 in directories of mode 0700, because
    /// they hold the span's token.
    pub fn write_agy_workspace(&self, dir: &Path) -> std::io::Result<()> {
        self.write_agy_workspace_waiting(dir, DEFAULT_HOOK_WAIT_SECS)
    }

    /// [`Self::write_agy_workspace`], with the hook allowed to wait `wait_secs` for the gate's answer. A Builder's hook can
    /// be held open by an approval card, so it waits as long as the card may stay up. AGY's hook `timeout` is set to
    /// `wait_secs + 10` (minimum 15 s) so `run_agy_hook`'s internal `wait_secs` deadline always emits an explicit deny before
    /// AGY can fail open (`specs/147 AC-3`).
    pub fn write_agy_workspace_waiting(&self, dir: &Path, wait_secs: u64) -> std::io::Result<()> {
        use std::os::unix::fs::DirBuilderExt;
        let agents = dir.join(".agents");
        let _ = std::fs::remove_dir_all(&agents);
        let plugin = agents.join("plugins").join(AGY_PLUGIN_NAME);
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&plugin)?;
        write_private(&plugin.join("plugin.json"), format!(r#"{{"name":"{AGY_PLUGIN_NAME}"}}"#).as_bytes())?;
        let agy_cfg = json!({"mcpServers": {AGY_SERVER_NAME: {"command": self.program.display().to_string(), "args": ["__mcp-bridge"], "env": {"DELPHI_BRIDGE_SOCKET": self.socket().display().to_string(), "DELPHI_BRIDGE_TOKEN": self.token}}}});
        write_private(&plugin.join("mcp_config.json"), agy_cfg.to_string().as_bytes())?;
        let command = format!("DELPHI_BRIDGE_SOCKET={} DELPHI_BRIDGE_TOKEN={} DELPHI_HOOK_WAIT={} {} __agy-hook", sh_quote(&self.socket().display().to_string()), sh_quote(&self.token), wait_secs, sh_quote(&self.program.display().to_string()));
        let agy_timeout = wait_secs.saturating_add(10).max(15);
        let hooks = json!({"delphi-gate": {"PreToolUse": [{"matcher": ".*", "hooks": [{"type": "command", "command": command, "timeout": agy_timeout}]}]}});
        write_private(&agents.join("hooks.json"), hooks.to_string().as_bytes())
    }

    /// The MCP config file to hand the CLI (`--mcp-config`).
    pub fn config_path(&self) -> &Path {
        &self.config_path
    }

    /// The span's token (tests connect with it).
    pub fn token(&self) -> &str {
        &self.token
    }

    pub fn socket(&self) -> PathBuf {
        self.dir.join("b.sock")
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.accept.abort();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

struct Shared {
    tools: Vec<Value>,
    names: Vec<String>,
    instructions: String,
    token: String,
    tx: mpsc::Sender<BridgeCall>,
    hook: Option<HookPolicy>,
    notes: mpsc::UnboundedSender<HookNote>,
    refusals: Arc<std::sync::Mutex<Refusals>>,
    /// The span's standing-limits reminder (`specs/085` §4): a second content block on the reply to a call that ran.
    reminder: Option<String>,
    /// §24.16 item 6: the Claude carrier's account-connector gate, set once the plan's bindings are known.
    connector_gate: Arc<std::sync::Mutex<Option<Arc<ConnectorGate>>>>,
}

/// What this launch's own report established, shared with the span's loop and the gate: set once, by the launch's own pre-objective
/// verification, and never from stored evidence.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LaunchFacts {
    /// `(server, status)` as this process reported them.
    pub servers: Vec<(String, String)>,
    /// Tool name to the identity this process reported for its connector: the only connector tools a call may name.
    pub verified: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>>,
    /// Another `PreToolUse` hook is in force on this launch (the CLI's effective settings list one besides ours), so it could rewrite a
    /// call's input after ours judged it: the hook's decisions are not reused at the permission path.
    pub other_pretooluse: bool,
}

/// A hash of a call's exact input, over its canonical JSON.
pub fn input_hash(input: &Value) -> String {
    let mut s = String::new();
    delphi_core::canonical::canonical_json(input, &mut s);
    blake3::hash(s.as_bytes()).to_hex().to_string()
}

/// This launch's verified connector facts; `None` until the launch has verified them (a call is then refused).
pub type ReportedServers = Arc<std::sync::Mutex<Option<LaunchFacts>>>;

/// The line a launch's own SessionStart hook prints on stderr (never stdout, which would enter the model's context) on proof.
pub const HOOK_NONCE_MARK: &str = "delphi-gate-nonce:";

/// What the hook decided for one tool-use id: `(tool, input hash, (allowed, why))`.
type DecidedCall = (String, String, (bool, String));

/// The fail-closed pre-effect gate of a Claude span's account connectors (§24.16 item 6), answered over the span's socket to the
/// carrier's `PreToolUse` hook, which fires in every permission mode. It holds the evaluated bindings and nothing else.
pub struct ConnectorGate {
    pub bindings: Vec<crate::plan::Binding>,
    /// What this launch verified from its own report, shared with the span's loop.
    pub servers: ReportedServers,
    /// This launch's own nonce, written only into this launch's settings: the ping must echo it.
    pub nonce: String,
    /// Set when this launch's `SessionStart` hook reached this server with this launch's nonce: the proof its hooks loaded.
    pub pinged: Arc<std::sync::atomic::AtomicBool>,
    /// `(tool, allowed, reason)` for each call the hook asked about, for the span's log.
    pub verdicts: std::sync::Mutex<Vec<(String, bool, String)>>,
    /// Where a call that passed the gate is put to the span's policy, in the hook (set by the launcher; none: the permission path decides).
    pub ask: std::sync::Mutex<Option<mpsc::Sender<ConnectorAsk>>>,
    /// What the hook's policy decided, by tool-use id, bound to the tool name and a hash of the exact input it judged: `(tool, input
    /// hash, (allowed, why))`. The permission path reuses it only for the same tool and the same input.
    pub decided: std::sync::Mutex<std::collections::HashMap<String, DecidedCall>>,
}

impl ConnectorGate {
    pub fn new(bindings: Vec<crate::plan::Binding>, servers: ReportedServers) -> ConnectorGate {
        let nonce = random_hex(16).unwrap_or_else(|_| format!("{:x}", std::process::id()));
        ConnectorGate { bindings, servers, nonce, pinged: Default::default(), verdicts: Default::default(), ask: Default::default(), decided: Default::default() }
    }

    /// Keep the hook's decision for a call, bound to its tool-use id, tool name and the hash of its exact input.
    pub fn record_decided(&self, tool_use_id: &str, tool: &str, input: &Value, verdict: (bool, String)) {
        self.decided.lock().unwrap().insert(tool_use_id.to_string(), (tool.to_string(), input_hash(input), verdict));
    }

    /// The decision the hook recorded for this tool-use id, taken once, and only for the same tool and the same input: a permission request
    /// whose tool or input differs (the CLI or another hook changed it) is decided again. When another `PreToolUse` hook is in force on this
    /// launch (it could rewrite the input after ours ran), nothing is reused and every permission request is decided again.
    pub fn take_decided(&self, tool_use_id: &str, tool: &str, input: &Value) -> Option<(bool, String)> {
        let kept = self.decided.lock().unwrap().remove(tool_use_id)?;
        let other_hook = self.servers.lock().unwrap().as_ref().is_some_and(|f| f.other_pretooluse);
        (!other_hook && kept.0 == tool && kept.1 == input_hash(input)).then_some(kept.2)
    }

    /// Does this tool name fall under the gate: any MCP call that is not Delphi's own (by exact prefix, so a lookalike is not), and the
    /// CLI's resource tools that reach MCP servers indirectly.
    pub fn applies(tool: &str) -> bool {
        let own = tool.len() >= TOOL_PREFIX.len() && tool.is_char_boundary(TOOL_PREFIX.len()) && tool[..TOOL_PREFIX.len()] == *TOOL_PREFIX;
        let lower = tool.to_ascii_lowercase();
        !own && (lower.starts_with("mcp__") || lower.contains("mcpresource"))
    }

    /// `Ok` lets the call go on to the carrier's own permission flow (it never grants by itself); `Err` is the refusal.
    pub fn verdict(&self, tool: &str, presented: &std::collections::BTreeMap<String, String>) -> Result<(), String> {
        if !Self::applies(tool) {
            return Ok(());
        }
        let facts = self.servers.lock().unwrap().clone();
        // Exact name, mapped to the identity this process reported for it; no verified facts (the launch has not verified) is a refusal.
        let out = match &facts {
            None => Err("this launch has not verified its connectors".to_string()),
            Some(f) => match f.verified.get(tool) {
                None => Err(format!("`{tool}` is not a connector this launch verified")),
                Some(_) => match crate::plan::gate_connector_call(&self.bindings, tool, Some(&f.servers), presented) {
                    crate::plan::ConnectorCall::Refused(why) => Err(why),
                    crate::plan::ConnectorCall::Bound(_) => Ok(()),
                },
            },
        };
        self.verdicts.lock().unwrap().push((tool.chars().take(120).collect(), out.is_ok(), out.as_ref().err().cloned().unwrap_or_default()));
        out
    }
}

fn same_token(a: &str, b: &str) -> bool {
    // Hash both so the comparison does not depend on where the strings first differ.
    blake3::hash(a.as_bytes()) == blake3::hash(b.as_bytes())
}

async fn serve(stream: UnixStream, shared: Arc<Shared>) {
    let (r, w) = stream.into_split();
    let writer = Arc::new(Mutex::new(w));
    let mut lines = BufReader::new(r);
    let mut buf = String::new();
    // The first line is the token and nothing else.
    match lines.read_line(&mut buf).await {
        Ok(n) if n > 0 && n < 256 && serde_json::from_str::<Value>(&buf).ok().and_then(|v| v["token"].as_str().map(|t| same_token(t, &shared.token))).unwrap_or(false) => {}
        // Nothing legitimate opens a connection and then fails to say who it is; a connection that closes before saying anything is not counted.
        Ok(0) | Err(_) => return,
        _ => {
            let mut r = shared.refusals.lock().unwrap();
            r.bad_connections = r.bad_connections.saturating_add(1);
            return;
        }
    }
    loop {
        buf.clear();
        match lines.read_line(&mut buf).await {
            Ok(0) | Err(_) => return,
            Ok(n) if n > MAX_LINE => return,
            Ok(_) => {}
        }
        let Ok(req) = serde_json::from_str::<Value>(&buf) else { continue };
        let (shared, writer) = (shared.clone(), writer.clone());
        // Each request on its own task: a slow tool call must not hold up a `ping` behind it.
        tokio::spawn(async move {
            if let Some(resp) = handle(&shared, &req).await {
                let mut line = resp.to_string();
                line.push('\n');
                let mut w = writer.lock().await;
                let _ = w.write_all(line.as_bytes()).await;
                let _ = w.flush().await;
            }
        });
    }
}

fn error(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// One JSON-RPC request. `None` for a notification, which has no answer.
async fn handle(shared: &Shared, req: &Value) -> Option<Value> {
    let id = req.get("id").filter(|v| !v.is_null())?.clone();
    let method = req["method"].as_str().unwrap_or("");
    Some(match method {
        "initialize" => {
            let version = req["params"]["protocolVersion"].as_str().unwrap_or(DEFAULT_PROTOCOL);
            json!({"jsonrpc": "2.0", "id": id, "result": {"protocolVersion": version, "capabilities": {"tools": {}}, "serverInfo": {"name": SERVER_NAME, "version": env!("CARGO_PKG_VERSION")}, "instructions": shared.instructions}})
        }
        "ping" => json!({"jsonrpc": "2.0", "id": id, "result": {}}),
        "tools/list" => json!({"jsonrpc": "2.0", "id": id, "result": {"tools": shared.tools}}),
        "tools/call" => {
            let name = req["params"]["name"].as_str().unwrap_or("").to_string();
            let call_id = req["params"]["_meta"]["claudecode/toolUseId"].as_str().unwrap_or("").to_string();
            let mut ran = false;
            let content = if !shared.names.contains(&name) {
                let mut r = shared.refusals.lock().unwrap();
                r.not_offered = r.not_offered.saturating_add(1);
                let shown: String = name.chars().take(60).collect();
                if r.tools.len() < MAX_REFUSED_NAMES && !r.tools.contains(&shown) {
                    r.tools.push(shown);
                }
                drop(r);
                ToolResult { content: format!("`{}` is not one of the tools Delphi offered this task", name), is_error: true }
            } else {
                let (reply, rx) = oneshot::channel();
                let args = req["params"].get("arguments").cloned().unwrap_or_else(|| json!({}));
                if shared.tx.send(BridgeCall { name, args, call_id, reply }).await.is_err() {
                    ToolResult { content: "this task has ended; the tool was not run".into(), is_error: true }
                } else {
                    match rx.await {
                        Ok(r) => {
                            ran = true;
                            r
                        }
                        Err(_) => ToolResult { content: "this task ended before the tool finished".into(), is_error: true },
                    }
                }
            };
            let mut text = content.content;
            let total = text.chars().count();
            if total > MAX_REPLY_CHARS {
                // Fixed words and two numbers: the note says what was left out and how to ask for less, and repeats nothing of the result.
                text = text.chars().take(MAX_REPLY_CHARS).collect::<String>() + &format!("\n[cut: the bridge returns at most {} characters of a result and this one had {}; ask for less, such as a smaller `limit`, a narrower query or `detail: concise`]", MAX_REPLY_CHARS, total);
            }
            // The reminder is the last block and is added after the size cut, so a long result cannot push it out.
            let mut blocks = vec![json!({"type": "text", "text": text})];
            if let (true, Some(r)) = (ran, &shared.reminder) {
                blocks.push(json!({"type": "text", "text": r}));
            }
            json!({"jsonrpc": "2.0", "id": id, "result": {"content": blocks, "isError": content.is_error}})
        }
        // The Antigravity CLI's `PreToolUse` gate asks whether a tool call may run (`run_agy_hook`).
        "delphi/hook" => match &shared.hook {
            Some(policy) => {
                let call = &req["params"]["toolCall"];
                let tool = call["name"].as_str().unwrap_or("");
                let (mut allowed, mut reason) = policy.decide_call(tool, &call["args"]);
                if let (false, Some(ask), true, true) = (allowed, &policy.ask, AGY_BUILDER_TOOLS.contains(&tool), policy.builder_files) {
                    let (reply, answer) = oneshot::channel();
                    (allowed, reason) = if ask.send(HookAsk { tool: tool.to_string(), args: call["args"].clone(), reply }).await.is_err() {
                        (false, "denied by Delphi: this task has ended".to_string())
                    } else {
                        answer.await.unwrap_or((false, "denied by Delphi: this task ended before the call was judged".to_string()))
                    };
                }
                let _ = shared.notes.send(HookNote { tool: tool.to_string(), allowed, summary: summarize_args(&call["args"]), reason: if allowed { String::new() } else { reason.chars().take(300).collect() }, arg_keys: arg_keys(&call["args"]), args: call["args"].clone() });
                json!({"jsonrpc": "2.0", "id": id, "result": {"decision": if allowed { "allow" } else { "deny" }, "reason": reason}})
            }
            None => error(&id, -32601, "this task has no gate"),
        },
        // The Claude carrier's `PreToolUse` connector gate (`run_claude_hook`); a span with no gate answers a refusal, never a pass.
        "delphi/connector-gate" => {
            let gate = shared.connector_gate.lock().unwrap().clone();
            let tool = req["params"]["tool"].as_str().unwrap_or("");
            let (allowed, reason) = match (gate, tool.is_empty()) {
                (_, true) => (false, "the call names no tool".to_string()),
                (None, _) => (false, "this task has no connector gate".to_string()),
                (Some(g), _) => {
                    let presented: std::collections::BTreeMap<String, String> = req["params"]["identity"].as_object().map(|o| o.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()).unwrap_or_default();
                    match g.verdict(tool, &presented) {
                        Ok(()) => {
                            // Delphi's per-call policy runs here, before the call, whether or not the CLI ever asks for permission.
                            let tx = g.ask.lock().unwrap().clone();
                            match tx {
                                None => (true, String::new()),
                                Some(tx) => {
                                    let (reply, answer) = oneshot::channel();
                                    let ask = ConnectorAsk { tool: tool.to_string(), input: req["params"]["input"].clone(), tool_use_id: req["params"]["tool_use_id"].as_str().map(String::from), identity: presented, reply };
                                    if tx.send(ask).await.is_err() {
                                        (false, "the span's policy is no longer running".to_string())
                                    } else {
                                        answer.await.unwrap_or((false, "the span's policy did not answer".to_string()))
                                    }
                                }
                            }
                        }
                        Err(why) => (false, why),
                    }
                }
            };
            json!({"jsonrpc": "2.0", "id": id, "result": {"decision": if allowed { "allow" } else { "deny" }, "reason": reason}})
        }
        "delphi/hook-ping" => {
            // Only this launch's nonce proves this launch's hooks ran: another process, or a copy of the settings, has none.
            let said = req["params"]["nonce"].as_str().unwrap_or("");
            let mut ok = false;
            if let Some(g) = shared.connector_gate.lock().unwrap().as_ref() {
                ok = !said.is_empty() && same_token(said, &g.nonce);
                if ok {
                    g.pinged.store(true, std::sync::atomic::Ordering::SeqCst);
                }
            }
            if ok {
                json!({"jsonrpc": "2.0", "id": id, "result": {}})
            } else {
                error(&id, -32602, "not this launch's nonce")
            }
        }
        // The CLI probes with methods of newer protocol revisions (`server/discover`); the right answer is "no such method".
        _ => error(&id, -32601, "method not found"),
    })
}

/// `delphi __mcp-bridge`: the relay the CLI starts as its MCP server. It connects to the span's socket
/// (`DELPHI_BRIDGE_SOCKET`, or `--socket <path>`), sends the token from `DELPHI_BRIDGE_TOKEN`, and copies lines both
/// ways. Exit code 0 when either side closes. The command line is the same for every span, so an administrator who
/// allows MCP servers by command (`allowedMcpServers` with `serverCommand`) can pin it once.
pub fn run_relay(args: &[String]) -> i32 {
    let socket = args.iter().position(|a| a == "--socket").and_then(|i| args.get(i + 1)).cloned().or_else(|| std::env::var("DELPHI_BRIDGE_SOCKET").ok()).filter(|s| !s.is_empty());
    let token = std::env::var("DELPHI_BRIDGE_TOKEN").unwrap_or_default();
    let (Some(socket), false) = (socket, token.is_empty()) else {
        eprintln!("usage: delphi __mcp-bridge (with DELPHI_BRIDGE_SOCKET and DELPHI_BRIDGE_TOKEN set)");
        return 2;
    };
    // SAFETY: single-threaded here; the child tools the CLI runs never inherit the token.
    unsafe { std::env::remove_var("DELPHI_BRIDGE_TOKEN") };
    let mut stream = match std::os::unix::net::UnixStream::connect(&socket) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("cannot reach the Delphi bridge: {}", e);
            delphi_core::elog::error("tool", "bridge_unreachable", "the tool bridge relay could not reach the span's server", serde_json::json!({"kind": format!("{:?}", e.kind())}));
            return 1;
        }
    };
    if stream.write_all(format!("{}\n", json!({"token": token})).as_bytes()).is_err() {
        return 1;
    }
    let mut up = match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return 1,
    };
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut std::io::stdin().lock(), &mut up);
        // The CLI closed its end: let the server see EOF.
        let _ = up.shutdown(std::net::Shutdown::Write);
    });
    let mut out = std::io::stdout().lock();
    let mut chunk = [0u8; 8192];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return 0,
            Ok(n) => {
                if out.write_all(&chunk[..n]).is_err() || out.flush().is_err() {
                    return 0;
                }
            }
        }
    }
}

/// `delphi __agy-hook`: the `PreToolUse` hook the Antigravity CLI runs before every tool call. It reads the call (JSON on
/// stdin), asks the span's server over its socket (`DELPHI_BRIDGE_SOCKET`, `DELPHI_BRIDGE_TOKEN`) and prints the decision
/// as the CLI expects it. It holds no policy of its own. Because `agy 1.5.27` fails **open** on non-zero exit, empty stdout,
/// or hook timeout (`specs/147` §9 P8), the entire execution (stdin read, JSON parse, socket connect/write/read) runs inside
/// a worker thread bounded by `DELPHI_HOOK_WAIT` and wrapped in `catch_unwind`, always printing an explicit `{"decision":"deny"}`
/// and exiting 0 on any error, panic, EOF, or deadline (`specs/147 AC-3`).
pub fn run_agy_hook() -> i32 {
    let wait_secs = std::env::var("DELPHI_HOOK_WAIT").ok().and_then(|v| v.parse::<u64>().ok()).filter(|s| (1..=86_400).contains(s)).unwrap_or(DEFAULT_HOOK_WAIT_SECS);
    let socket = std::env::var("DELPHI_BRIDGE_SOCKET").ok().filter(|s| !s.is_empty());
    let token = std::env::var("DELPHI_BRIDGE_TOKEN").unwrap_or_default();
    let out = run_agy_hook_io(std::io::stdin(), socket, token, std::time::Duration::from_secs(wait_secs));
    let mut so = std::io::stdout().lock();
    let _ = writeln!(so, "{out}").and_then(|_| so.flush());
    0
}

fn agy_hook_reply(decision: &str, reason: &str) -> Value {
    json!({"decision": decision, "reason": reason})
}

fn agy_hook_deny(why: &str) -> Value {
    agy_hook_reply("deny", &format!("denied by Delphi: {why}"))
}

fn run_agy_hook_io<R: Read + Send + 'static>(stdin: R, socket: Option<String>, token: String, wait: std::time::Duration) -> Value {
    let (tx, rx) = std::sync::mpsc::channel::<Value>();
    std::thread::spawn(move || {
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
            let mut payload = String::new();
            if stdin.take(1 << 20).read_to_string(&mut payload).is_err() {
                return agy_hook_deny("the tool call could not be read");
            }
            let Ok(params) = serde_json::from_str::<Value>(&payload) else {
                return agy_hook_deny("the tool call was not valid JSON");
            };
            let Some(socket) = socket.filter(|s| !s.is_empty()) else {
                return agy_hook_deny("this task's gate is not configured");
            };
            let Ok(mut stream) = std::os::unix::net::UnixStream::connect(&socket) else {
                return agy_hook_deny("the gate could not be reached");
            };
            let _ = stream.set_read_timeout(Some(wait));
            let _ = stream.set_write_timeout(Some(wait));
            let request = json!({"jsonrpc": "2.0", "id": 1, "method": "delphi/hook", "params": params});
            if stream.write_all(format!("{}\n{}\n", json!({"token": token}), request).as_bytes()).is_err() {
                return agy_hook_deny("the gate could not be reached");
            }
            let mut line = String::new();
            if std::io::BufRead::read_line(&mut std::io::BufReader::new(&stream), &mut line).is_err() {
                return agy_hook_deny("the gate did not answer");
            }
            match serde_json::from_str::<Value>(&line) {
                Ok(v) if v["result"]["decision"] == "allow" => agy_hook_reply("allow", ""),
                Ok(v) => agy_hook_deny(v["result"]["reason"].as_str().map(|r| r.trim_start_matches("denied by Delphi: ")).filter(|r| !r.is_empty()).unwrap_or("the gate refused it")),
                Err(_) => agy_hook_deny("the gate's answer was not understood"),
            }
        }));
        let out = res.unwrap_or_else(|_| agy_hook_deny("the gate panicked"));
        let _ = tx.send(out);
    });
    match rx.recv_timeout(wait) {
        Ok(v) => v,
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => agy_hook_deny("the gate timed out"),
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => agy_hook_deny("the gate stopped unexpectedly"),
    }
}

/// `delphi __claude-hook [ping]`: the hook the Claude CLI runs for the span's account-connector gate (§24.16 item 6). `PreToolUse` mode
/// reads the call (JSON on stdin: `tool_name`), asks the span's server over its socket and exits 0 to let the carrier's own permission
/// flow go on, or exits 2 with the reason on stderr, which the carrier treats as a block in every permission mode. Any failure (an
/// unreadable call, an unreachable server, a deadline, a panic) is exit 2: it holds no policy of its own and never passes by default.
/// `ping` mode (the `SessionStart` entry) tells the server the settings loaded, and always exits 0.
pub fn run_claude_hook(args: &[String]) -> i32 {
    let wait = std::time::Duration::from_secs(std::env::var("DELPHI_HOOK_WAIT").ok().and_then(|v| v.parse::<u64>().ok()).filter(|s| (1..=86_400).contains(s)).unwrap_or(DEFAULT_HOOK_WAIT_SECS));
    let socket = std::env::var("DELPHI_BRIDGE_SOCKET").ok().filter(|s| !s.is_empty());
    let token = std::env::var("DELPHI_BRIDGE_TOKEN").unwrap_or_default();
    let ping = args.first().map(String::as_str) == Some("ping");
    let nonce = std::env::var("DELPHI_HOOK_NONCE").unwrap_or_default();
    match run_claude_hook_io(std::io::stdin(), socket, token, nonce.clone(), wait, ping) {
        Ok(()) => {
            // Proof for the launching process, which reads it from its own stream's `hook_response` stderr; never stdout (model context).
            if ping {
                eprintln!("{HOOK_NONCE_MARK}{nonce}");
            }
            0
        }
        Err(why) => {
            eprintln!("denied by Delphi: {why}");
            if ping {
                0
            } else {
                2
            }
        }
    }
}

fn run_claude_hook_io<R: Read + Send + 'static>(stdin: R, socket: Option<String>, token: String, nonce: String, wait: std::time::Duration, ping: bool) -> Result<(), String> {
    let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
    std::thread::spawn(move || {
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || -> Result<(), String> {
            let mut payload = String::new();
            stdin.take(1 << 20).read_to_string(&mut payload).map_err(|_| "the tool call could not be read".to_string())?;
            let call: Value = serde_json::from_str(&payload).map_err(|_| "the tool call was not valid JSON".to_string())?;
            let socket = socket.ok_or_else(|| "this task's gate is not configured".to_string())?;
            let mut stream = std::os::unix::net::UnixStream::connect(&socket).map_err(|_| "the gate could not be reached".to_string())?;
            let _ = stream.set_read_timeout(Some(wait));
            let _ = stream.set_write_timeout(Some(wait));
            let request = if ping { json!({"jsonrpc": "2.0", "id": 1, "method": "delphi/hook-ping", "params": {"nonce": nonce}}) } else { json!({"jsonrpc": "2.0", "id": 1, "method": "delphi/connector-gate", "params": {"tool": call["tool_name"], "tool_use_id": call.get("tool_use_id").cloned().unwrap_or(Value::Null), "input": call.get("tool_input").cloned().unwrap_or(Value::Null), "identity": call.get("connector_identity").or_else(|| call.get("identity")).cloned().unwrap_or(Value::Null)}}) };
            stream.write_all(format!("{}\n{}\n", json!({"token": token}), request).as_bytes()).map_err(|_| "the gate could not be reached".to_string())?;
            let mut line = String::new();
            std::io::BufRead::read_line(&mut std::io::BufReader::new(&stream), &mut line).map_err(|_| "the gate did not answer".to_string())?;
            let v: Value = serde_json::from_str(&line).map_err(|_| "the gate's answer was not understood".to_string())?;
            if ping {
                return if v["result"].is_object() { Ok(()) } else { Err("the gate did not answer the ping".into()) };
            }
            match v["result"]["decision"].as_str() {
                Some("allow") => Ok(()),
                _ => Err(v["result"]["reason"].as_str().filter(|r| !r.is_empty()).unwrap_or("the gate refused it").to_string()),
            }
        }));
        let _ = tx.send(res.unwrap_or_else(|_| Err("the gate panicked".into())));
    });
    rx.recv_timeout(wait).unwrap_or_else(|_| Err("the gate timed out".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;

    fn defs() -> Vec<ToolDef> {
        vec![ToolDef { name: "timer".into(), description: "Wake me later.".into(), input_schema: json!({"type": "object", "properties": {"note": {"type": "string"}}}) }]
    }

    async fn client(b: &Bridge, token: &str) -> (BufReader<tokio::net::unix::OwnedReadHalf>, tokio::net::unix::OwnedWriteHalf) {
        let (r, mut w) = UnixStream::connect(b.socket()).await.unwrap().into_split();
        w.write_all(format!("{}\n", json!({"token": token})).as_bytes()).await.unwrap();
        (BufReader::new(r), w)
    }

    async fn ask(r: &mut BufReader<tokio::net::unix::OwnedReadHalf>, w: &mut tokio::net::unix::OwnedWriteHalf, req: Value) -> Value {
        w.write_all(format!("{}\n", req).as_bytes()).await.unwrap();
        let mut line = String::new();
        r.read_line(&mut line).await.unwrap();
        serde_json::from_str(&line).unwrap()
    }

    #[tokio::test]
    async fn the_handshake_lists_the_offered_tools_and_refuses_unknown_methods_politely() {
        let (b, _rx) = Bridge::start(defs(), "Use `timer` to wait.".into(), Path::new("/x/delphi")).await.unwrap();
        let (mut r, mut w) = client(&b, b.token()).await;
        let init = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-11-25", "capabilities": {}}})).await;
        assert_eq!((init["result"]["protocolVersion"].as_str(), init["result"]["serverInfo"]["name"].as_str(), init["result"]["instructions"].as_str()), (Some("2025-11-25"), Some("delphi"), Some("Use `timer` to wait.")));
        w.write_all(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n").await.unwrap();
        let probe = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": "server-discover-probe-1", "method": "server/discover"})).await;
        assert_eq!((probe["id"].as_str(), probe["error"]["code"].as_i64()), (Some("server-discover-probe-1"), Some(-32601)));
        let list = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"})).await;
        assert_eq!(list["result"]["tools"][0]["name"], "timer");
        assert_eq!(list["result"]["tools"][0]["inputSchema"]["type"], "object");
        assert_eq!(list["result"]["tools"][0]["_meta"]["antigravity/alwaysLoad"], true, "agy offers the tool directly, by its own name, instead of behind call_mcp_tool");
        assert!(ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 3, "method": "ping"})).await["result"].is_object());
    }

    #[tokio::test]
    async fn a_tool_call_reaches_the_span_loop_and_its_result_goes_back_to_the_cli() {
        let (b, mut rx) = Bridge::start(defs(), String::new(), Path::new("/x/delphi")).await.unwrap();
        let (mut r, mut w) = client(&b, b.token()).await;
        let span = tokio::spawn(async move {
            let call = rx.recv().await.expect("a call");
            assert_eq!((call.name.as_str(), call.args["note"].as_str(), call.call_id.as_str()), ("timer", Some("check CI"), "toolu_1"));
            call.reply.send(ToolResult { content: "set for 12:00".into(), is_error: false }).unwrap();
        });
        let resp = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": {"name": "timer", "arguments": {"note": "check CI"}, "_meta": {"claudecode/toolUseId": "toolu_1"}}})).await;
        span.await.unwrap();
        assert_eq!((resp["id"].as_i64(), resp["result"]["content"][0]["text"].as_str(), resp["result"]["isError"].as_bool()), (Some(9), Some("set for 12:00"), Some(false)));
    }

    #[tokio::test]
    async fn a_tool_that_was_not_offered_is_refused_without_reaching_the_span() {
        let (b, mut rx) = Bridge::start(defs(), String::new(), Path::new("/x/delphi")).await.unwrap();
        let (mut r, mut w) = client(&b, b.token()).await;
        let resp = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "write_file", "arguments": {}}})).await;
        assert_eq!(resp["result"]["isError"], true);
        assert!(resp["result"]["content"][0]["text"].as_str().unwrap().contains("not one of the tools"));
        assert!(rx.try_recv().is_err(), "nothing was queued for the span");
    }

    #[tokio::test]
    async fn a_connection_without_the_span_token_gets_nothing_and_is_closed() {
        let (b, _rx) = Bridge::start(defs(), String::new(), Path::new("/x/delphi")).await.unwrap();
        let (r, mut w) = UnixStream::connect(b.socket()).await.unwrap().into_split();
        w.write_all(b"{\"token\":\"wrong\"}\n{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/list\"}\n").await.unwrap();
        let mut rest = Vec::new();
        BufReader::new(r).read_to_end(&mut rest).await.unwrap();
        assert!(rest.is_empty(), "a wrong token is answered with silence, not with the tool list");
    }

    #[tokio::test]
    async fn the_socket_directory_is_private_and_removed_with_the_bridge() {
        use std::os::unix::fs::PermissionsExt;
        let (b, _rx) = Bridge::start(defs(), String::new(), Path::new("/x/delphi")).await.unwrap();
        let dir = b.dir.clone();
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        assert_eq!(std::fs::metadata(b.config_path()).unwrap().permissions().mode() & 0o777, 0o600);
        let cfg: Value = serde_json::from_str(&std::fs::read_to_string(b.config_path()).unwrap()).unwrap();
        assert_eq!(cfg["mcpServers"]["delphi"]["args"], json!(["__mcp-bridge"]), "the same command line for every span, so an administrator can allow it once by command");
        assert_eq!(cfg["mcpServers"]["delphi"]["env"]["DELPHI_BRIDGE_SOCKET"], b.socket().display().to_string());
        assert_eq!(cfg["mcpServers"]["delphi"]["env"]["DELPHI_BRIDGE_TOKEN"], b.token());
        drop(b);
        assert!(!dir.exists());
    }

    #[tokio::test]
    async fn a_call_after_the_span_ended_is_answered_with_an_error_not_a_hang() {
        let (b, rx) = Bridge::start(defs(), String::new(), Path::new("/x/delphi")).await.unwrap();
        drop(rx);
        let (mut r, mut w) = client(&b, b.token()).await;
        let resp = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "timer", "arguments": {}}})).await;
        assert_eq!(resp["result"]["isError"], true);
    }

    #[tokio::test]
    async fn a_notification_gets_no_reply_and_a_line_that_is_not_json_is_skipped_without_closing_the_connection() {
        let (b, _rx) = Bridge::start(defs(), String::new(), Path::new("/x/delphi")).await.unwrap();
        let (mut r, mut w) = client(&b, b.token()).await;
        w.write_all(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\nthis is not json\n{\"jsonrpc\":\"2.0\",\"id\":null,\"method\":\"ping\"}\n").await.unwrap();
        // None of those three lines is answered (a notification, garbage, and a null id are not requests), so the first
        // line back is the answer to the ping that follows.
        let pong = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 7, "method": "ping"})).await;
        assert_eq!(pong["id"], 7, "{}", pong);
    }

    #[tokio::test]
    async fn a_slow_tool_call_does_not_hold_up_a_ping_and_each_reply_carries_its_own_id() {
        let (b, mut rx) = Bridge::start(defs(), String::new(), Path::new("/x/delphi")).await.unwrap();
        let (mut r, mut w) = client(&b, b.token()).await;
        w.write_all(format!("{}\n", json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "timer", "arguments": {}}})).as_bytes()).await.unwrap();
        let held = rx.recv().await.expect("the call reached the span");
        // The call is waiting for an approval card, say. The CLI's ping is answered meanwhile.
        let pong = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 2, "method": "ping"})).await;
        assert_eq!(pong["id"], 2);
        held.reply.send(ToolResult { content: "late".into(), is_error: false }).unwrap();
        let mut line = String::new();
        r.read_line(&mut line).await.unwrap();
        let late: Value = serde_json::from_str(&line).unwrap();
        assert_eq!((late["id"].as_i64(), late["result"]["content"][0]["text"].as_str()), (Some(1), Some("late")));
    }

    #[tokio::test]
    async fn many_clients_at_once_each_get_the_answer_to_their_own_call() {
        let (b, mut rx) = Bridge::start(defs(), String::new(), Path::new("/x/delphi")).await.unwrap();
        let span = tokio::spawn(async move {
            // Answer in reverse arrival order, so a bridge that paired replies by position would swap them.
            let mut calls = Vec::new();
            while calls.len() < 8 {
                calls.push(rx.recv().await.expect("a call"));
            }
            for call in calls.into_iter().rev() {
                let note = call.args["note"].as_str().unwrap().to_string();
                call.reply.send(ToolResult { content: format!("echo {}", note), is_error: false }).unwrap();
            }
        });
        let mut clients = Vec::new();
        for i in 0..8 {
            let (mut r, mut w) = client(&b, b.token()).await;
            clients.push(tokio::spawn(async move {
                let resp = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 100 + i, "method": "tools/call", "params": {"name": "timer", "arguments": {"note": format!("n{}", i)}}})).await;
                (i, resp)
            }));
        }
        for c in clients {
            let (i, resp) = c.await.unwrap();
            assert_eq!((resp["id"].as_i64(), resp["result"]["content"][0]["text"].as_str()), (Some(100 + i), Some(format!("echo n{}", i).as_str())));
        }
        span.await.unwrap();
    }

    #[tokio::test]
    async fn a_reply_longer_than_the_limit_is_cut_with_a_note_so_one_result_cannot_fill_the_clis_context() {
        let (b, mut rx) = Bridge::start(defs(), String::new(), Path::new("/x/delphi")).await.unwrap();
        let (mut r, mut w) = client(&b, b.token()).await;
        let span = tokio::spawn(async move {
            let call = rx.recv().await.unwrap();
            call.reply.send(ToolResult { content: "é".repeat(MAX_REPLY_CHARS + 50), is_error: false }).unwrap();
        });
        let resp = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "timer", "arguments": {}}})).await;
        span.await.unwrap();
        let text = resp["result"]["content"][0]["text"].as_str().unwrap();
        let want = format!("[cut: the bridge returns at most {} characters of a result and this one had {}; ask for less, such as a smaller `limit`, a narrower query or `detail: concise`]", MAX_REPLY_CHARS, MAX_REPLY_CHARS + 50);
        assert!(text.ends_with(&want), "{}", text.chars().rev().take(160).collect::<String>().chars().rev().collect::<String>());
        assert_eq!(text.chars().filter(|c| *c == 'é').count(), MAX_REPLY_CHARS, "cut on a character, never inside one");
    }

    #[tokio::test]
    async fn a_call_with_no_arguments_reaches_the_span_as_an_empty_object_and_with_no_call_id() {
        let (b, mut rx) = Bridge::start(defs(), String::new(), Path::new("/x/delphi")).await.unwrap();
        let (mut r, mut w) = client(&b, b.token()).await;
        let span = tokio::spawn(async move {
            let call = rx.recv().await.unwrap();
            let seen = (call.args.clone(), call.call_id.clone());
            call.reply.send(ToolResult { content: "ok".into(), is_error: false }).unwrap();
            seen
        });
        ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "timer"}})).await;
        assert_eq!(span.await.unwrap(), (json!({}), String::new()));
    }

    #[tokio::test]
    async fn a_span_that_drops_the_call_without_answering_gives_the_cli_an_error_not_a_hang() {
        let (b, mut rx) = Bridge::start(defs(), String::new(), Path::new("/x/delphi")).await.unwrap();
        let (mut r, mut w) = client(&b, b.token()).await;
        let span = tokio::spawn(async move { drop(rx.recv().await.unwrap()) });
        let resp = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "timer", "arguments": {}}})).await;
        span.await.unwrap();
        assert_eq!(resp["result"]["isError"], true);
        assert!(resp["result"]["content"][0]["text"].as_str().unwrap().contains("ended before the tool finished"));
    }

    #[tokio::test]
    async fn a_request_line_over_the_limit_closes_the_connection_and_the_bridge_keeps_serving_others() {
        let (b, _rx) = Bridge::start(defs(), String::new(), Path::new("/x/delphi")).await.unwrap();
        let (mut r, mut w) = client(&b, b.token()).await;
        let mut huge = vec![b'x'; MAX_LINE + 10];
        huge.push(b'\n');
        let _ = w.write_all(&huge).await; // the server may close while this is still being written
        let mut rest = Vec::new();
        let _ = r.read_to_end(&mut rest).await;
        assert!(rest.is_empty(), "no answer to a line that size");
        let (mut r2, mut w2) = client(&b, b.token()).await;
        assert!(ask(&mut r2, &mut w2, json!({"jsonrpc": "2.0", "id": 1, "method": "ping"})).await["result"].is_object());
    }

    #[tokio::test]
    async fn a_first_line_that_is_not_just_the_token_closes_the_connection_in_silence() {
        let (b, _rx) = Bridge::start(defs(), String::new(), Path::new("/x/delphi")).await.unwrap();
        let long = format!("{}\n", json!({"token": b.token(), "padding": "x".repeat(300)}));
        for first in [long, "not json\n".to_string(), "{\"nope\":1}\n".to_string(), "{\"token\":17}\n".to_string()] {
            let (r, mut w) = UnixStream::connect(b.socket()).await.unwrap().into_split();
            w.write_all(first.as_bytes()).await.unwrap();
            w.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n").await.unwrap();
            let mut rest = Vec::new();
            BufReader::new(r).read_to_end(&mut rest).await.unwrap();
            assert!(rest.is_empty(), "answered {:?}: {}", first.chars().take(30).collect::<String>(), String::from_utf8_lossy(&rest));
        }
    }

    #[tokio::test]
    async fn calls_for_tools_that_were_not_offered_are_counted_by_name_once_each_and_bounded_and_taking_them_starts_again() {
        let (b, _rx) = Bridge::start(defs(), String::new(), Path::new("/x/delphi")).await.unwrap();
        let (mut r, mut w) = client(&b, b.token()).await;
        assert!(b.take_refusals().is_empty());
        for (i, name) in ["write_file", "write_file", "write_file"].iter().chain(["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"].iter()).enumerate() {
            ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": i, "method": "tools/call", "params": {"name": name, "arguments": {"secret": "never recorded"}}})).await;
        }
        ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 99, "method": "tools/call", "params": {"name": "x".repeat(200), "arguments": {}}})).await;
        let got = b.take_refusals();
        assert_eq!(got.not_offered, 16, "every refused call is counted");
        assert_eq!(got.tools.len(), MAX_REFUSED_NAMES, "but only the first few distinct names are kept");
        assert_eq!(got.tools[0], "write_file");
        assert_eq!(got.tools.iter().filter(|t| *t == "write_file").count(), 1, "a name once, however often it was asked for");
        assert!(!format!("{:?}", got).contains("never recorded"), "arguments are never kept");
        assert!(b.take_refusals().is_empty(), "taking resets the count");
        // The offered tool is not a refusal.
        ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 1, "method": "ping"})).await;
        assert!(b.take_refusals().is_empty());
    }

    #[tokio::test]
    async fn a_name_cut_to_sixty_characters_is_what_is_kept_of_a_refused_tool() {
        let (b, _rx) = Bridge::start(defs(), String::new(), Path::new("/x/delphi")).await.unwrap();
        let (mut r, mut w) = client(&b, b.token()).await;
        ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": "ü".repeat(200), "arguments": {}}})).await;
        assert_eq!(b.take_refusals().tools, vec!["ü".repeat(60)]);
    }

    #[tokio::test]
    async fn connections_that_do_not_open_with_the_token_are_counted_but_one_that_just_closes_is_not() {
        let (b, _rx) = Bridge::start(defs(), String::new(), Path::new("/x/delphi")).await.unwrap();
        // A wrong token, a first line that is not JSON, and one that is far too long.
        for first in ["{\"token\":\"wrong\"}\n".to_string(), "hello\n".to_string(), format!("{}\n", "x".repeat(400))] {
            let (r, mut w) = UnixStream::connect(b.socket()).await.unwrap().into_split();
            w.write_all(first.as_bytes()).await.unwrap();
            let mut rest = Vec::new();
            BufReader::new(r).read_to_end(&mut rest).await.unwrap(); // the server closes, which is how we know it has judged the line
        }
        // A probe that connects and goes away without a word is not an attack on the token.
        drop(UnixStream::connect(b.socket()).await.unwrap());
        let (mut r, mut w) = client(&b, b.token()).await;
        assert!(ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 1, "method": "ping"})).await["result"].is_object());
        let got = b.take_refusals();
        assert_eq!((got.bad_connections, got.not_offered), (3, 0));
    }

    #[tokio::test]
    async fn every_offered_tool_is_listed_in_the_order_given_and_only_those_can_be_called() {
        let mut offered = defs();
        offered.push(ToolDef { name: "name_thread".into(), description: "Name a thread.".into(), input_schema: json!({"type": "object", "properties": {"tasks": {"type": "array", "items": {"type": "string"}}}}) });
        let (b, mut rx) = Bridge::start(offered, String::new(), Path::new("/x/delphi")).await.unwrap();
        let (mut r, mut w) = client(&b, b.token()).await;
        let list = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"})).await;
        let names: Vec<&str> = list["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["timer", "name_thread"]);
        // A name that differs only by case or by the CLI's prefix is not the tool: the span is asked for exact names.
        for wrong in ["Timer", "mcp__delphi__timer", "timer ", ""] {
            let resp = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": wrong, "arguments": {}}})).await;
            assert_eq!(resp["result"]["isError"], true, "{:?}", wrong);
        }
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn an_agy_seats_web_read_of_a_rejected_host_is_refused_and_any_other_is_let_through() {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join("operator")).unwrap();
        std::fs::write(crate::operator_sources::file(home.path()), "[[source]]\nhost = \"a.example\"\nreuse = \"full\"\nblock = true\n").unwrap();
        let mut p = agy_policy();
        p.sources_home = Some(home.path().to_path_buf());
        let (ok, why) = p.decide_call("read_url_content", &json!({"Url": "https://sub.a.example/page"}));
        assert!(!ok && why.contains("delphi sources unblock a.example"), "{why}");
        assert!(!p.has_read_outside(), "a refused read brings nothing in");
        assert!(p.decide_call("read_url_content", &json!({"Url": "https://b.example/page"})).0);
        assert!(p.decide_call("search_web", &json!({"query": "a.example"})).0, "a search is not filtered (§20.11 stated limits)");
    }

    fn agy_policy() -> HookPolicy {
        HookPolicy::new(vec![AGY_TOOL_PREFIX.into()], vec!["search_web".into(), "read_url_content".into()])
    }

    #[tokio::test]
    async fn a_gated_bridge_gives_every_array_an_items_key_because_gemini_rejects_the_whole_request_without_one() {
        let sloppy = ToolDef { name: "t".into(), description: "d".into(), input_schema: json!({"type": "object", "properties": {
            "bare": {"type": "array"},
            "typed": {"type": "array", "items": {"type": "string"}},
            "nested": {"type": "array", "items": {"type": "object", "properties": {"inner": {"type": "array"}}}},
            "either": {"type": ["array", "null"]},
            "choice": {"anyOf": [{"type": "array"}, {"type": "string"}]}}}) };
        let ask_tools = |hook: Option<HookPolicy>| {
            let tool = sloppy.clone();
            async move {
                let (b, _calls, _notes) = Bridge::start_gated(vec![tool], String::new(), Path::new("/x/delphi"), hook).await.unwrap();
                let (mut r, mut w) = client(&b, b.token()).await;
                ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"})).await["result"]["tools"][0]["inputSchema"]["properties"].clone()
            }
        };
        let g = ask_tools(Some(agy_policy())).await;
        assert_eq!(g["bare"]["items"], json!({}));
        assert_eq!(g["typed"]["items"], json!({"type": "string"}), "an items that is there is left alone");
        assert_eq!(g["nested"]["items"]["properties"]["inner"]["items"], json!({}));
        assert_eq!(g["either"]["items"], json!({}));
        assert_eq!(g["choice"]["anyOf"][0]["items"], json!({}));
        // The Claude CLI's bridge offers the schema exactly as Delphi defined it.
        let c = ask_tools(None).await;
        assert!(c["bare"].get("items").is_none() && c["nested"]["items"]["properties"]["inner"].get("items").is_none());
    }

    #[test]
    fn the_gate_lets_delphis_tools_and_the_listed_web_tools_through_and_tells_the_model_why_the_rest_is_denied() {
        let g = agy_policy();
        for ok in ["mcp_delphibridge_b_timer", "mcp_delphibridge_b_dispatch_agent", "search_web", "read_url_content"] {
            assert_eq!(g.decide(ok), (true, String::new()), "{}", ok);
        }
        for bad in ["run_command", "view_file", "write_to_file", "browser_subagent", "invoke_subagent", "define_subagent", "schedule", "generate_image", "send_command_input"] {
            let (allowed, why) = g.decide(bad);
            assert!(!allowed, "{}", bad);
            assert!(why.starts_with("denied by Delphi:") && why.contains(bad) && why.contains("mcp_delphibridge_b_") && why.contains("search_web"), "the model is told what to use instead: {}", why);
        }
        // The generic MCP caller would reach the same tools by another name, so the model is sent to the direct names.
        assert!(g.decide("call_mcp_tool").1.contains("directly by their names"));
        // A lookalike or user plugin tool (`mcp_delphi_delphi_*`) is not the internal bridge, and a call that names no tool is denied.
        assert!(!g.decide("mcp_delphi_delphi_timer").0 && !g.decide("mcp_delphi_other_timer").0 && !g.decide("xmcp_delphibridge_b_timer").0 && !g.decide("").0);
        // No web tools listed: none allowed, and the reason does not mention them.
        let none = HookPolicy::new(vec![AGY_TOOL_PREFIX.into()], vec![]);
        assert!(!none.decide("search_web").0 && !none.decide("run_command").1.contains("search_web"));
    }

    #[test]
    fn a_web_tool_through_the_gate_raises_the_flag_and_delphis_own_tools_and_denials_do_not() {
        let g = agy_policy();
        assert!(!g.has_read_outside());
        assert!(g.decide("mcp_delphibridge_b_timer").0 && !g.decide("run_command").0);
        assert!(!g.has_read_outside(), "neither Delphi's tool nor a denial brings in outside text");
        assert!(g.decide("search_web").0);
        assert!(g.has_read_outside(), "set by the decision, before the CLI runs the tool");
        // A clone shares the flag, which is how the span's loop sees what the server's copy did.
        let h = agy_policy();
        let seen_by_loop = h.clone();
        assert!(h.decide("read_url_content").0 && seen_by_loop.has_read_outside());
    }

    #[tokio::test]
    async fn the_hook_asks_the_span_over_the_socket_and_every_decision_is_noted_for_the_log() {
        let (b, _calls, mut notes) = Bridge::start_gated(defs(), String::new(), Path::new("/x/delphi"), Some(agy_policy())).await.unwrap();
        let (mut r, mut w) = client(&b, b.token()).await;
        let hook = |name: &str, args: Value| json!({"jsonrpc": "2.0", "id": 5, "method": "delphi/hook", "params": {"toolCall": {"name": name, "args": args}, "conversationId": "c"}});
        let allow = ask(&mut r, &mut w, hook("mcp_delphibridge_b_timer", json!({"note": "x"}))).await;
        assert_eq!((allow["result"]["decision"].as_str(), allow["result"]["reason"].as_str()), (Some("allow"), Some("")));
        let deny = ask(&mut r, &mut w, hook("run_command", json!({"CommandLine": "echo leaked > proof.txt"}))).await;
        assert_eq!(deny["result"]["decision"], "deny");
        assert!(deny["result"]["reason"].as_str().unwrap().contains("run_command"));
        let nameless = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 6, "method": "delphi/hook", "params": {}})).await;
        assert_eq!(nameless["result"]["decision"], "deny", "a payload without a tool is refused, not waved through");
        let seen: Vec<HookNote> = std::iter::from_fn(|| notes.try_recv().ok()).collect();
        assert_eq!(seen[0], HookNote { tool: "mcp_delphibridge_b_timer".into(), allowed: true, summary: String::new(), reason: String::new(), arg_keys: vec!["note".into()], args: seen[0].args.clone() });
        assert_eq!((seen[1].tool.as_str(), seen[1].allowed, seen[1].summary.as_str()), ("run_command", false, "echo leaked > proof.txt"));
        // `specs/135` §14.9 item 2: a refusal carries the gate's reason and the argument names, never their values.
        assert!(seen[1].reason.contains("run_command") && seen[1].arg_keys == vec!["CommandLine".to_string()], "{:?}", seen[1]);
        assert_eq!(seen.len(), 3);
    }

    /// `specs/135` AC-20: an edit or shell call whose approval bridge does not answer (the span that would judge it is gone) is refused;
    /// so is one whose bridge has no gate at all. No grace applies.
    #[tokio::test]
    async fn an_edit_or_shell_call_with_no_answer_from_the_bridge_is_refused() {
        let (ask_tx, ask_rx) = mpsc::channel::<HookAsk>(1);
        drop(ask_rx);
        let policy = HookPolicy::new(vec![AGY_TOOL_PREFIX.into()], vec![]).for_builder(ask_tx);
        let (b, _calls, _notes) = Bridge::start_gated(defs(), String::new(), Path::new("/x/delphi"), Some(policy)).await.unwrap();
        let (mut r, mut w) = client(&b, b.token()).await;
        for (tool, args) in [("write_file", json!({"Path": "/w/a.txt", "Content": "x"})), ("edit_file", json!({"Path": "/w/a.txt"})), ("run_command", json!({"CommandLine": "ls"}))] {
            let resp = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 1, "method": "delphi/hook", "params": {"toolCall": {"name": tool, "args": args}}})).await;
            assert_eq!(resp["result"]["decision"], "deny", "{tool}: {resp}");
        }
        // A forge reader's policy: the read list on the copy only; edits and the shell are not on it, whatever the bridge says.
        let d = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(d.path()).unwrap();
        std::fs::write(root.join("a.rs"), "x").unwrap();
        let reader = HookPolicy::new(vec![], vec![]).with_forge(root.clone(), crate::forge_tools::default_read("agy"));
        assert!(reader.decide_call("view_file", &json!({"AbsolutePath": root.join("a.rs").display().to_string()})).0);
        for (tool, args) in [("write_to_file", json!({"TargetFile": root.join("a.rs").display().to_string()})), ("run_command", json!({"CommandLine": "ls"})), ("view_file", json!({"AbsolutePath": "/etc/hosts"}))] {
            assert!(!reader.decide_call(tool, &args).0, "{tool}");
        }
    }

    /// Round 10 (P2): an Agy Builder's file tools reach the approval loop only when the plan's projected `write:worktree` is held.
    #[tokio::test]
    async fn spec_058_e3_s1_round10_the_builder_hook_enables_file_tools_only_with_the_projected_worktree_write() {
        for (held, want) in [(true, "allow"), (false, "deny")] {
            let (ask_tx, mut ask_rx) = mpsc::channel::<HookAsk>(1);
            let asked = Arc::new(std::sync::atomic::AtomicBool::new(false));
            let seen = asked.clone();
            tokio::spawn(async move {
                while let Some(a) = ask_rx.recv().await {
                    seen.store(true, std::sync::atomic::Ordering::SeqCst);
                    let _ = a.reply.send((true, String::new()));
                }
            });
            let policy = HookPolicy::new(vec![AGY_TOOL_PREFIX.into()], vec![]).for_builder(ask_tx).with_builder_files(held);
            let (b, _calls, _notes) = Bridge::start_gated(defs(), String::new(), Path::new("/x/delphi"), Some(policy)).await.unwrap();
            let (mut r, mut w) = client(&b, b.token()).await;
            let resp = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 1, "method": "delphi/hook", "params": {"toolCall": {"name": "write_file", "args": {"Path": "/w/a.txt"}}}})).await;
            assert_eq!(resp["result"]["decision"], want, "held={held}: {resp}");
            assert_eq!(asked.load(std::sync::atomic::Ordering::SeqCst), held, "a plan without write:worktree never reaches the approval loop");
        }
    }

    #[tokio::test]
    async fn a_bridge_without_a_gate_does_not_answer_the_hook() {
        let (b, _rx) = Bridge::start(defs(), String::new(), Path::new("/x/delphi")).await.unwrap();
        let (mut r, mut w) = client(&b, b.token()).await;
        let resp = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 1, "method": "delphi/hook", "params": {"toolCall": {"name": "run_command"}}})).await;
        assert_eq!(resp["error"]["code"], -32601, "no policy means no allow");
        assert!(resp.get("result").is_none());
    }

    #[tokio::test]
    async fn the_agy_workspace_holds_the_plugin_and_the_gate_privately_and_replaces_an_earlier_span() {
        use std::os::unix::fs::PermissionsExt;
        let (b, _calls, _notes) = Bridge::start_gated(defs(), "notes".into(), Path::new("/opt/it's here/delphi"), Some(agy_policy())).await.unwrap();
        let ws = tempfile::tempdir().unwrap();
        // An earlier span's leftovers, and a file that is not Delphi's, in the same directory.
        std::fs::create_dir_all(ws.path().join(".agents/plugins/delphibridge")).unwrap();
        std::fs::write(ws.path().join(".agents/plugins/delphibridge/stale.json"), "old").unwrap();
        std::fs::write(ws.path().join("keep.txt"), "mine").unwrap();
        b.write_agy_workspace(ws.path()).unwrap();
        let plugin = ws.path().join(".agents/plugins/delphibridge");
        assert!(!plugin.join("stale.json").exists() && ws.path().join("keep.txt").exists());
        assert_eq!(std::fs::read_to_string(plugin.join("plugin.json")).unwrap(), r#"{"name":"delphibridge"}"#);
        let agy_mcp: Value = serde_json::from_str(&std::fs::read_to_string(plugin.join("mcp_config.json")).unwrap()).unwrap();
        assert!(agy_mcp["mcpServers"]["b"].is_object() && agy_mcp["mcpServers"].get("delphi").is_none(), "{agy_mcp}");
        // The gate: one PreToolUse hook for every tool, running `delphi __agy-hook` with this span's socket and token.
        let hooks: Value = serde_json::from_str(&std::fs::read_to_string(ws.path().join(".agents/hooks.json")).unwrap()).unwrap();
        let h = &hooks["delphi-gate"]["PreToolUse"][0];
        assert_eq!(h["matcher"], ".*");
        let cmd = h["hooks"][0]["command"].as_str().unwrap();
        assert!(cmd.contains(&format!("DELPHI_BRIDGE_SOCKET='{}'", b.socket().display())) && cmd.contains(&format!("DELPHI_BRIDGE_TOKEN='{}'", b.token())), "{}", cmd);
        assert!(cmd.ends_with("'/opt/it'\\''s here/delphi' __agy-hook"), "a quote in the path is escaped, not trusted: {}", cmd);
        assert_eq!((h["hooks"][0]["type"].as_str(), h["hooks"][0]["timeout"].as_u64()), (Some("command"), Some(20)));
        // Private: the files hold the span's token.
        for f in [plugin.join("mcp_config.json"), ws.path().join(".agents/hooks.json")] {
            assert_eq!(std::fs::metadata(&f).unwrap().permissions().mode() & 0o777, 0o600, "{}", f.display());
        }
        assert_eq!(std::fs::metadata(ws.path().join(".agents")).unwrap().permissions().mode() & 0o777, 0o700);
    }

    /// `specs/147 AC-2`: internal bridge uses hyphen-free `delphibridge` / `b` (`mcp_delphibridge_b_`), disjoint from user plugin `mcp_delphi_delphi_`.
    #[tokio::test]
    async fn agy_workspace_uses_isolated_bridge_prefix() {
        assert_eq!(AGY_PLUGIN_NAME, "delphibridge");
        assert_eq!(AGY_SERVER_NAME, "b");
        assert_eq!(AGY_TOOL_PREFIX, "mcp_delphibridge_b_");
        let policy = agy_policy();
        assert!(policy.decide("mcp_delphibridge_b_timer").0);
        assert!(!policy.decide("mcp_delphi_delphi_timer").0, "user plugin tools are never waved through the internal bridge policy");
        let (b, _calls, _notes) = Bridge::start_gated(defs(), String::new(), Path::new("/x/delphi"), Some(policy)).await.unwrap();
        let ws = tempfile::tempdir().unwrap();
        b.write_agy_workspace(ws.path()).unwrap();
        assert!(ws.path().join(".agents/plugins/delphibridge/plugin.json").is_file());
        assert!(!ws.path().join(".agents/plugins/delphi").exists());
    }

    /// `specs/147 AC-3`: AGY's hook `timeout` always exceeds `DELPHI_HOOK_WAIT` by at least 10 seconds (min 15 s).
    #[tokio::test]
    async fn agy_workspace_hook_timeout_exceeds_internal_wait() {
        let (b, _calls, _notes) = Bridge::start_gated(defs(), String::new(), Path::new("/x/delphi"), Some(agy_policy())).await.unwrap();
        let ws = tempfile::tempdir().unwrap();
        for (wait, want) in [(1u64, 15u64), (5, 15), (10, 20), (660, 670)] {
            b.write_agy_workspace_waiting(ws.path(), wait).unwrap();
            let hooks: Value = serde_json::from_str(&std::fs::read_to_string(ws.path().join(".agents/hooks.json")).unwrap()).unwrap();
            let got = hooks["delphi-gate"]["PreToolUse"][0]["hooks"][0]["timeout"].as_u64().unwrap();
            assert_eq!(got, want, "wait={wait}");
            assert!(got >= wait + 10 || got >= 15);
        }
    }

    /// `specs/147 AC-3`: `run_agy_hook_io` returns an explicit deny JSON on bad JSON, stalled stdin, missing socket, and stalled socket.
    #[test]
    fn run_agy_hook_denies_explicitly_on_error_and_deadline() {
        struct StalledReader;
        impl Read for StalledReader {
            fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
                std::thread::sleep(std::time::Duration::from_secs(5));
                Ok(0)
            }
        }
        let short = std::time::Duration::from_millis(120);
        let bad = run_agy_hook_io(std::io::Cursor::new("not json"), None, String::new(), short);
        assert_eq!(bad["decision"], "deny");
        let missing = run_agy_hook_io(std::io::Cursor::new(r#"{"toolCall":{"name":"run_command"}}"#), Some("/nonexistent/delphi.sock".into()), "tok".into(), short);
        assert_eq!(missing["decision"], "deny");
        let t0 = std::time::Instant::now();
        let stalled_stdin = run_agy_hook_io(StalledReader, Some("/nonexistent/delphi.sock".into()), "tok".into(), short);
        assert_eq!(stalled_stdin["decision"], "deny");
        assert!(stalled_stdin["reason"].as_str().unwrap().contains("timed out"), "{stalled_stdin}");
        assert!(t0.elapsed() < std::time::Duration::from_secs(2), "internal deadline must fire promptly");

        // Stalled unix socket listener that accepts and never replies.
        let dir = tempfile::tempdir().unwrap();
        let sock_path = dir.path().join("stall.sock");
        let listener = std::os::unix::net::UnixListener::bind(&sock_path).unwrap();
        let _server = std::thread::spawn(move || {
            if let Ok((_conn, _)) = listener.accept() {
                std::thread::sleep(std::time::Duration::from_secs(5));
            }
        });
        let t1 = std::time::Instant::now();
        let stalled_sock = run_agy_hook_io(
            std::io::Cursor::new(r#"{"toolCall":{"name":"run_command"}}"#),
            Some(sock_path.display().to_string()),
            "tok".into(),
            short,
        );
        assert_eq!(stalled_sock["decision"], "deny");
        assert!(t1.elapsed() < std::time::Duration::from_secs(2), "socket deadline must fire promptly");
    }

    fn facts_of(tools: &[&str], identity: &[(&str, &str)]) -> ReportedServers {
        let servers: Vec<(String, String)> = tools.iter().filter_map(|t| t.strip_prefix("mcp__").and_then(|r| r.split_once("__")).map(|(s, _)| (s.to_string(), "connected".to_string()))).collect();
        let id: std::collections::BTreeMap<String, String> = identity.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let verified = tools.iter().map(|t| (t.to_string(), id.clone())).collect();
        Arc::new(std::sync::Mutex::new(Some(LaunchFacts { servers, verified, other_pretooluse: false })))
    }

    fn gate_of(tools: &[&str]) -> Arc<ConnectorGate> {
        Arc::new(ConnectorGate::new(tools.iter().map(|t| crate::plan::Binding::exact_name(t)).collect(), facts_of(tools, &[])))
    }

    async fn gate_says(b: &Bridge, tool: &str) -> String {
        let (mut r, mut w) = client(b, b.token()).await;
        let v = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 1, "method": "delphi/connector-gate", "params": {"tool": tool}})).await;
        v["result"]["decision"].as_str().unwrap_or("none").to_string()
    }

    /// §24.16 item 6: the gate covers every non-Delphi MCP call, by exact prefix, and an unbound, lookalike, indirect or empty call is refused.
    #[tokio::test]
    async fn spec_058_e3_s1_the_connector_gate_refuses_every_mcp_call_the_plan_does_not_name() {
        let (b, _rx) = Bridge::start(defs(), "x".into(), Path::new("/x/delphi")).await.unwrap();
        assert_eq!(gate_says(&b, "mcp__claude_ai_Docs__search").await, "deny", "a span with no gate refuses, never passes");
        b.set_connector_gate(gate_of(&["mcp__claude_ai_Docs__search"]));
        let cases = [
            ("mcp__claude_ai_Docs__search", "allow"),
            ("mcp__claude_ai_Docs__delete", "deny"),
            ("mcp__claude_ai_Late__search", "deny"),
            ("mcp__other__search", "deny"),
            ("mcp__delphix__search", "deny"),
            ("ListMcpResourcesTool", "deny"),
            ("ReadMcpResourceTool", "deny"),
            ("mcp__delphi__timer", "allow"),
            ("Bash", "allow"),
            ("", "deny"),
        ];
        for (tool, want) in cases {
            assert_eq!(gate_says(&b, tool).await, want, "{tool}");
        }
    }

    /// Identity mode: a call is allowed by exact name when the identity this launch verified for it matches the binding, and refused
    /// when it differs or nothing was verified.
    #[tokio::test]
    async fn spec_058_e3_s1_an_identity_binding_is_allowed_by_exact_name_only_for_the_identity_this_launch_verified() {
        let (b, _rx) = Bridge::start(defs(), "x".into(), Path::new("/x/delphi")).await.unwrap();
        let tool = "mcp__claude_ai_Docs__search";
        let bind = || vec![crate::plan::Binding::with_identity(tool, &[("account", "a1")])];
        b.set_connector_gate(Arc::new(ConnectorGate::new(bind(), facts_of(&[tool], &[("account", "a1")]))));
        let says = |p: Value| {
            let b = &b;
            async move {
                let (mut r, mut w) = client(b, b.token()).await;
                let v = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 1, "method": "delphi/connector-gate", "params": {"tool": tool, "identity": p}})).await;
                v["result"]["decision"].as_str().unwrap_or("none").to_string()
            }
        };
        assert_eq!(says(json!({"account": "a1"})).await, "allow", "the call's own metadata matches the pin");
        assert_eq!(says(json!({})).await, "deny", "round 10: no metadata on the call is refused, never filled from the start-up report");
        assert_eq!(says(json!({"account": "other"})).await, "deny", "another identity");
        assert_eq!(says(json!({"account": 7})).await, "deny", "a non-string value is unverifiable");
        b.set_connector_gate(Arc::new(ConnectorGate::new(bind(), Default::default())));
        assert_eq!(says(json!({"account": "a1"})).await, "deny", "nothing verified at launch: refuse");
    }

    /// Round 14 (item 4): a matched connector call reaches the span's policy in the PreToolUse hook (no permission request involved),
    /// its decision is returned from there, kept by tool-use id so the permission path does not ask twice, and a stopped policy refuses.
    #[tokio::test]
    async fn spec_058_e3_s1_round14_the_hook_puts_a_matched_call_to_the_span_policy_and_records_the_decision() {
        let (b, _rx) = Bridge::start(defs(), "x".into(), Path::new("/x/delphi")).await.unwrap();
        let tool = "mcp__claude_ai_Docs__search";
        let g = gate_of(&[tool]);
        let (tx, mut policy) = mpsc::channel::<ConnectorAsk>(4);
        *g.ask.lock().unwrap() = Some(tx);
        b.set_connector_gate(g.clone());
        let g2 = g.clone();
        let answers = tokio::spawn(async move {
            let mut seen = vec![];
            while let Some(a) = policy.recv().await {
                let allow = a.input["q"] == "ok";
                if let Some(id) = &a.tool_use_id {
                    g2.record_decided(id, &a.tool, &a.input, (allow, "no".into()));
                }
                seen.push((a.tool.clone(), a.tool_use_id.clone()));
                let _ = a.reply.send((allow, if allow { String::new() } else { "no".into() }));
                if seen.len() == 2 {
                    break;
                }
            }
            seen
        });
        let say = |input: Value, id: &str| {
            let (b, id) = (&b, id.to_string());
            async move {
                let (mut r, mut w) = client(b, b.token()).await;
                let v = ask(&mut r, &mut w, json!({"jsonrpc": "2.0", "id": 1, "method": "delphi/connector-gate", "params": {"tool": tool, "tool_use_id": id, "input": input}})).await;
                (v["result"]["decision"].as_str().unwrap_or("none").to_string(), v["result"]["reason"].as_str().unwrap_or("").to_string())
            }
        };
        assert_eq!(say(json!({"q": "ok"}), "toolu_1").await.0, "allow");
        let (d, why) = say(json!({"q": "bad"}), "toolu_2").await;
        assert_eq!((d.as_str(), why.as_str()), ("deny", "no"), "the policy's refusal is the hook's");
        assert_eq!(answers.await.unwrap(), vec![(tool.to_string(), Some("toolu_1".to_string())), (tool.to_string(), Some("toolu_2".to_string()))]);
        assert_eq!(g.take_decided("toolu_1", tool, &json!({"q": "other"})), None, "a different input is decided again");
        assert_eq!(g.take_decided("toolu_1", tool, &json!({"q": "ok"})), None, "and the entry was taken");
        g.record_decided("toolu_1", tool, &json!({"q": "ok", "n": 1}), (true, "no".into()));
        assert_eq!(g.take_decided("toolu_1", "mcp__claude_ai_Docs__other", &json!({"n": 1, "q": "ok"})), None, "a different tool is decided again");
        g.record_decided("toolu_1", tool, &json!({"q": "ok", "n": 1}), (true, "no".into()));
        assert_eq!(g.take_decided("toolu_1", tool, &json!({"n": 1, "q": "ok"})), Some((true, "no".into())), "the same tool and input (any key order) reuse it, once");
        assert_eq!(g.take_decided("toolu_1", tool, &json!({"n": 1, "q": "ok"})), None, "taken once");
        // Another PreToolUse hook on the launch could rewrite the input: nothing is reused.
        g.servers.lock().unwrap().as_mut().unwrap().other_pretooluse = true;
        g.record_decided("toolu_9", tool, &json!({"q": "ok"}), (true, String::new()));
        assert_eq!(g.take_decided("toolu_9", tool, &json!({"q": "ok"})), None, "decided again at the permission path");
        // A call the gate refuses never reaches the policy; a policy that is gone refuses.
        assert_eq!(gate_says(&b, "mcp__claude_ai_Docs__delete").await, "deny");
        assert_eq!(say(json!({"q": "ok"}), "toolu_3").await.0, "deny", "the span's policy is no longer running");
    }

    #[tokio::test]
    async fn spec_058_e3_s1_the_hook_settings_merge_with_the_existing_ones_in_every_mode() {
        let (b, _rx) = Bridge::start(defs(), "x".into(), Path::new("/x/delphi")).await.unwrap();
        let s: Value = serde_json::from_str(&b.claude_hook_settings(Some(r#"{"env":{"A":"1"},"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[]}]}}"#), 30)).unwrap();
        assert_eq!(s["env"]["A"], "1", "the existing settings are kept");
        let pre = s["hooks"]["PreToolUse"].as_array().unwrap();
        assert_eq!((pre.len(), pre[0]["matcher"].as_str(), pre[1]["matcher"].as_str()), (2, Some("Bash"), Some(".*")), "the gate matches every tool and the old hook stays");
        let cmd = pre[1]["hooks"][0]["command"].as_str().unwrap();
        assert!(cmd.contains("__claude-hook") && cmd.contains("DELPHI_BRIDGE_TOKEN=") && !cmd.ends_with(" ping"), "{cmd}");
        assert!(s["hooks"]["SessionStart"][0]["hooks"][0]["command"].as_str().unwrap().ends_with("__claude-hook ping"));
        let bad: Value = serde_json::from_str(&b.claude_hook_settings(Some("not json"), 30)).unwrap();
        assert!(bad["hooks"]["PreToolUse"].is_array(), "unreadable settings are replaced, not trusted");
    }

    /// Round 9 (P1a-3): an identity the PreToolUse event carries goes through the hook and the bridge, and a changed one is blocked.
    #[tokio::test]
    async fn spec_058_e3_s1_round9_the_hook_blocks_a_call_whose_presented_identity_differs_from_the_verified_one() {
        let (b, _rx) = Bridge::start(defs(), "x".into(), Path::new("/x/delphi")).await.unwrap();
        let tool = "mcp__claude_ai_Docs__search";
        let bind = vec![crate::plan::Binding::with_identity(tool, &[("config.id", "mcpsrv_1")])];
        let g = Arc::new(ConnectorGate::new(bind, facts_of(&[tool], &[("config.id", "mcpsrv_1")])));
        b.set_connector_gate(g.clone());
        let (sock, tok) = (b.socket().display().to_string(), b.token().to_string());
        let short = std::time::Duration::from_secs(2);
        let hook = |event: Value| {
            let (s, t, n) = (sock.clone(), tok.clone(), g.nonce.clone());
            async move { tokio::task::spawn_blocking(move || run_claude_hook_io(std::io::Cursor::new(event.to_string()), Some(s), t, n, short, false)).await.unwrap() }
        };
        assert!(hook(json!({"tool_name": tool})).await.is_err(), "round 10: an identity-mode call with no metadata is refused");
        assert!(hook(json!({"tool_name": tool, "connector_identity": {"config.id": "mcpsrv_1"}})).await.is_ok());
        assert!(hook(json!({"tool_name": tool, "connector_identity": {"config.id": "mcpsrv_2"}})).await.is_err(), "a changed id is blocked through the hook");
        assert!(hook(json!({"tool_name": tool, "identity": {"unrelated": "x"}})).await.is_err(), "identity that cannot be checked is blocked");
    }

    #[tokio::test]
    async fn spec_058_e3_s1_the_claude_hook_blocks_on_every_failure_and_passes_only_on_an_allow() {
        let (b, _rx) = Bridge::start(defs(), "x".into(), Path::new("/x/delphi")).await.unwrap();
        let g = gate_of(&["mcp__claude_ai_Docs__search"]);
        b.set_connector_gate(g.clone());
        let sock = b.socket().display().to_string();
        let tok = b.token().to_string();
        let short = std::time::Duration::from_secs(2);
        let nonce = g.nonce.clone();
        let run = move |input: &'static str, sock: Option<String>, tok: String, ping: bool| { let nonce = nonce.clone(); tokio::task::spawn_blocking(move || run_claude_hook_io(std::io::Cursor::new(input), sock, tok, nonce, short, ping)) };
        let call = |t: &str| -> &'static str { Box::leak(json!({"tool_name": t}).to_string().into_boxed_str()) };
        assert!(run(call("mcp__claude_ai_Docs__search"), Some(sock.clone()), tok.clone(), false).await.unwrap().is_ok());
        assert!(run(call("mcp__claude_ai_Docs__other"), Some(sock.clone()), tok.clone(), false).await.unwrap().is_err());
        assert!(run("not json", Some(sock.clone()), tok.clone(), false).await.unwrap().is_err());
        assert!(run(call("mcp__claude_ai_Docs__search"), None, tok.clone(), false).await.unwrap().is_err(), "no socket: blocked");
        assert!(run(call("mcp__claude_ai_Docs__search"), Some(sock.clone()), "wrong".into(), false).await.unwrap().is_err(), "a wrong token: blocked");
        assert!(!g.pinged.load(std::sync::atomic::Ordering::SeqCst));
        // Another process's ping (a wrong nonce) never satisfies this launch's gate.
        let stranger = tokio::task::spawn_blocking({ let (s, t) = (sock.clone(), tok.clone()); move || run_claude_hook_io(std::io::Cursor::new("{}"), Some(s), t, "not-the-nonce".into(), short, true) }).await.unwrap();
        assert!(stranger.is_err() && !g.pinged.load(std::sync::atomic::Ordering::SeqCst), "a ping with another nonce is refused");
        assert!(run("{}", Some(sock), tok, true).await.unwrap().is_ok());
        assert!(g.pinged.load(std::sync::atomic::Ordering::SeqCst), "the ping reaches the gate");
        assert_eq!(g.verdicts.lock().unwrap().len(), 2, "each connector call is recorded");
    }
}
