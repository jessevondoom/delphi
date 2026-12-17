//! What each model path can actually do (`specs/020` §4).
//!
//! A role that dispatches work (the orchestrator) chooses a family and a tier, and Delphi's router then picks the
//! endpoint. What a task can do depends on that endpoint: an API seat has every Delphi tool; a Claude subscription
//! seat has them over the MCP bridge plus whatever its profile adds; an `agy` seat is advice only. Without this the
//! orchestrator plans from a belief, which is how a text-only seat was asked to set timers.
//!
//! Two sources feed [`render`]: the ratified configuration (what Delphi will start and offer) and the record each
//! CLI session leaves of what it really reported at start-up (`system/init`: tool names and MCP server states), so a
//! tool an organization's policy removed shows up as missing rather than assumed.

use delphi_adapter::config::{AccessPath, ApprovalSource, Config, Endpoint, HarnessProfile};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// What one subscription CLI reported when it last started a span.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct SeatRecord {
    pub endpoint_id: String,
    pub harness: String,
    pub model: String,
    /// The tool names the CLI offered the model.
    pub tools: Vec<String>,
    /// `(server, status)` for every MCP server the CLI loaded.
    pub mcp_servers: Vec<(String, String)>,
    /// Did this launch carry the Delphi bridge?
    pub bridge: bool,
    pub seen_unix: i64,
    /// The CLI version line this start-up report came from, so identity evidence is never carried across an upgrade (§24.16 item 6).
    #[serde(default)]
    pub cli_version: Option<String>,
    /// `(server, identity fields)` for each account connector server the CLI's `system/init` listed: the provider, account or instance
    /// values it exposes, empty when it exposes none. Evidence for the binding mode, never a grant.
    #[serde(default)]
    pub connector_identity: Vec<(String, BTreeMap<String, String>)>,
    /// The `mcp__claude_ai_*` tool names the last launch that loaded the account's connectors offered. A later launch that loaded none
    /// (strict config) does not erase them: the account's connectors are a fact about the account, not about one launch.
    #[serde(default)]
    pub connector_tools: Vec<String>,
    /// The executable the evidence came from (its path): evidence is never carried to another executable (§24.16 item 6).
    #[serde(default)]
    pub executable: Option<String>,
    /// Whether a verified discovery (a pre-plan status report or the operator's probe) showed this CLI exposing connector identity:
    /// `Some(true)` when an account connector carried identity fields, `Some(false)` when connected account connectors carried none,
    /// `None` when nothing was established. Only `Some(false)` lets an unlisted version bind by exact name (§24.16 item 6).
    #[serde(default)]
    pub identity_exposed: Option<bool>,
}

impl SeatRecord {
    /// Set `identity_exposed` from verified connector identity (the `source` field is not identity).
    fn exposed_from(&mut self, identity: &[(String, BTreeMap<String, String>)]) {
        self.identity_exposed = Some(identity.iter().any(|(_, f)| f.keys().any(|k| k != crate::harness::SOURCE_FIELD)));
    }
}

/// The records, kept in `local/harness-tools.json` so the picture survives a daemon restart.
pub struct Inventory {
    path: Option<PathBuf>,
    seats: Mutex<BTreeMap<String, SeatRecord>>,
}

impl Inventory {
    pub fn memory() -> Inventory {
        Inventory { path: None, seats: Mutex::new(BTreeMap::new()) }
    }

    /// Where the agy conformance record sits: beside the inventory, so a test with an in-memory inventory has none.
    pub fn gate_path(&self) -> Option<PathBuf> {
        self.path.as_ref().map(|p| p.with_file_name("agy-gate.json"))
    }

