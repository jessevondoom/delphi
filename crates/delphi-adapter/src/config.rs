//! The model-access part of `config.toml` (`specs/009` §5, `specs/002` §4): endpoints, the access
//! policy, family→tier maps and the per-model catalog.
//!
//! Parsing is strict and returns every problem at once. The `[[endpoints]]`, `[access]` and
//! `[auth.*]` blocks are what `local/ratified.lock` pins; this module only reads them.

use crate::credential::CredentialRef;
use delphi_core::budget::Price;
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum AccessPath {
    #[serde(rename = "api")]
    Api,
    #[serde(rename = "cloud")]
    Cloud,
    #[serde(rename = "gateway-native")]
    GatewayNative,
    #[serde(rename = "gateway-compat")]
    GatewayCompat,
    #[serde(rename = "harness")]
    Harness,
}

impl AccessPath {
    pub fn as_str(&self) -> &'static str {
        match self {
            AccessPath::Api => "api",
            AccessPath::Cloud => "cloud",
            AccessPath::GatewayNative => "gateway-native",
            AccessPath::GatewayCompat => "gateway-compat",
            AccessPath::Harness => "harness",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Endpoint {
    pub id: String,
    pub family: String,
    pub path: AccessPath,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub region: Option<String>,
    /// Vertex AI project.
    #[serde(default)]
    pub project: Option<String>,
    #[serde(default)]
    pub base_url: Option<String>,
    pub credential: String,
    /// Tier → concrete model ID for this endpoint; overrides the global `[models.<family>]`.
    #[serde(default)]
    pub models: BTreeMap<String, String>,
    /// Extra request headers (for example a cost-center header). Values are treated as secrets for redaction.
    #[serde(default)]
    pub headers: BTreeMap<String, String>,
    #[serde(default)]
    pub cost_model: Option<String>,
    #[serde(default)]
    pub harness: Option<String>,
    /// `anthropic-beta` flags to send. When empty and thinking is on, the interleaved-thinking flag is used.
    #[serde(default)]
    pub betas: Vec<String>,
}

impl Endpoint {
    /// Can a role that writes files or runs commands be served here? Every API path can. A subscription
    /// harness can only if it has a per-action approval bridge: `claude` does, `agy` does not (`specs/009` §7B),
    /// so `agy` is limited to read-only roles and Council seats. (The engine adds an `agy` seat whose gate it has seen
    /// hold, `specs/020` §8.7; that is a fact about the installed CLI, not about the configuration.)
    pub fn can_mutate(&self) -> bool {
        self.path != AccessPath::Harness || self.harness.as_deref().unwrap_or("claude") == "claude"
    }

    /// Is a call here paid for by a subscription metered in tokens, rather than priced from the catalog?
    pub fn is_metered_by_subscription(&self) -> bool {
        self.path == AccessPath::Harness || self.cost_model.as_deref() == Some("subscription")
    }

    /// A model running on this machine (`cost_model = "local"`): it costs nothing, so it needs no prices to be reserved against.
    pub fn is_local(&self) -> bool {
        self.cost_model.as_deref() == Some("local")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum AuthFlow {
    #[serde(rename = "device_code")]
    DeviceCode,
    #[serde(rename = "client_credentials")]
    ClientCredentials,
    /// Authorization code with PKCE, redirected to a loopback port (`specs/010` §5).
    #[serde(rename = "loopback_pkce")]
    LoopbackPkce,
}

/// One `[auth.<name>]` block (`specs/009` §4.1). Delphi ships no client ids: they come from the operator.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AuthBlock {
    pub flow: AuthFlow,
    /// OIDC discovery root; or give the URLs below directly.
    #[serde(default)]
    pub issuer: Option<String>,
    #[serde(default)]
    pub token_url: Option<String>,
    #[serde(default)]
    pub device_authorization_url: Option<String>,
    #[serde(default)]
    pub authorization_url: Option<String>,
    pub client_id: String,
    #[serde(default)]
    pub scopes: Vec<String>,
    #[serde(default)]
    pub audience: Option<String>,
    /// `keychain:<name>` only; never an inline secret.
    #[serde(default)]
    pub client_secret: Option<String>,
    /// Loopback PKCE: the fixed port registered with the provider (an ephemeral one when unset).
    #[serde(default)]
    pub redirect_port: Option<u16>,
    /// Extra query parameters for the authorization request, for providers that need them to issue a refresh
    /// token (Google: `access_type = "offline"`, `prompt = "consent"`).
    #[serde(default)]
    pub authorization_params: BTreeMap<String, String>,
}

/// What a connector tool does, as the operator ratified it (`specs/010` §3, §6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum ToolClass {
    /// Reads. Amber on first use per task unless `first_use = "allow"`; always asks when a tainted span puts text in a query.
    #[serde(rename = "read")]
    Read,
    /// Creates something private (a draft, a hold with no invitees). Amber, with the full payload.
    #[serde(rename = "draft")]
    Draft,
    /// Sends, posts, shares, invites or deletes. Red, bound to the payload's hash, never auto-approved.
    #[serde(rename = "write")]
    Write,
}

impl ToolClass {
    pub fn as_str(&self) -> &'static str {
        match self {
            ToolClass::Read => "read",
            ToolClass::Draft => "draft",
            ToolClass::Write => "write",
        }
    }
}

fn default_max_arg_chars() -> usize {
    128
}

fn default_calls_per_minute() -> u32 {
    30
}

fn default_max_result_chars() -> usize {
    20_000
}

fn default_transport() -> String {
    "http".into()
}

/// One `[connectors.<name>]` block (`specs/010` §3). Pinned by hash with `[access]`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Connector {
    /// `http` (Streamable HTTP). stdio is later.
    #[serde(default = "default_transport")]
    pub transport: String,
    pub url: String,
    /// The `[auth.<name>]` block whose login signs the operator in (`delphi auth login <name>`). `None` means the
    /// server needs no login.
    #[serde(default)]
    pub login: Option<String>,
    /// The identity the login must resolve to (an email, a Slack team id). Checked after login; a mismatch discards the token.
    #[serde(default)]
    pub account: Option<String>,
    /// Exact host names this connector may reach, redirects included. No wildcards.
    pub hosts: Vec<String>,
    /// Canonical role IDs offered these tools.
    pub roles: Vec<String>,
    /// Delphi's own allowlist and classification of the server's tools. Anything not listed is invisible.
    pub tools: BTreeMap<String, ToolClass>,
    #[serde(default = "default_max_arg_chars")]
    pub max_arg_chars: usize,
    /// `ask` (Amber once per task) or `allow` (Green) for read tools.
    #[serde(default)]
    pub first_use: Option<String>,
    #[serde(default = "default_calls_per_minute")]
    pub calls_per_minute: u32,
    /// A tool result longer than this goes to the payload store, and the model gets an excerpt and a pointer.
    #[serde(default = "default_max_result_chars")]
    pub max_result_chars: usize,
    /// How `account` is looked up after login: `google` (the OpenID userinfo email). Others arrive with their connectors.
    #[serde(default)]
    pub identity: Option<String>,
}

/// Who answers the tool-permission questions a subscription CLI raises (`specs/020` §5).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ApprovalSource {
    /// Delphi's own tiers, taint gates and cards decide every request.
    Delphi,
    /// For roles that do not edit files or run commands, the CLI's own policy decides (organization settings and
    /// its auto-mode classifier); Delphi is asked only about what that policy cannot settle. Builders always stay on
    /// Delphi's rules. This is the default: the organization's own policy is the stronger authority (operator, 2026-10-25).
    #[default]
    Delegate,
}

/// The CLI's own tools every role without a worktree gets unless a profile says otherwise. File access is not here on
/// purpose: Delphi's own file tools carry the role's scope and the provenance stamps the CLI's cannot.
pub const DEFAULT_NATIVE_TOOLS: [&str; 2] = ["WebSearch", "WebFetch"];

fn default_native_tools() -> Vec<String> {
    DEFAULT_NATIVE_TOOLS.iter().map(|s| s.to_string()).collect()
}

/// One `[harness.<name>]` block (`specs/020` §3). Optional: with no block every default below applies, so nothing has to
/// be ratified to use them. A block is pinned by hash with `[access]`, so a local edit cannot widen what it narrows.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HarnessProfile {
    /// Offer the role's Delphi tools to the CLI over a per-span MCP bridge. Off means the old text-only seat.
    #[serde(default = "yes")]
    pub bridge: bool,
    #[serde(default)]
    pub approvals: ApprovalSource,
    /// The CLI's own built-in tools given to roles that have no worktree. Builders always get the CLI's standard set.
    #[serde(default = "default_native_tools")]
    pub native_tools: Vec<String>,
    /// Let the CLI load the MCP servers its sign-in provides (claude.ai connectors the organization set up, and any the
    /// operator configured for the CLI). Off, the CLI is started with only the Delphi bridge (`--strict-mcp-config`).
    #[serde(default = "yes")]
    pub claudeai_connectors: bool,
    /// Exact names (`mcp__<server>__<tool>`) of the account's connector tools that only read. A listed tool is allowed
    /// without a card; any other connector tool the CLI asks about is treated as a possible write (a Red card).
    #[serde(default)]
    pub connector_reads: Vec<String>,
    /// Extra environment variable names passed through to the CLI, for setups that configure it that way
    /// (`ANTHROPIC_BASE_URL`, `AWS_PROFILE`, `CLAUDE_CODE_USE_BEDROCK`). Names only; the values come from the daemon's environment.
    #[serde(default)]
    pub env_allow: Vec<String>,
    /// Reserved for the strict (sandboxed) profile of `specs/009` §7; read and ignored today.
    #[serde(default)]
    pub profile: Option<String>,
    /// CLI features (`specs/021`): `effort`, `max_turns`, `max_budget_usd`, `fallback_models`, `partial_messages`, `session`,
    /// `json_schema`, `add_dirs`, `agents`, `settings`, and for agy `mode`, `sandbox`, `print_timeout_secs`. They are kept as
    /// raw values here so the block stays ratified and strict about unknown keys; the engine checks and reads them
    /// (`harness_opts.rs`), and reports a bad value on attach.
    #[serde(default)]
    pub effort: Option<toml::Value>,
    #[serde(default)]
    pub json_schema: Option<toml::Value>,
    #[serde(default)]
    pub session: Option<toml::Value>,
    #[serde(default)]
    pub add_dirs: Option<toml::Value>,
    #[serde(default)]
    pub sandbox: Option<toml::Value>,
    #[serde(default)]
    pub print_timeout_secs: Option<toml::Value>,
    /// `idle_secs` (`specs/089` §19): how long this CLI may send no event before it is killed, 60 to 1800 s. Raw, as `effort` is, so a
    /// value of the wrong type is a notice from the engine, never a config that fails to load.
    #[serde(default)]
    pub idle_secs: Option<toml::Value>,
    #[serde(default)]
    pub max_turns: Option<toml::Value>,
    #[serde(default)]
    pub max_budget_usd: Option<toml::Value>,
    #[serde(default)]
    pub fallback_models: Option<toml::Value>,
    #[serde(default)]
    pub partial_messages: Option<toml::Value>,
    #[serde(default)]
    pub agents: Option<toml::Value>,
    #[serde(default)]
    pub settings: Option<toml::Value>,
    #[serde(default)]
    pub mode: Option<toml::Value>,
    /// Copilot (`specs/051` §8): `"gh"` lets `delphi doctor` read the account's quota snapshot through the operator's `gh` login.
    /// Claude (`specs/149` §4.2): `"oauth"` reads the usage endpoint with Claude's own login token. Both are a credential Delphi does
    /// not otherwise hold, on an undocumented endpoint. Off when absent or `"off"`.
    #[serde(default)]
    pub quota_source: Option<String>,
    /// The most bytes of prompt a seat on this CLI is sent (`specs/131` S2). Unset: 150,000, the default for a carrier whose input
    /// ceiling has not been measured. Over it, the context slices from pointers are shortened (never the system text or the contract).
    #[serde(default)]
    pub max_prompt_bytes: Option<u64>,
    /// Where this CLI is installed, an absolute path recorded by `delphi doctor` or `delphi init` (`specs/137` §4.1 item 2). With no
    /// `[daemon] path` ratified, its directory is added to the daemon's `PATH`.
    #[serde(default)]
    pub path: Option<String>,
    /// When a seat on this CLI starts with the CLI's own sandbox switched on (`specs/137` §4.3): `unattended` (the default) for every
    /// seat but the interactive session's own turn-by-turn seat, `always`, or `never`. Ratified with the rest of the block.
    #[serde(default)]
    pub native_sandbox: NativeSandbox,
}

/// `[harness.<cli>] native_sandbox` (`specs/137` §4.3 item 1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NativeSandbox {
    /// Every seat except the interactive one. Whether a client happens to be attached is not consulted.
    #[default]
    Unattended,
    Always,
    Never,
}

impl NativeSandbox {
    pub fn as_str(self) -> &'static str {
        match self {
            NativeSandbox::Unattended => "unattended",
            NativeSandbox::Always => "always",
            NativeSandbox::Never => "never",
        }
    }

    /// Whether a seat asks for the carrier's sandbox: `attended` is the interactive session's own turn-by-turn seat.
    pub fn wanted(self, attended: bool) -> bool {
        match self {
            NativeSandbox::Unattended => !attended,
            NativeSandbox::Always => true,
            NativeSandbox::Never => false,
        }
    }
}

impl Default for HarnessProfile {
    fn default() -> Self {
        HarnessProfile { bridge: true, approvals: ApprovalSource::Delegate, native_tools: default_native_tools(), claudeai_connectors: true, connector_reads: vec![], env_allow: vec![], profile: None, effort: None, json_schema: None, session: None, add_dirs: None, sandbox: None, print_timeout_secs: None, idle_secs: None, max_turns: None, max_budget_usd: None, fallback_models: None, partial_messages: None, agents: None, settings: None, mode: None, quota_source: None, max_prompt_bytes: None, path: None, native_sandbox: NativeSandbox::Unattended }
    }
}

/// `[daemon]` (`specs/137` §4.1): the environment every daemon starts with. Ratified (`lock::ACCESS_KEYS`), read when a daemon starts.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DaemonConfig {
    /// The daemon's `PATH`, as absolute directories. Unset: the starting process's `PATH` plus each `[harness.<cli>] path` directory
    /// (the fixed `/usr/bin:/bin:/usr/sbin:/sbin` plus those when it has none, 137-A1).
    pub path: Option<Vec<String>>,
    /// Names of the operator's environment variables a daemon receives besides the base and the `env:` credentials (for example
    /// `SSH_AUTH_SOCK`, `HTTPS_PROXY`). Names only; a reserved name is an error.
    pub env_pass: Vec<String>,
}

/// `[quota]` (`specs/149` §5). `routing`: `off` (default), `advise` (headroom breaks ties) or `avoid` (also leaves out a seat whose
/// tightest window is over `avoid_above` when another allowed endpoint of the same family and tier has headroom).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct QuotaConfig {
    pub routing: Option<String>,
    /// Above 0, at most 1; 0.90 when unset.
    pub avoid_above: Option<f64>,
    /// Seconds after which a meter is stale; 600 when unset.
    pub max_age_secs: Option<i64>,
}

/// The keys of `[forge]` that `delphi forge clean` reads (`specs/135` §24.5 and its erratum E1). Read from the operator's
/// `config.toml` only, never from a project's files. A value outside its range is refused when the configuration loads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgeCleanConfig {
    /// `disk_clean_percent`: the disk use, in percent of a filesystem, above which the skill cleans before building (50 to 99).
    pub disk_clean_percent: u32,
    /// `cache_globs`: the build-cache locations reported; each expanded from `~` only.
    pub cache_globs: Vec<String>,
    /// `cache_idle_hours`: a cache modified more recently than this is kept (1 to 720).
    pub cache_idle_hours: u32,
}

impl Default for ForgeCleanConfig {
    fn default() -> Self {
        ForgeCleanConfig { disk_clean_percent: 85, cache_globs: vec!["~/.cache/delphi-target-*".into(), "~/.cache/delphi-*-target".into()], cache_idle_hours: 24 }
    }
}

impl ForgeCleanConfig {
    /// The three keys of a parsed `config.toml`; absent keys take their defaults, a bad value is an error naming the key.
    pub fn of_config(root: &toml::Value) -> Result<ForgeCleanConfig, Vec<String>> {
        let mut c = ForgeCleanConfig::default();
        let mut errs = Vec::new();
        let f = root.get("forge");
        let int = |k: &str| f.and_then(|f| f.get(k));
        if let Some(v) = int("disk_clean_percent") {
            match v.as_integer().filter(|n| (50..=99).contains(n)) {
                Some(n) => c.disk_clean_percent = n as u32,
                None => errs.push(format!("[forge] disk_clean_percent = {} is not valid: a whole number from 50 to 99 (85 is the default)", v)),
            }
        }
        if let Some(v) = int("cache_idle_hours") {
            match v.as_integer().filter(|n| (1..=720).contains(n)) {
                Some(n) => c.cache_idle_hours = n as u32,
                None => errs.push(format!("[forge] cache_idle_hours = {} is not valid: a whole number from 1 to 720 (24 is the default)", v)),
            }
        }
        if let Some(v) = int("cache_globs") {
            match v.as_array().map(|a| a.iter().map(|x| x.as_str().filter(|s| !s.is_empty()).map(str::to_string)).collect::<Option<Vec<String>>>()) {
                Some(Some(g)) => c.cache_globs = g,
                _ => errs.push("[forge] cache_globs must be a list of non-empty strings (paths, `~` expanded, `*` and `?` in a name)".into()),
            }
        }
        if errs.is_empty() { Ok(c) } else { Err(errs) }
    }

    /// As [`ForgeCleanConfig::of_config`], from a `config.toml` text.
    pub fn of_config_text(text: &str) -> Result<ForgeCleanConfig, Vec<String>> {
        let root: toml::Value = toml::from_str(text).map_err(|e| vec![format!("config.toml is not valid TOML: {}", e)])?;
        ForgeCleanConfig::of_config(&root)
    }
}

/// The shipped family table (`specs/091` SR-2), the one list of family names: a new family is a table entry, never a change to
/// routing or to this check (`specs/056` §3.6, `specs/132` OD-5). A workspace's own `model-families.toml` is read by the engine.
const SHIPPED_FAMILY_TABLE: &str = include_str!("../../delphi-engine/src/model_families.toml");

fn family_rows() -> Vec<(String, String)> {
    let Ok(v) = toml::from_str::<toml::Value>(SHIPPED_FAMILY_TABLE) else { return vec![] };
    v.get("family").and_then(|f| f.as_array()).into_iter().flatten().filter_map(|r| Some((r.get("pattern")?.as_str()?.to_ascii_lowercase(), r.get("family")?.as_str()?.to_string()))).collect()
}

/// Every family name a config may use: those of the family table, then `local` (a local server, whose models no vendor table maps).
pub fn known_families() -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (_, f) in family_rows() {
        if !out.contains(&f) {
            out.push(f);
        }
    }
    out.push("local".into());
    out
}

/// The family the shipped table gives a model id, first match wins; `*` matches any run of characters.
pub fn family_of_model(model: &str) -> Option<String> {
    let m = model.to_ascii_lowercase();
    let glob = |p: &str| -> bool {
        let parts: Vec<&str> = p.split('*').collect();
        if parts.len() == 1 {
            return p == m;
        }
        let (first, last) = (parts[0], parts[parts.len() - 1]);
        if !m.starts_with(first) || !m.ends_with(last) || m.len() < first.len() + last.len() {
            return false;
        }
        let mut at = first.len();
        let end = m.len() - last.len();
        parts[1..parts.len() - 1].iter().all(|mid| match m[at..end].find(mid) {
            Some(i) => {
                at += i + mid.len();
                true
            }
            None => false,
        })
    };
    family_rows().into_iter().find(|(p, _)| glob(p)).map(|(_, f)| f)
}

pub(crate) fn host_of(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let auth = rest.split(['/', '?', '#']).next()?;
    let auth = auth.rsplit('@').next()?;
    let host = if let Some(stripped) = auth.strip_prefix('[') { stripped.split(']').next()? } else { auth.split(':').next()? };
    (!host.is_empty()).then(|| host.to_lowercase())
}

impl Connector {
    pub fn host(&self) -> Option<String> {
        host_of(&self.url)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Access {
    #[serde(default)]
    pub order: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    pub allowed_endpoints: Option<Vec<String>>,
    /// The operator's standing consent for read-only foreign seats, tokens per 24 hours (`specs/104` §5, §12 A4). Pinned with the rest of
    /// `[access]`: only the ratified copy counts. 0 (the default) is off.
    #[serde(default)]
    pub standing_foreign_tokens: u64,
    /// Role → model family (any family the family table names, or `local`) for roles that should not use the default (`primary`).
    #[serde(default)]
    pub role_family: BTreeMap<String, String>,
    /// The family roles are served by unless `role_family` says otherwise (`specs/035` D-1). Unset: `claude` when an allowed
    /// Claude endpoint exists, else the first allowed family.
    #[serde(default)]
    pub primary: Option<String>,
    /// The families tried, in this order, when the primary has nothing usable (`specs/035` D-2). Unlisted ones follow in declaration order, `local` last.
    #[serde(default)]
    pub failover: Vec<String>,
    /// What to do when only a weaker or reduced model is left (`specs/035` D-4).
    #[serde(default)]
    pub on_weaker: OnWeaker,
}

/// `[access] on_weaker`: `ask` puts a card to the operator; `finish` lets a task already under way carry on without one;
/// `never` runs nothing weaker and waits for the primary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OnWeaker {
    #[default]
    Ask,
    Finish,
    Never,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct CatalogEntry {
    pub max_output_tokens: u64,
    #[serde(default)]
    pub min_thinking_budget: u32,
    #[serde(default)]
    pub max_thinking_budget: u32,
    /// The context window in tokens; 0 means unknown, which routing never treats as too small.
    #[serde(default)]
    pub context_tokens: u64,
    /// Claude: the thinking budget counts inside `max_tokens`; Gemini: it is additive.
    #[serde(default = "yes")]
    pub thinking_in_max_tokens: bool,
    #[serde(default)]
    pub input_usd_per_mtok: f64,
    #[serde(default)]
    pub cache_read_usd_per_mtok: f64,
    #[serde(default)]
    pub cache_write_usd_per_mtok: f64,
    #[serde(default)]
    pub output_usd_per_mtok: f64,
    /// A reduced model is never a peer of one that is not, whatever tier it is mapped to (`specs/035` D-3). Unset: reduced
    /// when the endpoint is `cost_model = "local"`.
    #[serde(default)]
    pub reduced: Option<bool>,
    /// The lineage the model belongs to when that is not its endpoint's family: a Claude model served from Gemini's own pool is
    /// `lineage = "claude"` (`specs/035` D-10). Unset: the endpoint's family.
    #[serde(default)]
    pub lineage: Option<String>,
}

fn yes() -> bool {
    true
}

impl CatalogEntry {
    pub fn price(&self) -> Price {
        Price { input: self.input_usd_per_mtok, output: self.output_usd_per_mtok, cache_read: self.cache_read_usd_per_mtok, cache_write: self.cache_write_usd_per_mtok }
    }

    pub fn has_prices(&self) -> bool {
        self.input_usd_per_mtok > 0.0 && self.output_usd_per_mtok > 0.0
    }
}

/// The live configuration, replaceable while the daemon runs (for example when the operator ratifies new
/// endpoints). Readers take a snapshot with [`SharedConfig::get`] and use it for the whole operation.
#[derive(Clone)]
pub struct SharedConfig(std::sync::Arc<std::sync::RwLock<std::sync::Arc<Config>>>);

impl SharedConfig {
    pub fn new(c: Config) -> SharedConfig {
        SharedConfig(std::sync::Arc::new(std::sync::RwLock::new(std::sync::Arc::new(c))))
    }

    pub fn get(&self) -> std::sync::Arc<Config> {
        self.0.read().unwrap().clone()
    }

    pub fn set(&self, c: Config) {
        *self.0.write().unwrap() = std::sync::Arc::new(c);
    }
}

/// Thresholds of the model pool (`specs/002` §4.1). Every field is optional in `[routing.pool]`.
#[derive(Debug, Clone, PartialEq)]
pub struct PoolTuning {
    /// Consecutive throttles of one `(endpoint, model)` that, over `throttle_window_secs`, count as exhaustion.
    pub throttle_attempts: u32,
    pub throttle_window_secs: i64,
    /// First re-probe of an exhausted model with no known reset time, then doubling up to `reprobe_max_secs`.
    pub reprobe_first_secs: i64,
    pub reprobe_max_secs: i64,
}

impl Default for PoolTuning {
    fn default() -> PoolTuning {
        PoolTuning { throttle_attempts: 3, throttle_window_secs: 600, reprobe_first_secs: 900, reprobe_max_secs: 4 * 3600 }
    }
}

/// How a dispatch picks its model (`specs/056`): `static` is the role's tier as before (the default, until a benchmark shows
/// `discovered` no worse, 056 OD-5); `discovered` assigns by capability class, evidence and quota.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Assignment {
    #[default]
    Static,
    Discovered,
}

impl Assignment {
    pub fn parse(s: &str) -> Option<Assignment> {
        match s {
            "static" => Some(Assignment::Static),
            "discovered" => Some(Assignment::Discovered),
            _ => None,
        }
    }
}

/// A carrier's cost class (`specs/132` §5.2): `low` under 1x, `standard` at 1x, `premium` over 1x. Ordered, so a cap admits
/// every class at or below it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum CostClass {
    Low,
    #[default]
    Standard,
    Premium,
}

impl CostClass {
    pub fn parse(s: &str) -> Option<CostClass> {
        match s {
            "low" => Some(CostClass::Low),
            "standard" => Some(CostClass::Standard),
            "premium" => Some(CostClass::Premium),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            CostClass::Low => "low",
            CostClass::Standard => "standard",
            CostClass::Premium => "premium",
        }
    }
}

/// `[routing] max_cost_class` (`specs/056` §10.5): the highest cost class that may serve a role. Ratified (`lock::PINNED_KEYS`), so
/// the daemon reads it only from the ratified copy. Absent, every role's cap is `standard` (OD-A1). A cap only removes candidates.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CostCap {
    pub default: CostClass,
    pub roles: BTreeMap<String, CostClass>,
}

/// The core roles a per-role `max_cost_class` may name; any other role takes the `default`.
pub const COST_CAP_ROLES: &[&str] = &["orchestrator", "builder", "architect", "investigator", "scout", "strategist", "red-team", "writer", "messenger", "validator", "administrator", "assistant", "advocate"];

impl CostCap {
    pub fn of(&self, role: &str) -> CostClass {
        self.roles.get(role).copied().unwrap_or(self.default)
    }

    /// `"standard"` for every role, or `{ default = "standard", architect = "premium" }`. Every error is a sentence.
    pub fn parse(v: &toml::Value) -> Result<CostCap, String> {
        const VALUES: &str = "\"low\", \"standard\" or \"premium\"";
        let class = |what: &str, v: &toml::Value| v.as_str().and_then(CostClass::parse).ok_or_else(|| format!("[routing] max_cost_class{what} must be {VALUES}, not {v}"));
        match v {
            toml::Value::String(_) => Ok(CostCap { default: class("", v)?, roles: BTreeMap::new() }),
            toml::Value::Table(t) => {
                let default = t.get("default").ok_or("[routing] max_cost_class as a table needs a `default` for the roles it does not name")?;
                let mut cap = CostCap { default: class(".default", default)?, roles: BTreeMap::new() };
                for (role, x) in t.iter().filter(|(k, _)| *k != "default") {
                    if !COST_CAP_ROLES.contains(&role.as_str()) {
                        return Err(format!("[routing] max_cost_class names `{role}`, which is not a role (one of {})", COST_CAP_ROLES.join(", ")));
                    }
                    cap.roles.insert(role.clone(), class(&format!(".{role}"), x)?);
                }
                Ok(cap)
            }
            other => Err(format!("[routing] max_cost_class must be {VALUES}, or a table of them with a `default`, not {other}")),
        }
    }
}

/// How the orchestrator learns of bundle agents (`specs/041` §4, §5.7): `flat` is the one-line-per-agent list as before (the
/// default, until the labeled set meets the recall bar); `auto` swaps in the domain index and `search_agent_registry` once
/// there are more agents than the list holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RegistryMode {
    #[default]
    Flat,
    Auto,
}

impl RegistryMode {
    pub fn parse(s: &str) -> Option<RegistryMode> {
        match s {
            "flat" => Some(RegistryMode::Flat),
            "auto" => Some(RegistryMode::Auto),
            _ => None,
        }
    }
}

/// Results per `(role, kind, model)` that make measured evidence "enough" (`specs/056` OD-3).
pub const DEFAULT_EVIDENCE_ENOUGH: u32 = 8;

/// Largest grade, up or down (`specs/056` §4).
pub const GRADE_LIMIT: i32 = 2;

/// One role's grades: the role's own and one per task kind (`specs/056` §4).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RoleGrade {
    pub role: i32,
    pub kinds: BTreeMap<String, i32>,
}

/// `[grades]` (ratified): a small signed integer per role, `architect = 1`, or per kind, `[grades.builder] docs = -1` with
/// `default` for the role itself. Positive promotes, negative nerfs, within ±2.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Grades {
    pub roles: BTreeMap<String, RoleGrade>,
}

impl Grades {
    /// The grade for `role`, for `kind` when one is named and set, else the role's own; 0 when none.
    pub fn of(&self, role: &str, kind: Option<&str>) -> i32 {
        let Some(g) = self.roles.get(role) else { return 0 };
        kind.and_then(|k| g.kinds.get(k).copied()).unwrap_or(g.role)
    }

    pub fn parse(v: &toml::Value) -> Result<Grades, Vec<String>> {
        let Some(t) = v.as_table() else { return Err(vec!["[grades] must be a table".into()]) };
        let mut out = Grades::default();
        let mut errs = Vec::new();
        let mut one = |what: String, x: &toml::Value| match x.as_integer() {
            Some(n) if n.abs() <= GRADE_LIMIT as i64 => Some(n as i32),
            _ => {
                errs.push(format!("[grades] {what} must be a whole number from -{GRADE_LIMIT} to {GRADE_LIMIT}"));
                None
            }
        };
        for (role, x) in t {
            let mut g = RoleGrade::default();
            match x {
                toml::Value::Table(kinds) => {
                    for (k, n) in kinds {
                        let Some(n) = one(format!("{role}.{k}"), n) else { continue };
                        if k == "default" { g.role = n } else { g.kinds.insert(k.clone(), n); }
                    }
                }
                n => g.role = one(role.clone(), n).unwrap_or(0),
            }
            out.roles.insert(role.clone(), g);
        }
        if errs.is_empty() { Ok(out) } else { Err(errs) }
    }
}

/// `[routing] single_call_harness` (`specs/143` §2.1 item 4): whether a harness endpoint may serve a single call (one prompt, one
/// answer, no tools) through the single-turn bridge.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SingleCallHarness {
    /// A harness serves a single call only when no other allowed endpoint is eligible for it.
    #[default]
    Auto,
    /// A harness competes like any endpoint.
    On,
    /// A harness never serves a single call.
    Off,
}

impl SingleCallHarness {
    /// The key, as a notice and the doctor name it.
    pub const KEY: &'static str = "[routing] single_call_harness";

    pub fn parse(s: &str) -> Option<SingleCallHarness> {
        match s {
            "auto" => Some(SingleCallHarness::Auto),
            "on" => Some(SingleCallHarness::On),
            "off" => Some(SingleCallHarness::Off),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            SingleCallHarness::Auto => "auto",
            SingleCallHarness::On => "on",
            SingleCallHarness::Off => "off",
        }
    }
}

/// `[routing]`: the model pool and per-role targets (`specs/002` §4.1, D-26). Other keys in the table
/// (`enable_dynamic_scaling`, …) are not read here.
#[derive(Debug, Clone, PartialEq)]
pub struct Routing {
    /// Model IDs in preference order, as written; `None` when `[routing.pool]` has no `order`.
    pub pool: Option<Vec<String>>,
    /// Role → target model ID.
    pub targets: BTreeMap<String, String>,
    pub tuning: PoolTuning,
    /// `[routing] assignment` (`specs/056`).
    pub assignment: Assignment,
    /// `[routing] evidence_enough`: measured results that make a model scored by them alone.
    pub evidence_enough: u32,
    /// `[routing.reserve] <role>`: the share (0 to 1) of the mission budget kept for that role; other roles cannot spend it.
    pub reserve: BTreeMap<String, f64>,
    /// `[routing] registry` (`specs/041`).
    pub registry: RegistryMode,
    /// `[routing] emergency_endpoint` and `emergency_model` (`specs/056` §3.5): a local model that only saves state when
    /// every ratified seat is out of quota. Both set, or neither (off). Never part of ordinary routing.
    pub emergency: Option<(String, String)>,
    /// `[routing] max_cost_class` (`specs/056` §10.5), ratified; `standard` for every role when absent.
    pub max_cost_class: CostCap,
    /// `[routing] single_call_harness` (`specs/143` §2.1 item 4); `auto` when absent.
    pub single_call_harness: SingleCallHarness,
    /// `[routing] single_call_harness_timeout_secs` (`specs/143` §2.3 item 4): how long a bridged call may run. 180 when absent.
    pub single_call_harness_timeout_secs: u64,
    /// `[routing] single_call_harness_parallel` (`specs/143` §2.3 item 3): bridged calls at once on one endpoint. 2 when absent.
    pub single_call_harness_parallel: u64,
}

/// The longest a bridged call runs when the config does not say.
pub const DEFAULT_SINGLE_CALL_TIMEOUT_SECS: u64 = 180;

/// `[bridge]` (`specs/143`): the single-turn harness bridge.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BridgeConfig {
    /// `[bridge.claude] credential`: a credential reference (never the token) for the subscription token the bridge signs the
    /// `claude` CLI in with (`specs/143` §2.2 item 1, §2.9). Absent: that CLI is not eligible for a single call (§2.9 item 4).
    pub claude_credential: Option<String>,
    /// `[bridge.copilot] credential`: a credential reference for the token the bridge signs the `copilot` CLI in with (`specs/143`
    /// slice C: a fine-grained personal access token with the Copilot Requests permission, set as `COPILOT_GITHUB_TOKEN` in the
    /// child's environment only). Absent: that CLI is not eligible for a single call.
    pub copilot_credential: Option<String>,
    /// `[bridge.copilot] probed`: the fingerprint of the `copilot` program whose one-prompt probe passed (AC-10), written by
    /// `delphi bridge setup copilot` and ratified like any configuration. Absent: the CLI is not eligible. A program that no longer
    /// has this fingerprint (an update) is not launched until it is probed again.
    pub copilot_probed: Option<String>,
    /// `[bridge.limits]` (`specs/143` §2.3 item 6): what one credential may spend through the bridge.
    pub limits: BridgeLimits,
    /// `[bridge.jobs]` (`specs/143` §2.8 item 4): for each job, whether its bridged calls run by themselves, only by hand, or not.
    pub jobs: BridgeJobs,
}

/// A job's mode through the bridge (`specs/143` §2.8 item 4). It governs bridged calls only: a job an API endpoint serves is governed
/// by its own switches, and where one of those says no this mode cannot say yes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum JobMode {
    /// Runs by itself while the daemon is idle, within every limit, and by hand.
    #[default]
    Auto,
    /// Runs only when the operator starts it.
    Manual,
    /// Does not run through a harness at all; its command says so.
    Off,
}

impl JobMode {
    pub fn parse(s: &str) -> Option<JobMode> {
        match s {
            "auto" => Some(JobMode::Auto),
            "manual" => Some(JobMode::Manual),
            "off" => Some(JobMode::Off),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            JobMode::Auto => "auto",
            JobMode::Manual => "manual",
            JobMode::Off => "off",
        }
    }
}

/// `[bridge.jobs]` (`specs/143` §2.8 item 4): one mode for each job the bridge can serve. Every one is `auto` unless set, but `pages`,
/// which is `manual` (`specs/144` §2.7 item 5: a long page nobody asked for is not built until the trial passes).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BridgeJobs {
    pub pages: JobMode,
    pub summaries: JobMode,
    pub validation: JobMode,
    pub session_summaries: JobMode,
    pub consolidation: JobMode,
}

impl Default for BridgeJobs {
    fn default() -> Self {
        BridgeJobs { pages: JobMode::Manual, summaries: JobMode::Auto, validation: JobMode::Auto, session_summaries: JobMode::Auto, consolidation: JobMode::Auto }
    }
}

impl BridgeJobs {
    /// The keys of the table, in its order.
    pub const KEYS: [&'static str; 5] = ["pages", "summaries", "validation", "session_summaries", "consolidation"];

    fn slot(&mut self, key: &str) -> Option<&mut JobMode> {
        match key {
            "pages" => Some(&mut self.pages),
            "summaries" => Some(&mut self.summaries),
            "validation" => Some(&mut self.validation),
            "session_summaries" => Some(&mut self.session_summaries),
            "consolidation" => Some(&mut self.consolidation),
            _ => None,
        }
    }
}

/// `[bridge.limits]` (`specs/143` §2.3 item 6), for each credential. Guesses until a week of use shows what a subscription allows.
#[derive(Debug, Clone, PartialEq)]
pub struct BridgeLimits {
    /// The rolling window, in hours.
    pub window_hours: u64,
    /// The most bridged calls in any window.
    pub window_calls: u64,
    /// The most tokens in any window.
    pub window_tokens: u64,
    /// The most bridged calls in a day (UTC).
    pub daily_calls: u64,
    /// The most tokens in a day.
    pub daily_tokens: u64,
    /// The ceiling nothing passes, as a multiple of the daily cap.
    pub ceiling_factor: u64,
    /// The share of the window and of the daily cap that jobs nobody started may use.
    pub idle_share: f64,
}

impl Default for BridgeLimits {
    fn default() -> BridgeLimits {
        BridgeLimits { window_hours: 5, window_calls: 30, window_tokens: 300_000, daily_calls: 100, daily_tokens: 1_000_000, ceiling_factor: 3, idle_share: 0.5 }
    }
}

impl BridgeConfig {
    /// The key, as a notice and the doctor name it.
    pub const CLAUDE_CREDENTIAL_KEY: &'static str = "[bridge.claude] credential";
    pub const COPILOT_CREDENTIAL_KEY: &'static str = "[bridge.copilot] credential";
    pub const COPILOT_PROBED_KEY: &'static str = "[bridge.copilot] probed";

    /// The credential reference the bridge signs `harness` in with, or `None` (no token named, or a CLI the bridge never runs).
    pub fn credential_for(&self, harness: &str) -> Option<&str> {
        match harness {
            "claude" => self.claude_credential.as_deref(),
            "copilot" => self.copilot_credential.as_deref(),
            _ => None,
        }
    }

    /// The key that names `harness`'s credential, as a notice and the doctor name it.
    pub fn credential_key(harness: &str) -> &'static str {
        match harness {
            "copilot" => Self::COPILOT_CREDENTIAL_KEY,
            _ => Self::CLAUDE_CREDENTIAL_KEY,
        }
    }

    /// Whether `s` has the shape of a program fingerprint (`[bridge.copilot] probed`): sixteen lower-case hexadecimal digits.
    pub fn is_fingerprint(s: &str) -> bool {
        s.len() == 16 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }
}

impl Default for Routing {
    fn default() -> Routing {
        Routing { pool: None, targets: BTreeMap::new(), tuning: PoolTuning::default(), assignment: Assignment::Static, evidence_enough: DEFAULT_EVIDENCE_ENOUGH, reserve: BTreeMap::new(), registry: RegistryMode::Flat, emergency: None, max_cost_class: CostCap::default(), single_call_harness: SingleCallHarness::Auto, single_call_harness_timeout_secs: DEFAULT_SINGLE_CALL_TIMEOUT_SECS, single_call_harness_parallel: 2 }
    }
}

#[derive(Deserialize, Default)]
struct PoolRaw {
    order: Option<Vec<String>>,
    throttle_attempts: Option<u32>,
    throttle_window_secs: Option<i64>,
    reprobe_first_secs: Option<i64>,
    reprobe_max_secs: Option<i64>,
}

/// One slot of the pool: a model on one endpoint. Quotas belong to this pair, not to the model alone.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct PoolKey {
    pub endpoint_id: String,
    pub model_id: String,
    pub tier: String,
    pub family: String,
}

#[derive(Debug, Clone, Default)]
pub struct Config {
    pub endpoints: Vec<Endpoint>,
    pub access: Access,
    pub routing: Routing,
    /// family → tier → model ID.
    pub models: BTreeMap<String, BTreeMap<String, String>>,
    pub catalog: BTreeMap<String, CatalogEntry>,
    pub auth: BTreeMap<String, AuthBlock>,
    pub connectors: BTreeMap<String, Connector>,
    /// `[harness.<cli>]` (`claude`, `agy`): how Delphi runs and equips each subscription CLI.
    pub harness: BTreeMap<String, HarnessProfile>,
    /// `[bridge]`: the single-turn harness bridge (`specs/143`).
    pub bridge: BridgeConfig,
    /// `[search]`: the engines the archives pane's research job asks, in order (`specs/028` §10).
    pub search: crate::research::SearchConfig,
    /// `[validator]`: the fact validator's mode and the operator's additions to the source list (`specs/040` §15.1, §6.1).
    pub validator: ValidatorConfig,
    /// `[grades]`: promote and nerf, per role and optionally per task kind (`specs/056` §4).
    pub grades: Grades,
    /// `[library]`: generated search pages (`specs/057` §5, §6) and the acquisition job (`specs/055` §8).
    pub library: LibraryConfig,
    /// `[learning]`: capture and the bounds on the learning loop (`specs/031` §3.6). The engine clamps each value to the core's bounds.
    pub learning: LearningConfig,
    /// `[history]`: the project history (`specs/102` §7). Types are checked here; the ranges are the engine's (`history_record::Settings`).
    pub history: HistoryConfig,
    /// `[mcp]`: the server for host agents (`specs/062` §3.4).
    pub mcp: McpConfig,
    /// `[retrieval]`: knowledge retrieval for agents (`specs/064` §4).
    pub retrieval: RetrievalConfig,
    /// `[projects]`: research recall across the workspace's projects (`specs/115` §2).
    pub projects: ProjectsConfig,
    /// `[handling]`: which arrival paths carry which handling traits (`specs/121` §3 item 1).
    pub handling: HandlingConfig,
    /// `[memory]`: the provisional tier and the digest's daily limit (`specs/116` §2 item 7, §3 item 4).
    pub memory: MemoryConfig,
    /// `[agents]`: operator direct interaction, fleet accessibility, and quarantine (`specs/063` §3.1).
    pub agents: AgentsConfig,
    /// `[host.models.<host>]`: the model name each council role's subagent file asks for on a host that takes free names (`specs/086` §6.3).
    pub host: HostConfig,
    /// `[daemon]`: the daemon's `PATH` and the variables it receives by name (`specs/137` §4.1).
    pub daemon: DaemonConfig,
    /// `[quota]`: what the live usage meters may do (`specs/149` §5). Off by default; a meter can only lower a seat's preference.
    pub quota: QuotaConfig,
    /// `[theme]`: what this program reads of it (`specs/001` §6G.2). `[theme] name` is read where the pack is loaded.
    pub theme: ThemeConfig,
}

/// `[theme] persona` (`specs/001` §6G.2): what fills each role's persona slot. One key serves the daemon's seats and the host packs.
/// It selects among texts that are already ratified and is not itself ratified (OD-7).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PersonaMode {
    /// The slot is empty: the behaviour before the switch existed, byte for byte. The default.
    #[default]
    Off,
    /// The role's core clause alone, with no name and no voice.
    Core,
    /// The active theme's persona for the role.
    Theme,
}

impl PersonaMode {
    pub const VALUES: [&'static str; 3] = ["off", "core", "theme"];

    pub fn as_str(&self) -> &'static str {
        match self {
            PersonaMode::Off => "off",
            PersonaMode::Core => "core",
            PersonaMode::Theme => "theme",
        }
    }

    /// The mode a `config.toml` sets: absent is `off`; `true` is `theme` and `false` is `off` (a toggle works, OD-1). Anything else
    /// is refused, naming the key and the three values.
    pub fn of_config(root: &toml::Value) -> Result<PersonaMode, String> {
        let Some(v) = root.get("theme").and_then(|t| t.get("persona")) else { return Ok(PersonaMode::Off) };
        let mode = match v {
            toml::Value::Boolean(true) => PersonaMode::Theme,
            toml::Value::Boolean(false) => PersonaMode::Off,
            toml::Value::String(s) if s == "off" => PersonaMode::Off,
            toml::Value::String(s) if s == "core" => PersonaMode::Core,
            toml::Value::String(s) if s == "theme" => PersonaMode::Theme,
            other => return Err(format!("[theme] persona = {} is not valid: use \"off\", \"core\" or \"theme\" (true means \"theme\", false means \"off\")", other)),
        };
        Ok(mode)
    }

    /// As [`PersonaMode::of_config`], from a `config.toml` text; a text that is not TOML is `off` here (its load fails elsewhere).
    pub fn of_config_text(text: &str) -> Result<PersonaMode, String> {
        match toml::from_str::<toml::Value>(text) {
            Ok(v) => PersonaMode::of_config(&v),
            Err(_) => Ok(PersonaMode::Off),
        }
    }
}

/// `[theme]` as this program reads it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ThemeConfig {
    pub persona: PersonaMode,
}

/// Hosts whose subagent files may name a model freely (the others take fixed aliases or tiers that Delphi chooses).
pub const HOST_MODEL_HOSTS: &[&str] = &["copilot", "codex"];
/// The roles that have a council subagent file (`specs/086` §5.2).
pub const HOST_COUNCIL_ROLES: &[&str] = &["architect", "red-team", "strategist", "builder"];

/// `[host]` (`specs/086` §6.3). Only `models`: host, then role, to a model name. No entry means the file sets no model line.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HostConfig {
    pub models: BTreeMap<String, BTreeMap<String, String>>,
}

impl HostConfig {
    fn check(&self) -> Result<(), String> {
        for (host, roles) in &self.models {
            if !HOST_MODEL_HOSTS.contains(&host.as_str()) {
                return Err(format!("models.{host}: unknown host (only {} take a model name from you; Claude Code and agy use aliases that Delphi chooses)", HOST_MODEL_HOSTS.join(" and ")));
            }
            for (role, model) in roles {
                if !HOST_COUNCIL_ROLES.contains(&role.as_str()) {
                    return Err(format!("models.{host}.{role}: unknown role (one of {})", HOST_COUNCIL_ROLES.join(", ")));
                }
                if model.is_empty() || model.len() > 80 || !model.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | ':' | '/')) {
                    return Err(format!("models.{host}.{role}: `{model}` is not a model name (1 to 80 letters, digits and . _ - : /)"));
                }
            }
        }
        Ok(())
    }
}

/// `[agents]` (`specs/063` §3.1). Operator direct interaction, fleet accessibility, and quarantine.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(default)]
pub struct AgentsConfig {
    pub interactive: Vec<String>,
    pub enabled: Vec<String>,
    pub forbidden: Vec<String>,
    pub fleet: String,
}

impl Default for AgentsConfig {
    fn default() -> Self {
        AgentsConfig {
            interactive: Vec::new(),
            enabled: vec![
                "orchestrator".into(),
                "architect".into(),
                "builder".into(),
                "red-team".into(),
                "strategist".into(),
            ],
            forbidden: Vec::new(),
            fleet: "all".into(),
        }
    }
}

impl AgentsConfig {
    pub fn active_interactive(&self) -> Vec<String> {
        let list = if !self.interactive.is_empty() {
            &self.interactive
        } else {
            &self.enabled
        };
        list.iter().filter(|r| !self.is_forbidden(r)).cloned().collect()
    }

    pub fn is_forbidden(&self, role: &str) -> bool {
        self.forbidden.iter().any(|f| f == role)
    }

    pub fn is_interactive(&self, role: &str) -> bool {
        if self.is_forbidden(role) {
            return false;
        }
        if !self.interactive.is_empty() {
            self.interactive.iter().any(|r| r == role)
        } else {
            self.enabled.iter().any(|r| r == role)
        }
    }
}