    /// Load the file if it is there and parses; anything else starts empty (the record is a cache of what the CLIs said).
    pub fn open(path: PathBuf) -> Inventory {
        let seats = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str::<Vec<SeatRecord>>(&t).ok()).unwrap_or_default();
        Inventory { path: Some(path), seats: Mutex::new(seats.into_iter().map(|s| (s.endpoint_id.clone(), s)).collect()) }
    }

    /// Take the file's content, if there is a file that parses: `delphi endpoints test --probe` writes it from another process.
    fn refresh(&self, seats: &mut BTreeMap<String, SeatRecord>) {
        if let Some(list) = self.path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str::<Vec<SeatRecord>>(&t).ok()) {
            *seats = list.into_iter().map(|s| (s.endpoint_id.clone(), s)).collect();
        }
    }

    /// Remember a session's start-up report. Written only when it changed, so a busy daemon does not rewrite the file per span.
    pub fn record(&self, mut rec: SeatRecord) {
        let mut seats = self.seats.lock().unwrap();
        self.refresh(&mut seats);
        // A start-up report carries no identity evidence of its own: it arrives in a later event and is set by `record_connectors`.
        if let (true, Some(old)) = (rec.cli_version.is_none() && rec.connector_identity.is_empty(), seats.get(&rec.endpoint_id)) {
            rec.cli_version = old.cli_version.clone();
            rec.connector_identity = old.connector_identity.clone();
            rec.connector_tools = old.connector_tools.clone();
            rec.executable = old.executable.clone();
            rec.identity_exposed = old.identity_exposed;
        }
        let same = seats.get(&rec.endpoint_id).is_some_and(|old| SeatRecord { seen_unix: 0, ..old.clone() } == SeatRecord { seen_unix: 0, ..rec.clone() });
        if same {
            return;
        }
        seats.insert(rec.endpoint_id.clone(), rec);
        self.save(&seats);
    }

    /// Set the identity evidence a seat's start-up report carried (`connector_identity`: what each account connector server exposed), with
    /// the CLI version it came from. Nothing is written for an endpoint with no record, or when the evidence has not changed.
    pub fn record_connectors(&self, endpoint_id: &str, executable: &str, cli_version: Option<String>, identity: Vec<(String, BTreeMap<String, String>)>, tools: Vec<String>) {
        let mut seats = self.seats.lock().unwrap();
        self.refresh(&mut seats);
        let Some(rec) = seats.get_mut(endpoint_id) else { return };
        // A launch that loaded no account connector (strict config) lists none and shows nothing about what the CLI exposes: keep what is known.
        if identity.is_empty() || (rec.executable.as_deref() == Some(executable) && rec.cli_version == cli_version && rec.connector_identity == identity && rec.connector_tools == tools) {
            return;
        }
        // §24.16 item 6 (round 9): a pin is never replaced by a later observation. On the same executable and version, a server already
        // pinned keeps its pinned identity; only servers not yet pinned are added. A different executable or version starts again.
        let same = rec.executable.as_deref() == Some(executable) && rec.cli_version == cli_version;
        let mut merged: Vec<(String, BTreeMap<String, String>)> = if same { rec.connector_identity.clone() } else { vec![] };
        for (server, fields) in identity {
            if !merged.iter().any(|(s, _)| *s == server) {
                merged.push((server, fields));
            }
        }
        let exposed = if same { rec.identity_exposed } else { None };
        rec.executable = Some(executable.to_string());
        rec.cli_version = cli_version;
        rec.connector_identity = merged;
        rec.connector_tools = tools;
        rec.identity_exposed = exposed;
        self.save(&seats);
    }

    /// Pin what an evaluation's own pre-plan discovery (or `endpoints test --probe`) verified of the seat's account connectors
    /// (§24.16 item 6): each connected `claudeai` server's identity fields and tool names, and whether the CLI exposes identity at all.
    /// Creates the seat's record when it has none. With `repin` false, a server already pinned on this executable and version keeps its
    /// pin; the operator's explicit probe re-pins. Nothing is written when no account connector was reported. Only usable evidence is
    /// stored (§24.17 item 2): for a release that requires a launch pin, a server whose report has no valid nested `config.id` is not
    /// recorded, and an earlier unusable record for it is replaced by a later usable one; a usable pin is never replaced except by the
    /// operator's `repin`. A server listed twice is kept visibly twice, so the binding builder sees the ambiguity. Returns whether the
    /// report was complete: every connected account server usable and none listed twice. An incomplete or empty report is a failure
    /// the caller retries after a backoff.
    pub fn pin_discovered(&self, endpoint_id: &str, executable: &str, cli_version: Option<String>, servers: &[crate::harness::ReportedServer], repin: bool) -> bool {
        let norm = |n: &str| -> String { n.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect() };
        let release = cli_version.as_deref().and_then(|l| l.split_whitespace().next()).unwrap_or("").to_string();
        let usable = |f: &BTreeMap<String, String>| -> bool {
            if crate::plan::PIN_REQUIRED.contains(&release.as_str()) {
                f.get("config.id").is_some_and(|i| crate::plan::pin_ok(i))
            } else if crate::plan::NO_IDENTITY_METADATA.contains(&release.as_str()) {
                true
            } else {
                f.keys().any(|k| k != crate::harness::SOURCE_FIELD)
            }
        };
        let account: Vec<&crate::harness::ReportedServer> = servers.iter().filter(|s| s.source.as_deref() == Some("claudeai") && s.status == "connected").collect();
        if account.is_empty() {
            return false;
        }
        let mut seats = self.seats.lock().unwrap();
        self.refresh(&mut seats);
        let rec = seats.entry(endpoint_id.to_string()).or_insert_with(|| SeatRecord { endpoint_id: endpoint_id.to_string(), harness: "claude".into(), ..Default::default() });
        let same = rec.executable.as_deref() == Some(executable) && rec.cli_version == cli_version;
        let mut identity: Vec<(String, BTreeMap<String, String>)> = if same && !repin { rec.connector_identity.clone() } else { vec![] };
        let mut tools: Vec<String> = if same && !repin { rec.connector_tools.clone() } else { vec![] };
        // Duplicates are counted before the usability filter (§24.17 item 2): a server reported twice, or listing one tool twice, is
        // ambiguous whatever either record says, so it is never saved, and the report is incomplete.
        // The same rule as the launch check (`plan::verify_launch_with`): every record with the same normalised name counts, whatever its
        // state or kind, and a tool listed twice under the normalised tool name is ambiguous.
        let count = |n: &str| servers.iter().filter(|s| norm(&s.name) == n).count();
        let ambiguous = |s: &crate::harness::ReportedServer| count(&norm(&s.name)) > 1 || s.tools.iter().any(|t| s.tools.iter().filter(|u| crate::plan::norm_server(u) == crate::plan::norm_server(t)).count() > 1);
        let reported_clean: std::collections::BTreeSet<String> = account.iter().filter(|s| !ambiguous(s) && usable(&s.identity)).map(|s| norm(&s.name)).collect();
        // Cached state: a server cached twice is a cached duplicate and is no pin; a clean, usable report removes it. An unusable earlier
        // record is replaced by a usable report; a unique usable pin is never replaced (except by `repin`, which starts afresh).
        let cached_twice: std::collections::BTreeSet<String> = identity.iter().map(|(n, _)| norm(n)).filter(|n| identity.iter().filter(|(m, _)| norm(m) == *n).count() > 1).collect();
        let dropped: std::collections::BTreeSet<String> = identity
            .iter()
            .filter(|(n, f)| (cached_twice.contains(&norm(n)) || !usable(f)) && reported_clean.contains(&norm(n)))
            .map(|(n, _)| norm(n))
            .collect();
        identity.retain(|(n, _)| !dropped.contains(&norm(n)));
        tools.retain(|t| !dropped.iter().any(|n| t.starts_with(&format!("mcp__{n}__"))));
        let pinned: Vec<String> = identity.iter().filter(|(n, f)| usable(f) && !cached_twice.contains(&norm(n))).map(|(n, _)| norm(n)).collect();
        let mut complete = true;
        for s in &account {
            let n = norm(&s.name);
            if ambiguous(s) || !usable(&s.identity) {
                complete = false;
                continue;
            }
            if pinned.contains(&n) {
                continue;
            }
            let mut f = s.identity.clone();
            f.insert(crate::harness::SOURCE_FIELD.to_string(), "claudeai".into());
            identity.push((s.name.clone(), f));
            tools.extend(s.tools.iter().map(|t| format!("mcp__{n}__{t}")));
        }
        if !cached_twice.is_empty() && cached_twice.iter().any(|n| !dropped.contains(n)) {
            complete = false;
        }
        tools.sort();
        if identity.is_empty() {
            return false;
        }
        rec.exposed_from(&identity);
        rec.executable = Some(executable.to_string());
        rec.cli_version = cli_version;
        rec.connector_identity = identity;
        rec.connector_tools = tools;
        self.save(&seats);
        complete
    }

    fn save(&self, seats: &BTreeMap<String, SeatRecord>) {
        if let Some(p) = &self.path {
            let list: Vec<&SeatRecord> = seats.values().collect();
            if let Ok(text) = serde_json::to_vec_pretty(&list) {
                let _ = delphi_core::lock::write_atomic(p, &text);
            }
        }
    }

    pub fn seats(&self) -> Vec<SeatRecord> {
        let mut seats = self.seats.lock().unwrap();
        self.refresh(&mut seats);
        seats.values().cloned().collect()
    }
}