/// `[retrieval]` (`specs/064` §4.2, `specs/116` §4 item 2). `auto`: a span starts with passages from the knowledge base. `start_passages`
/// and `start_chars`: how many, and how many characters in all (six and 4,000 by default; at most ten and 16,000; zero in either
/// gives a span none). The three ranking terms of `specs/116` §7 item 3 are each a share of a result's score, off at zero (the
/// default) and at most [`MAX_RANK_TERM`]: `use_boost` raises an item the daemon handed to spans that then ended well, `dispute_penalty`
/// lowers an item flagged wrong, and `confidence_weight` raises a validated fact by its stored `confidence`. `eval_every_days`: how
/// often the daemon runs the golden set's `service` path while idle (`specs/140` §2.6 item 4); 7 by default, 0 is off.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RetrievalConfig {
    pub auto: bool,
    pub start_passages: usize,
    pub start_chars: usize,
    /// How many characters a chat turn's retrieved passages and pointers may take in all (`specs/058` §24.2 R2): [`DEFAULT_TURN_CHARS`]
    /// by default, at most [`MAX_START_CHARS`]; 0 gives a turn none.
    pub turn_chars: usize,
    pub use_boost: f64,
    pub dispute_penalty: f64,
    pub confidence_weight: f64,
    pub eval_every_days: u32,
}

/// The most `[retrieval] start_passages` and `start_chars` may be.
pub const MAX_START_PASSAGES: usize = 10;
pub const MAX_START_CHARS: usize = 16_000;
/// `[retrieval] turn_chars` unless set (`specs/058` §24.2 R2: about 8,000 characters).
pub const DEFAULT_TURN_CHARS: usize = 8000;
/// The most each ranking term of `[retrieval]` may be: a share of a result's score, so no term can more than move a result a little.
pub const MAX_RANK_TERM: f64 = 0.5;

impl Default for RetrievalConfig {
    fn default() -> RetrievalConfig {
        RetrievalConfig { auto: true, start_passages: 6, start_chars: 4000, turn_chars: DEFAULT_TURN_CHARS, use_boost: 0.0, dispute_penalty: 0.0, confidence_weight: 0.0, eval_every_days: 7 }
    }
}

impl RetrievalConfig {
    /// Are the three ranking terms each a number from 0 to [`MAX_RANK_TERM`]?
    pub fn terms_ok(&self) -> bool {
        [self.use_boost, self.dispute_penalty, self.confidence_weight].iter().all(|t| t.is_finite() && (0.0..=MAX_RANK_TERM).contains(t))
    }

    /// The `[retrieval]` settings in a `config.toml`'s text; `None` when they cannot be read as written or are out of range. The
    /// daemon reads the ranking terms from the file at each search, so a change needs no restart; `None` is read as all terms off.
    pub fn read(text: &str) -> Option<RetrievalConfig> {
        let root = toml::from_str::<toml::Value>(text).ok()?;
        let c = match root.get("retrieval") {
            None => RetrievalConfig::default(),
            Some(v) => v.clone().try_into::<RetrievalConfig>().ok()?,
        };
        c.terms_ok().then_some(c)
    }
}

/// `[projects]` (`specs/115` §2 item 1). `research_sharing`: `workspace` (the default) lets a session read the research of the
/// workspace's other projects that are not private, labelled; `project` keeps a project's research to that project. The engine
/// reads the key from the file at each search (`scope::research_sharing`), so a change needs no restart; here it is type-checked.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProjectsConfig {
    pub research_sharing: String,
    /// What is added to the score of a result of the session's own project, so it ranks ahead of another project's at equal score
    /// (`specs/115` §3 item 3). Between 0 and [`MAX_OWN_PROJECT_BOOST`].
    pub own_project_boost: f64,
}

/// The most `[projects] own_project_boost` may be.
pub const MAX_OWN_PROJECT_BOOST: f64 = 0.1;

/// The two values of `[projects] research_sharing`.
pub const RESEARCH_SHARING: [&str; 2] = ["project", "workspace"];

impl Default for ProjectsConfig {
    fn default() -> ProjectsConfig {
        ProjectsConfig { research_sharing: "workspace".into(), own_project_boost: 0.001 }
    }
}

/// `[handling]` (`specs/121` §3 item 1): which arrival paths carry which handling traits. The traits say how a piece of data is
/// to be handled (`personal`, shown as private; `internal`; `confidential`); they are not a trust tier and decide no tool, no
/// `source_type` and no promotion. Only the operator edits this table (`config.toml` is a path no agent can write).
///
/// A `[[handling.path]]` row names a connector or import kind and, optionally, the start of a locator (a folder, a channel, a
/// space, an address), and the traits an item arriving that way carries. A row is what makes a path *configured*: a marking in
/// the content counts only on a configured path, and so does the research weight of `internal` (`specs/121` §7). Where no row
/// matches, the built-in defaults of `specs/121` §3 item 1 apply, and they configure nothing.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct HandlingConfig {
    /// The organisation's mail domains (`example.com`). A message or a meeting whose every address is on one is also `internal`.
    pub org_domains: Vec<String>,
    /// List addresses: an email sent to one is `internal` and not `personal`.
    pub list_addresses: Vec<String>,
    /// An email to more than this many recipients is company-wide: `internal`, not `personal`.
    pub company_wide_recipients: usize,
    pub path: Vec<HandlingPath>,
    /// The git remotes an `internal` file may be pushed to, labelled, after the operator confirms (`specs/141` §2.4, the repository
    /// row). Compared whole, after a trailing `/` and `.git` are dropped ([`HandlingConfig::is_internal_remote`]); no prefix and no
    /// pattern. Empty (the default): an `internal` file is refused at every remote.
    pub internal_remotes: Vec<String>,
}

/// One `[[handling.path]]` row.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HandlingPath {
    /// A connector or import kind: `email`, `dm`, `slack`, `wiki`, `private-doc`, `meeting`, `file`, `web`, `internal`, `person`, ...
    pub kind: String,
    /// The start of the item's locator this row is for (compared without case); absent, the row is for every item of the kind.
    #[serde(default)]
    pub under: Option<String>,
    /// The traits the path carries: any of [`HANDLING_TRAITS`]. Empty: the path is configured and carries none.
    #[serde(default)]
    pub traits: Vec<String>,
}

/// The handling traits, by their code names (`specs/121` §2 item 1).
pub const HANDLING_TRAITS: [&str; 3] = ["personal", "internal", "confidential"];
/// The most `[[handling.path]]` rows.
pub const MAX_HANDLING_PATHS: usize = 200;
/// The most `internal_remotes`.
pub const MAX_INTERNAL_REMOTES: usize = 50;

/// A remote URL as `internal_remotes` compares it: trimmed, without a trailing `/` or `.git`.
fn remote_key(url: &str) -> &str {
    let u = url.trim().trim_end_matches('/');
    u.strip_suffix(".git").unwrap_or(u).trim_end_matches('/')
}

impl Default for HandlingConfig {
    fn default() -> HandlingConfig {
        HandlingConfig { org_domains: Vec::new(), list_addresses: Vec::new(), company_wide_recipients: 10, path: Vec::new(), internal_remotes: Vec::new() }
    }
}

impl HandlingConfig {
    /// What is wrong with the table, or nothing.
    pub fn check(&self) -> Result<(), String> {
        if self.path.len() > MAX_HANDLING_PATHS {
            return Err(format!("at most {} [[handling.path]] rows", MAX_HANDLING_PATHS));
        }
        if self.company_wide_recipients == 0 {
            return Err("company_wide_recipients is at least 1".into());
        }
        for d in &self.org_domains {
            if d.trim().is_empty() || d.contains('@') || d.contains(char::is_whitespace) {
                return Err(format!("org_domains: `{}` is not a domain (write `example.com`)", d));
            }
        }
        for a in &self.list_addresses {
            if !a.contains('@') || a.contains(char::is_whitespace) {
                return Err(format!("list_addresses: `{}` is not an address", a));
            }
        }
        if self.internal_remotes.len() > MAX_INTERNAL_REMOTES {
            return Err(format!("at most {} internal_remotes", MAX_INTERNAL_REMOTES));
        }
        for r in &self.internal_remotes {
            if remote_key(r).is_empty() || r.len() > 400 || r.contains(char::is_whitespace) {
                return Err(format!("internal_remotes: `{}` is not a remote URL (write it as `git remote get-url` prints it)", r));
            }
        }
        for (i, p) in self.path.iter().enumerate() {
            let ok = !p.kind.is_empty() && p.kind.len() <= 40 && p.kind.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_');
            if !ok {
                return Err(format!("path {}: kind `{}` is not a kind (lower-case letters, digits, `-`, `_`)", i + 1, p.kind));
            }
            if p.under.as_deref().is_some_and(|u| u.trim().is_empty() || u.len() > 400) {
                return Err(format!("path {}: `under` is 1 to 400 characters when given", i + 1));
            }
            if let Some(bad) = p.traits.iter().find(|t| !HANDLING_TRAITS.contains(&t.as_str())) {
                return Err(format!("path {}: trait `{}` is not one of personal, internal, confidential", i + 1, bad));
            }
        }
        Ok(())
    }

    /// Is `url` (as `git remote get-url` prints it) on `internal_remotes`? The whole URL, after a trailing `/` and `.git` are
    /// dropped from both; nothing else is normalised, so a remote written another way (SSH for HTTPS) is not on the list.
    pub fn is_internal_remote(&self, url: &str) -> bool {
        let key = remote_key(url);
        !key.is_empty() && self.internal_remotes.iter().any(|r| remote_key(r) == key)
    }

    /// The table as `config.toml` holds it. A file that does not parse, or a table that fails [`HandlingConfig::check`], reads as
    /// the defaults with no rows: nothing is then a configured path, so no marking and no weight is given by a broken file.
    pub fn read(config_toml: &str) -> HandlingConfig {
        toml::from_str::<toml::Value>(config_toml).ok().and_then(|v| v.get("handling").cloned()).and_then(|v| v.try_into::<HandlingConfig>().ok()).filter(|c| c.check().is_ok()).unwrap_or_default()
    }
}

/// `[memory]` (`specs/116` §2 item 7, §3 item 4). `provisional`: an agent's note is kept in the provisional tier, where a later span
/// of the same role may retrieve it as an unreviewed passage of data; off, a note stages as it did before the tier. On by default
/// (the operator, 2026-11-14). `digest_daily`: how many items the digest shows a day (10 by default, at most 100; zero shows none).
/// Neither key loads anything into a system prompt.
///
/// `consolidate` (`specs/116` §6): `false` (the default) runs no consolidation; `"mechanical"` merges exact and near-exact duplicate
/// provisional notes, with no model; `true` (or `"model"`) does that and asks one tool-less model call for proposals, which go to the
/// digest and change nothing until the operator accepts one. `consolidate_tokens` caps the model's share of a day (30,000).
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MemoryConfig {
    pub provisional: bool,
    pub digest_daily: usize,
    pub consolidate: Consolidate,
    pub consolidate_tokens: u64,
}

/// `[memory] consolidate`: off, the mechanical pass alone, or that and the model's proposals.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Consolidate {
    #[default]
    Off,
    Mechanical,
    Model,
}

impl<'de> serde::Deserialize<'de> for Consolidate {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Consolidate, D::Error> {
        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Raw {
            B(bool),
            S(String),
        }
        match Raw::deserialize(d)? {
            Raw::B(false) => Ok(Consolidate::Off),
            Raw::B(true) => Ok(Consolidate::Model),
            Raw::S(s) if s == "mechanical" => Ok(Consolidate::Mechanical),
            Raw::S(s) if s == "model" => Ok(Consolidate::Model),
            Raw::S(s) => Err(serde::de::Error::custom(format!("consolidate is false, true, \"mechanical\" or \"model\", not \"{s}\""))),
        }
    }
}

/// The most `[memory] digest_daily` may be.
pub const MAX_DIGEST_DAILY: usize = 100;
/// The most `[memory] consolidate_tokens` may be.
pub const MAX_CONSOLIDATE_TOKENS: u64 = 1_000_000;

impl Default for MemoryConfig {
    fn default() -> MemoryConfig {
        MemoryConfig { provisional: true, digest_daily: 10, consolidate: Consolidate::Off, consolidate_tokens: 30_000 }
    }
}

impl MemoryConfig {
    /// The `[memory]` settings in a `config.toml`'s text, or `None` when they cannot be read as written or are out of range. The
    /// daemon reads the file at each use, so turning the tier off takes effect at once; `None` is treated as off (fail closed).
    pub fn read(text: &str) -> Option<MemoryConfig> {
        let root = toml::from_str::<toml::Value>(text).ok()?;
        let c = match root.get("memory") {
            None => MemoryConfig::default(),
            Some(v) => v.clone().try_into::<MemoryConfig>().ok()?,
        };
        (c.digest_daily <= MAX_DIGEST_DAILY && c.consolidate_tokens <= MAX_CONSOLIDATE_TOKENS).then_some(c)
    }
}

/// `[mcp]` (`specs/062` §3.2, §3.4). `enabled` is the operator's switch; `allow_remote` is reserved for a later spec and
/// cannot be turned on in this version.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct McpConfig {
    pub enabled: bool,
    pub allow_remote: bool,
    /// Which form of a Delphi agent's identity the `signature` field carries (`specs/066` §7); every form is always sent.
    pub badge_style: BadgeStyle,
    /// Which colour pair the ANSI form of an identity uses (`specs/087` §5.1): Delphi cannot see the host's terminal background,
    /// so the operator says it once. The plain and markdown forms carry no colour and ignore it.
    pub badge_mode: BadgeMode,
    /// Whether the badge in an identity is plain ASCII (`[0-0]` for `⟦•─•⟧`, `specs/087` §6.2): for a host whose terminal or font
    /// cannot draw the badge's characters. `DELPHI_ASCII_BADGES=1` in the environment of the process that builds the identity
    /// has the same effect; this key is the one a host-spawned server always sees.
    pub badge_ascii: bool,
    /// How many different generated packs (`spawn_agent_pack`) one named task may have (`specs/098` §9). A cap on one-off agent
    /// *definitions*, not on calls: asking again for a pack already made costs nothing, and `specs/062` §9 still holds that host
    /// calls have no limit or quota. `0` allows none.
    pub max_packs_per_task: u32,
    /// How many different generated packs one server session may have in all, so a host that cycles task names cannot spawn packs
    /// without end (`specs/098` §9). `0` allows none.
    pub max_packs_per_session: u32,
    /// Whether `delphi mcp --hook <event>` may print into a host's context (`specs/105` §2, A2). On by default (§13, which reversed
    /// OD-1 on 2026-11-14); `session_hooks = false`, set with `delphi mcp --hooks off`, turns them off. `enabled = false` silences
    /// the hooks whatever this says.
    pub session_hooks: bool,
    /// Whether the shell-command hook (`delphi mcp --hook pre-tool`) adds the ratified skill section or lesson for a command about to
    /// run (`specs/106` §15.4 item 7). On by default; `false` turns only that hook's output off. `session_hooks = false` and
    /// `enabled = false` silence it too.
    pub command_skills: bool,
    /// Whether host sessions may message each other (`specs/001` §6H.6 item 8, OD-10). On by default; `false` removes the three
    /// messaging tools, the pointers and the presence writes, and the message store is not written. `enabled = false` and
    /// `session_hooks = false` still silence every hook.
    pub session_messages: bool,
}

/// `[mcp] badge_mode`: the terminal background the ANSI identity is coloured for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BadgeMode {
    #[default]
    Dark,
    Light,
}

impl BadgeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            BadgeMode::Dark => "dark",
            BadgeMode::Light => "light",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BadgeStyle {
    #[default]
    Plain,
    Ansi,
    Markdown,
}

impl BadgeStyle {
    pub fn as_str(self) -> &'static str {
        match self {
            BadgeStyle::Plain => "plain",
            BadgeStyle::Ansi => "ansi",
            BadgeStyle::Markdown => "markdown",
        }
    }
}

impl Default for McpConfig {
    fn default() -> McpConfig {
        McpConfig { enabled: true, allow_remote: false, badge_style: BadgeStyle::Plain, badge_mode: BadgeMode::Dark, badge_ascii: false, max_packs_per_task: 5, max_packs_per_session: 20, session_hooks: true, command_skills: true, session_messages: true }
    }
}

impl McpConfig {
    /// The `[mcp]` settings in a `config.toml`'s text, or `None` when they cannot be read as written or are out of range
    /// (the daemon then refuses, as the server does: fail closed).
    pub fn read(text: &str) -> Option<McpConfig> {
        let root = toml::from_str::<toml::Value>(text).ok()?;
        let c = match root.get("mcp") {
            None => McpConfig::default(),
            Some(v) => v.clone().try_into::<McpConfig>().ok()?,
        };
        (!c.allow_remote).then_some(c)
    }

    /// Whether the server answers tool calls, read from a `config.toml`'s text. Anything that cannot be read as the operator
    /// wrote it (invalid TOML, a wrong type under `[mcp]`) is "off": the switch fails closed.
    pub fn enabled_in(text: &str) -> bool {
        let Ok(root) = toml::from_str::<toml::Value>(text) else { return false };
        match root.get("mcp") {
            None => true,
            Some(v) => v.clone().try_into::<McpConfig>().map(|c| c.enabled && !c.allow_remote).unwrap_or(false),
        }
    }
}

/// `[library]`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LibraryConfig {
    pub pages: PagesConfig,
    pub acquire: AcquireConfig,
    /// How much of a web page whose licence is unknown (or closed) a research run keeps (`specs/119` §3, `specs/142` §2.5). The default
    /// is `local_text`.
    #[serde(deserialize_with = "de_unknown_licence")]
    pub unknown_licence: UnknownLicence,
    /// The old name of [`LibraryConfig::text_cache_max_mib`] (`specs/119` §3 item 5), read as it when the new key is absent.
    pub private_text_max_mib: u64,
    /// The most text kept with no open licence, in MiB (`specs/142` §2.4 item 1): the text and `raw` of what research kept privately,
    /// of every held capture and of every host capture. Past it the least recently used is evicted, its `raw` first. Default 1024,
    /// at least 16. With this key absent and `private_text_max_mib` set, that value is the cap.
    pub text_cache_max_mib: u64,
    /// The most bytes one host session may hand over with `capture_source` in an hour, in MiB (`specs/142` §2.2 item 7). Default 16,
    /// at least 1. One session may also hand over at most 120 sources an hour.
    pub handover_session_mib: u64,
    /// The most bytes all host sessions together may hand over in an hour, in MiB (`specs/142` §2.2 item 7), so several sessions cannot
    /// do together what one may not. Default 64, at least 1. All sessions together may also hand over at most 300 sources an hour.
    pub handover_hour_mib: u64,
    /// The tokens source summaries may spend in a week (`specs/142` §2.6 item 3). Default 300,000, at least 1. Through the bridge it is
    /// the summaries' row of the admission table (`specs/143` §2.3), counted from its ledger; past it a source reads `summary: pending`
    /// and is summarised when the week's spend falls back under it.
    pub summary_week_tokens: u64,
    /// `all` (the shipped default, `specs/141` §2.4 item 2), `deny` or `allow` (`specs/098` §7.2). Read by the doctor and the seat check
    /// from the file itself ([`PrivateToModels::read`]); named here so that `[library]` with it parses.
    #[serde(deserialize_with = "de_private_to_models")]
    pub private_to_models: String,
}

impl Default for LibraryConfig {
    fn default() -> Self {
        LibraryConfig { pages: PagesConfig::default(), acquire: AcquireConfig::default(), unknown_licence: UnknownLicence::default(), private_text_max_mib: 500, text_cache_max_mib: 1024, handover_session_mib: 16, handover_hour_mib: 64, summary_week_tokens: 300_000, private_to_models: "all".into() }
    }
}

/// `[library] unknown_licence` (`specs/119` §3 item 1; `specs/142` §2.5 item 1 made `local_text` the default, the operator's decision
/// of 2026-11-25).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UnknownLicence {
    /// The behaviour before spec 119: an address, a title and a hash; no text. A claim's anchor keeps its quote alone.
    Pointer,
    /// The passages a run quoted, each at most 300 characters with up to 200 on either side, as kept excerpts.
    Excerpts,
    /// The whole text, kept as a private source: indexed for nothing that leaves the install, quoted at most 300 characters at a time.
    PrivateText,
    /// The whole text, kept for local reading (`specs/142` §2.5): `rights: held` and the `text_held` mark, not private, indexed for the
    /// operator and the operator's agents at `external_untrusted`; what of it may leave in any output is `body_may_leave`.
    #[default]
    LocalText,
}

impl UnknownLicence {
    pub fn as_str(self) -> &'static str {
        match self {
            UnknownLicence::Pointer => "pointer",
            UnknownLicence::Excerpts => "excerpts",
            UnknownLicence::PrivateText => "private_text",
            UnknownLicence::LocalText => "local_text",
        }
    }

    pub fn parse(s: &str) -> Option<UnknownLicence> {
        match s {
            "pointer" => Some(UnknownLicence::Pointer),
            "excerpts" => Some(UnknownLicence::Excerpts),
            "private_text" => Some(UnknownLicence::PrivateText),
            "local_text" => Some(UnknownLicence::LocalText),
            _ => None,
        }
    }

    /// The setting as `config.toml` says it, for a reader that has only the file (the daemon's research run reads it at each run). A file
    /// that cannot be read, or a value that is not one of the three, keeps the default.
    pub fn read(config_toml: &str) -> UnknownLicence {
        toml::from_str::<toml::Value>(config_toml).ok().and_then(|v| v.get("library")?.get("unknown_licence")?.as_str().and_then(UnknownLicence::parse)).unwrap_or_default()
    }
}

fn de_unknown_licence<'de, D: serde::Deserializer<'de>>(d: D) -> Result<UnknownLicence, D::Error> {
    let s = <String as serde::Deserialize>::deserialize(d)?;
    UnknownLicence::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("unknown_licence `{}` is not one of pointer, excerpts, private_text, local_text", s)))
}

fn de_private_to_models<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    let s = <String as serde::Deserialize>::deserialize(d)?;
    match PrivateToModels::parse(&s) {
        Some(m) => Ok(m.as_str().to_string()),
        None => Err(serde::de::Error::custom(format!("private_to_models `{}` is not one of all, deny, allow", s))),
    }
}

/// `[library] private_to_models` (`specs/141` §2.4 item 2): what labelled research may enter the prompt of a model route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PrivateToModels {
    /// The shipped default, on every install (OD-1): private and internal research goes to every model route that is configured,
    /// other model families included.
    #[default]
    All,
    /// No library-private entry enters any model prompt.
    Deny,
    /// The older value (`specs/098` §7.2): a model of the host's own family reads private entries; a foreign family never does.
    Allow,
}

impl PrivateToModels {
    pub fn as_str(self) -> &'static str {
        match self {
            PrivateToModels::All => "all",
            PrivateToModels::Deny => "deny",
            PrivateToModels::Allow => "allow",
        }
    }

    pub fn parse(s: &str) -> Option<PrivateToModels> {
        match s {
            "all" => Some(PrivateToModels::All),
            "deny" => Some(PrivateToModels::Deny),
            "allow" => Some(PrivateToModels::Allow),
            _ => None,
        }
    }

    /// The setting as `config.toml` says it, for a reader that has only the file: `Ok(all)` only when `[library] private_to_models` is
    /// validly absent (an empty file, no `[library]`, or `[library]` without the key). A file that cannot be parsed, a `[library]` that is
    /// not a table, and a value that is not one of the three are `Err`, saying why; the config parser refuses them on load.
    pub fn read_checked(config_toml: &str) -> Result<PrivateToModels, String> {
        let v = toml::from_str::<toml::Value>(config_toml).map_err(|_| "config.toml does not parse".to_string())?;
        let Some(lib) = v.get("library") else { return Ok(PrivateToModels::default()) };
        let Some(lib) = lib.as_table() else { return Err("`[library]` in config.toml is not a table".into()) };
        match lib.get("private_to_models") {
            None => Ok(PrivateToModels::default()),
            Some(x) => x.as_str().and_then(PrivateToModels::parse).ok_or_else(|| "`[library] private_to_models` is not one of all, deny, allow".to_string()),
        }
    }

    /// [`PrivateToModels::read_checked`] for a reader that must act: what cannot be read is read as `deny`, so a typo, a broken file or a
    /// wrong type never widens what a model is sent.
    pub fn read(config_toml: &str) -> PrivateToModels {
        PrivateToModels::read_checked(config_toml).unwrap_or(PrivateToModels::Deny)
    }

    /// The one plain line `delphi init`, `delphi research setup` and `delphi handling status` print (`specs/141` §2.4 item 2).
    pub const NOTICE: &'static str = "private and internal research is sent to every model you have configured, other model families included; set `[library] private_to_models = \"deny\"` to keep it from them";
}

/// Whether a page may use external search: `ask` (the default) needs `--external` or the console's key each time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PagesExternal {
    #[default]
    Ask,
    Off,
    On,
}

/// `[library.pages]` (`specs/057` §6). `external_ttl` is how long a page that used external search stays fresh.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PagesConfig {
    pub enabled: bool,
    #[serde(deserialize_with = "de_external")]
    pub external: PagesExternal,
    pub max_tokens: u64,
    /// The longest topic page the writer may write, in tokens (`specs/139` §2.3 item 4): topic pages are written at the `long` depth;
    /// `max_tokens` still governs search pages.
    pub long_max_tokens: u64,
    #[serde(deserialize_with = "de_ttl", rename = "external_ttl")]
    pub external_ttl_secs: u64,
    /// Pages the daemon builds in one day; a cache hit is free. Search pages also count against the validator's share (`specs/040`
    /// §20); topic pages count against `week_tokens` instead.
    pub per_day: u32,
    /// What writing and validating topic pages may spend in seven days, in tokens (`specs/139` §2.3 item 8). Not a meter of its own:
    /// one row of the admission table (`specs/143` §2.3 item 6), counted from the one ledger.
    pub week_tokens: u64,
    /// The bounds, in days, on the cache lifetime the `writer` proposes for a page (`specs/097` §4.4).
    pub min_ttl_days: u32,
    pub max_ttl_days: u32,
    /// Topic pages that are due are rebuilt by the daemon while it is idle, within `per_day` (`specs/117` §2 item 3). `false`, the
    /// default (`specs/144` §2.7 item 5), leaves rebuilding to the operator (`delphi pages rebuild`), and a queued expansion waits for
    /// it too. Idle rebuilds spend model tokens nobody asked for at that moment.
    pub auto_rebuild: bool,
    /// When a research run ends `done` or `partial`, and when a host's `record_research` returns, the research topic's topic page is made
    /// and its seed written at once, and the writer's expansion is queued for the next idle time (`specs/139` §2.5): only as `auto_rebuild`
    /// (and, through the bridge, `[bridge.jobs] pages`) allows, with citable evidence and page budget left (`specs/144` §2.5 item 6). The
    /// seed calls no model. `false` turns the trigger off.
    pub build_after_research: bool,
    /// Pages due because the writer's role changed that the idle rebuild takes in one day, oldest first, inside `per_day` and the page
    /// budget (`specs/139` §2.6 item 5). `delphi pages rebuild --stale-writer` rebuilds the rest at once.
    pub stale_writer_per_day: u32,
}

impl Default for PagesConfig {
    fn default() -> Self {
        PagesConfig { enabled: true, external: PagesExternal::Ask, max_tokens: 3000, long_max_tokens: 8000, external_ttl_secs: 7 * 86_400, per_day: 20, week_tokens: 600_000, min_ttl_days: 1, max_ttl_days: 365, auto_rebuild: false, build_after_research: true, stale_writer_per_day: 3 }
    }
}

fn de_external<'de, D: serde::Deserializer<'de>>(d: D) -> Result<PagesExternal, D::Error> {
    let s = <String as serde::Deserialize>::deserialize(d)?;
    match s.as_str() {
        "ask" => Ok(PagesExternal::Ask),
        "off" => Ok(PagesExternal::Off),
        "on" => Ok(PagesExternal::On),
        _ => Err(serde::de::Error::custom(format!("external `{}` is not one of ask, off, on", s))),
    }
}

/// `"7d"`, `"12h"`, `"90m"` or a bare number of days.
pub fn parse_ttl(s: &str) -> Option<u64> {
    let s = s.trim();
    let (n, unit) = match s.char_indices().find(|(_, c)| !c.is_ascii_digit()) {
        Some((i, _)) => s.split_at(i),
        None => (s, "d"),
    };
    let n: u64 = n.parse().ok()?;
    let per = match unit.trim() {
        "d" => 86_400,
        "h" => 3_600,
        "m" => 60,
        _ => return None,
    };
    n.checked_mul(per).filter(|v| *v > 0)
}

fn de_ttl<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    #[derive(serde::Deserialize)]
    #[serde(untagged)]
    enum V {
        N(u64),
        S(String),
    }
    let secs = match <V as serde::Deserialize>::deserialize(d)? {
        V::N(n) => parse_ttl(&n.to_string()),
        V::S(s) => parse_ttl(&s),
    };
    secs.ok_or_else(|| serde::de::Error::custom("external_ttl is a duration such as \"7d\", \"12h\" or \"90m\""))
}

/// `[learning]`. Types are checked here so `delphi doctor` names a wrong one; the floors and ceilings are the engine's
/// (`delphi_engine::learn::LearningSettings`). No key loads unratified content, and an unknown key is a boot notice.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default)]
pub struct LearningConfig {
    pub capture: Option<bool>,
    pub max_notes: Option<i64>,
    pub triggers: Option<Vec<String>>,
    pub retro_min_tasks: Option<i64>,
    pub exposure_randomization: Option<bool>,
}

/// `[history]` (`specs/102` §7). Off by default until slice S8; a wrong type is a `delphi doctor` problem, and the engine clamps each number.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default)]
pub struct HistoryConfig {
    pub enabled: Option<bool>,
    pub paste_chars: Option<i64>,
    pub to_models: Option<String>,
    pub budget_mb: Option<i64>,
    pub retention_days: Option<i64>,
    pub timeline: Option<bool>,
}

/// `[validator] mode` (`specs/040` §15.1). Ordered so that `min` is the stricter of two.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ValidatorMode {
    Off,
    #[default]
    Advisory,
    Ratify,
}

impl ValidatorMode {
    pub fn parse(s: &str) -> Option<ValidatorMode> {
        Some(match s {
            "off" => ValidatorMode::Off,
            "advisory" => ValidatorMode::Advisory,
            "ratify" => ValidatorMode::Ratify,
            _ => return None,
        })
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            ValidatorMode::Off => "off",
            ValidatorMode::Advisory => "advisory",
            ValidatorMode::Ratify => "ratify",
        }
    }
}

/// `[validator]`. The domain lists extend Appendix A and are the operator's alone (a ratified setting, GOVERNANCE §5.7).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ValidatorConfig {
    #[serde(deserialize_with = "de_mode")]
    pub mode: ValidatorMode,
    pub sources: ValidatorSources,
    /// What to do with a claim supported only by Weak sources (`specs/040` §27): keep it labelled, or refuse it.
    #[serde(deserialize_with = "de_weak")]
    pub weak_sources: WeakSources,
    /// Background validation of library claims (`specs/040` §18.3): while the daemon is idle, run the validator in advisory mode, at low priority and
    /// inside a token cap, on the claims that wait. Never ratifies. Off by default, since it spends tokens; it also needs `mode` not `off`.
    pub background: bool,
}

/// `[validator] weak_sources`. Weak sources never count as evidence; this only says whether a claim they alone support is kept.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WeakSources {
    #[default]
    Label,
    Off,
}

impl WeakSources {
    pub fn as_str(&self) -> &'static str {
        match self {
            WeakSources::Label => "label",
            WeakSources::Off => "off",
        }
    }
}