/// Names shown for a long tool list: the first few, then a count.
fn brief(names: &[String], max: usize) -> String {
    if names.len() <= max {
        names.join(", ")
    } else {
        format!("{}, and {} more", names[..max].join(", "), names.len() - max)
    }
}

fn models(e: &Endpoint) -> String {
    ["fast", "workhorse", "frontier"].iter().filter_map(|t| e.models.get(*t).map(|m| format!("{}={}", t, m))).collect::<Vec<_>>().join(", ")
}

fn claude_seat(e: &Endpoint, p: &HarnessProfile, seen: Option<&SeatRecord>) -> String {
    let mut s = format!("- `{}` (family claude; Claude Code signed in to the organization's or your subscription{}):\n", e.id, if models(e).is_empty() { String::new() } else { format!("; models {}", models(e)) });
    if p.bridge {
        s.push_str("  - Delphi tools: YES, over the MCP bridge (they appear to the model as `mcp__delphi__<tool>`). A role gets the same Delphi tools it would get on an API seat, each call run under Delphi's own classification, taint gates and approvals. Builders use the CLI's own file and shell tools instead of Delphi's file-writing and shell tools.\n");
    } else {
        s.push_str("  - Delphi tools: NO (the bridge is off in `[harness.claude]`). Roles without a worktree run text-only here: no timer, no dispatch, no file or connector tools.\n");
    }
    if p.native_tools.is_empty() {
        s.push_str("  - CLI built-in tools for roles without a worktree: none.\n");
    } else {
        s.push_str(&format!("  - CLI built-in tools for roles without a worktree: {}. Content they fetch is untrusted (L0).\n", p.native_tools.join(", ")));
    }
    s.push_str("  - Roles with a worktree and shell (Builders): the CLI's standard tools, every request answered by Delphi's rules.\n");
    if p.claudeai_connectors {
        s.push_str("  - Connectors: the CLI's own MCP servers load: the signed-in account's connectors (set up by the organization) and any you configured for the CLI. Anything they return is untrusted (L0); the organization's policy decides which exist, and the list below shows which loaded.\n");
    } else {
        s.push_str("  - Connectors: the account's own connectors are OFF here. Delphi's native connectors (`[connectors.*]`) still work through the bridge.\n");
    }
    s.push_str(&match p.approvals {
        ApprovalSource::Delegate => "  - Approvals: delegated. The CLI runs in auto mode, so the organization's policy and the CLI's own classifier answer first; Delphi asks the operator only for what they cannot settle. Delphi's own tools and Builders stay on Delphi's rules.\n".to_string(),
        ApprovalSource::Delphi => "  - Approvals: Delphi answers every request.\n".to_string(),
    });
    match seen {
        Some(r) => {
            let others: Vec<String> = r.mcp_servers.iter().map(|(n, st)| format!("{} ({})", n, st)).collect();
            s.push_str(&format!("  - Last session reported {} tool(s): {}. MCP servers: {}.\n", r.tools.len(), brief(&r.tools, 24), if others.is_empty() { "none".into() } else { others.join(", ") }));
        }
        None => s.push_str("  - No session has reported its tools yet; the lists above are what Delphi will ask for, not yet confirmed.\n"),
    }
    s
}