fn de_weak<'de, D: serde::Deserializer<'de>>(d: D) -> Result<WeakSources, D::Error> {
    let s = <String as serde::Deserialize>::deserialize(d)?;
    match s.as_str() {
        "label" => Ok(WeakSources::Label),
        "off" => Ok(WeakSources::Off),
        _ => Err(serde::de::Error::custom(format!("weak_sources `{}` is not one of label, off", s))),
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ValidatorSources {
    pub primary: Vec<String>,
    pub reputable: Vec<String>,
    pub weak: Vec<String>,
}

fn de_mode<'de, D: serde::Deserializer<'de>>(d: D) -> Result<ValidatorMode, D::Error> {
    let s = <String as serde::Deserialize>::deserialize(d)?;
    ValidatorMode::parse(&s).ok_or_else(|| serde::de::Error::custom(format!("mode `{}` is not one of off, advisory, ratify", s)))
}

/// `[library.acquire]` (`specs/055` §8): the acquisition job proposes public-domain and research sources, in one batch in the digest.
/// Off until the operator turns it on, because it reaches out to archives. Ratified, since it names where the daemon fetches from.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AcquireConfig {
    pub enabled: bool,
    /// Bytes acquisition may hold in the library, in MiB. The library budget (`specs/055` §3.6) still applies; nothing is evicted.
    pub byte_budget_mib: u64,
    /// The largest text one acquired source may have, in MiB.
    pub max_item_mib: u64,
    /// Sources in one proposed batch.
    pub batch_size: usize,
    /// The scout's share of the install's tokens over the trailing week, in percent (`specs/040` §20.2). 0 keeps the job model-free.
    pub token_share_percent: u64,
    /// Topics the operator wants, beside the workspace's project names.
    pub interests: Vec<String>,
}

impl Default for AcquireConfig {
    fn default() -> Self {
        AcquireConfig { enabled: false, byte_budget_mib: 2048, max_item_mib: 16, batch_size: 8, token_share_percent: 5, interests: Vec::new() }
    }
}

impl AcquireConfig {
    fn check(&self) -> Result<(), String> {
        if self.byte_budget_mib == 0 || self.max_item_mib == 0 {
            return Err("byte_budget_mib and max_item_mib must be at least 1".into());
        }
        if !(1..=20).contains(&self.batch_size) {
            return Err("batch_size must be between 1 and 20".into());
        }
        if self.token_share_percent > 10 {
            return Err("token_share_percent is at most 10 (specs/040 section 20.2)".into());
        }
        if self.interests.len() > 50 || self.interests.iter().any(|i| i.trim().is_empty() || i.chars().count() > 80) {
            return Err("interests: at most 50 topics of 1 to 80 characters".into());
        }
        Ok(())
    }
}

const TIERS: [&str; 3] = ["fast", "workhorse", "frontier"];

pub(crate) fn is_loopback(url: &str) -> bool {
    let rest = url.strip_prefix("http://").unwrap_or("");
    // A bracketed IPv6 literal contains colons, so it is taken whole before the port is split off.
    let host = if rest.starts_with('[') { rest.split_inclusive(']').next().unwrap_or("") } else { rest.split(['/', ':']).next().unwrap_or("") };
    host == "127.0.0.1" || host == "localhost" || host == "[::1]"
}

impl Config {
    /// Parse the model-access blocks of a `config.toml`. Returns all problems found.
    pub fn parse(text: &str) -> Result<Config, Vec<String>> {
        let root: toml::Value = toml::from_str(text).map_err(|e| vec![format!("config.toml is not valid TOML: {}", e)])?;
        let mut errs = Vec::new();
        let mut cfg = Config::default();

        if let Some(list) = root.get("endpoints") {
            match list.clone().try_into::<Vec<Endpoint>>() {
                Ok(v) => cfg.endpoints = v,
                Err(e) => errs.push(format!("[[endpoints]]: {}", e)),
            }
        }
        if let Some(a) = root.get("access") {
            match a.clone().try_into::<Access>() {
                Ok(v) => cfg.access = v,
                Err(e) => errs.push(format!("[access]: {}", e)),
            }
        }
        if let Some(a) = root.get("auth") {
            match a.clone().try_into::<BTreeMap<String, AuthBlock>>() {
                Ok(v) => cfg.auth = v,
                Err(e) => errs.push(format!("[auth.*]: {}", e)),
            }
        }
        if let Some(c) = root.get("connectors") {
            match c.clone().try_into::<BTreeMap<String, Connector>>() {
                Ok(v) => cfg.connectors = v,
                Err(e) => errs.push(format!("[connectors.*]: {}", e)),
            }
        }
        if let Some(g) = root.get("grades") {
            match Grades::parse(g) {
                Ok(v) => cfg.grades = v,
                Err(es) => errs.extend(es),
            }
        }
        if let Some(s) = root.get("search") {
            match crate::research::SearchConfig::parse(s, cfg.endpoints.iter().any(|e| e.family == "gemini")) {
                Ok(v) => cfg.search = v,
                Err(es) => errs.extend(es),
            }
        }
        if let Some(v) = root.get("validator") {
            match v.clone().try_into::<ValidatorConfig>() {
                Ok(v) => cfg.validator = v,
                Err(e) => errs.push(format!("[validator]: {}", e)),
            }
        }
        if let Some(table) = root.get("library") {
            match table.clone().try_into::<LibraryConfig>() {
                Ok(v) if v.private_text_max_mib == 0 => errs.push("[library]: private_text_max_mib is at least 1".into()),
                Ok(v) if v.text_cache_max_mib < 16 => errs.push("[library]: text_cache_max_mib is at least 16".into()),
                Ok(v) if v.handover_session_mib == 0 || v.handover_hour_mib == 0 => errs.push("[library]: handover_session_mib and handover_hour_mib are at least 1".into()),
                Ok(v) if v.summary_week_tokens == 0 => errs.push("[library]: summary_week_tokens is at least 1".into()),
                Ok(mut v) => match v.acquire.check() {
                    Ok(()) => {
                        // `specs/142` §2.4 item 1: the old key is read as the new one's name when the new key is absent.
                        if table.get("text_cache_max_mib").is_none() && table.get("private_text_max_mib").is_some() {
                            v.text_cache_max_mib = v.private_text_max_mib;
                        }
                        cfg.library = v
                    }
                    Err(e) => errs.push(format!("[library.acquire]: {}", e)),
                },
                Err(e) => errs.push(format!("[library]: {}", e)),
            }
        }
        if let Some(v) = root.get("learning") {
            match v.clone().try_into::<LearningConfig>() {
                Ok(v) => cfg.learning = v,
                Err(e) => errs.push(format!("[learning]: {}", e)),
            }
        }
        if let Some(v) = root.get("mcp") {
            match v.clone().try_into::<McpConfig>() {
                Ok(v) if v.allow_remote => errs.push("[mcp] allow_remote: remote access is not supported in this version (specs/062 §3.2)".to_string()),
                Ok(v) => cfg.mcp = v,
                Err(e) => errs.push(format!("[mcp]: {}", e)),
            }
        }
        if let Some(v) = root.get("retrieval") {
            match v.clone().try_into::<RetrievalConfig>() {
                Ok(v) if v.start_passages > MAX_START_PASSAGES || v.start_chars > MAX_START_CHARS || v.turn_chars > MAX_START_CHARS => errs.push(format!("[retrieval]: start_passages is at most {} and start_chars and turn_chars at most {} (specs/116 §4 item 2, specs/058 §24.2 R2)", MAX_START_PASSAGES, MAX_START_CHARS)),
                Ok(v) if !v.terms_ok() => errs.push(format!("[retrieval]: use_boost, dispute_penalty and confidence_weight are each a number from 0 to {} (specs/116 §7 item 3)", MAX_RANK_TERM)),
                Ok(v) => cfg.retrieval = v,
                Err(e) => errs.push(format!("[retrieval]: {}", e)),
            }
        }
        // `specs/135` §21 item 2: `[forge] ask_family_tools` is `readonly` or `none`; anything else is refused, never read as the default.
        if let Some(v) = root.get("forge").and_then(|f| f.get("ask_family_tools")) {
            if !matches!(v.as_str(), Some("readonly" | "none")) {
                errs.push("[forge] ask_family_tools: \"readonly\" or \"none\" (specs/135 §21 item 2)".to_string());
            }
        }
        if let Some(v) = root.get("projects") {
            match v.clone().try_into::<ProjectsConfig>() {
                Ok(v) if !RESEARCH_SHARING.contains(&v.research_sharing.as_str()) => errs.push("[projects] research_sharing: \"project\" or \"workspace\" (specs/115 §2)".to_string()),
                Ok(v) if !(v.own_project_boost.is_finite() && (0.0..=MAX_OWN_PROJECT_BOOST).contains(&v.own_project_boost)) => errs.push(format!("[projects] own_project_boost: a number from 0 to {} (specs/115 §3)", MAX_OWN_PROJECT_BOOST)),
                Ok(v) => cfg.projects = v,
                Err(e) => errs.push(format!("[projects]: {}", e)),
            }
        }
        if let Some(v) = root.get("handling") {
            match v.clone().try_into::<HandlingConfig>() {
                Ok(v) => match v.check() {
                    Ok(()) => cfg.handling = v,
                    Err(e) => errs.push(format!("[handling]: {}", e)),
                },
                Err(e) => errs.push(format!("[handling]: {}", e)),
            }
        }
        if let Some(v) = root.get("memory") {
            match v.clone().try_into::<MemoryConfig>() {
                Ok(v) if v.digest_daily > MAX_DIGEST_DAILY => errs.push(format!("[memory]: digest_daily is at most {} (specs/116 §3 item 4)", MAX_DIGEST_DAILY)),
                Ok(v) if v.consolidate_tokens > MAX_CONSOLIDATE_TOKENS => errs.push(format!("[memory]: consolidate_tokens is at most {} (specs/116 §6 item 1)", MAX_CONSOLIDATE_TOKENS)),
                Ok(v) => cfg.memory = v,
                Err(e) => errs.push(format!("[memory]: {}", e)),
            }
        }
        if let Some(v) = root.get("host") {
            match v.clone().try_into::<HostConfig>() {
                Ok(v) => match v.check() {
                    Ok(()) => cfg.host = v,
                    Err(e) => errs.push(format!("[host]: {e}")),
                },
                Err(e) => errs.push(format!("[host]: {}", e)),
            }
        }
        if let Some(v) = root.get("agents") {
            match v.clone().try_into::<AgentsConfig>() {
                Ok(v) => cfg.agents = v,
                Err(e) => errs.push(format!("[agents]: {}", e)),
            }
        }
        if let Some(v) = root.get("daemon") {
            match v.clone().try_into::<DaemonConfig>() {
                Ok(v) => cfg.daemon = v,
                Err(e) => errs.push(format!("[daemon]: {}", e)),
            }
        }
        if let Some(v) = root.get("quota") {
            match v.clone().try_into::<QuotaConfig>() {
                Ok(v) => cfg.quota = v,
                Err(e) => errs.push(format!("[quota]: {}", e)),
            }
        }
        match PersonaMode::of_config(&root) {
            Ok(m) => cfg.theme.persona = m,
            Err(e) => errs.push(e),
        }
        if let Err(e) = ForgeCleanConfig::of_config(&root) {
            errs.extend(e);
        }
        // `[harness]` also carries scalar settings of its own (`subscription_budget_tokens`); only its sub-tables are profiles.
        if let Some(h) = root.get("harness").and_then(|h| h.as_table()) {
            for (name, v) in h.iter().filter(|(_, v)| v.is_table()) {
                match v.clone().try_into::<HarnessProfile>() {
                    Ok(p) => {
                        cfg.harness.insert(name.clone(), p);
                    }
                    Err(e) => errs.push(format!("[harness.{}]: {}", name, e)),
                }
            }
        }
        if let Some(c) = root.get("bridge").and_then(|b| b.get("claude")).and_then(|c| c.get("credential")) {
            // A reference, never a secret: the same kinds an endpoint's credential takes. The value is not shown when it is refused.
            match c.as_str().map(crate::credential::CredentialRef::parse) {
                Some(Ok(_)) => cfg.bridge.claude_credential = c.as_str().map(String::from),
                Some(Err(e)) => errs.push(format!("[bridge.claude] credential: {e}")),
                None => errs.push("[bridge.claude] credential must be a credential reference, such as \"keychain:bridge-claude\"".into()),
            }
        }
        if let Some(c) = root.get("bridge").and_then(|b| b.get("copilot")).and_then(|c| c.get("credential")) {
            match c.as_str().map(crate::credential::CredentialRef::parse) {
                Some(Ok(_)) => cfg.bridge.copilot_credential = c.as_str().map(String::from),
                Some(Err(e)) => errs.push(format!("[bridge.copilot] credential: {e}")),
                None => errs.push("[bridge.copilot] credential must be a credential reference, such as \"keychain:bridge-copilot\"".into()),
            }
        }
        if let Some(p) = root.get("bridge").and_then(|b| b.get("copilot")).and_then(|c| c.get("probed")) {
            match p.as_str() {
                Some(f) if BridgeConfig::is_fingerprint(f) => cfg.bridge.copilot_probed = Some(f.to_string()),
                _ => errs.push("[bridge.copilot] probed must be the fingerprint `delphi bridge setup copilot` writes (16 hexadecimal digits)".into()),
            }
        }
        if let Some(l) = root.get("bridge").and_then(|b| b.get("limits")).and_then(|l| l.as_table()) {
            let lim = &mut cfg.bridge.limits;
            for (key, slot) in [("window_hours", &mut lim.window_hours), ("window_calls", &mut lim.window_calls), ("window_tokens", &mut lim.window_tokens), ("daily_calls", &mut lim.daily_calls), ("daily_tokens", &mut lim.daily_tokens), ("ceiling_factor", &mut lim.ceiling_factor)] {
                if let Some(v) = l.get(key) {
                    match v.as_integer().filter(|n| *n >= 1) {
                        Some(n) => *slot = n as u64,
                        None => errs.push(format!("[bridge.limits] {key} must be a whole number of 1 or more")),
                    }
                }
            }
            if let Some(v) = l.get("idle_share") {
                match v.as_float().or_else(|| v.as_integer().map(|n| n as f64)).filter(|s| (0.0..=1.0).contains(s)) {
                    Some(s) => lim.idle_share = s,
                    None => errs.push("[bridge.limits] idle_share must be a number from 0 to 1".into()),
                }
            }
            for key in l.keys().filter(|k| !["window_hours", "window_calls", "window_tokens", "daily_calls", "daily_tokens", "ceiling_factor", "idle_share"].contains(&k.as_str())) {
                errs.push(format!("[bridge.limits] has no key `{key}`"));
            }
        }
        if let Some(j) = root.get("bridge").and_then(|b| b.get("jobs")).and_then(|j| j.as_table()) {
            for (key, v) in j {
                let mode = v.as_str().and_then(JobMode::parse);
                match (cfg.bridge.jobs.slot(key), mode) {
                    (Some(slot), Some(m)) => *slot = m,
                    (Some(_), None) => errs.push(format!("[bridge.jobs] {key} must be \"auto\", \"manual\" or \"off\"")),
                    (None, _) => errs.push(format!("[bridge.jobs] has no key `{key}` (expected {})", BridgeJobs::KEYS.join(", "))),
                }
            }
        }
        if let Some(r) = root.get("routing").and_then(|r| r.as_table()) {
            if let Some(p) = r.get("pool") {
                match p.clone().try_into::<PoolRaw>() {
                    Ok(raw) => {
                        cfg.routing.pool = raw.order;
                        let d = PoolTuning::default();
                        cfg.routing.tuning = PoolTuning {
                            throttle_attempts: raw.throttle_attempts.unwrap_or(d.throttle_attempts),
                            throttle_window_secs: raw.throttle_window_secs.unwrap_or(d.throttle_window_secs),
                            reprobe_first_secs: raw.reprobe_first_secs.unwrap_or(d.reprobe_first_secs),
                            reprobe_max_secs: raw.reprobe_max_secs.unwrap_or(d.reprobe_max_secs),
                        };
                    }
                    Err(e) => errs.push(format!("[routing.pool]: {}", e)),
                }
            }
            if let Some(t) = r.get("targets") {
                match t.clone().try_into::<BTreeMap<String, String>>() {
                    // Template placeholders such as "<model id>" count as unset, like `[models.*]`.
                    Ok(v) => cfg.routing.targets = v.into_iter().filter(|(_, id)| !id.trim().is_empty() && !id.starts_with('<')).collect(),
                    Err(e) => errs.push(format!("[routing.targets]: {}", e)),
                }
            }
            if let Some(a) = r.get("assignment") {
                match a.as_str().and_then(Assignment::parse) {
                    Some(v) => cfg.routing.assignment = v,
                    None => errs.push("[routing] assignment must be \"static\" or \"discovered\"".into()),
                }
            }
            if let Some(v) = r.get("max_cost_class") {
                match CostCap::parse(v) {
                    Ok(cap) => cfg.routing.max_cost_class = cap,
                    Err(e) => errs.push(e),
                }
            }
            if let Some(a) = r.get("single_call_harness") {
                match a.as_str().and_then(SingleCallHarness::parse) {
                    Some(v) => cfg.routing.single_call_harness = v,
                    None => errs.push("[routing] single_call_harness must be \"auto\", \"on\" or \"off\"".into()),
                }
            }
            if let Some(n) = r.get("single_call_harness_parallel") {
                match n.as_integer().filter(|n| (1..=16).contains(n)) {
                    Some(n) => cfg.routing.single_call_harness_parallel = n as u64,
                    None => errs.push("[routing] single_call_harness_parallel must be a whole number from 1 to 16".into()),
                }
            }
            if let Some(n) = r.get("single_call_harness_timeout_secs") {
                match n.as_integer().filter(|n| (1..=3600).contains(n)) {
                    Some(n) => cfg.routing.single_call_harness_timeout_secs = n as u64,
                    None => errs.push("[routing] single_call_harness_timeout_secs must be a whole number of seconds from 1 to 3600".into()),
                }
            }
            if let Some(a) = r.get("registry") {
                match a.as_str().and_then(RegistryMode::parse) {
                    Some(v) => cfg.routing.registry = v,
                    None => errs.push("[routing] registry must be \"flat\" or \"auto\"".into()),
                }
            }
            // `specs/041` §14: role cards and example scoring, both off by default; `route_any::settings_in` reads them (a wrong type is off).
            for key in ["cards", "examples"] {
                if r.get(key).is_some_and(|v| v.as_bool().is_none()) {
                    errs.push(format!("[routing] {key} must be true or false"));
                }
            }
            match (r.get("emergency_endpoint").and_then(|v| v.as_str()), r.get("emergency_model").and_then(|v| v.as_str())) {
                (None, None) => {}
                (Some(e), Some(m)) if !e.trim().is_empty() && !m.trim().is_empty() => cfg.routing.emergency = Some((e.trim().into(), m.trim().into())),
                _ => errs.push("[routing] emergency_endpoint and emergency_model must both be set to non-empty strings, or neither".into()),
            }
            if let Some(n) = r.get("evidence_enough") {
                match n.as_integer().filter(|n| *n >= 1) {
                    Some(n) => cfg.routing.evidence_enough = n as u32,
                    None => errs.push("[routing] evidence_enough must be a whole number of at least 1".into()),
                }
            }
            if let Some(t) = r.get("reserve") {
                match t.clone().try_into::<BTreeMap<String, f64>>() {
                    Ok(v) if v.values().all(|x| (0.0..=1.0).contains(x)) && v.values().sum::<f64>() <= 1.0 => cfg.routing.reserve = v,
                    Ok(_) => errs.push("[routing.reserve] each share must be between 0 and 1, and together at most 1".into()),
                    Err(e) => errs.push(format!("[routing.reserve]: {}", e)),
                }
            }
            if let Some(list) = &cfg.routing.pool {
                // Placeholders in a template count as unset, so an untouched template parses.
                cfg.routing.pool = Some(list.iter().filter(|id| !id.trim().is_empty() && !id.starts_with('<')).cloned().collect()).filter(|v: &Vec<String>| !v.is_empty());
            }
        }
        if let Some(models) = root.get("models").and_then(|m| m.as_table()) {
            for (k, v) in models {
                if k == "catalog" {
                    match v.clone().try_into::<BTreeMap<String, CatalogEntry>>() {
                        Ok(c) => cfg.catalog = c,
                        Err(e) => errs.push(format!("[models.catalog]: {}", e)),
                    }
                    continue;
                }
                match v.clone().try_into::<BTreeMap<String, String>>() {
                    Ok(tiers) => {
                        for t in tiers.keys() {
                            if !TIERS.contains(&t.as_str()) {
                                errs.push(format!("[models.{}]: unknown tier `{}` (expected fast, workhorse or frontier)", k, t));
                            }
                        }
                        // Template placeholders such as "<claude fast model id>" count as unset.
                        cfg.models.insert(k.clone(), tiers.into_iter().filter(|(_, id)| !id.trim().is_empty() && !id.starts_with('<')).collect());
                    }
                    Err(e) => errs.push(format!("[models.{}]: {}", k, e)),
                }
            }
        }
        errs.extend(cfg.validate());
        if let Some((e, _)) = &cfg.routing.emergency {
            if !cfg.endpoint(e).is_some_and(|ep| ep.is_local()) {
                errs.push(format!("[routing] emergency_endpoint `{}` must be a configured endpoint with cost_model = \"local\"", e));
            }
        }
        if errs.is_empty() {
            Ok(cfg)
        } else {
            Err(errs)
        }
    }

    fn validate(&self) -> Vec<String> {
        let mut errs = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        for e in &self.endpoints {
            if !seen.insert(e.id.clone()) {
                errs.push(format!("endpoint id `{}` is defined twice", e.id));
            }
            if e.id.trim().is_empty() || e.family.trim().is_empty() {
                errs.push("every endpoint needs a non-empty id and family".into());
            }
            if let Err(m) = CredentialRef::parse(&e.credential) {
                errs.push(format!("endpoint `{}`: {}", e.id, m));
            }
            if e.credential == "none" && !(e.path == AccessPath::GatewayCompat && e.base_url.as_deref().is_some_and(is_loopback)) {
                errs.push(format!("endpoint `{}`: credential \"none\" is only for a local server: a gateway-compat endpoint whose base_url is http://localhost, 127.0.0.1 or [::1]", e.id));
            }
            match e.path {
                AccessPath::Cloud => {
                    match e.platform.as_deref() {
                        Some("bedrock") | Some("vertex") => {}
                        other => errs.push(format!("endpoint `{}`: cloud endpoints need platform = \"bedrock\" or \"vertex\" (got {:?})", e.id, other)),
                    }
                    if e.region.as_deref().unwrap_or("").is_empty() {
                        errs.push(format!("endpoint `{}`: cloud endpoints need a region", e.id));
                    }
                    if e.platform.as_deref() == Some("vertex") && e.project.as_deref().unwrap_or("").is_empty() {
                        errs.push(format!("endpoint `{}`: vertex endpoints need a project", e.id));
                    }
                    if let Some(u) = &e.base_url {
                        if !(u.starts_with("https://") || is_loopback(u)) {
                            errs.push(format!("endpoint `{}`: base_url `{}` must be https (plain http only to loopback)", e.id, u));
                        }
                    }
                }
                AccessPath::GatewayNative | AccessPath::GatewayCompat => match e.base_url.as_deref() {
                    Some(u) if u.starts_with("https://") || is_loopback(u) => {}
                    Some(u) => errs.push(format!("endpoint `{}`: base_url `{}` must be https (plain http only to loopback)", e.id, u)),
                    None => errs.push(format!("endpoint `{}`: gateway endpoints need a base_url", e.id)),
                },
                AccessPath::Harness => {
                    // One login, several vendors (`specs/132` §5.1): a Copilot endpoint names only models of its own family, since
                    // planning reads the endpoint's family. A model the table does not map is not judged here.
                    if e.harness.as_deref() == Some("copilot") {
                        for (tier, model) in &e.models {
                            if let Some(f) = family_of_model(model).filter(|f| *f != e.family) {
                                errs.push(format!("endpoint `{}`: its {} model `{}` is family `{}`, but the endpoint's family is `{}`; a Copilot endpoint names only models of its own family (declare one endpoint per family)", e.id, tier, model, f, e.family));
                            }
                        }
                    }
                    if e.harness.as_deref().unwrap_or("").is_empty() {
                        errs.push(format!("endpoint `{}`: harness endpoints need `harness = \"claude\"|\"agy\"|\"codex\"|\"copilot\"` (`gemini` is accepted but the Gemini CLI no longer supports personal sign-in)", e.id));
                    }
                }
                AccessPath::Api => {
                    if let Some(u) = &e.base_url {
                        if !(u.starts_with("https://") || is_loopback(u)) {
                            errs.push(format!("endpoint `{}`: base_url `{}` must be https (plain http only to loopback)", e.id, u));
                        }
                    }
                }
            }
        }
        let allowed = self.allowed();
        for id in &allowed {
            if !seen.contains(id) {
                errs.push(format!("[access] allowed_endpoints names unknown endpoint `{}`", id));
            }
        }
        for (family, order) in &self.access.order {
            for id in order {
                match self.endpoints.iter().find(|e| &e.id == id) {
                    None => errs.push(format!("[access] order.{} names unknown endpoint `{}`", family, id)),
                    Some(e) if &e.family != family => errs.push(format!("[access] order.{} lists `{}`, which belongs to family `{}`", family, id, e.family)),
                    Some(_) if !allowed.contains(id) => errs.push(format!("[access] order.{} lists `{}`, which is not in allowed_endpoints", family, id)),
                    Some(_) => {}
                }
            }
        }
        for (name, a) in &self.auth {
            let url_ok = |u: &str| u.starts_with("https://") || is_loopback(u);
            for (field, v) in [("issuer", &a.issuer), ("token_url", &a.token_url), ("device_authorization_url", &a.device_authorization_url), ("authorization_url", &a.authorization_url)] {
                if let Some(u) = v {
                    if !url_ok(u) {
                        errs.push(format!("[auth.{}] {} must be https", name, field));
                    }
                }
            }
            if a.client_id.trim().is_empty() {
                errs.push(format!("[auth.{}] needs a client_id (Delphi ships none; your identity provider's admin issues one)", name));
            }
            if a.issuer.is_none() && a.token_url.is_none() {
                errs.push(format!("[auth.{}] needs an issuer (OIDC discovery) or a token_url", name));
            }
            match a.flow {
                AuthFlow::DeviceCode if a.issuer.is_none() && a.device_authorization_url.is_none() => errs.push(format!("[auth.{}] the device_code flow needs an issuer or a device_authorization_url", name)),
                AuthFlow::LoopbackPkce if a.issuer.is_none() && a.authorization_url.is_none() => errs.push(format!("[auth.{}] the loopback_pkce flow needs an issuer or an authorization_url", name)),
                AuthFlow::ClientCredentials if a.client_secret.is_none() => errs.push(format!("[auth.{}] the client_credentials flow needs a client_secret = \"keychain:<name>\"", name)),
                _ => {}
            }
            if let Some(sec) = &a.client_secret {
                if !matches!(CredentialRef::parse(sec), Ok(CredentialRef::Keychain(_))) {
                    errs.push(format!("[auth.{}] client_secret must be a keychain reference (`keychain:<name>`), never an inline value", name));
                }
            }
        }
        for (name, h) in &self.harness {
            if !matches!(name.as_str(), "claude" | "agy" | "codex" | "copilot") {
                errs.push(format!("[harness.{}] only `claude`, `agy`, `codex` and `copilot` are known harnesses", name));
            }
            let ident = |s: &str| !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            for t in &h.native_tools {
                if !ident(t) {
                    errs.push(format!("[harness.{}] native_tools entry `{}` must be a tool name (letters, digits, `_`)", name, t));
                }
            }
            for t in &h.connector_reads {
                if !(t.starts_with("mcp__") && t.len() <= 128 && t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))) {
                    errs.push(format!("[harness.{}] connector_reads entry `{}` must be an exact tool name like `mcp__<server>__<tool>`", name, t));
                }
            }
            for v in &h.env_allow {
                if !(ident(v) && v.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') && !v.starts_with(|c: char| c.is_ascii_digit())) {
                    errs.push(format!("[harness.{}] env_allow entry `{}` must be an environment variable name (A-Z, 0-9, `_`); give names, never values", name, v));
                }
            }
            if let Some(p) = &h.path {
                if !p.starts_with('/') || p.contains(':') || p.ends_with('/') {
                    errs.push(format!("[harness.{}] path must be the absolute path of the `{}` program (as `delphi doctor` proposes it)", name, name));
                }
            }
            match h.quota_source.as_deref() {
                None | Some("off") => {}
                Some("gh") if name == "copilot" => {}
                Some("oauth") if name == "claude" => {}
                Some(other) => errs.push(format!("[harness.{}] quota_source `{}` is not valid: only the copilot block takes \"gh\" and the claude block \"oauth\" (or \"off\")", name, other)),
            }
            // agy has no flag for an MCP config, a tool list or an approval bridge. Delphi gives it a plugin and a gate hook in the
            // span's own `.agents/` instead (`specs/020` §8), so from its block the engine reads `bridge`, `native_tools` (the
            // web tools the gate lets through; Claude names are translated) and `env_allow`. `approvals`, `claudeai_connectors`
            // and `connector_reads` mean nothing to it.
        }
        if let Some(r) = self.quota.routing.as_deref().filter(|r| !matches!(*r, "off" | "advise" | "avoid")) {
            errs.push(format!("[quota] routing `{}` is not valid: use \"off\", \"advise\" or \"avoid\"", r));
        }
        if self.quota.avoid_above.is_some_and(|a| !(a > 0.0 && a <= 1.0)) {
            errs.push("[quota] avoid_above must be above 0 and at most 1 (0.90 is the default)".into());
        }
        if self.quota.max_age_secs.is_some_and(|a| !(60..=86_400).contains(&a)) {
            errs.push("[quota] max_age_secs must be between 60 and 86400 (600 is the default)".into());
        }
        // `[daemon]` (`specs/137` §4.1 items 2-4): absolute directories, names only, and never a reserved name.
        for d in self.daemon.path.iter().flatten() {
            if !d.starts_with('/') || d.contains(':') {
                errs.push(format!("[daemon] path entry `{}` must be an absolute directory (no `:`); `delphi doctor` proposes the list", d));
            }
        }
        for v in &self.daemon.env_pass {
            if !delphi_core::daemon_env::valid_name(v) {
                errs.push(format!("[daemon] env_pass entry `{}` must be an environment variable name (letters, digits, `_`); give names, never values", v));
            } else if delphi_core::daemon_env::reserved(v) {
                errs.push(format!("[daemon] env_pass lists `{}`, a name Delphi reserves (PATH, DYLD_*, LD_*, DELPHI_AUTHORIZED_RUN, DELPHI_BRIDGE_* and the variables Delphi sets itself); it never reaches a daemon: remove it", v));
            }
        }
        for ep in &self.endpoints {
            if let Some(n) = ep.credential.strip_prefix("env:").map(str::trim).filter(|n| delphi_core::daemon_env::reserved(n)) {
                errs.push(format!("endpoint `{}`: credential `env:{}` names a variable Delphi reserves; it never reaches a daemon: name another variable", ep.id, n));
            }
        }
        for (name, c) in &self.connectors {
            let ok_name = !name.is_empty() && name.len() <= 32 && name.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-') && !name.starts_with('-');
            if !ok_name {
                errs.push(format!("[connectors.{}] the name must be lowercase letters, digits and `-` (it prefixes every tool name)", name));
            }
            if c.transport != "http" {
                errs.push(format!("[connectors.{}] transport `{}` is not supported (only `http`)", name, c.transport));
            }
            if !(c.url.starts_with("https://") || is_loopback(&c.url)) {
                errs.push(format!("[connectors.{}] url must be https (plain http only to loopback)", name));
            }
            match c.host() {
                None => errs.push(format!("[connectors.{}] url has no host", name)),
                Some(h) if !c.hosts.iter().any(|x| x.to_lowercase() == h) => errs.push(format!("[connectors.{}] hosts must include the url's own host `{}`", name, h)),
                Some(_) => {}
            }
            if c.hosts.is_empty() || c.hosts.iter().any(|h| h.contains('*') || h.contains('/') || h.contains(':') || h.trim().is_empty()) {
                errs.push(format!("[connectors.{}] hosts are exact host names: no wildcards, schemes, paths or ports", name));
            }
            if c.roles.is_empty() {
                errs.push(format!("[connectors.{}] roles is empty, so no agent would be offered these tools", name));
            }
            if c.tools.is_empty() {
                errs.push(format!("[connectors.{}] tools is empty: a connector offers only the tools you list", name));
            }
            for t in c.tools.keys() {
                if t.is_empty() || t.len() > 48 || !t.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-') {
                    errs.push(format!("[connectors.{}] tool name `{}` must be letters, digits, `_` and `-`", name, t));
                }
            }
            if let Some(f) = &c.first_use {
                if f != "ask" && f != "allow" {
                    errs.push(format!("[connectors.{}] first_use must be \"ask\" or \"allow\"", name));
                }
            }
            if c.max_arg_chars == 0 || c.max_arg_chars > 4096 {
                errs.push(format!("[connectors.{}] max_arg_chars must be between 1 and 4096", name));
            }
            if c.identity.as_deref() == Some("google") && !c.hosts.iter().any(|h| h.eq_ignore_ascii_case("openidconnect.googleapis.com")) {
                errs.push(format!("[connectors.{}] identity = \"google\" asks openidconnect.googleapis.com who signed in, so that host must be in `hosts`", name));
            }
            if let Some(i) = &c.identity {
                if i != "google" {
                    errs.push(format!("[connectors.{}] identity `{}` is not supported (only \"google\")", name, i));
                }
            }
            if let Some(l) = &c.login {
                if !self.auth.contains_key(l) {
                    errs.push(format!("[connectors.{}] login names `{}`, but there is no [auth.{}] block", name, l, l));
                }
            }
            if c.account.is_some() && c.identity.is_none() && c.login.is_some() {
                errs.push(format!("[connectors.{}] `account` needs `identity` (how the signed-in identity is looked up, for example \"google\")", name));
            }
            if c.login.is_some() && c.account.is_none() {
                errs.push(format!("[connectors.{}] a connector with a login needs `account`: the identity it must resolve to, so the wrong browser profile cannot sign in", name));
            }
        }
        for e in &self.endpoints {
            if let Ok(CredentialRef::Oauth2(n)) = CredentialRef::parse(&e.credential) {
                if !self.auth.contains_key(&n) {
                    errs.push(format!("endpoint `{}`: credential oauth2:{} has no [auth.{}] block", e.id, n, n));
                }
            }
        }
        let families = known_families();
        let named = families.join("`, `");
        for (role, family) in &self.access.role_family {
            if !families.contains(family) {
                errs.push(format!("[access] role_family.{} names unknown family `{}` (use `{}`)", role, family, named));
            } else if !self.endpoints.iter().any(|e| &e.family == family && allowed.contains(&e.id)) {
                errs.push(format!("[access] role_family.{} = `{}`, but no allowed endpoint serves that family", role, family));
            }
        }
        for (what, family) in self.access.primary.iter().map(|p| ("primary", p)).chain(self.access.failover.iter().map(|f| ("failover", f))) {
            if !families.contains(family) {
                errs.push(format!("[access] {} names unknown family `{}` (use `{}`)", what, family, named));
            } else if !self.endpoints.iter().any(|e| &e.family == family && allowed.contains(&e.id)) {
                errs.push(format!("[access] {} = `{}`, but no allowed endpoint serves that family", what, family));
            }
        }
        let t = &self.routing.tuning;
        if t.throttle_attempts == 0 || t.throttle_window_secs <= 0 || t.reprobe_first_secs <= 0 || t.reprobe_max_secs < t.reprobe_first_secs {
            errs.push("[routing.pool]: throttle_attempts, throttle_window_secs and reprobe_first_secs must be positive, and reprobe_max_secs at least reprobe_first_secs".into());
        }
        if let Some(order) = &self.routing.pool {
            let mut seen = std::collections::BTreeSet::new();
            for id in order {
                if !seen.insert(id.as_str()) {
                    errs.push(format!("[routing.pool] order lists `{}` twice", id));
                } else if self.endpoints_serving(id).is_empty() {
                    errs.push(format!("[routing.pool] order: `{}` is not served by any allowed endpoint (check [models.*], the endpoints' `models` and allowed_endpoints)", id));
                }
            }
        }
        for (role, id) in &self.routing.targets {
            if self.endpoints_serving(id).is_empty() {
                errs.push(format!("[routing.targets] {} = `{}` is not served by any allowed endpoint", role, id));
            } else if let Some(order) = &self.routing.pool {
                if !order.contains(id) {
                    errs.push(format!("[routing.targets] {} = `{}` is not in [routing.pool] order", role, id));
                }
            }
        }
        errs
    }

    /// Every allowed endpoint that serves `model_id` for some tier, grouped by family in policy order
    /// ([`Config::endpoints_for`]). Each is returned once, with the highest tier that names the model.
    pub fn endpoints_serving(&self, model_id: &str) -> Vec<PoolKey> {
        let mut families: Vec<&str> = Vec::new();
        let allowed = self.allowed();
        for e in &self.endpoints {
            if allowed.contains(&e.id) && !families.contains(&e.family.as_str()) {
                families.push(&e.family);
            }
        }
        let mut out = Vec::new();
        for fam in families {
            for ep in self.endpoints_for(fam) {
                if let Some(tier) = TIERS.iter().rev().find(|t| self.resolve_model(ep, t).as_deref() == Some(model_id)) {
                    out.push(PoolKey { endpoint_id: ep.id.clone(), model_id: model_id.to_string(), tier: tier.to_string(), family: fam.to_string() });
                }
            }
        }
        out
    }

    /// The pool in preference order. With `[routing.pool] order`, each model expands to its endpoints
    /// in policy order. Without it, every configured tier, family by family, highest tier first.
    pub fn pool_entries(&self) -> Vec<PoolKey> {
        let mut out: Vec<PoolKey> = Vec::new();
        let mut push = |k: PoolKey| {
            if !out.iter().any(|o| o.endpoint_id == k.endpoint_id && o.model_id == k.model_id) {
                out.push(k);
            }
        };
        if let Some(order) = &self.routing.pool {
            for id in order {
                for k in self.endpoints_serving(id) {
                    push(k);
                }
            }
            return out;
        }
        let allowed = self.allowed();
        let mut families: Vec<&str> = Vec::new();
        for e in &self.endpoints {
            if allowed.contains(&e.id) && !families.contains(&e.family.as_str()) {
                families.push(&e.family);
            }
        }
        for fam in families {
            for tier in TIERS.iter().rev() {
                for ep in self.endpoints_for(fam) {
                    if let Some(model_id) = self.resolve_model(ep, tier) {
                        push(PoolKey { endpoint_id: ep.id.clone(), model_id, tier: tier.to_string(), family: fam.to_string() });
                    }
                }
            }
        }
        out
    }

    /// The model family a role is served by: its `role_family`, else the primary.
    pub fn family_for_role(&self, role: &str) -> &str {
        self.access.role_family.get(role).map(String::as_str).unwrap_or_else(|| self.primary_family())
    }

    /// The family roles are served by unless told otherwise (`specs/035` D-1). Claude stays the default where it is configured; a
    /// workspace without it is not sent looking for it.
    pub fn primary_family(&self) -> &str {
        if let Some(p) = self.access.primary.as_deref() {
            return p;
        }
        let allowed = self.allowed();
        if self.endpoints.iter().any(|e| e.family == "claude" && allowed.contains(&e.id)) {
            return "claude";
        }
        self.endpoints.iter().find(|e| allowed.contains(&e.id)).map(|e| e.family.as_str()).unwrap_or("claude")
    }

    /// Where a family stands in the failover order (lower is tried first): its place in `[access] failover`, then the
    /// others in declaration order, `local` last (`specs/035` D-2).
    pub fn failover_rank(&self, family: &str) -> usize {
        if let Some(i) = self.access.failover.iter().position(|f| f == family) {
            return i;
        }
        if family == "local" {
            return usize::MAX;
        }
        self.access.failover.len() + self.endpoints.iter().position(|e| e.family == family).unwrap_or(usize::MAX / 2 - 1)
    }

    /// The lineage of a pool pair: the catalog's `lineage`, else the endpoint's family (`specs/035` D-10).
    pub fn lineage_of(&self, key: &PoolKey) -> String {
        self.catalog_entry(&key.model_id).and_then(|c| c.lineage.clone()).unwrap_or_else(|| key.family.clone())
    }

    /// Is this model reduced (`specs/035` D-3): marked so in the catalog, or served by a local endpoint?
    pub fn is_reduced(&self, endpoint_id: &str, model_id: &str) -> bool {
        match self.catalog_entry(model_id).and_then(|c| c.reduced) {
            Some(r) => r,
            None => self.endpoint(endpoint_id).is_some_and(|e| e.is_local()),
        }
    }

    /// The compliance pin: endpoints a request may be sent to. Without `allowed_endpoints`, all of them.
    pub fn allowed(&self) -> Vec<String> {
        self.access.allowed_endpoints.clone().unwrap_or_else(|| self.endpoints.iter().map(|e| e.id.clone()).collect())
    }

    pub fn is_allowed(&self, endpoint_id: &str) -> bool {
        self.allowed().iter().any(|a| a == endpoint_id)
    }

    pub fn endpoint(&self, id: &str) -> Option<&Endpoint> {
        self.endpoints.iter().find(|e| e.id == id)
    }

    /// Allowed endpoints for a family in policy order: the explicit `order` first, then any other
    /// allowed endpoint of that family in declaration order. Failover walks this list and never
    /// leaves it (`specs/009` §5).
    pub fn endpoints_for(&self, family: &str) -> Vec<&Endpoint> {
        let allowed = self.allowed();
        let mut out: Vec<&Endpoint> = Vec::new();
        for id in self.access.order.get(family).into_iter().flatten() {
            if let Some(e) = self.endpoint(id) {
                // The family is checked here too, not only by `validate`: an `order` entry naming another family's endpoint never joins it.
                if e.family == family && allowed.contains(id) && !out.iter().any(|o| o.id == e.id) {
                    out.push(e);
                }
            }
        }
        for e in &self.endpoints {
            if e.family == family && allowed.contains(&e.id) && !out.iter().any(|o| o.id == e.id) {
                out.push(e);
            }
        }
        out
    }

    /// Concrete model ID for `tier` on `endpoint`: the endpoint's own map wins over `[models.<family>]`.
    pub fn resolve_model(&self, endpoint: &Endpoint, tier: &str) -> Option<String> {
        endpoint.models.get(tier).cloned().or_else(|| self.models.get(&endpoint.family).and_then(|m| m.get(tier)).cloned())
    }

    pub fn catalog_entry(&self, model_id: &str) -> Option<&CatalogEntry> {
        self.catalog.get(model_id)
    }

    /// Thinking budget to send for `model_id`, or `None` to omit `thinking` entirely
    /// (`specs/002` §2.1, §4): a request of 0 omits it, a budget under the model's minimum is raised
    /// to the minimum, one above the maximum is capped. Models whose catalog minimum is above 0 and
    /// that cannot disable thinking are handled by the caller via `min_thinking_budget`.
    pub fn clamp_thinking(&self, model_id: &str, requested: u32) -> Option<u32> {
        if requested == 0 {
            return None;
        }
        let entry = self.catalog.get(model_id);
        let min = entry.map(|e| e.min_thinking_budget).filter(|m| *m > 0).unwrap_or(1024);
        let max = entry.map(|e| e.max_thinking_budget).filter(|m| *m > 0).unwrap_or(u32::MAX);
        Some(requested.clamp(min, max.max(min)))
    }

    /// What `doctor` should flag: routable models without prices make budget reservation impossible.
    pub fn problems(&self) -> Vec<String> {
        let mut out = Vec::new();
        for e in &self.endpoints {
            if e.path == AccessPath::Harness {
                continue;
            }
            for tier in TIERS {
                if let Some(model) = self.resolve_model(e, tier) {
                    match self.catalog.get(&model) {
                        None => out.push(format!("endpoint `{}`: model `{}` ({}) has no [models.catalog] entry", e.id, model, tier)),
                        Some(c) if !c.has_prices() && !matches!(e.cost_model.as_deref(), Some("subscription" | "local")) => {
                            out.push(format!("endpoint `{}`: model `{}` has no prices; budget reservation is impossible", e.id, model))
                        }
                        Some(_) => {}
                    }
                }
            }
        }
        out
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn host_models_map_a_role_to_a_name_for_free_name_hosts_and_refuse_the_rest() {
        let c = Config::parse("[host.models.codex]\narchitect = \"gpt-x\"\nred-team = \"o9\"\n[host.models.copilot]\nbuilder = \"claude-y\"\n").unwrap();
        assert_eq!(c.host.models["codex"]["red-team"], "o9");
        assert!(Config::parse("").unwrap().host.models.is_empty());
        for (bad, word) in [("[host.models.agy]\narchitect = \"pro\"\n", "unknown host"), ("[host.models.claude-code]\narchitect = \"opus\"\n", "unknown host"), ("[host.models.codex]\nwriter = \"x\"\n", "unknown role"), ("[host.models.codex]\narchitect = \"a b\"\n", "not a model name"), ("[host.models.codex]\narchitect = \"\"\n", "not a model name"), ("[host]\nsurprise = 1\n", "unknown field")] {
            let e = Config::parse(bad).unwrap_err().join(" ");
            assert!(e.contains(word), "{bad}: {e}");
        }
    }

    #[test]
    fn mcp_defaults_on_and_refuses_remote_access() {
        assert!(Config::parse("").unwrap().mcp.enabled);
        assert!(!Config::parse("[mcp]\nenabled = false\n").unwrap().mcp.enabled);
        assert!(Config::parse("[mcp]\nallow_remote = true\n").unwrap_err().iter().any(|e| e.contains("allow_remote")));
        assert!(Config::parse("[mcp]\nsurprise = 1\n").is_err());
        // There is no limit or quota on host calls: the switch is the only setting (`specs/062` §9).
        assert!(Config::parse("[mcp]\nmax_help_per_session = 5\n").is_err() && Config::parse("[mcp]\ncooldown_seconds = 5\n").is_err());
        assert!(McpConfig::read("[mcp]\nenabled = 3\n").is_none() && McpConfig::read("").is_some());
        assert_eq!(McpConfig::read("").unwrap().badge_style, BadgeStyle::Plain);
        assert_eq!(McpConfig::read("[mcp]\nbadge_style = \"markdown\"\n").unwrap().badge_style.as_str(), "markdown");
        assert!(McpConfig::read("[mcp]\nbadge_style = \"neon\"\n").is_none() && !McpConfig::enabled_in("[mcp]\nbadge_style = \"neon\"\n"));
        // Spec 087 §5.1: the colour pair of the ANSI form; dark unless the operator says light.
        assert_eq!(McpConfig::read("").unwrap().badge_mode, BadgeMode::Dark);
        assert_eq!(McpConfig::read("[mcp]\nbadge_mode = \"light\"\n").unwrap().badge_mode.as_str(), "light");
        assert!(McpConfig::read("[mcp]\nbadge_mode = \"sepia\"\n").is_none());
        // Spec 087 §6.2: the badge is Unicode unless the operator asks for ASCII.
        assert!(!McpConfig::read("").unwrap().badge_ascii);
        assert!(McpConfig::read("[mcp]\nbadge_ascii = true\n").unwrap().badge_ascii);
        assert!(McpConfig::read("[mcp]\nbadge_ascii = \"yes\"\n").is_none());
        // Spec 098 §9: caps on different generated packs (not on calls: `max_help_per_session` above is still refused).
        let d = McpConfig::read("").unwrap();
        assert_eq!((d.max_packs_per_task, d.max_packs_per_session), (5, 20));
        let c = McpConfig::read("[mcp]\nmax_packs_per_task = 2\nmax_packs_per_session = 9\n").unwrap();
        assert_eq!((c.max_packs_per_task, c.max_packs_per_session), (2, 9));
        assert_eq!(McpConfig::read("[mcp]\nmax_packs_per_task = 0\n").unwrap().max_packs_per_task, 0);
        assert!(McpConfig::read("").unwrap().session_hooks, "an empty config means the hooks are on (spec 105 §13)");
        assert!(McpConfig::read("[mcp]\nenabled = true\n").unwrap().session_hooks, "a table without the key means on");
        assert!(McpConfig::read("[mcp]\nsession_hooks = true\n").unwrap().session_hooks);
        assert!(!McpConfig::read("[mcp]\nsession_hooks = false\n").unwrap().session_hooks);
        assert!(McpConfig::read("[mcp]\nsession_hooks = \"yes\"\n").is_none());
        // Spec 106 §15.4 item 7: the command hook's own switch, on by default.
        assert!(McpConfig::read("").unwrap().command_skills && McpConfig::read("[mcp]\nsession_hooks = true\n").unwrap().command_skills);
        assert!(!McpConfig::read("[mcp]\ncommand_skills = false\n").unwrap().command_skills);
        assert!(McpConfig::read("[mcp]\ncommand_skills = 1\n").is_none());
        // Spec 001 §6H.6 item 8: the messaging switch, on by default.
        assert!(McpConfig::read("").unwrap().session_messages && McpConfig::read("[mcp]\nsession_hooks = false\n").unwrap().session_messages);
        assert!(!McpConfig::read("[mcp]\nsession_messages = false\n").unwrap().session_messages);
        assert!(McpConfig::read("[mcp]\nsession_messages = \"no\"\n").is_none());
        assert!(McpConfig::read("[mcp]\nmax_packs_per_task = -1\n").is_none() && McpConfig::read("[mcp]\nmax_packs_per_session = \"many\"\n").is_none());
    }

    /// `specs/115` §2 item 1: research is shared across a workspace's projects unless the operator says `project`.
    #[test]
    fn research_sharing_defaults_to_workspace_and_takes_only_its_two_words() {
        assert_eq!(Config::parse("").unwrap().projects.research_sharing, "workspace");
        assert_eq!(Config::parse("[projects]\n").unwrap().projects.research_sharing, "workspace");
        for word in RESEARCH_SHARING {
            assert_eq!(Config::parse(&format!("[projects]\nresearch_sharing = \"{word}\"\n")).unwrap().projects.research_sharing, word);
        }
        assert_eq!(Config::parse("").unwrap().projects.own_project_boost, 0.001);
        assert_eq!(Config::parse("[projects]\nown_project_boost = 0.0\n").unwrap().projects.own_project_boost, 0.0);
        for bad in ["research_sharing = \"all\"", "research_sharing = true", "research_sharing = \"Workspace\"", "research_sharin = \"project\"", "own_project_boost = 0.5", "own_project_boost = -0.001", "own_project_boost = \"big\""] {
            assert!(Config::parse(&format!("[projects]\n{bad}\n")).is_err(), "{bad}");
        }
    }

    /// `specs/116` §4 item 2: a span starts with six passages and 4,000 characters unless the operator says otherwise, inside fixed ceilings.
    #[test]
    fn the_start_budget_defaults_to_six_passages_and_four_thousand_characters_and_is_bounded() {
        let d = Config::parse("").unwrap().retrieval;
        assert_eq!((d.auto, d.start_passages, d.start_chars), (true, 6, 4000));
        let set = Config::parse("[retrieval]\nstart_passages = 3\nstart_chars = 1500\n").unwrap().retrieval;
        assert_eq!((set.auto, set.start_passages, set.start_chars), (true, 3, 1500));
        assert_eq!(Config::parse("[retrieval]\nstart_passages = 0\n").unwrap().retrieval.start_passages, 0, "zero gives a span none");
        assert_eq!(d.turn_chars, 8000, "specs/058 AC-A12-2: a turn takes about 8,000 characters by default");
        assert_eq!(Config::parse("[retrieval]\nturn_chars = 2000\n").unwrap().retrieval.turn_chars, 2000);
        for bad in ["turn_chars = 16001", "start_passages = 11", "start_chars = 16001", "start_passages = -1", "start_pasages = 3"] {
            assert!(Config::parse(&format!("[retrieval]\n{bad}\n")).is_err(), "{bad}");
        }
    }

    /// `specs/116` §2 item 7 and §3 item 4: the provisional tier is on unless the operator turns it off, and the digest shows ten a day.
    #[test]
    fn the_provisional_tier_is_on_by_default_and_the_digest_limit_is_ten_and_bounded() {
        let d = Config::parse("").unwrap().memory;
        assert_eq!((d.provisional, d.digest_daily), (true, 10));
        let set = Config::parse("[memory]\nprovisional = false\ndigest_daily = 25\n").unwrap().memory;
        assert_eq!((set.provisional, set.digest_daily), (false, 25));
        assert_eq!(Config::parse("[memory]\ndigest_daily = 0\n").unwrap().memory.digest_daily, 0, "zero shows none");
        for bad in ["provisional = \"yes\"", "digest_daily = 101", "digest_daily = -1", "provisonal = true"] {
            assert!(Config::parse(&format!("[memory]\n{bad}\n")).is_err(), "{bad}");
            assert!(MemoryConfig::read(&format!("[memory]\n{bad}\n")).is_none(), "the daemon's own read fails closed: {bad}");
        }
        assert!(MemoryConfig::read("").unwrap().provisional && MemoryConfig::read("[mcp]\nenabled = true\n").unwrap().provisional);
        assert!(!MemoryConfig::read("[memory]\nprovisional = false\n").unwrap().provisional);
        assert!(MemoryConfig::read("not toml [").is_none());
    }

    /// `specs/116` §7 item 3: the three ranking terms are off at zero and bounded.
    #[test]
    fn the_ranking_terms_are_zero_by_default_and_bounded() {
        let d = Config::parse("").unwrap().retrieval;
        assert_eq!((d.use_boost, d.dispute_penalty, d.confidence_weight), (0.0, 0.0, 0.0));
        let set = Config::parse("[retrieval]\nuse_boost = 0.2\ndispute_penalty = 0.5\nconfidence_weight = 0.1\n").unwrap().retrieval;
        assert_eq!((set.use_boost, set.dispute_penalty, set.confidence_weight), (0.2, 0.5, 0.1));
        for bad in ["use_boost = 0.6", "dispute_penalty = -0.1", "confidence_weight = \"high\"", "use_boost = nan"] {
            assert!(Config::parse(&format!("[retrieval]\n{bad}\n")).is_err(), "{bad}");
            assert!(RetrievalConfig::read(&format!("[retrieval]\n{bad}\n")).is_none(), "{bad}");
        }
        assert_eq!(RetrievalConfig::read("").unwrap().use_boost, 0.0);
    }

    /// `specs/116` §6 item 1: consolidation is off by default, takes false, true, "mechanical" or "model", and its token cap is bounded.
    #[test]
    fn consolidation_is_off_by_default_and_its_words_and_cap_are_checked() {
        let d = Config::parse("").unwrap().memory;
        assert_eq!((d.consolidate, d.consolidate_tokens), (Consolidate::Off, 30_000));
        for (v, want) in [("false", Consolidate::Off), ("true", Consolidate::Model), ("\"mechanical\"", Consolidate::Mechanical), ("\"model\"", Consolidate::Model)] {
            assert_eq!(Config::parse(&format!("[memory]\nconsolidate = {v}\n")).unwrap().memory.consolidate, want, "{v}");
            assert_eq!(MemoryConfig::read(&format!("[memory]\nconsolidate = {v}\n")).unwrap().consolidate, want, "{v}");
        }
        for bad in ["consolidate = \"always\"", "consolidate = 1", "consolidate_tokens = 2000000", "consolidate_tokens = -1"] {
            assert!(Config::parse(&format!("[memory]\n{bad}\n")).is_err(), "{bad}");
        }
    }

    #[test]
    fn mcp_switch_reads_fail_closed() {
        assert!(McpConfig::enabled_in(""));
        assert!(!McpConfig::enabled_in("[mcp]\nenabled = false\n"));
        assert!(!McpConfig::enabled_in("[mcp]\nenabled = \"no\"\n"));
        assert!(!McpConfig::enabled_in("[mcp]\nallow_remote = true\n"));
        assert!(!McpConfig::enabled_in("[[["));
    }

    #[test]
    fn library_pages_defaults_and_ttl_forms() {
        let d = Config::parse(SAMPLE).unwrap().library.pages;
        assert!(d.enabled && d.external == PagesExternal::Ask);
        assert!(d.build_after_research, "specs/139 §2.5 item 3: the seed is written when research ends unless it is turned off");
        assert!(!Config::parse(&format!("{}\n[library.pages]\nbuild_after_research = false\n", SAMPLE)).unwrap().library.pages.build_after_research);
        assert_eq!(d.stale_writer_per_day, 3, "specs/139 §2.6 item 5: three a day");
        assert_eq!(Config::parse(&format!("{}\n[library.pages]\nstale_writer_per_day = 0\n", SAMPLE)).unwrap().library.pages.stale_writer_per_day, 0);
        assert!(!d.auto_rebuild, "specs/144 §2.7 item 5: no idle rebuild unless it is turned on");
        assert!(Config::parse(&format!("{}\n[library.pages]\nauto_rebuild = true\n", SAMPLE)).unwrap().library.pages.auto_rebuild);
        assert_eq!((d.max_tokens, d.external_ttl_secs, d.per_day, d.min_ttl_days, d.max_ttl_days), (3000, 7 * 86_400, 20, 1, 365));
        assert_eq!(d.long_max_tokens, 8000, "specs/139 §2.3 item 4: a topic page's cap");
        assert_eq!(Config::parse(&format!("{}\n[library.pages]\nlong_max_tokens = 6000\n", SAMPLE)).unwrap().library.pages.long_max_tokens, 6000);
        assert_eq!(d.week_tokens, 600_000, "specs/139 §2.3 item 8: the page budget of a week");
        assert_eq!(Config::parse(&format!("{}\n[library.pages]\nweek_tokens = 90000\n", SAMPLE)).unwrap().library.pages.week_tokens, 90_000);
        for (v, secs) in [("3", 3 * 86_400), ("\"12h\"", 12 * 3600), ("\"90m\"", 5400), ("\"7d\"", 7 * 86_400)] {
            let c = Config::parse(&format!("{}\n[library.pages]\nexternal = \"off\"\nexternal_ttl = {}\n", SAMPLE, v)).unwrap().library.pages;
            assert_eq!((c.external, c.external_ttl_secs), (PagesExternal::Off, secs), "{v}");
        }
        assert!(Config::parse(&format!("{}\n[library.pages]\nexternal = \"maybe\"\n", SAMPLE)).is_err());
        assert!(Config::parse(&format!("{}\n[library.pages]\nexternal_ttl = \"soon\"\n", SAMPLE)).is_err());
    }

    pub const SAMPLE: &str = r#"
[models.claude]
fast = "haiku-x"
workhorse = "sonnet-x"
frontier = "<claude frontier model id>"

[models.catalog."haiku-x"]
max_output_tokens = 8000
input_usd_per_mtok = 1.0
output_usd_per_mtok = 5.0

[models.catalog."sonnet-x"]
max_output_tokens = 64000
min_thinking_budget = 1024
max_thinking_budget = 32000
input_usd_per_mtok = 3.0
cache_read_usd_per_mtok = 0.3
cache_write_usd_per_mtok = 3.75
output_usd_per_mtok = 15.0

[[endpoints]]
id = "direct"
family = "claude"
path = "api"
credential = "keychain:anthropic"

[[endpoints]]
id = "bedrock-us"
family = "claude"
path = "cloud"
platform = "bedrock"
region = "us-east-1"
credential = "aws:work-sso"
models = { workhorse = "bedrock-sonnet-x" }

[[endpoints]]
id = "corp-gateway"
family = "claude"
path = "gateway-native"
base_url = "https://llm-gateway.example.internal/anthropic"
credential = "command:[\"corp-token\",\"--json\"]"
headers = { "X-Cost-Center" = "eng-123" }

[access]
order = { claude = ["corp-gateway", "bedrock-us"] }
allowed_endpoints = ["corp-gateway", "bedrock-us"]
"#;

    #[test]
    fn validator_defaults_to_advisory_and_modes_order_by_strictness() {
        assert_eq!(Config::parse("").map(|c| c.validator.mode).unwrap_or(ValidatorMode::Off), ValidatorMode::Advisory);
        let c = Config::parse("[validator]\nmode = \"ratify\"\n[validator.sources]\nprimary = [\"example.org\"]\n").unwrap();
        assert_eq!(c.validator.mode.min(ValidatorMode::Advisory), ValidatorMode::Advisory);
        assert!(Config::parse("[validator]\nmode = \"yes\"\n").is_err());
    }

    #[test]
    fn parses_and_resolves_models_with_endpoint_overrides() {
        let c = Config::parse(SAMPLE).unwrap();
        assert_eq!(c.endpoints.len(), 3);
        let bedrock = c.endpoint("bedrock-us").unwrap();
        assert_eq!(c.resolve_model(bedrock, "workhorse").as_deref(), Some("bedrock-sonnet-x"), "endpoint map wins");
        assert_eq!(c.resolve_model(bedrock, "fast").as_deref(), Some("haiku-x"), "falls back to [models.claude]");
        assert_eq!(c.resolve_model(bedrock, "frontier"), None, "template placeholders are unset");
        assert!((c.catalog_entry("sonnet-x").unwrap().price().cache_write - 3.75).abs() < 1e-9);
    }

    fn with_routing(extra: &str) -> Result<Config, Vec<String>> {
        Config::parse(&format!("{}\n{}", SAMPLE, extra))
    }

    fn slots(c: &Config) -> Vec<String> {
        c.pool_entries().iter().map(|k| format!("{}/{}", k.endpoint_id, k.model_id)).collect()
    }

    #[test]
    fn only_a_harness_without_an_approval_bridge_is_read_only_and_context_is_optional() {
        let text = format!(
            "{}\n[[endpoints]]\nid = \"c\"\nfamily = \"claude\"\npath = \"harness\"\nharness = \"claude\"\ncredential = \"harness-login\"\n[[endpoints]]\nid = \"a\"\nfamily = \"gemini\"\npath = \"harness\"\nharness = \"agy\"\ncredential = \"harness-login\"\ncost_model = \"subscription\"\n[models.catalog.\"big\"]\nmax_output_tokens = 1\ncontext_tokens = 1000000\n",
            SAMPLE
        );
        let c = Config::parse(&text).unwrap();
        let can = |id: &str| c.endpoint(id).unwrap().can_mutate();
        assert_eq!((can("direct"), can("bedrock-us"), can("corp-gateway"), can("c"), can("a")), (true, true, true, true, false));
        assert!(c.endpoint("a").unwrap().is_metered_by_subscription() && c.endpoint("c").unwrap().is_metered_by_subscription() && !c.endpoint("direct").unwrap().is_metered_by_subscription());
        assert_eq!((c.catalog_entry("big").unwrap().context_tokens, c.catalog_entry("sonnet-x").unwrap().context_tokens), (1_000_000, 0), "unset means unknown");
    }

    /// `specs/137` AC-15: `native_sandbox` defaults to `unattended`, takes the three named values, and refuses any other.
    #[test]
    fn native_sandbox_defaults_to_unattended_and_takes_only_its_three_values() {
        assert_eq!(HarnessProfile::default().native_sandbox, NativeSandbox::Unattended);
        for (v, want) in [("unattended", NativeSandbox::Unattended), ("always", NativeSandbox::Always), ("never", NativeSandbox::Never)] {
            let c = Config::parse(&format!("{}\n[harness.claude]\nnative_sandbox = \"{v}\"\n", SAMPLE)).unwrap();
            assert_eq!((c.harness["claude"].native_sandbox, c.harness["claude"].native_sandbox.as_str()), (want, v));
        }
        assert!(Config::parse(&format!("{}\n[harness.agy]\nnative_sandbox = \"sometimes\"\n", SAMPLE)).is_err());
        // Attended is the interactive seat: only `always` sandboxes it; `never` sandboxes nothing.
        let table: Vec<(bool, bool)> = [NativeSandbox::Unattended, NativeSandbox::Always, NativeSandbox::Never].iter().map(|n| (n.wanted(true), n.wanted(false))).collect();
        assert_eq!(table, [(false, true), (true, true), (false, false)]);
    }

    #[test]
    fn harness_profiles_default_to_full_capability_and_a_partial_block_keeps_the_other_defaults() {
        assert_eq!(Config::parse(SAMPLE).unwrap().harness.len(), 0, "no block is the normal case: the defaults apply in the engine, nothing to ratify");
        let d = HarnessProfile::default();
        assert_eq!((d.bridge, d.approvals, d.claudeai_connectors, d.native_tools.as_slice(), d.connector_reads.len()), (true, ApprovalSource::Delegate, true, &["WebSearch".to_string(), "WebFetch".to_string()][..], 0), "the operator's 2026-10-25 decision: full capability out of the box");
        // A block that names one thing changes only that thing.
        // `[harness]` has scalar settings of its own, which must not be mistaken for a profile.
        let mixed = Config::parse(&format!("{}\n[harness]\nsubscription_budget_tokens = 1000\n[harness.claude]\nbridge = false\n", SAMPLE)).unwrap();
        assert_eq!(mixed.harness.keys().collect::<Vec<_>>(), ["claude"]);
        let narrow = Config::parse(&format!("{}\n[harness.claude]\napprovals = \"delphi\"\n", SAMPLE)).unwrap();
        assert_eq!(narrow.harness["claude"], HarnessProfile { approvals: ApprovalSource::Delphi, ..Default::default() });
        let off = Config::parse(&format!("{}\n[harness.claude]\nbridge = false\nclaudeai_connectors = false\nnative_tools = []\n", SAMPLE)).unwrap();
        assert_eq!((off.harness["claude"].bridge, off.harness["claude"].claudeai_connectors, off.harness["claude"].native_tools.len(), off.harness["claude"].approvals), (false, false, 0, ApprovalSource::Delegate));
        let ok = format!("{}\n[harness.claude]\nconnector_reads = [\"mcp__claude_ai_Slack__slack_search\"]\nenv_allow = [\"AWS_PROFILE\", \"CLAUDE_CODE_USE_BEDROCK\"]\nprofile = \"default\"\n[harness.agy]\nenv_allow = [\"HTTPS_PROXY\"]\n", SAMPLE);
        let c = Config::parse(&ok).unwrap();
        let h = &c.harness["claude"];
        assert_eq!((h.connector_reads.len(), h.env_allow.len()), (1, 2));
        assert_eq!(c.harness["agy"], HarnessProfile { env_allow: vec!["HTTPS_PROXY".into()], ..Default::default() });
        assert_eq!(Config::parse(&format!("{}\n[harness.copilot]\nquota_source = \"gh\"\n", SAMPLE)).unwrap().harness["copilot"].quota_source.as_deref(), Some("gh"));
        // specs/131 S2: a per-carrier prompt budget; one carrier's key leaves the others on the default.
        let b = Config::parse(&format!("{}\n[harness.codex]\nmax_prompt_bytes = 90000\n", SAMPLE)).unwrap();
        assert_eq!((b.harness["codex"].max_prompt_bytes, b.harness.get("agy").and_then(|h| h.max_prompt_bytes)), (Some(90_000), None));
        for (bad, needle) in [
            ("[harness.claude]\nenv_allow = [\"aws_profile\"]\n", "environment variable name"),
            ("[harness.claude]\nenv_allow = [\"TOKEN=abc\"]\n", "give names, never values"),
            ("[harness.claude]\nnative_tools = [\"Web Search\"]\n", "must be a tool name"),
            ("[harness.claude]\nconnector_reads = [\"slack_search\"]\n", "exact tool name"),
            ("[harness.claude]\nsurprise = 1\n", "unknown field"),
            ("[harness.gemini]\n", "only `claude`, `agy`, `codex` and `copilot`"),
            ("[harness.codex]\nquota_source = \"gh\"\n", "only the copilot block takes"),
            ("[harness.copilot]\nquota_source = \"yes\"\n", "only the copilot block takes"),
            ("[harness.claude]\nquota_source = \"gh\"\n", "the claude block \"oauth\""),
        ] {
            let errs = Config::parse(&format!("{}\n{}", SAMPLE, bad)).unwrap_err().join("; ");
            assert!(errs.contains(needle), "{} -> {}", bad, errs);
        }
    }

    /// specs/132 O1, AC-1: the harness endpoint's error names every harness, `copilot` among them.
    #[test]
    fn a_harness_endpoint_without_a_harness_is_told_every_harness_name() {
        let bad = "[[endpoints]]\nid = \"h\"\nfamily = \"claude\"\npath = \"harness\"\ncredential = \"harness-login\"\n";
        let errs = Config::parse(&format!("{}\n{}", bad, SAMPLE)).unwrap_err().join("; ");
        assert!(errs.contains("harness endpoints need") && errs.contains("\"codex\"|\"copilot\""), "{}", errs);
    }

    /// specs/132 OD-5 and the Council's P1: family names come from the family table, so `kimi` and `mai` are accepted with no code
    /// change, and an unknown name is still refused.
    #[test]
    fn family_names_come_from_the_family_table() {
        let fams = known_families();
        for f in ["claude", "gemini", "openai", "kimi", "mai", "local"] {
            assert!(fams.iter().any(|x| x == f), "{f}: {fams:?}");
        }
        assert_eq!(family_of_model("kimi-k3").as_deref(), Some("kimi"));
        assert_eq!(family_of_model("gpt-6.2-sol").as_deref(), Some("openai"));
        assert_eq!(family_of_model("gemini-3.8-flash").as_deref(), Some("gemini"));
        assert_eq!(family_of_model("qwen3:8b"), None);
        let ep = "[[endpoints]]\nid = \"copilot-kimi\"\nfamily = \"kimi\"\npath = \"harness\"\nharness = \"copilot\"\ncredential = \"harness-login\"\nmodels = { fast = \"kimi-k3\", workhorse = \"kimi-k3\", frontier = \"kimi-k3\" }\n";
        let ok = format!("{}\n{}", ep, SAMPLE).replace("allowed_endpoints = [\"corp-gateway\", \"bedrock-us\"]", "allowed_endpoints = [\"corp-gateway\", \"bedrock-us\", \"copilot-kimi\"]\nrole_family = { red-team = \"kimi\" }");
        Config::parse(&ok).unwrap();
        let bad = ok.replace("red-team = \"kimi\"", "red-team = \"moonshot\"");
        let errs = Config::parse(&bad).unwrap_err().join("; ");
        assert!(errs.contains("unknown family `moonshot`") && errs.contains("`kimi`"), "{errs}");
    }

    /// specs/132 AC-6: a Copilot endpoint with `family = "gemini"` and a `claude-*` model fails the config check, naming both.
    #[test]
    fn a_mixed_vendor_copilot_endpoint_is_refused() {
        let ep = "[[endpoints]]\nid = \"copilot-gemini\"\nfamily = \"gemini\"\npath = \"harness\"\nharness = \"copilot\"\ncredential = \"harness-login\"\nmodels = { fast = \"gemini-4-argon\", workhorse = \"gemini-4-argon\", frontier = \"claude-opus-5.5\" }\n";
        let errs = Config::parse(&format!("{}\n{}", ep, SAMPLE)).unwrap_err().join("; ");
        assert!(errs.contains("`claude-opus-5.5` is family `claude`, but the endpoint's family is `gemini`"), "{errs}");
        // The same models on an agy endpoint are not judged by this rule (agy names its own models).
        assert!(Config::parse(&format!("{}\n{}", ep.replace("copilot\"\ncredential", "agy\"\ncredential"), SAMPLE)).is_ok());
    }

    /// The operator's staged `agy-oss` endpoint (GPT-OSS through agy): an agy endpoint whose family is `openai` is accepted, and
    /// a role can be mapped to it.
    #[test]
    fn an_agy_endpoint_serving_an_openai_model_is_accepted() {
        let ep = "[[endpoints]]\nid = \"agy-oss\"\nfamily = \"openai\"\npath = \"harness\"\nharness = \"agy\"\ncredential = \"harness-login\"\nmodels = { fast = \"gpt-oss-120b-medium\", workhorse = \"gpt-oss-120b-medium\", frontier = \"gpt-oss-120b-medium\" }\n";
        let text = format!("{}\n{}", ep, SAMPLE).replace("allowed_endpoints = [\"corp-gateway\", \"bedrock-us\"]", "allowed_endpoints = [\"corp-gateway\", \"bedrock-us\", \"agy-oss\"]\nrole_family = { red-team = \"openai\" }");
        let c = Config::parse(&text).unwrap();
        assert_eq!(c.endpoints.iter().find(|e| e.id == "agy-oss").map(|e| e.family.as_str()), Some("openai"));
    }

    #[test]
    fn without_a_pool_every_configured_tier_is_used_family_by_family_highest_tier_first() {
        let c = Config::parse(SAMPLE).unwrap();
        assert_eq!(c.routing, Routing::default());
        assert_eq!(slots(&c), vec!["corp-gateway/sonnet-x", "bedrock-us/bedrock-sonnet-x", "corp-gateway/haiku-x", "bedrock-us/haiku-x"]);
        assert_eq!(c.routing.tuning, PoolTuning { throttle_attempts: 3, throttle_window_secs: 600, reprobe_first_secs: 900, reprobe_max_secs: 14_400 });
    }

    #[test]
    fn grades_are_per_role_or_kind_and_bounded() {
        let c = with_routing("[grades]\narchitect = 1\n[grades.builder]\ndefault = -1\ndocs = -2").unwrap();
        assert_eq!((c.grades.of("architect", None), c.grades.of("builder", None), c.grades.of("builder", Some("docs")), c.grades.of("builder", Some("code")), c.grades.of("writer", None)), (1, -1, -2, -1, 0));
        assert!(with_routing("[grades]\narchitect = 3").is_err());
        assert!(with_routing("[grades]\narchitect = \"high\"").is_err());
    }

    #[test]
    fn the_emergency_model_is_off_unless_both_keys_name_a_local_endpoint() {
        assert_eq!(with_routing("").unwrap().routing.emergency, None);
        let ep = "[[endpoints]]\nid = \"here\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:K\"\ncost_model = \"local\"\nbase_url = \"http://localhost:11434\"\n";
        let ok = with_routing(&format!("{ep}[routing]\nemergency_endpoint = \"here\"\nemergency_model = \"tiny\"")).unwrap();
        assert_eq!(ok.routing.emergency, Some(("here".into(), "tiny".into())));
        for bad in ["[routing]\nemergency_endpoint = \"here\"", "[routing]\nemergency_model = \"tiny\"", "[routing]\nemergency_endpoint = \"nope\"\nemergency_model = \"tiny\""] {
            assert!(with_routing(&format!("{ep}{bad}")).is_err(), "{bad}");
        }
    }

    #[test]
    fn the_agent_registry_is_flat_unless_asked_for() {
        assert_eq!(with_routing("").unwrap().routing.single_call_harness, SingleCallHarness::Auto, "specs/143 §2.4 item 2: the shipped default");
        for (word, mode) in [("auto", SingleCallHarness::Auto), ("on", SingleCallHarness::On), ("off", SingleCallHarness::Off)] {
            assert_eq!(with_routing(&format!("[routing]\nsingle_call_harness = \"{word}\"")).unwrap().routing.single_call_harness, mode);
            assert_eq!(mode.as_str(), word);
        }
        assert_eq!(with_routing("").unwrap().routing.single_call_harness_timeout_secs, 180);
        assert_eq!(with_routing("[routing]\nsingle_call_harness_timeout_secs = 30").unwrap().routing.single_call_harness_timeout_secs, 30);
        assert!(with_routing("[routing]\nsingle_call_harness_timeout_secs = 0").is_err());
        assert_eq!(with_routing("").unwrap().bridge.claude_credential, None);
        assert_eq!(with_routing("").unwrap().routing.single_call_harness_parallel, 2);
        assert_eq!(with_routing("[routing]\nsingle_call_harness_parallel = 1").unwrap().routing.single_call_harness_parallel, 1);
        assert!(with_routing("[routing]\nsingle_call_harness_parallel = 0").is_err());
        assert_eq!(with_routing("").unwrap().bridge.limits, BridgeLimits::default());
        let set = with_routing("[bridge.limits]\nwindow_hours = 4\nwindow_calls = 10\nwindow_tokens = 1000\ndaily_calls = 20\ndaily_tokens = 2000\nceiling_factor = 2\nidle_share = 0.25").unwrap().bridge.limits;
        assert_eq!(set, BridgeLimits { window_hours: 4, window_calls: 10, window_tokens: 1000, daily_calls: 20, daily_tokens: 2000, ceiling_factor: 2, idle_share: 0.25 });
        for bad in ["window_calls = 0", "idle_share = 1.5", "weekly = 3"] {
            assert!(with_routing(&format!("[bridge.limits]\n{bad}")).is_err(), "{bad}");
        }
        assert_eq!(with_routing("[bridge.claude]\ncredential = \"keychain:bridge-claude\"").unwrap().bridge.claude_credential.as_deref(), Some("keychain:bridge-claude"));
        let copilot = with_routing("[bridge.copilot]\ncredential = \"keychain:bridge-copilot\"\nprobed = \"0123456789abcdef\"").unwrap().bridge;
        assert_eq!((copilot.credential_for("copilot"), copilot.copilot_probed.as_deref(), copilot.credential_for("codex")), (Some("keychain:bridge-copilot"), Some("0123456789abcdef"), None));
        assert!(with_routing("[bridge.copilot]\nprobed = \"yes\"").is_err(), "a probe is a fingerprint, not a word");
        assert!(with_routing("[bridge.copilot]\ncredential = \"github_pat_pasted\"").unwrap_err().join("; ").contains("[bridge.copilot] credential"));
        let pasted = with_routing("[bridge.claude]\ncredential = \"sk-ant-oat01-pasted-secret\"").unwrap_err().join("; ");
        assert!(pasted.contains("[bridge.claude] credential") && !pasted.contains("pasted-secret"), "a pasted token is refused and not shown: {pasted}");
        assert!(with_routing("[routing]\nsingle_call_harness = \"maybe\"").is_err_and(|e| e.join("; ").contains("must be \"auto\", \"on\" or \"off\"")));
        assert_eq!(with_routing("").unwrap().routing.registry, RegistryMode::Flat);
        assert_eq!(with_routing("[routing]\nregistry = \"auto\"").unwrap().routing.registry, RegistryMode::Auto);
        assert!(with_routing("[routing]\nregistry = \"on\"").is_err());
        // `specs/041` §14: cards and examples are booleans.
        assert!(with_routing("[routing]\ncards = true\nexamples = false").is_ok());
        assert!(with_routing("[routing]\ncards = \"yes\"").is_err());
        assert!(with_routing("[routing]\nexamples = 1").is_err());
    }

    #[test]
    fn assignment_defaults_to_static_and_its_keys_are_checked() {
        let c = with_routing("").unwrap();
        assert_eq!((c.routing.assignment, c.routing.evidence_enough), (Assignment::Static, 8));
        let c = with_routing("[routing]\nassignment = \"discovered\"\nevidence_enough = 3\n[routing.reserve]\nvalidator = 0.2").unwrap();
        assert_eq!((c.routing.assignment, c.routing.evidence_enough, c.routing.reserve["validator"]), (Assignment::Discovered, 3, 0.2));
        for bad in ["[routing]\nassignment = \"auto\"", "[routing]\nevidence_enough = 0", "[routing.reserve]\nvalidator = 1.5", "[routing.reserve]\nvalidator = 0.6\nbuilder = 0.6"] {
            assert!(with_routing(bad).is_err(), "{bad}");
        }
    }

    /// specs/056 §10.5 tests 5, 7 and 8 (the config half): absent is `standard`; one value or a table with a `default`; bad values fail
    /// with a sentence.
    #[test]
    fn max_cost_class_is_standard_when_absent_per_role_with_a_default_and_checked() {
        let cap = |extra: &str| with_routing(extra).map(|c| c.routing.max_cost_class);
        let absent = cap("").unwrap();
        assert_eq!((absent.of("architect"), absent.of("builder")), (CostClass::Standard, CostClass::Standard));
        assert_eq!(cap("[routing]\nmax_cost_class = \"low\"").unwrap().of("architect"), CostClass::Low);
        let per_role = cap("[routing]\nmax_cost_class = { default = \"standard\", architect = \"premium\" }").unwrap();
        assert_eq!((per_role.of("architect"), per_role.of("builder"), per_role.of("some-one-off")), (CostClass::Premium, CostClass::Standard, CostClass::Standard));
        for (bad, says) in [("\"cheap\"", "must be \"low\", \"standard\" or \"premium\""), ("3", "or a table of them"), ("{ architect = \"premium\" }", "needs a `default`"), ("{ default = \"low\", wizard = \"premium\" }", "`wizard`, which is not a role"), ("{ default = \"low\", architect = 2 }", "max_cost_class.architect must be")] {
            let errs = cap(&format!("[routing]\nmax_cost_class = {bad}")).unwrap_err().join("; ");
            assert!(errs.contains(says), "{bad}: {errs}");
        }
        assert!(CostClass::Low < CostClass::Standard && CostClass::Standard < CostClass::Premium);
    }

    #[test]
    fn a_pool_order_expands_each_model_to_the_allowed_endpoints_that_serve_it_in_policy_order() {
        let c = with_routing("[routing.pool]\norder = [\"haiku-x\", \"sonnet-x\"]\nthrottle_attempts = 5\n[routing.targets]\nbuilder = \"sonnet-x\"").unwrap();
        // `direct` serves both models but is outside allowed_endpoints; bedrock-us names a different workhorse model.
        assert_eq!(slots(&c), vec!["corp-gateway/haiku-x", "bedrock-us/haiku-x", "corp-gateway/sonnet-x"]);
        let first = &c.pool_entries()[0];
        assert_eq!((first.tier.as_str(), first.family.as_str()), ("fast", "claude"));
        assert_eq!((c.routing.tuning.throttle_attempts, c.routing.tuning.throttle_window_secs), (5, 600), "unset keys keep their defaults");
        assert_eq!(c.routing.targets.get("builder").map(String::as_str), Some("sonnet-x"));
    }

    #[test]
    fn a_bad_pool_or_target_is_reported_in_full() {
        let errs = with_routing("[routing.pool]\norder = [\"sonnet-x\", \"sonnet-x\", \"nope-x\"]\nreprobe_first_secs = 100\nreprobe_max_secs = 10\n[routing.targets]\nbuilder = \"haiku-x\"\nred-team = \"ghost-x\"").unwrap_err().join("\n");
        for want in ["lists `sonnet-x` twice", "`nope-x` is not served by any allowed endpoint", "reprobe_max_secs at least reprobe_first_secs", "builder = `haiku-x` is not in [routing.pool] order", "red-team = `ghost-x` is not served"] {
            assert!(errs.contains(want), "missing `{}` in:\n{}", want, errs);
        }
        assert!(with_routing("[routing.pool]\norder = \"sonnet-x\"").is_err(), "order must be a list");
    }

    #[test]
    fn template_placeholders_and_unrelated_routing_keys_are_ignored() {
        let c = with_routing("[routing]\nenable_dynamic_scaling = true\nmax_parallel_agents = 4\n[routing.pool]\norder = [\"<claude frontier model id>\"]\n[routing.targets]\nred-team = \"<model id>\"").unwrap();
        assert_eq!((c.routing.pool.clone(), c.routing.targets.clone()), (None, BTreeMap::new()));
        assert_eq!(slots(&c).len(), 4, "an untouched template behaves as no pool");
    }

    #[test]
    fn the_pin_applies_to_ordering_and_failover() {
        let c = Config::parse(SAMPLE).unwrap();
        assert!(!c.is_allowed("direct"));
        let ids: Vec<&str> = c.endpoints_for("claude").iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, vec!["corp-gateway", "bedrock-us"], "policy order, and `direct` is outside the pin");
    }

    /// `endpoints_for` checks the family itself (P2-2 of the #1351 review): an `order` entry naming another family's endpoint, which
    /// `validate` would refuse, still never joins the family's list.
    #[test]
    fn an_order_entry_of_another_family_never_joins_its_list() {
        let mut c = Config::parse(SAMPLE).unwrap();
        c.access.order.insert("gemini".into(), vec!["corp-gateway".into()]);
        assert!(c.endpoints_for("gemini").is_empty(), "a claude endpoint is not a gemini one");
        assert!(c.endpoints_for("claude").iter().any(|e| e.id == "corp-gateway"));
    }

    #[test]
    fn unpinned_config_allows_everything_in_declaration_order() {
        let text = SAMPLE.split("[access]").next().unwrap();
        let c = Config::parse(text).unwrap();
        let ids: Vec<&str> = c.endpoints_for("claude").iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, vec!["direct", "bedrock-us", "corp-gateway"]);
    }

    #[test]
    fn validation_reports_every_problem() {
        let bad = r#"
[[endpoints]]
id = "a"
family = "claude"
path = "cloud"
platform = "vertex"
credential = "gcloud-adc"
[[endpoints]]
id = "a"
family = "claude"
path = "gateway-native"
base_url = "http://evil.example.com"
credential = "whatever:x"
[[endpoints]]
id = "h"
family = "claude"
path = "harness"
credential = "harness-login"
[access]
allowed_endpoints = ["a", "ghost"]
order = { gemini = ["a"] }
"#;
        let errs = Config::parse(bad).unwrap_err().join("\n");
        for needle in ["defined twice", "need a region", "need a project", "must be https", "unknown credential source", "harness endpoints need", "unknown endpoint `ghost`", "belongs to family `claude`"] {
            assert!(errs.contains(needle), "missing `{}` in:\n{}", needle, errs);
        }
    }

    #[test]
    fn role_family_must_name_a_known_family_with_an_allowed_endpoint() {
        let base = "[[endpoints]]\nid = \"d\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:K\"\n";
        let gem = "[[endpoints]]\nid = \"g\"\nfamily = \"gemini\"\npath = \"api\"\ncredential = \"env:K\"\n";
        let ok = Config::parse(&format!("{}{}[access]\nrole_family = {{ architect = \"gemini\" }}\n", base, gem)).unwrap();
        assert_eq!((ok.family_for_role("architect"), ok.family_for_role("builder")), ("gemini", "claude"));
        let errs = Config::parse(&format!("{}[access]\nrole_family = {{ architect = \"gemini\", scribe = \"gpt\" }}\n", base)).unwrap_err().join("\n");
        assert!(errs.contains("no allowed endpoint serves that family") && errs.contains("unknown family `gpt`"), "{}", errs);
        let pinned = Config::parse(&format!("{}{}[access]\nallowed_endpoints = [\"d\"]\nrole_family = {{ architect = \"gemini\" }}\n", base, gem)).unwrap_err().join("\n");
        assert!(pinned.contains("no allowed endpoint serves that family"), "the pin counts: {}", pinned);
    }

    #[test]
    fn loopback_http_is_allowed_for_local_gateways_and_tests() {
        let t = "[[endpoints]]\nid=\"l\"\nfamily=\"claude\"\npath=\"gateway-native\"\nbase_url=\"http://127.0.0.1:9999\"\ncredential=\"env:K\"\n";
        assert!(Config::parse(t).is_ok());
    }

    #[test]
    fn credential_none_is_only_for_a_loopback_compat_endpoint() {
        let ep = |path: &str, url: &str| format!("[[endpoints]]\nid=\"o\"\nfamily=\"local\"\npath=\"{}\"\nbase_url=\"{}\"\ncredential=\"none\"\n", path, url);
        assert!(Config::parse(&ep("gateway-compat", "http://localhost:11434")).is_ok());
        assert!(Config::parse(&ep("gateway-compat", "http://[::1]:11434")).is_ok());
        for bad in [ep("gateway-compat", "https://gw.example.internal"), ep("gateway-native", "http://127.0.0.1:1"), ep("api", "http://127.0.0.1:1")] {
            let errs = Config::parse(&bad).unwrap_err().join("\n");
            assert!(errs.contains("only for a local server"), "{}", errs);
        }
    }

    #[test]
    fn a_local_family_is_declared_last_so_it_is_the_last_resort() {
        let cfg = "[[endpoints]]\nid=\"c\"\nfamily=\"claude\"\npath=\"harness\"\nharness=\"claude\"\ncredential=\"harness-login\"\ncost_model=\"subscription\"\n[endpoints.models]\nworkhorse=\"sonnet\"\n[[endpoints]]\nid=\"ollama\"\nfamily=\"local\"\npath=\"gateway-compat\"\nbase_url=\"http://localhost:11434\"\ncredential=\"none\"\n[endpoints.models]\nworkhorse=\"qwen3:8b\"\n[access]\nrole_family = { scribe = \"local\" }\n";
        let c = Config::parse(cfg).unwrap();
        let ids: Vec<_> = c.pool_entries().iter().map(|k| k.endpoint_id.clone()).collect();
        assert_eq!(ids, ["c", "ollama"]);
        assert_eq!(c.family_for_role("scribe"), "local");
    }

    #[test]
    fn thinking_budget_clamping() {
        let c = Config::parse(SAMPLE).unwrap();
        assert_eq!(c.clamp_thinking("sonnet-x", 0), None, "0 omits thinking entirely");
        assert_eq!(c.clamp_thinking("sonnet-x", 500), Some(1024), "below the minimum is raised");
        assert_eq!(c.clamp_thinking("sonnet-x", 8192), Some(8192));
        assert_eq!(c.clamp_thinking("sonnet-x", 90_000), Some(32_000), "capped at the model maximum");
        assert_eq!(c.clamp_thinking("unknown-model", 100), Some(1024), "provider minimum when the catalog is silent");
    }

    #[test]
    fn doctor_flags_unpriced_and_uncataloged_models() {
        let c = Config::parse(SAMPLE).unwrap();
        let p = c.problems().join("\n");
        assert!(p.contains("bedrock-sonnet-x") && p.contains("no [models.catalog] entry"), "{}", p);
        let priced = SAMPLE.replace("input_usd_per_mtok = 1.0", "input_usd_per_mtok = 0.0");
        assert!(Config::parse(&priced).unwrap().problems().join("\n").contains("no prices"));
    }

    const GOOD_CONNECTOR: &str = r#"
[auth.google]
flow = "loopback_pkce"
issuer = "https://accounts.google.com"
client_id = "cid"
[connectors.docs]
url = "https://mcp.example.com/mcp"
hosts = ["mcp.example.com", "openidconnect.googleapis.com"]
login = "google"
account = "me@example.com"
identity = "google"
roles = ["orchestrator"]
tools = { search = "read", note = "draft", send = "write" }
"#;

    #[test]
    fn a_connector_catalog_parses_with_defaults_and_classes() {
        let c = Config::parse(GOOD_CONNECTOR).unwrap();
        let d = &c.connectors["docs"];
        assert_eq!((d.max_arg_chars, d.calls_per_minute, d.max_result_chars, d.transport.as_str()), (128, 30, 20_000, "http"));
        assert_eq!(d.tools["send"], ToolClass::Write);
        assert_eq!(d.tools["note"], ToolClass::Draft);
        assert_eq!(d.host().as_deref(), Some("mcp.example.com"));
    }

    #[test]
    fn a_connector_catalog_is_validated_strictly() {
        let bad = |edit: &dyn Fn(&str) -> String| Config::parse(&edit(GOOD_CONNECTOR)).unwrap_err().join("\n");
        assert!(bad(&|t| t.replace("https://mcp.example.com/mcp", "http://mcp.example.com/mcp")).contains("must be https"));
        assert!(bad(&|t| t.replace("\"mcp.example.com\", ", "\"other.example.com\", ")).contains("hosts must include the url's own host"));
        assert!(bad(&|t| t.replace(", \"openidconnect.googleapis.com\"", "")).contains("openidconnect.googleapis.com"));
        assert!(bad(&|t| t.replace("hosts = [\"mcp.example.com\", ", "hosts = [\"*.example.com\", \"mcp.example.com\", ")).contains("no wildcards"));
        assert!(bad(&|t| t.replace("roles = [\"orchestrator\"]", "roles = []")).contains("roles is empty"));
        assert!(bad(&|t| t.replace("tools = { search = \"read\", note = \"draft\", send = \"write\" }", "tools = {}")).contains("tools is empty"));
        assert!(bad(&|t| t.replace("search = \"read\"", "\"bad name\" = \"read\"")).contains("tool name"));
        assert!(bad(&|t| t.replace("search = \"read\"", "search = \"admin\"")).contains("[connectors.*]"), "an unknown class is a parse error");
        assert!(bad(&|t| t.replace("login = \"google\"", "login = \"nowhere\"")).contains("no [auth.nowhere] block"));
        assert!(bad(&|t| t.replace("account = \"me@example.com\"\n", "")).contains("needs `account`"), "a login without a pinned account is refused");
        assert!(bad(&|t| t.replace("[connectors.docs]", "[connectors.Docs_X]")).contains("lowercase"));
        assert!(bad(&|t| t.replace("[connectors.docs]", "[connectors.docs]\nfirst_use = \"sometimes\"")).contains("first_use"));
        assert!(bad(&|t| t.replace("[connectors.docs]", "[connectors.docs]\nmax_arg_chars = 100000")).contains("max_arg_chars"));
    }

    #[test]
    fn library_acquisition_is_off_by_default_and_its_keys_are_checked() {
        let off = Config::parse(SAMPLE).unwrap().library.acquire;
        assert!(!off.enabled && off.token_share_percent == 5 && off.interests.is_empty());
        let on = Config::parse(&format!("{}\n[library.acquire]\nenabled = true\ninterests = [\"siege engines\"]\nbatch_size = 4\n", SAMPLE)).unwrap().library.acquire;
        assert!(on.enabled && on.batch_size == 4 && on.interests == ["siege engines"]);
        for (bad, why) in [("batch_size = 0", "batch_size"), ("token_share_percent = 11", "token_share_percent"), ("interests = [\"\"]", "interests"), ("byte_budget_mib = 0", "byte_budget_mib"), ("licence = \"cc0\"", "licence")] {
            let errs = Config::parse(&format!("{}\n[library.acquire]\n{}\n", SAMPLE, bad)).unwrap_err().join("\n");
            assert!(errs.contains(why), "{}: {}", bad, errs);
        }
    }

    /// `specs/119` §3 item 1 and `specs/142` §2.5 item 1: `local_text` by default; `pointer`, `excerpts` and `private_text` only when set;
    /// any other word is a problem the doctor
    /// names. `private_to_models` parses beside it (it was refused as an unknown field of `[library]` before).
    #[test]
    fn unknown_licence_defaults_to_local_text_and_its_neighbours_parse() {
        let def = Config::parse(SAMPLE).unwrap().library;
        assert_eq!((def.unknown_licence, def.private_text_max_mib, def.private_to_models.as_str()), (UnknownLicence::LocalText, 500, "all"));
        assert_eq!(PrivateToModels::read(""), PrivateToModels::All, "a fresh install with no [library] table behaves as `all` (AC-18)");
        assert_eq!(PrivateToModels::read("[library]\nprivate_to_models = \"deny\"\n"), PrivateToModels::Deny);
        assert_eq!(PrivateToModels::read("[library]\nprivate_to_models = \"allow\"\n"), PrivateToModels::Allow);
        assert_eq!(PrivateToModels::read("[library]\nprivate_to_models = \"all\"\n"), PrivateToModels::All);
        assert_eq!(PrivateToModels::read("[library]\nprivate_to_models = \"maybe\"\n"), PrivateToModels::Deny, "a typo never widens");
        // `read_checked`: `all` only when the key is validly absent; a broken file, a non-table `[library]` or a bad value is an error
        assert_eq!(PrivateToModels::read_checked("[library]\nlicence = \"x\"\n"), Ok(PrivateToModels::All));
        for bad in ["[library\nprivate_to_models = \"deny\"\n", "library = \"deny\"\n", "[library]\nprivate_to_models = 3\n", "[library]\nprivate_to_models = \"maybe\"\n"] {
            assert!(PrivateToModels::read_checked(bad).is_err(), "{bad}");
            assert_eq!(PrivateToModels::read(bad), PrivateToModels::Deny, "{bad}: an actor reads what it cannot verify as deny");
        }
        assert_eq!(Config::parse(&format!("{}\n[library]\nprivate_to_models = \"all\"\n", SAMPLE)).unwrap().library.private_to_models, "all");
        for (word, want) in [("pointer", UnknownLicence::Pointer), ("excerpts", UnknownLicence::Excerpts), ("private_text", UnknownLicence::PrivateText), ("local_text", UnknownLicence::LocalText)] {
            let c = Config::parse(&format!("{}\n[library]\nunknown_licence = \"{}\"\nprivate_to_models = \"allow\"\nprivate_text_max_mib = 20\n", SAMPLE, word)).unwrap().library;
            assert_eq!((c.unknown_licence, c.private_text_max_mib, c.private_to_models.as_str()), (want, 20, "allow"));
            assert_eq!(UnknownLicence::read(&format!("[library]\nunknown_licence = \"{}\"\n", word)), want);
        }
        for (bad, why) in [("unknown_licence = \"full\"", "unknown_licence"), ("private_text_max_mib = 0", "private_text_max_mib"), ("private_to_models = \"maybe\"", "private_to_models")] {
            let errs = Config::parse(&format!("{}\n[library]\n{}\n", SAMPLE, bad)).unwrap_err().join("\n");
            assert!(errs.contains(why), "{}: {}", bad, errs);
        }
        assert_eq!(UnknownLicence::read("[library]\nunknown_licence = \"full\"\n"), UnknownLicence::LocalText, "a wrong word keeps the default");
    }

    /// `specs/142` §2.4 item 1 and AC-12: the cache cap is 1 GiB by default and at least 16 MiB; with no new key set and
    /// `private_text_max_mib = 20` the cap is 20 MiB; the new key wins when both are set.
    #[test]
    fn the_text_cache_cap_defaults_to_a_gibibyte_and_reads_the_old_key_when_the_new_one_is_absent() {
        let lib = |body: &str| Config::parse(&format!("{}\n[library]\n{}\n", SAMPLE, body)).map(|c| c.library);
        assert_eq!(Config::parse(SAMPLE).unwrap().library.text_cache_max_mib, 1024);
        assert_eq!(lib("unknown_licence = \"pointer\"").unwrap().text_cache_max_mib, 1024);
        assert_eq!(lib("private_text_max_mib = 20").unwrap().text_cache_max_mib, 20);
        assert_eq!(lib("text_cache_max_mib = 64").unwrap().text_cache_max_mib, 64);
        assert_eq!(lib("private_text_max_mib = 20\ntext_cache_max_mib = 64").unwrap().text_cache_max_mib, 64);
        assert_eq!(lib("text_cache_max_mib = 16").unwrap().text_cache_max_mib, 16);
        let err = lib("text_cache_max_mib = 15").unwrap_err();
        assert!(format!("{err:?}").contains("text_cache_max_mib is at least 16"), "{err:?}");
        assert_eq!(UnknownLicence::read("not toml ["), UnknownLicence::LocalText);
    }

    #[test]
    fn agents_config_supports_interactive_forbidden_and_fleet() {
        let def = Config::parse(SAMPLE).unwrap().agents;
        assert_eq!(def.fleet, "all");
        assert!(def.forbidden.is_empty());
        assert_eq!(def.active_interactive(), vec!["orchestrator", "architect", "builder", "red-team", "strategist"]);
        assert!(def.is_interactive("orchestrator"));
        assert!(!def.is_forbidden("scout"));

        let custom = Config::parse(&format!("{}\n[agents]\ninteractive = [\"orchestrator\"]\nforbidden = [\"scout\"]\nfleet = \"all\"\n", SAMPLE)).unwrap().agents;
        assert_eq!(custom.interactive, vec!["orchestrator"]);
        assert_eq!(custom.forbidden, vec!["scout"]);
        assert_eq!(custom.active_interactive(), vec!["orchestrator"]);
        assert!(custom.is_interactive("orchestrator"));
        assert!(!custom.is_interactive("builder"));
        assert!(custom.is_forbidden("scout"));
        assert!(!custom.is_interactive("scout"));
    }

    /// `specs/121` §3 item 1: the table is empty by default; rows, domains and list addresses parse; a wrong trait, kind or key is
    /// a problem; and a broken table read from the file directly configures nothing.
    #[test]
    fn the_handling_table_is_empty_by_default_and_its_rows_are_checked() {
        let def = Config::parse(SAMPLE).unwrap().handling;
        assert_eq!(def, HandlingConfig::default());
        assert!(def.path.is_empty() && def.company_wide_recipients == 10);
        let text = "[handling]\norg_domains = [\"example.com\"]\nlist_addresses = [\"all@example.com\"]\ncompany_wide_recipients = 25\n[[handling.path]]\nkind = \"wiki\"\nunder = \"https://wiki.example.com/hr/\"\ntraits = [\"internal\", \"confidential\"]\n[[handling.path]]\nkind = \"file\"\n";
        let c = Config::parse(&format!("{}\n{}", SAMPLE, text)).unwrap().handling;
        assert_eq!((c.org_domains.len(), c.list_addresses.len(), c.company_wide_recipients, c.path.len()), (1, 1, 25, 2));
        assert_eq!(c.path[0], HandlingPath { kind: "wiki".into(), under: Some("https://wiki.example.com/hr/".into()), traits: vec!["internal".into(), "confidential".into()] });
        assert!(c.path[1].traits.is_empty() && c.path[1].under.is_none());
        assert_eq!(HandlingConfig::read(text), c);
        for bad in ["[handling]\nsecret = true\n", "[[handling.path]]\nkind = \"wiki\"\ntraits = [\"private\"]\n", "[[handling.path]]\nkind = \"Wiki Space\"\n", "[[handling.path]]\ntraits = [\"internal\"]\n", "[handling]\norg_domains = [\"a@example.com\"]\n", "[handling]\nlist_addresses = [\"example.com\"]\n", "[handling]\ncompany_wide_recipients = 0\n"] {
            let errs = Config::parse(&format!("{}\n{}", SAMPLE, bad)).unwrap_err().join("\n");
            assert!(errs.contains("[handling]"), "{bad}: {errs}");
            assert_eq!(HandlingConfig::read(bad), HandlingConfig::default(), "{bad}: a broken table configures nothing");
        }
    }

    /// `specs/141` §2.4 (the repository row; slice D): `internal_remotes` is empty by default; a listed remote matches whole, with or
    /// without a trailing `.git` or `/`; a prefix, another scheme or another repository does not; a remote with a space is a problem.
    #[test]
    fn internal_remotes_match_a_whole_remote_and_nothing_else() {
        assert!(HandlingConfig::default().internal_remotes.is_empty());
        assert!(!HandlingConfig::default().is_internal_remote("https://git.example.com/team/notes.git"));
        let c = HandlingConfig::read("[handling]\ninternal_remotes = [\"https://git.example.com/team/notes.git\"]\n");
        for yes in ["https://git.example.com/team/notes.git", "https://git.example.com/team/notes", "https://git.example.com/team/notes/", " https://git.example.com/team/notes.git "] {
            assert!(c.is_internal_remote(yes), "{yes}");
        }
        for no in ["https://git.example.com/team", "https://git.example.com/team/notes-public.git", "git@git.example.com:team/notes.git", "https://git.example.com/team/notes.git/extra", ""] {
            assert!(!c.is_internal_remote(no), "{no}");
        }
        let errs = Config::parse(&format!("{}\n[handling]\ninternal_remotes = [\"a b\"]\n", SAMPLE)).unwrap_err().join("\n");
        assert!(errs.contains("internal_remotes"), "{errs}");
    }
}