fn agy_seat(e: &Endpoint, p: &HarnessProfile, seen: Option<&SeatRecord>) -> String {
    let m = if models(e).is_empty() { String::new() } else { format!("; models {}", models(e)) };
    let mut s = if p.bridge {
        format!("- `{}` (family gemini; the Antigravity CLI `agy`{}): GATED, WITH DELPHI'S TOOLS.\n", e.id, m)
    } else {
        format!("- `{}` (family gemini; the Antigravity CLI `agy`{}): ADVICE-ONLY.\n", e.id, m)
    };
    if p.bridge {
        let web = crate::bridge::agy_native_tools(&p.native_tools);
        s.push_str(&format!("  - Delphi tools: YES, over a plugin the span carries in its own working directory (they appear to the model as `{}<tool>`). A role gets the same Delphi tools it would get on an API seat, each call run under Delphi's classification, taint gates and approvals.\n", crate::bridge::AGY_TOOL_PREFIX));
        s.push_str(&format!("  - Its own tools: a hook asks Delphi before every one and denies all but {}. Its shell, browser, scheduling and subagent tools are switched off, and a hook that fails counts as a denial. (A Builder's file tools go to Delphi for judgement and approval, and its commands run through Delphi's `run_command`.)\n", if web.is_empty() { "none of them".to_string() } else { web.join(", ") }));
        s.push_str("  - Trust: its span starts untrusted (L0) unless `delphi endpoints test --probe` has watched the hook deny every kind of tool on the installed `agy` version; after that it starts as trusted as any role and drops to untrusted when it reads the web. The projects are checked afterwards either way. While it is untrusted, actions that need a trusted span (dispatching, writing specs) ask the operator on a Red card, and it cannot be a Builder (Delphi routes Builder tasks elsewhere).\n");
        s.push_str("  - Good for: a second family that can orchestrate, dispatch, read through Delphi's scoped tools, and sit on a Council or red-team seat; a fallback when Claude's quota is out.\n");
    } else {
        s.push_str("  - No Delphi tool reaches it (the bridge is off in `[harness.agy]`). Do not give it work that needs `timer`, `dispatch_agent`, scoped file access or connectors, and never a Builder task.\n");
        s.push_str("  - It brings its own tools (browser, web search, URL reading, shell, file edit, image generation, scheduling, MCP calls) and nothing here gates them. Delphi therefore runs it in an empty directory, treats everything it returns as untrusted (L0) and discards the run if a project checkout changed.\n");
        s.push_str("  - Good for: a second opinion from another model family, Council seats, red-team review of text you quote to it.\n");
    }
    match seen {
        Some(r) => s.push_str(&format!("  - Last session reported {} tool(s): {}.\n", r.tools.len(), brief(&r.tools, 20))),
        None => s.push_str("  - No session has reported its tools yet.\n"),
    }
    s
}