#[cfg(test)]
mod bridge_jobs_tests {
    use super::*;

    // `specs/143` §2.8 item 4: every job is `auto` unless set, but `pages`, which is `manual` (`specs/144` §2.7 item 5); each takes
    // auto, manual or off; another value or another key is refused.
    #[test]
    fn bridge_jobs_default_to_auto_and_take_only_their_three_modes() {
        assert_eq!(Config::parse("").unwrap().bridge.jobs, BridgeJobs::default());
        assert_eq!(BridgeJobs::default().pages, JobMode::Manual);
        assert_eq!(Config::parse("[bridge.jobs]\npages = \"auto\"\n").unwrap().bridge.jobs.pages, JobMode::Auto);
        let c = Config::parse("[bridge.jobs]\npages = \"manual\"\nconsolidation = \"off\"\n").unwrap();
        assert_eq!((c.bridge.jobs.pages, c.bridge.jobs.consolidation, c.bridge.jobs.summaries), (JobMode::Manual, JobMode::Off, JobMode::Auto));
        let e = Config::parse("[bridge.jobs]\npages = \"sometimes\"\n").unwrap_err().join("; ");
        assert!(e.contains("[bridge.jobs] pages must be"), "{e}");
        let e = Config::parse("[bridge.jobs]\nwriting = \"auto\"\n").unwrap_err().join("; ");
        assert!(e.contains("has no key `writing`"), "{e}");
    }