fn api_seat(e: &Endpoint) -> String {
    let how = match e.path {
        AccessPath::Api => "direct API",
        AccessPath::Cloud => "cloud platform",
        AccessPath::GatewayNative => "gateway (native)",
        AccessPath::GatewayCompat => "gateway (compat; reasoning continuity is degraded)",
        AccessPath::Harness => "harness",
    };
    format!("- `{}` (family {}; {}{}): FULL. Every Delphi tool the role is entitled to, turn by turn, each call under Delphi's approvals.\n", e.id, e.family, how, if models(e).is_empty() { String::new() } else { format!("; models {}", models(e)) })
}

/// The text given to a role that dispatches work. `seen` are the CLIs' own start-up reports.
pub fn render(cfg: &Config, seen: &[SeatRecord]) -> String {
    let mut out = String::from("Tools by model path, from the ratified configuration and what each CLI last reported. Delphi chooses the endpoint for a task from the family and tier you ask for; plan around what that path can do.\n\n");
    let mut any = false;
    for e in cfg.endpoints.iter().filter(|e| cfg.is_allowed(&e.id)) {
        any = true;
        let rec = seen.iter().find(|r| r.endpoint_id == e.id);
        out.push_str(&match (e.path, e.harness.as_deref().unwrap_or("claude")) {
            (AccessPath::Harness, "claude") => claude_seat(e, &cfg.harness.get("claude").cloned().unwrap_or_default(), rec),
            (AccessPath::Harness, "agy") => agy_seat(e, &cfg.harness.get("agy").cloned().unwrap_or_default(), rec),
            (AccessPath::Harness, "codex") => format!("- `{}` (family openai; the Codex CLI `codex`{}): READ-ONLY, UNPROVEN. It answers in text from the prompt alone: no Delphi tools reach it, its output is untrusted (L0), and a Builder task is refused (specs/047 S1). Good for: a second opinion or a Council seat; a fallback when another family's quota is out.\n", e.id, if models(e).is_empty() { String::new() } else { format!("; models {}", models(e)) }),
            (AccessPath::Harness, "copilot") => format!("- `{}` (family {}; the GitHub Copilot CLI `copilot`{}): READ-ONLY, UNPROVEN. One login serves several vendors' models, so the endpoint's family must be the vendor of its model and an answer from any other model is refused. It answers in text from the prompt alone: no Delphi tools reach it, its output is untrusted (L0), and a Builder task is refused (specs/051 S1). Good for: a cross-family second opinion on one login.\n", e.id, e.family, if models(e).is_empty() { String::new() } else { format!("; models {}", models(e)) }),
            (AccessPath::Harness, other) => format!("- `{}` (harness `{}`): not supported; Delphi cannot run it.\n", e.id, other),
            _ => api_seat(e),
        });
    }
    if !any {
        out.push_str("(no endpoint is configured)\n");
    }
    out.push_str("\nWhen a family has more than one path, the ratified order in `[access.order]` decides which is tried first, and a path that is out of quota hands the task to the next. A task that has already acted is never retried elsewhere.\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = r#"
[[endpoints]]
id = "claude-sub"
family = "claude"
path = "harness"
harness = "claude"
credential = "harness-login"
cost_model = "subscription"
models = { fast = "haiku", workhorse = "sonnet", frontier = "opus" }

[[endpoints]]
id = "agy-sub"
family = "gemini"
path = "harness"
harness = "agy"
credential = "harness-login"
cost_model = "subscription"
models = { fast = "gemini-3.8-flash-low" }

[access]
allowed_endpoints = ["claude-sub", "agy-sub"]
[access.order]
claude = ["claude-sub"]
gemini = ["agy-sub"]
"#;

    fn seat(id: &str, tools: &[&str]) -> SeatRecord {
        SeatRecord { endpoint_id: id.into(), harness: "claude".into(), model: "opus".into(), tools: tools.iter().map(|s| s.to_string()).collect(), mcp_servers: vec![("delphi".into(), "connected".into())], bridge: true, seen_unix: 1, ..Default::default() }
    }

    #[test]
    fn the_orchestrator_is_told_which_seat_has_which_tools_by_default() {
        let cfg = Config::parse(BASE).unwrap();
        let text = render(&cfg, &[]);
        assert!(text.contains("`claude-sub`") && text.contains("Delphi tools: YES, over the MCP bridge") && text.contains("mcp__delphi__"));
        assert!(text.contains("CLI built-in tools for roles without a worktree: WebSearch, WebFetch. Content they fetch is untrusted"));
        assert!(text.contains("the CLI's own MCP servers load"));
        assert!(text.contains("Approvals: delegated") && text.contains("Builders stay on Delphi's rules"));
        assert!(text.contains("`agy-sub`") && text.contains("GATED, WITH DELPHI'S TOOLS") && text.contains("mcp_delphibridge_b_") && text.contains("denies all but search_web, read_url_content") && text.contains("cannot be a Builder") && text.contains("starts untrusted (L0) unless") && text.contains("Red card"), "{}", text);
        assert!(!text.contains("ADVICE-ONLY"), "the seat is not advice-only any more");
        assert!(text.contains("No session has reported its tools yet"));
    }

    #[test]
    fn a_narrowed_profile_changes_what_the_seat_claims_and_what_the_cli_reported_is_shown() {
        let cfg = Config::parse(&format!("{}\n[harness.claude]\napprovals = \"delphi\"\nnative_tools = []\nclaudeai_connectors = false\n", BASE)).unwrap();
        let text = render(&cfg, &[seat("claude-sub", &["mcp__delphi__timer", "WebSearch"])]);
        assert!(text.contains("CLI built-in tools for roles without a worktree: none"));
        assert!(text.contains("the account's own connectors are OFF"));
        assert!(text.contains("Approvals: Delphi answers every request"));
        assert!(text.contains("Last session reported 2 tool(s): mcp__delphi__timer, WebSearch. MCP servers: delphi (connected)"), "{}", text);
        let off = Config::parse(&format!("{}\n[harness.claude]\nbridge = false\n", BASE)).unwrap();
        assert!(render(&off, &[]).contains("Delphi tools: NO (the bridge is off"));
    }

    #[test]
    fn an_agy_seat_with_its_bridge_off_is_advice_only_again_and_the_web_tools_follow_the_profile() {
        let off = Config::parse(&format!("{}\n[harness.agy]\nbridge = false\n", BASE)).unwrap();
        let text = render(&off, &[]);
        assert!(text.contains("ADVICE-ONLY") && text.contains("No Delphi tool reaches it") && !text.contains("GATED"), "{}", text);
        let narrow = Config::parse(&format!("{}\n[harness.agy]\nnative_tools = []\n", BASE)).unwrap();
        assert!(render(&narrow, &[]).contains("denies all but none of them"));
        let own = Config::parse(&format!("{}\n[harness.agy]\nnative_tools = [\"WebSearch\", \"Read\", \"search_web\"]\n", BASE)).unwrap();
        let t = render(&own, &[]);
        assert!(t.contains("denies all but search_web. "), "a Claude-only name means nothing to agy, and a repeat is not listed twice: {}", t);
    }

    #[test]
    fn an_api_endpoint_is_full_and_an_endpoint_outside_the_pin_is_not_mentioned() {
        let cfg = Config::parse(&format!("{}\n[[endpoints]]\nid = \"direct\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:K\"\n", BASE)).unwrap();
        assert!(!render(&cfg, &[]).contains("`direct`"), "not in allowed_endpoints");
        let all = Config::parse(&BASE.replace("allowed_endpoints = [\"claude-sub\", \"agy-sub\"]", "allowed_endpoints = [\"claude-sub\", \"agy-sub\", \"direct\"]").replace("[access.order]", "[[endpoints]]\nid = \"direct\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:K\"\n[access.order]")).unwrap();
        assert!(render(&all, &[]).contains("`direct` (family claude; direct API): FULL"));
    }

    #[test]
    fn records_persist_and_an_unchanged_report_does_not_rewrite_the_file() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("harness-tools.json");
        let inv = Inventory::open(p.clone());
        inv.record(seat("claude-sub", &["a", "b"]));
        let first = std::fs::metadata(&p).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        inv.record(SeatRecord { seen_unix: 99, ..seat("claude-sub", &["a", "b"]) });
        assert_eq!(std::fs::metadata(&p).unwrap().modified().unwrap(), first, "same tools, same servers: nothing to write");
        inv.record(seat("claude-sub", &["a", "b", "c"]));
        assert_eq!(Inventory::open(p).seats()[0].tools.len(), 3);
        std::fs::write(d.path().join("bad.json"), "not json").unwrap();
        assert!(Inventory::open(d.path().join("bad.json")).seats().is_empty(), "a damaged cache starts empty");
    }

    #[test]
    fn long_tool_lists_are_shortened() {
        let names: Vec<String> = (0..60).map(|i| format!("t{}", i)).collect();
        let b = brief(&names, 24);
        assert!(b.ends_with("and 36 more") && b.starts_with("t0, t1"));
    }

    /// §24.16 item 6: the connector evidence is kept with the CLI version it came from, and a launch that loaded none (strict config)
    /// never erases it.
    #[test]
    fn connector_evidence_is_kept_with_its_version_and_a_launch_that_saw_none_does_not_erase_it() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("harness-tools.json");
        let inv = Inventory::open(p.clone());
        inv.record_connectors("claude-sub", "/bin/claude", Some("2.1.400".into()), vec![("claude.ai Docs".into(), BTreeMap::new())], vec!["x".into()]);
        assert!(inv.seats().is_empty(), "no record for the endpoint: nothing is invented");
        inv.record(seat("claude-sub", &["a"]));
        inv.record_connectors("claude-sub", "/bin/claude", Some("2.1.400".into()), vec![("claude.ai Docs".into(), BTreeMap::new())], vec!["mcp__claude_ai_Docs__s".into()]);
        inv.record(seat("claude-sub", &["a", "b"]));
        inv.record_connectors("claude-sub", "/bin/claude", Some("2.1.400".into()), vec![], vec![]);
        let s = Inventory::open(p).seats();
        assert_eq!((s[0].cli_version.as_deref(), s[0].connector_identity.len(), s[0].connector_tools.clone()), (Some("2.1.400"), 1, vec!["mcp__claude_ai_Docs__s".to_string()]), "a new record and an empty report keep the evidence");
    }
}