    /// specs/137 AC-5, AC-6: `[daemon]` takes absolute directories and variable names; a reserved name in `env_pass` (or a reserved
    /// `env:` credential) is a config error naming it; `[harness.<cli>] path` is an absolute program path.
    #[test]
    fn specs_137_ac5_ac6_daemon_env_pass_refuses_a_reserved_name_by_name() {
        let c = Config::parse(&format!("{}\n[daemon]\npath = [\"/opt/homebrew/bin\", \"/usr/bin\"]\nenv_pass = [\"SSH_AUTH_SOCK\", \"https_proxy\"]\n[harness.claude]\npath = \"/var/op/.local/bin/claude\"\n", super::tests::SAMPLE)).unwrap();
        assert_eq!((c.daemon.path.as_deref().map(|p| p.len()), c.daemon.env_pass.len(), c.harness["claude"].path.as_deref()), (Some(2), 2, Some("/var/op/.local/bin/claude")));
        for (bad, want) in [
            ("[daemon]\nenv_pass = [\"DYLD_INSERT_LIBRARIES\"]\n", "`DYLD_INSERT_LIBRARIES`, a name Delphi reserves"),
            ("[daemon]\nenv_pass = [\"LD_PRELOAD\"]\n", "`LD_PRELOAD`, a name Delphi reserves"),
            ("[daemon]\nenv_pass = [\"DELPHI_AUTHORIZED_RUN\"]\n", "`DELPHI_AUTHORIZED_RUN`, a name Delphi reserves"),
            ("[daemon]\nenv_pass = [\"DELPHI_BRIDGE_TOKEN\"]\n", "`DELPHI_BRIDGE_TOKEN`, a name Delphi reserves"),
            ("[daemon]\nenv_pass = [\"PATH\"]\n", "`PATH`, a name Delphi reserves"),
            ("[daemon]\nenv_pass = [\"TOKEN=abc\"]\n", "give names, never values"),
            ("[daemon]\npath = [\"relative/bin\"]\n", "must be an absolute directory"),
            ("[daemon]\nshell = true\n", "unknown field `shell`"),
            ("[harness.claude]\npath = \"claude\"\n", "[harness.claude] path must be the absolute path"),
        ] {
            let e = Config::parse(&format!("{}\n{}", super::tests::SAMPLE, bad)).unwrap_err().join("; ");
            assert!(e.contains(want), "{bad}: {e}");
        }
        let e = Config::parse("[[endpoints]]\nid = \"x\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:DYLD_INSERT_LIBRARIES\"\n").unwrap_err().join("; ");
        assert!(e.contains("endpoint `x`: credential `env:DYLD_INSERT_LIBRARIES` names a variable Delphi reserves"), "{e}");
    }

    /// specs/149 §5: `[quota]` takes a routing mode, a threshold in (0, 1] and a staleness in seconds; anything else is named.
    #[test]
    fn specs_149_quota_table_is_validated() {
        let c = Config::parse(&format!("{}\n[quota]\nrouting = \"avoid\"\navoid_above = 0.8\nmax_age_secs = 300\n", super::tests::SAMPLE)).unwrap();
        assert_eq!((c.quota.routing.as_deref(), c.quota.avoid_above, c.quota.max_age_secs), (Some("avoid"), Some(0.8), Some(300)));
        for (bad, want) in [
            ("[quota]\nrouting = \"always\"\n", "[quota] routing `always`"),
            ("[quota]\navoid_above = 1.5\n", "avoid_above must be above 0"),
            ("[quota]\nmax_age_secs = 5\n", "max_age_secs must be between"),
            ("[quota]\nroute = true\n", "unknown field `route`"),
        ] {
            let e = Config::parse(&format!("{}\n{}", super::tests::SAMPLE, bad)).unwrap_err().join("; ");
            assert!(e.contains(want), "{bad}: {e}");
        }
    }
}

#[cfg(test)]
mod forge_clean_config_tests {
    use super::*;

    /// specs/135 AC-A10-11: `[forge] disk_clean_percent` defaults to 85, takes 50 to 99, and 49 or 100 is refused at load; erratum
    /// E1's `cache_globs` and `cache_idle_hours` (1 to 720) likewise.
    #[test]
    fn disk_clean_percent_config() {
        let with = |extra: &str| Config::parse(&format!("{}\n{}", super::tests::SAMPLE, extra));
        assert!(with("").is_ok());
        let d = ForgeCleanConfig::of_config_text("").unwrap();
        assert_eq!((d.disk_clean_percent, d.cache_idle_hours), (85, 24));
        assert_eq!(d.cache_globs, vec!["~/.cache/delphi-target-*", "~/.cache/delphi-*-target"]);
        let c = ForgeCleanConfig::of_config_text("[forge]\ndisk_clean_percent = 50\ncache_idle_hours = 720\ncache_globs = [\"~/x-*\"]\n").unwrap();
        assert_eq!((c.disk_clean_percent, c.cache_idle_hours, c.cache_globs.clone()), (50, 720, vec!["~/x-*".to_string()]));
        assert_eq!(ForgeCleanConfig::of_config_text("[forge]\ndisk_clean_percent = 99\n").unwrap().disk_clean_percent, 99);
        for (bad, want) in [
            ("[forge]\ndisk_clean_percent = 49\n", "disk_clean_percent = 49 is not valid"),
            ("[forge]\ndisk_clean_percent = 100\n", "disk_clean_percent = 100 is not valid"),
            ("[forge]\ndisk_clean_percent = \"85\"\n", "disk_clean_percent"),
            ("[forge]\ncache_idle_hours = 0\n", "cache_idle_hours = 0 is not valid"),
            ("[forge]\ncache_idle_hours = 721\n", "cache_idle_hours = 721"),
            ("[forge]\ncache_globs = \"~/x\"\n", "cache_globs must be a list"),
            ("[forge]\ncache_globs = [1]\n", "cache_globs must be a list"),
        ] {
            let e = with(bad).unwrap_err().join("; ");
            assert!(e.contains(want), "{bad}: {e}");
            assert!(ForgeCleanConfig::of_config_text(bad).is_err(), "{bad}");
        }
    }
}

#[cfg(test)]
mod persona_tests {
    use super::*;

    /// AC-P3 (`specs/001` §6G.2 item 1): `[theme] persona` takes `off`, `core`, `theme` and the booleans (`true` is `theme`, `false` is
    /// `off`); absent is `off`; an unknown value is refused when the config loads, naming the key and the values.
    #[test]
    fn theme_persona_values() {
        let with = |extra: &str| Config::parse(&format!("{}\n{}", super::tests::SAMPLE, extra));
        assert_eq!(with("").unwrap().theme.persona, PersonaMode::Off);
        for (line, want) in [("persona = \"off\"", PersonaMode::Off), ("persona = \"core\"", PersonaMode::Core), ("persona = \"theme\"", PersonaMode::Theme), ("persona = true", PersonaMode::Theme), ("persona = false", PersonaMode::Off)] {
            assert_eq!(with(&format!("[theme]\nname = \"greek\"\n{line}\n")).unwrap().theme.persona, want, "{line}");
        }
        for bad in ["persona = \"on\"", "persona = 1", "persona = \"Theme\"", "persona = []"] {
            let e = with(&format!("[theme]\n{bad}\n")).unwrap_err().join("; ");
            assert!(e.contains("[theme] persona") && e.contains("\"off\", \"core\" or \"theme\""), "{bad}: {e}");
        }
        assert_eq!(PersonaMode::of_config_text("[theme]\npersona = true\n"), Ok(PersonaMode::Theme));
        assert_eq!(PersonaMode::of_config_text("not toml ["), Ok(PersonaMode::Off));
    }
}
