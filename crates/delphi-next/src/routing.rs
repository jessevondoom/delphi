//! 0.10.0 3-Layer Routing Resolver + Pluggable Carrier Contract.
//!
//! - Layer 1: Shipped Defaults (read-only ranked candidates from 0.10.0 benchmark evidence,
//!   effort caps, do-not-route configs, Sonnet floor exclusions, cache-read circuit breaker).
//! - Layer 2: Auto-Detected Inventory (fast local PATH / env-var presence checks only;
//!   zero model calls, <2s, no secrets read or stored).
//! - Layer 3: Operator Overrides (optional tiny TOML config: `exclude`, `[pin]`).
//!
//! Decisions aligned with D-124, D-125, D-126, D-127, D-129, W-1, W-2.

use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Circuit breaker for cache-read tokens (catches loops like `gemini-4-carbon/low` at 46.3M).
pub const MAX_CACHE_READ_TOKENS_CIRCUIT_BREAKER: u64 = 20_000_000;
/// Alias kept for callers using the legacy `BYTES` name (`spec/routing-010.toml`).
pub const MAX_CACHE_READ_BYTES_CIRCUIT_BREAKER: u64 = MAX_CACHE_READ_TOKENS_CIRCUIT_BREAKER;

/// Models excluded by the D-126 Sonnet floor unless explicitly pinned by the operator.
pub const SONNET_FLOOR_EXCLUDE: &[&str] = &["claude-haiku-5-5", "haiku", "auto"];

/// Effort caps from frozen 0.10.0 Stage 1/2 evidence: `(canonical_model_id, max_effort)`.
pub const EFFORT_CAPS: &[(&str, &str)] = &[
    ("claude-sonnet-5-6", "medium"),
    ("claude-opus-5-6", "medium"),
    ("gemini-helium", "medium"),
];

/// Configs blocked from automatic routing (`host/model/effort`).
pub const DO_NOT_ROUTE: &[&str] = &[
    "antigravity/gemini-4-carbon/medium",
    "antigravity/gemini-4-hydrogen/medium",
    "copilot/gpt-6.3-astra/medium",
    "copilot/mai-code-2/medium",
];

/// Caution notes carried from `routing-010-v0.1.toml`.
pub const CAUTION_NOTES: &[&str] = &[
    "antigravity/gemini-4-carbon/low: 79.3% on Stage 2 recall, but 46.3M cache reads; keep behind circuit breaker",
    "claude-code/claude-sonnet-5-6/medium: 5/8 on bug-hunt, but 41-pt pass@2 vs pass^2 gap on recall (72% vs 31%)",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskClass {
    RuleRecall,
    BugHunt,
}

impl TaskClass {
    pub const ALL: [TaskClass; 2] = [TaskClass::RuleRecall, TaskClass::BugHunt];

    pub fn as_str(self) -> &'static str {
        match self {
            TaskClass::RuleRecall => "rule_recall",
            TaskClass::BugHunt => "bug_hunt",
        }
    }

    pub fn requires_tools(self) -> bool {
        match self {
            TaskClass::RuleRecall => true,
            TaskClass::BugHunt => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CarrierKind {
    Cli,
    Api,
    OpenAiCompat,
}

impl CarrierKind {
    pub fn as_str(self) -> &'static str {
        match self {
            CarrierKind::Cli => "cli",
            CarrierKind::Api => "api",
            CarrierKind::OpenAiCompat => "openai-compat",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CarrierCapabilities {
    pub tools: bool,
    pub system_prompt_flag: bool,
    pub local: bool,
}

/// Pluggable carrier contract (Layer 2 inventory & family derivation).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarrierDescriptor {
    pub id: String,
    pub kind: CarrierKind,
    pub capabilities: CarrierCapabilities,
    /// Binary name on `PATH` for `CarrierKind::Cli`.
    pub binary: Option<String>,
    /// Env var checked for presence only (value is never read or stored).
    pub env_var: Option<String>,
    /// Known canonical model IDs exposed by this carrier.
    pub models: Vec<String>,
}

impl CarrierDescriptor {
    /// Derive the model family from a canonical model ID so D-127 intra-CLI and
    /// gateway models stay honest.
    pub fn family_of(model: &str) -> String {
        let lower = model.trim().to_ascii_lowercase();
        // Strip gateway/provider prefixes if present, inspecting the leaf model ID first.
        let leaf = lower.rsplit('/').next().unwrap_or(lower.as_str());
        if leaf.starts_with("claude-") || leaf.starts_with("claude_") || leaf == "claude" || leaf == "sonnet" || leaf == "opus" || leaf == "haiku" {
            return "anthropic".into();
        }
        if leaf.starts_with("gemini-") || leaf.starts_with("gemini_") || leaf == "gemini" {
            return "google".into();
        }
        if leaf.starts_with("gpt-")
            || leaf.starts_with("gpt_")
            || leaf.starts_with("o1")
            || leaf.starts_with("o3")
            || leaf.starts_with("o4")
            || leaf.starts_with("codex")
        {
            return "openai".into();
        }
        if leaf.starts_with("mai-") || leaf.starts_with("mai_") {
            return "mai".into();
        }
        // Check explicit provider prefix if leaf wasn't recognized.
        for part in lower.split('/') {
            match part {
                "anthropic" => return "anthropic".into(),
                "google" => return "google".into(),
                "openai" => return "openai".into(),
                "mai" => return "mai".into(),
                _ => {}
            }
        }
        // Local architectures (e.g. `ollama/qwen3-coder:30b` -> `local:qwen3-coder`).
        let base = leaf.split(':').next().unwrap_or(leaf);
        for arch in ["qwen", "llama", "mistral", "deepseek", "phi", "gemma", "starcoder", "codellama"] {
            if base.starts_with(arch) {
                return format!("local:{base}");
            }
        }
        if lower.starts_with("ollama/") {
            return format!("local:{base}");
        }
        format!("unknown:{base}")
    }

    /// Map carrier id to the host name used in `routing-010-v0.1.toml`.
    pub fn host_alias(&self) -> &str {
        match self.id.as_str() {
            "claude" => "claude-code",
            "agy" => "antigravity",
            other => other,
        }
    }
}

/// Normalize user- or config-supplied host/carrier aliases to the canonical carrier id.
pub fn normalize_carrier_id(id: &str) -> &str {
    match id {
        "claude-code" => "claude",
        "antigravity" => "agy",
        other => other,
    }
}

/// Built-in pluggable carrier descriptors ready for `claude`, `agy`, `copilot`,
/// future `codex`, `ollama`, and inline API carriers.
pub fn default_carriers() -> Vec<CarrierDescriptor> {
    vec![
        CarrierDescriptor {
            id: "claude".into(),
            kind: CarrierKind::Cli,
            capabilities: CarrierCapabilities { tools: true, system_prompt_flag: true, local: false },
            binary: Some("claude".into()),
            env_var: None,
            models: vec!["claude-opus-5-6".into(), "claude-sonnet-5-6".into()],
        },
        CarrierDescriptor {
            id: "agy".into(),
            kind: CarrierKind::Cli,
            capabilities: CarrierCapabilities { tools: true, system_prompt_flag: false, local: false },
            binary: Some("agy".into()),
            env_var: None,
            // D-127: Antigravity exposes both Google and Anthropic models inside the same CLI.
            models: vec![
                "gemini-helium".into(),
                "gemini-4-neon".into(),
                "claude-opus-5-6".into(),
                "claude-sonnet-5-6".into(),
            ],
        },
        CarrierDescriptor {
            id: "copilot".into(),
            kind: CarrierKind::Cli,
            capabilities: CarrierCapabilities { tools: true, system_prompt_flag: false, local: false },
            binary: Some("copilot".into()),
            env_var: None,
            models: vec!["gpt-6.1-terra".into(), "gpt-6.2-sol".into()],
        },
        CarrierDescriptor {
            id: "codex".into(),
            kind: CarrierKind::Cli,
            capabilities: CarrierCapabilities { tools: true, system_prompt_flag: false, local: false },
            binary: Some("codex".into()),
            env_var: None,
            models: vec![],
        },
        CarrierDescriptor {
            id: "ollama".into(),
            kind: CarrierKind::OpenAiCompat,
            capabilities: CarrierCapabilities { tools: false, system_prompt_flag: false, local: true },
            binary: Some("ollama".into()),
            env_var: None,
            models: vec![],
        },
        CarrierDescriptor {
            id: "anthropic-api".into(),
            kind: CarrierKind::Api,
            capabilities: CarrierCapabilities { tools: false, system_prompt_flag: true, local: false },
            binary: None,
            env_var: Some("ANTHROPIC_API_KEY".into()),
            models: vec!["claude-opus-5-6".into(), "claude-sonnet-5-6".into()],
        },
        CarrierDescriptor {
            id: "gemini-api".into(),
            kind: CarrierKind::Api,
            capabilities: CarrierCapabilities { tools: false, system_prompt_flag: false, local: false },
            binary: None,
            env_var: Some("GEMINI_API_KEY".into()),
            models: vec!["gemini-helium".into(), "gemini-4-neon".into()],
        },
    ]
}

/// Layer 2: one probed carrier entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedCarrier {
    pub descriptor: CarrierDescriptor,
    pub available: bool,
    pub reason: String,
}

/// Layer 2: auto-detected local carrier inventory (zero model calls).
#[derive(Debug, Clone, Default)]
pub struct Inventory {
    pub carriers: Vec<DetectedCarrier>,
}

fn on_path(name: &str) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt;
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|d| d.join(name))
        .find(|p| p.is_absolute() && p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0))
}

impl Inventory {
    /// Fast local detection over all default carriers (`PATH` / env var presence only;
    /// never reads or stores secret values, makes zero model calls).
    pub fn detect_all() -> Inventory {
        let carriers = default_carriers()
            .into_iter()
            .map(|descriptor| {
                let (available, reason) = match descriptor.kind {
                    CarrierKind::Cli => match descriptor.binary.as_deref().and_then(on_path) {
                        Some(_) => (true, "found on PATH".into()),
                        None => (false, "not found on PATH".into()),
                    },
                    CarrierKind::Api => match descriptor.env_var.as_deref() {
                        Some(var) if std::env::var_os(var).is_some_and(|v| !v.is_empty()) => (true, format!("{var} set")),
                        Some(var) => (false, format!("{var} unset")),
                        None => (false, "no env var configured".into()),
                    },
                    CarrierKind::OpenAiCompat => match descriptor.binary.as_deref() {
                        Some(bin) if on_path(bin).is_some() => (true, format!("{bin} found on PATH")),
                        Some(_) => (false, "not found on PATH".into()),
                        None => match descriptor.env_var.as_deref() {
                            Some(var) if std::env::var_os(var).is_some_and(|v| !v.is_empty()) => (true, format!("{var} set")),
                            Some(var) => (false, format!("{var} unset")),
                            None => (false, "not configured".into()),
                        },
                    },
                };
                DetectedCarrier { descriptor, available, reason }
            })
            .collect();
        Inventory { carriers }
    }

    pub fn from_carriers(carriers: Vec<DetectedCarrier>) -> Inventory {
        Inventory { carriers }
    }

    pub fn find(&self, id: &str) -> Option<&DetectedCarrier> {
        let canon = normalize_carrier_id(id);
        self.carriers.iter().find(|c| normalize_carrier_id(&c.descriptor.id) == canon)
    }
}

/// Share of a carrier's quota, in percent used, at which routing backs off.
///
/// `soft_cap_pct <= hard_cap_pct <= 100` holds for every value read from TOML.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuotaCaps {
    pub soft_cap_pct: u8,
    pub hard_cap_pct: u8,
}

impl Default for QuotaCaps {
    fn default() -> Self {
        QuotaCaps { soft_cap_pct: 85, hard_cap_pct: 92 }
    }
}

impl QuotaCaps {
    pub fn new(soft_cap_pct: u8, hard_cap_pct: u8) -> Result<QuotaCaps, String> {
        if soft_cap_pct > 100 || hard_cap_pct > 100 {
            return Err(format!("routing `[quota]` caps must be at most 100 (soft {soft_cap_pct}, hard {hard_cap_pct})"));
        }
        if soft_cap_pct > hard_cap_pct {
            return Err(format!("routing `[quota]` soft_cap_pct {soft_cap_pct} exceeds hard_cap_pct {hard_cap_pct}"));
        }
        Ok(QuotaCaps { soft_cap_pct, hard_cap_pct })
    }

    /// Read the `[quota]` table; a key left out keeps its default.
    fn from_toml(value: &toml::Value) -> Result<QuotaCaps, String> {
        let table = value.as_table().ok_or_else(|| "routing `[quota]` must be a table".to_string())?;
        let mut caps = QuotaCaps::default();
        for (key, v) in table {
            let slot = match key.as_str() {
                "soft_cap_pct" => &mut caps.soft_cap_pct,
                "hard_cap_pct" => &mut caps.hard_cap_pct,
                _ => return Err(format!("routing `[quota]` has unknown key `{key}`")),
            };
            *slot = v
                .as_integer()
                .and_then(|n| u8::try_from(n).ok())
                .ok_or_else(|| format!("routing `[quota].{key}` must be a whole number from 0 to 100"))?;
        }
        QuotaCaps::new(caps.soft_cap_pct, caps.hard_cap_pct)
    }
}

/// Percent of quota used by `carrier`, if known. Aliases (`claude-code`, `antigravity`) may
/// name one carrier twice; the fullest reading wins.
fn quota_used(pct_by_carrier: &BTreeMap<String, Option<u8>>, carrier: &str) -> Option<u8> {
    let canon = normalize_carrier_id(carrier);
    pct_by_carrier
        .iter()
        .filter(|(id, _)| normalize_carrier_id(id) == canon)
        .filter_map(|(_, pct)| *pct)
        .max()
}

/// Reorder `candidates` by carrier quota.
///
/// The map holds the percent of quota **used** per carrier (higher means less room).
/// A carrier that is missing or `None` is unknown and treated as healthy. Carriers at or
/// over `hard_cap_pct` are dropped; those at or over `soft_cap_pct` move behind the healthy
/// ones. Order is otherwise preserved.
///
/// Pins are not considered here: a caller that honours an operator pin must resolve it
/// before (or regardless of) this filter.
pub fn apply_quota_headroom(
    candidates: &[Candidate],
    headroom_pct_by_carrier: &BTreeMap<String, Option<u8>>,
    caps: QuotaCaps,
) -> Vec<Candidate> {
    let mut healthy = Vec::new();
    let mut strained = Vec::new();
    for cand in candidates {
        match quota_used(headroom_pct_by_carrier, cand.carrier) {
            Some(pct) if pct >= caps.hard_cap_pct => {}
            Some(pct) if pct >= caps.soft_cap_pct => strained.push(*cand),
            _ => healthy.push(*cand),
        }
    }
    healthy.append(&mut strained);
    healthy
}

/// Layer 3: optional operator overrides (`exclude`, `[pin]`, `[quota]`). Starts empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Overrides {
    pub exclude: Vec<String>,
    pub pin: BTreeMap<String, String>,
    pub quota: QuotaCaps,
}

impl Overrides {
    pub fn parse_toml(text: &str) -> Result<Overrides, String> {
        let table: toml::Table = text.parse().map_err(|e: toml::de::Error| format!("cannot parse routing overrides: {}", e.message()))?;
        let exclude = match table.get("exclude") {
            None => Vec::new(),
            Some(toml::Value::Array(arr)) => arr
                .iter()
                .map(|v| v.as_str().map(str::to_string).ok_or_else(|| "routing `exclude` entries must be strings".to_string()))
                .collect::<Result<Vec<_>, _>>()?,
            Some(_) => return Err("routing `exclude` must be a list of carrier ids".into()),
        };
        let mut pin = BTreeMap::new();
        if let Some(val) = table.get("pin") {
            let tbl = val.as_table().ok_or_else(|| "routing `[pin]` must be a table".to_string())?;
            for (k, v) in tbl {
                let target = v.as_str().ok_or_else(|| format!("routing `[pin].{k}` must be a string"))?;
                pin.insert(k.clone(), target.to_string());
            }
        }
        let quota = table.get("quota").map(QuotaCaps::from_toml).transpose()?.unwrap_or_default();
        Ok(Overrides { exclude, pin, quota })
    }

    pub fn load(path: &Path) -> Result<Overrides, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse_toml(&text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Overrides::default()),
            Err(e) => Err(format!("cannot read {}: {e}", path.display())),
        }
    }

    pub fn is_excluded(&self, carrier_id: &str) -> bool {
        let canon = normalize_carrier_id(carrier_id);
        self.exclude.iter().any(|e| normalize_carrier_id(e) == canon)
    }
}

/// A Layer 1 shipped candidate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub carrier: &'static str,
    pub model: &'static str,
    pub effort: &'static str,
    pub evidence_note: &'static str,
}

pub fn shipped_candidates(task: TaskClass) -> &'static [Candidate] {
    match task {
        TaskClass::RuleRecall => &[
            Candidate { carrier: "agy", model: "gemini-helium", effort: "medium", evidence_note: "84.4% recall (26/32 both right)" },
            Candidate { carrier: "agy", model: "gemini-4-neon", effort: "low", evidence_note: "74.2% recall (lean alt)" },
            Candidate { carrier: "copilot", model: "gpt-6.2-sol", effort: "medium", evidence_note: "71.9% recall (rule 93.8%, skill 50.0%)" },
            Candidate { carrier: "claude", model: "claude-opus-5-6", effort: "medium", evidence_note: "71.8% recall (pass@2 0.81, pass^2 0.61)" },
            Candidate { carrier: "claude", model: "claude-sonnet-5-6", effort: "medium", evidence_note: "caution: 41-pt pass@2 vs pass^2 gap on recall" },
        ],
        TaskClass::BugHunt => &[
            Candidate { carrier: "copilot", model: "gpt-6.1-terra", effort: "medium", evidence_note: "5/8 found, 0 missed, 0 false alarms" },
            Candidate { carrier: "claude", model: "claude-sonnet-5-6", effort: "medium", evidence_note: "5/8 found, 0 missed, 0 false alarms" },
            Candidate { carrier: "agy", model: "gemini-helium", effort: "medium", evidence_note: "4/8 found, 0 missed, 0 false alarms" },
            Candidate { carrier: "claude", model: "claude-opus-5-6", effort: "medium", evidence_note: "4/8 found, 0 missed, 0 false alarms" },
        ],
    }
}

fn effort_rank(effort: &str) -> Option<u8> {
    match effort {
        "none" => Some(0),
        "low" => Some(1),
        "medium" => Some(2),
        "high" => Some(3),
        "xhigh" | "max" => Some(4),
        _ => None,
    }
}

/// Strip optional context window mark (`[200k]`, `[1m]`) and release date suffix
/// (`-20261231` or `-2026-12-31`). Returns `(canonical_stem, normalized_yyyymmdd)`.
fn split_canonical_model(name: &str) -> (&str, Option<String>) {
    let trimmed = name.trim();
    let window = |mark: &str| {
        mark.strip_suffix(']')
            .and_then(|m| m.strip_suffix(['k', 'm', 'K', 'M']))
            .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    };
    let stem = trimmed
        .rsplit_once('[')
        .filter(|(_, mark)| window(mark))
        .map_or(trimmed, |(s, _)| s);
    for (length, shape) in [(9, "-00000000"), (11, "-0000-00-00")] {
        if let Some((base, date)) = stem.len().checked_sub(length).and_then(|at| stem.split_at_checked(at)) {
            if date.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).eq(shape.chars()) {
                return (base, Some(date.replace('-', "")));
            }
        }
    }
    (stem, None)
}

/// Verify that the actual reported model matches the requested model after stripping
/// optional context window marks (`[200k]`, `[1m]`) and date suffixes (`-20261231` /
/// `-2026-12-31`). Returns `Err` if either model name is empty or mismatched.
pub fn verify_canonical_model(requested: &str, actual: &str) -> Result<(), String> {
    let (req_stem, req_date) = split_canonical_model(requested);
    let (act_stem, act_date) = split_canonical_model(actual);
    if req_stem.is_empty() {
        return Err("requested model is empty".into());
    }
    if act_stem.is_empty() {
        return Err(format!("actual model is empty (requested `{requested}`)"));
    }
    if req_stem != act_stem {
        return Err(format!(
            "model mismatch: requested `{requested}` (canonical `{req_stem}`), actual `{actual}` (canonical `{act_stem}`)"
        ));
    }
    if let (Some(rd), Some(ad)) = (req_date.as_deref(), act_date.as_deref()) {
        if rd != ad {
            return Err(format!(
                "model date mismatch: requested `{requested}` ({rd}), actual `{actual}` ({ad})"
            ));
        }
    }
    Ok(())
}

/// Clamp `requested_effort` down to `cap` when present and lower than the requested level.
/// Returns `(effective_effort, was_capped)`.
pub fn clamp_effort(requested_effort: &str, cap: Option<&str>) -> (String, bool) {
    if let Some(max_effort) = cap {
        if let (Some(req), Some(max)) = (effort_rank(requested_effort), effort_rank(max_effort)) {
            if req > max {
                return (max_effort.to_string(), true);
            }
        }
    }
    (requested_effort.to_string(), false)
}

/// Apply Layer 1 effort cap to `(model, effort)`. Returns `(effective_effort, was_capped)`.
pub fn apply_effort_cap(model: &str, effort: &str) -> (String, bool) {
    let lower = model.trim().to_ascii_lowercase();
    let leaf = lower.rsplit('/').next().unwrap_or(lower.as_str());
    let (stem, _) = split_canonical_model(leaf);
    let cap = EFFORT_CAPS.iter().find(|(m, _)| *m == stem).map(|(_, cap)| *cap);
    clamp_effort(effort, cap)
}

/// Trip when a run's cache-read token count exceeds the configured `limit`.
pub fn check_cache_read_breaker(cache_read_tokens: u64, limit: u64) -> Result<(), String> {
    if cache_read_tokens > limit {
        return Err(format!(
            "cache-read circuit breaker tripped: {cache_read_tokens} tokens exceeds limit {limit}"
        ));
    }
    Ok(())
}

/// Append one compact JSONL line to the drift ledger at `path`.
pub fn record_drift_event(path: &Path, event: &Value) -> Result<(), String> {
    use std::io::Write;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("cannot create drift ledger dir {}: {e}", parent.display()))?;
    }
    let line = serde_json::to_string(event)
        .map_err(|e| format!("cannot serialize drift event: {e}"))?;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("cannot open drift ledger {}: {e}", path.display()))?;
    file.write_all(format!("{line}\n").as_bytes())
        .map_err(|e| format!("cannot write drift ledger {}: {e}", path.display()))
}

fn is_do_not_route(host_alias: &str, carrier: &str, model: &str, effort: &str) -> bool {
    let key_alias = format!("{host_alias}/{model}/{effort}");
    let key_id = format!("{carrier}/{model}/{effort}");
    DO_NOT_ROUTE.iter().any(|c| *c == key_alias || *c == key_id)
}

fn is_floor_excluded(model: &str) -> bool {
    let lower = model.trim().to_ascii_lowercase();
    let leaf = lower.rsplit('/').next().unwrap_or(lower.as_str());
    let (stem, _) = split_canonical_model(leaf);
    SONNET_FLOOR_EXCLUDE.contains(&stem)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub carrier: String,
    pub model: String,
    pub effort: String,
    pub family: String,
    pub effort_capped: bool,
    pub pinned: bool,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeerChoice {
    CrossFamily(Route),
    SameFamilyOnly { route: Route, note: String },
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub target: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRoute {
    pub task_class: TaskClass,
    pub primary: Option<Route>,
    pub peer: PeerChoice,
    pub skipped: Vec<Skipped>,
    pub max_cache_read_bytes: u64,
}

/// Parse a pin string like `"ollama/qwen3-coder:30b"`, `"agy/gemini-helium/high"`,
/// or `"litellm/openai/gpt-6.1-terra"`.
fn parse_pin(raw: &str) -> (Option<String>, String, Option<String>) {
    let parts: Vec<&str> = raw.split('/').collect();
    if parts.len() >= 3 && effort_rank(parts[parts.len() - 1]).is_some() {
        let carrier = parts[0].to_string();
        let effort = parts[parts.len() - 1].to_string();
        let model = parts[1..parts.len() - 1].join("/");
        (Some(carrier), model, Some(effort))
    } else if parts.len() >= 2 {
        let carrier = parts[0].to_string();
        let model = parts[1..].join("/");
        (Some(carrier), model, None)
    } else {
        (None, raw.to_string(), None)
    }
}

/// Graceful degradation ladder for one `task_class`.
pub fn resolve(task_class: TaskClass, inventory: &Inventory, overrides: &Overrides) -> ResolvedRoute {
    resolve_with_headroom(task_class, inventory, overrides, &BTreeMap::new())
}

/// Carriers still under the hard cap, those at or over the soft cap last
/// (the inventory-fallback counterpart of `apply_quota_headroom`).
fn carriers_by_quota<'a>(
    inventory: &'a Inventory,
    used: &BTreeMap<String, Option<u8>>,
    caps: QuotaCaps,
) -> Vec<&'a DetectedCarrier> {
    let mut carriers: Vec<_> = inventory
        .carriers
        .iter()
        .filter(|c| !quota_used(used, &c.descriptor.id).is_some_and(|pct| pct >= caps.hard_cap_pct))
        .collect();
    carriers.sort_by_key(|c| quota_used(used, &c.descriptor.id).is_some_and(|pct| pct >= caps.soft_cap_pct));
    carriers
}

fn resolve_with_headroom(
    task_class: TaskClass,
    inventory: &Inventory,
    overrides: &Overrides,
    used: &BTreeMap<String, Option<u8>>,
) -> ResolvedRoute {
    let mut skipped = Vec::new();
    let mut primary: Option<Route> = None;

    // 1. Check Layer 3 explicit pin first (bypasses exclude, tool floor, sonnet floor, do_not_route).
    if let Some(pin_raw) = overrides.pin.get(task_class.as_str()) {
        let (pin_carrier, pin_model, pin_effort) = parse_pin(pin_raw);
        let target_carrier = pin_carrier.as_deref().and_then(|id| inventory.find(id));
        match target_carrier {
            Some(entry) if entry.available => {
                let raw_effort = pin_effort.as_deref().unwrap_or("medium");
                let (effort, effort_capped) = apply_effort_cap(&pin_model, raw_effort);
                let mut note = Some("pinned in Layer 3".to_string());
                if task_class.requires_tools() && !entry.descriptor.capabilities.tools {
                    note = Some("pinned in Layer 3 (carrier reports tools=false)".to_string());
                }
                primary = Some(Route {
                    carrier: entry.descriptor.id.clone(),
                    model: pin_model.clone(),
                    effort,
                    family: CarrierDescriptor::family_of(&pin_model),
                    effort_capped,
                    pinned: true,
                    note,
                });
            }
            Some(entry) => {
                skipped.push(Skipped {
                    target: format!("{}/{}", entry.descriptor.id, pin_model),
                    reason: format!("pinned carrier unavailable ({})", entry.reason),
                });
            }
            None => {
                skipped.push(Skipped {
                    target: pin_raw.clone(),
                    reason: "pinned carrier not registered in inventory".into(),
                });
            }
        }
    }

    // 2. Walk Layer 1 shipped candidates for primary if not pinned (or pin unavailable).
    let caps = overrides.quota;
    let candidates = apply_quota_headroom(shipped_candidates(task_class), used, caps);
    if primary.is_none() {
        for cand in shipped_candidates(task_class) {
            if !candidates.contains(cand) {
                skipped.push(Skipped {
                    target: format!("{}/{}/{}", cand.carrier, cand.model, cand.effort),
                    reason: format!("quota at or over hard_cap_pct {}", caps.hard_cap_pct),
                });
            }
        }
        for cand in &candidates {
            let target = format!("{}/{}/{}", cand.carrier, cand.model, cand.effort);
            if overrides.is_excluded(cand.carrier) {
                skipped.push(Skipped { target, reason: "excluded by Layer 3 override".into() });
                continue;
            }
            if is_floor_excluded(cand.model) {
                skipped.push(Skipped { target, reason: "excluded by D-126 Sonnet floor".into() });
                continue;
            }
            let Some(entry) = inventory.find(cand.carrier) else {
                skipped.push(Skipped { target, reason: "carrier not registered".into() });
                continue;
            };
            if is_do_not_route(entry.descriptor.host_alias(), cand.carrier, cand.model, cand.effort) {
                skipped.push(Skipped { target, reason: "listed in do_not_route".into() });
                continue;
            }
            if !entry.available {
                skipped.push(Skipped { target, reason: format!("unavailable ({})", entry.reason) });
                continue;
            }
            if task_class.requires_tools() && !entry.descriptor.capabilities.tools {
                skipped.push(Skipped { target, reason: "carrier lacks tools (requires_tools=true)".into() });
                continue;
            }
            let (effort, effort_capped) = apply_effort_cap(cand.model, cand.effort);
            primary = Some(Route {
                carrier: entry.descriptor.id.clone(),
                model: cand.model.into(),
                effort,
                family: CarrierDescriptor::family_of(cand.model),
                effort_capped,
                pinned: false,
                note: Some(cand.evidence_note.into()),
            });
            break;
        }
    }

    // 2b. If no shipped candidate matched, check any other available carrier with tools (e.g. gateway/local)
    //     while recording skipped tool-less gateways transparently.
    if primary.is_none() {
        for entry in carriers_by_quota(inventory, used, caps) {
            if !entry.available || overrides.is_excluded(&entry.descriptor.id) {
                continue;
            }
            if task_class.requires_tools() && !entry.descriptor.capabilities.tools {
                skipped.push(Skipped {
                    target: entry.descriptor.id.clone(),
                    reason: "carrier lacks tools (requires_tools=true)".into(),
                });
                continue;
            }
            if let Some(model) = entry.descriptor.models.iter().find(|m| !is_floor_excluded(m)) {
                let (effort, effort_capped) = apply_effort_cap(model, "medium");
                primary = Some(Route {
                    carrier: entry.descriptor.id.clone(),
                    model: model.clone(),
                    effort,
                    family: CarrierDescriptor::family_of(model),
                    effort_capped,
                    pinned: false,
                    note: Some("fallback from available inventory".into()),
                });
                break;
            }
        }
    }

    // 3. Pick cross-family peer (D-127 aware: checks other CLIs AND other families inside the same CLI).
    // A pin may put the primary on a carrier at or over the hard cap; never reuse that carrier as the reader.
    let peer = if let Some(ref p) = primary {
        let capped = quota_used(used, &p.carrier).is_some_and(|pct| pct >= caps.hard_cap_pct);
        find_cross_family_peer(task_class, p, inventory, overrides, used).unwrap_or_else(|| if capped { PeerChoice::None } else { PeerChoice::SameFamilyOnly {
            route: Route {
                carrier: p.carrier.clone(),
                model: p.model.clone(),
                effort: p.effort.clone(),
                family: p.family.clone(),
                effort_capped: p.effort_capped,
                pinned: false,
                note: Some("fresh-context reader".into()),
            },
            note: format!(
                "same-family only ({}): no second model family available; fresh-context read is not D-127 cross-family",
                p.family
            ),
        }})
    } else {
        PeerChoice::None
    };

    ResolvedRoute {
        task_class,
        primary,
        peer,
        skipped,
        max_cache_read_bytes: MAX_CACHE_READ_BYTES_CIRCUIT_BREAKER,
    }
}

fn find_cross_family_peer(
    task_class: TaskClass,
    primary: &Route,
    inventory: &Inventory,
    overrides: &Overrides,
    used: &BTreeMap<String, Option<u8>>,
) -> Option<PeerChoice> {
    // First pass: check Layer 1 ranked candidates across all available carriers.
    for cand in apply_quota_headroom(shipped_candidates(task_class), used, overrides.quota) {
        if overrides.is_excluded(cand.carrier) || is_floor_excluded(cand.model) {
            continue;
        }
        let Some(entry) = inventory.find(cand.carrier) else {
            continue;
        };
        if !entry.available || is_do_not_route(entry.descriptor.host_alias(), cand.carrier, cand.model, cand.effort) {
            continue;
        }
        if task_class.requires_tools() && !entry.descriptor.capabilities.tools {
            continue;
        }
        let family = CarrierDescriptor::family_of(cand.model);
        if family != primary.family {
            let (effort, effort_capped) = apply_effort_cap(cand.model, cand.effort);
            let note = if entry.descriptor.id == primary.carrier {
                Some("D-127 intra-CLI cross-family".into())
            } else {
                Some(cand.evidence_note.into())
            };
            return Some(PeerChoice::CrossFamily(Route {
                carrier: entry.descriptor.id.clone(),
                model: cand.model.into(),
                effort,
                family,
                effort_capped,
                pinned: false,
                note,
            }));
        }
    }

    // Second pass: D-127 intra-CLI and other available inventory models (e.g. `agy` exposing Claude models).
    for entry in carriers_by_quota(inventory, used, overrides.quota) {
        if !entry.available || overrides.is_excluded(&entry.descriptor.id) {
            continue;
        }
        if task_class.requires_tools() && !entry.descriptor.capabilities.tools {
            continue;
        }
        for model in &entry.descriptor.models {
            if is_floor_excluded(model) || is_do_not_route(entry.descriptor.host_alias(), &entry.descriptor.id, model, "medium") {
                continue;
            }
            let family = CarrierDescriptor::family_of(model);
            if family != primary.family {
                let (effort, effort_capped) = apply_effort_cap(model, "medium");
                let note = if entry.descriptor.id == primary.carrier {
                    Some("D-127 intra-CLI cross-family".into())
                } else {
                    Some("cross-family from available inventory".into())
                };
                return Some(PeerChoice::CrossFamily(Route {
                    carrier: entry.descriptor.id.clone(),
                    model: model.clone(),
                    effort,
                    family,
                    effort_capped,
                    pinned: false,
                    note,
                }));
            }
        }
    }
    None
}

pub fn resolve_all(inventory: &Inventory, overrides: &Overrides) -> Vec<ResolvedRoute> {
    resolve_all_with_headroom(inventory, overrides, &BTreeMap::new())
}

/// `resolve_all` with quota readings. `headroom` holds the percent of quota **used** per
/// carrier; a missing carrier is unknown and treated as healthy. Unpinned choices (primary
/// and peer) back off at the `[quota]` caps; an explicit `[pin]` is honoured regardless.
pub fn resolve_all_with_headroom(
    inventory: &Inventory,
    overrides: &Overrides,
    headroom: &BTreeMap<String, u8>,
) -> Vec<ResolvedRoute> {
    let used: BTreeMap<String, Option<u8>> = headroom.iter().map(|(id, pct)| (id.clone(), Some(*pct))).collect();
    TaskClass::ALL.iter().map(|t| resolve_with_headroom(*t, inventory, overrides, &used)).collect()
}

/// Compact human-readable routing plan table.
pub fn render_plan(routes: &[ResolvedRoute], inventory: &Inventory) -> String {
    let mut out = String::new();
    out.push_str("Detected carriers (zero model calls):\n");
    for c in &inventory.carriers {
        let state = if c.available { "available" } else { "absent   " };
        out.push_str(&format!(
            "  {:<14} {:<9} {:<13} tools={:<5} ({})\n",
            c.descriptor.id,
            state,
            c.descriptor.kind.as_str(),
            c.descriptor.capabilities.tools,
            c.reason
        ));
    }
    out.push('\n');
    out.push_str("Resolved routing plan:\n");
    for r in routes {
        let primary_str = match &r.primary {
            Some(p) => {
                let cap = if p.effort_capped { " [effort_cap]" } else { "" };
                let pin = if p.pinned { " [pinned]" } else { "" };
                format!("{}/{} ({}, {}){cap}{pin}", p.carrier, p.model, p.effort, p.family)
            }
            None => "(none)".into(),
        };
        let peer_str = match &r.peer {
            PeerChoice::CrossFamily(p) => {
                let intra = if r.primary.as_ref().is_some_and(|pr| pr.carrier == p.carrier) {
                    " [intra-CLI D-127]"
                } else {
                    ""
                };
                format!("{}/{} ({}, {}){intra}", p.carrier, p.model, p.effort, p.family)
            }
            PeerChoice::SameFamilyOnly { note, .. } => format!("same-family only — {note}"),
            PeerChoice::None => "(none)".into(),
        };
        out.push_str(&format!("  {}:\n", r.task_class.as_str()));
        out.push_str(&format!("    primary: {primary_str}\n"));
        out.push_str(&format!("    peer:    {peer_str}\n"));
        if !r.skipped.is_empty() {
            out.push_str("    skipped:\n");
            for s in &r.skipped {
                out.push_str(&format!("      - {}: {}\n", s.target, s.reason));
            }
        }
    }
    out.push_str(&format!(
        "\nGuardrails: circuit_breaker={} tokens, sonnet_floor_exclude=[{}]\n",
        MAX_CACHE_READ_TOKENS_CIRCUIT_BREAKER,
        SONNET_FLOOR_EXCLUDE.join(", ")
    ));
    out
}

pub fn plan_json(routes: &[ResolvedRoute], inventory: &Inventory) -> Value {
    let carriers: Vec<Value> = inventory
        .carriers
        .iter()
        .map(|c| {
            json!({
                "id": c.descriptor.id,
                "kind": c.descriptor.kind.as_str(),
                "available": c.available,
                "tools": c.descriptor.capabilities.tools,
                "system_prompt_flag": c.descriptor.capabilities.system_prompt_flag,
                "local": c.descriptor.capabilities.local,
                "reason": c.reason,
            })
        })
        .collect();
    let route_json = |r: &Route| {
        json!({
            "carrier": r.carrier,
            "model": r.model,
            "effort": r.effort,
            "family": r.family,
            "effort_capped": r.effort_capped,
            "pinned": r.pinned,
            "note": r.note,
        })
    };
    let resolved: Vec<Value> = routes
        .iter()
        .map(|r| {
            let peer = match &r.peer {
                PeerChoice::CrossFamily(p) => json!({"kind": "cross_family", "route": route_json(p)}),
                PeerChoice::SameFamilyOnly { route, note } => json!({"kind": "same_family_only", "route": route_json(route), "note": note}),
                PeerChoice::None => json!({"kind": "none"}),
            };
            let skipped: Vec<Value> = r.skipped.iter().map(|s| json!({"target": s.target, "reason": s.reason})).collect();
            json!({
                "task_class": r.task_class.as_str(),
                "primary": r.primary.as_ref().map(route_json),
                "peer": peer,
                "skipped": skipped,
                "max_cache_read_bytes": r.max_cache_read_bytes,
            })
        })
        .collect();
    json!({
        "carriers": carriers,
        "routes": resolved,
        "guardrails": {
            "sonnet_floor_exclude": SONNET_FLOOR_EXCLUDE,
            "max_cache_read_bytes_circuit_breaker": MAX_CACHE_READ_BYTES_CIRCUIT_BREAKER,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inv_with(ids: &[&str]) -> Inventory {
        let carriers = default_carriers()
            .into_iter()
            .map(|descriptor| {
                let available = ids.contains(&descriptor.id.as_str());
                let reason = if available { "mock available" } else { "mock absent" }.into();
                DetectedCarrier { descriptor, available, reason }
            })
            .collect();
        Inventory::from_carriers(carriers)
    }

    #[test]
    fn family_of_derives_from_canonical_model_id() {
        assert_eq!(CarrierDescriptor::family_of("claude-opus-5-6"), "anthropic");
        assert_eq!(CarrierDescriptor::family_of("anthropic/claude-sonnet-5-6"), "anthropic");
        assert_eq!(CarrierDescriptor::family_of("gemini-helium"), "google");
        assert_eq!(CarrierDescriptor::family_of("google/gemini-4-neon"), "google");
        assert_eq!(CarrierDescriptor::family_of("gpt-6.1-terra"), "openai");
        assert_eq!(CarrierDescriptor::family_of("litellm/openai/gpt-6.2-sol"), "openai");
        assert_eq!(CarrierDescriptor::family_of("mai-code-2"), "mai");
        assert_eq!(CarrierDescriptor::family_of("ollama/qwen3-coder:30b"), "local:qwen3-coder");
    }

    #[test]
    fn a_claude_only_resolves_same_family_only() {
        let inv = inv_with(&["claude"]);
        let r = resolve(TaskClass::RuleRecall, &inv, &Overrides::default());
        let p = r.primary.as_ref().expect("claude primary");
        assert_eq!(p.carrier, "claude");
        assert_eq!(p.family, "anthropic");
        match &r.peer {
            PeerChoice::SameFamilyOnly { note, .. } => assert!(note.contains("same-family only"), "{note}"),
            other => panic!("expected SameFamilyOnly, got {other:?}"),
        }
        let rendered = render_plan(&[r], &inv);
        assert!(rendered.contains("same-family only"), "{rendered}");
    }

    #[test]
    fn b_agy_only_gets_d127_intra_cli_cross_family() {
        let inv = inv_with(&["agy"]);
        let r = resolve(TaskClass::RuleRecall, &inv, &Overrides::default());
        let p = r.primary.as_ref().expect("agy primary");
        assert_eq!(p.carrier, "agy");
        assert_eq!(p.model, "gemini-helium");
        assert_eq!(p.family, "google");
        match &r.peer {
            PeerChoice::CrossFamily(peer) => {
                assert_eq!(peer.carrier, "agy");
                assert_eq!(peer.family, "anthropic");
                assert!(peer.note.as_deref().unwrap_or("").contains("D-127"));
            }
            other => panic!("expected D-127 intra-CLI CrossFamily, got {other:?}"),
        }
        let rendered = render_plan(&[r], &inv);
        assert!(rendered.contains("intra-CLI D-127"), "{rendered}");
    }

    #[test]
    fn c_full_three_cli_matches_benchmark_defaults() {
        let inv = inv_with(&["claude", "agy", "copilot"]);
        let recall = resolve(TaskClass::RuleRecall, &inv, &Overrides::default());
        let recall_p = recall.primary.expect("recall primary");
        assert_eq!((recall_p.carrier.as_str(), recall_p.model.as_str()), ("agy", "gemini-helium"));

        let bug = resolve(TaskClass::BugHunt, &inv, &Overrides::default());
        let bug_p = bug.primary.expect("bug_hunt primary");
        assert_eq!((bug_p.carrier.as_str(), bug_p.model.as_str()), ("copilot", "gpt-6.1-terra"));
        match &bug.peer {
            PeerChoice::CrossFamily(peer) => assert_eq!(peer.family, "anthropic"),
            other => panic!("expected cross-family peer, got {other:?}"),
        }
    }

    #[test]
    fn d_layer_3_exclude_and_pin_overrides() {
        let inv = inv_with(&["claude", "agy", "copilot", "ollama"]);
        let ov = Overrides::parse_toml(
            r#"
exclude = ["copilot"]

[pin]
bug_hunt = "ollama/qwen3-coder:30b"
"#,
        )
        .expect("parse overrides");

        let bug = resolve(TaskClass::BugHunt, &inv, &ov);
        let p = bug.primary.expect("pinned primary");
        assert!(p.pinned);
        assert_eq!(p.carrier, "ollama");
        assert_eq!(p.model, "qwen3-coder:30b");
        assert_eq!(p.family, "local:qwen3-coder");

        // Excluding agy promotes copilot/gpt-6.2-sol (71.9%) ahead of claude/claude-opus-5-6 (71.8%).
        let recall = resolve(TaskClass::RuleRecall, &inv, &Overrides::parse_toml("exclude = [\"agy\"]").unwrap());
        let rp = recall.primary.unwrap();
        assert_eq!((rp.carrier.as_str(), rp.model.as_str()), ("copilot", "gpt-6.2-sol"));
        assert!(recall.skipped.iter().any(|s| s.target.starts_with("agy/") && s.reason.contains("excluded")));

        // Copilot-only machine gets gpt-6.2-sol (not gpt-6.1-terra) on RuleRecall.
        let copilot_only = inv_with(&["copilot"]);
        let co_recall = resolve(TaskClass::RuleRecall, &copilot_only, &Overrides::default());
        let cp = co_recall.primary.unwrap();
        assert_eq!((cp.carrier.as_str(), cp.model.as_str(), cp.effort.as_str(), cp.family.as_str()), ("copilot", "gpt-6.2-sol", "medium", "openai"));
    }

    #[test]
    fn e_effort_cap_is_applied() {
        let (eff, capped) = apply_effort_cap("claude-sonnet-5-6", "high");
        assert_eq!((eff.as_str(), capped), ("medium", true));

        let (eff, capped) = apply_effort_cap("gemini-helium", "high");
        assert_eq!((eff.as_str(), capped), ("medium", true));

        let (eff, capped) = apply_effort_cap("gemini-4-hydrogen", "high");
        assert_eq!((eff.as_str(), capped), ("high", false));

        // Window marks and date suffixes must not bypass effort caps or Sonnet floor.
        let (eff, capped) = apply_effort_cap("claude-sonnet-5-6[1m]", "high");
        assert_eq!((eff.as_str(), capped), ("medium", true));
        let (eff, capped) = apply_effort_cap("claude-opus-5-6-20261231", "high");
        assert_eq!((eff.as_str(), capped), ("medium", true));
        let (eff, capped) = apply_effort_cap("gemini-helium[200k]", "high");
        assert_eq!((eff.as_str(), capped), ("medium", true));
        assert!(is_floor_excluded("claude-haiku-5-5[200k]"));
        assert!(is_floor_excluded("claude-haiku-5-5-20261001"));
        assert!(is_floor_excluded("haiku[1m]"));
        assert!(!is_floor_excluded("claude-sonnet-5-6[200k]"));

        let inv = inv_with(&["claude"]);
        let ov = Overrides::parse_toml("[pin]\nrule_recall = \"claude/claude-opus-5-6/high\"\n").unwrap();
        let r = resolve(TaskClass::RuleRecall, &inv, &ov);
        let p = r.primary.unwrap();
        assert_eq!(p.effort, "medium");
        assert!(p.effort_capped);
    }

    #[test]
    fn f_tool_less_openai_compat_gateway_skipped_unless_pinned() {
        let gateway = DetectedCarrier {
            descriptor: CarrierDescriptor {
                id: "litellm".into(),
                kind: CarrierKind::OpenAiCompat,
                capabilities: CarrierCapabilities { tools: false, system_prompt_flag: false, local: false },
                binary: None,
                env_var: Some("LITELLM_API_KEY".into()),
                models: vec!["openai/gpt-6.1-terra".into()],
            },
            available: true,
            reason: "LITELLM_API_KEY set".into(),
        };
        let inv = Inventory::from_carriers(vec![gateway]);

        // Unpinned: skipped because requires_tools=true and gateway has tools=false.
        let r = resolve(TaskClass::BugHunt, &inv, &Overrides::default());
        assert!(r.primary.is_none());
        assert!(r.skipped.iter().any(|s| s.target == "litellm" && s.reason.contains("lacks tools")));

        // Pinned: allowed with an honest note.
        let ov = Overrides::parse_toml("[pin]\nbug_hunt = \"litellm/openai/gpt-6.1-terra\"\n").unwrap();
        let r = resolve(TaskClass::BugHunt, &inv, &ov);
        let p = r.primary.expect("pinned gateway allowed");
        assert_eq!(p.carrier, "litellm");
        assert_eq!(p.family, "openai");
        assert!(p.note.as_deref().unwrap_or("").contains("tools=false"));
    }

    #[test]
    fn g_verify_canonical_model_strips_window_and_date_and_rejects_empty_or_mismatch() {
        for (req, act) in [
            ("claude-sonnet-5-6", "claude-sonnet-5-6"),
            ("claude-sonnet-5-6[200k]", "claude-sonnet-5-6"),
            ("m-4-5", "m-4-5-20251001"),
            ("m-4-5-2025-10-01", "m-4-5"),
            ("m-4-5[1m]", "m-4-5"),
            ("m-4-5[200k]", "m-4-5-20251001"),
            ("m-4-5-20251001", "m-4-5-2025-10-01"),
        ] {
            assert!(verify_canonical_model(req, act).is_ok(), "expected ok for {req} vs {act}");
        }
        assert!(verify_canonical_model("", "m-4-5").is_err());
        assert!(verify_canonical_model("m-4-5", "").is_err());
        assert!(verify_canonical_model("   ", "m-4-5").is_err());
        assert!(verify_canonical_model("m-4-5", "[200k]").is_err());
        assert!(verify_canonical_model("m-4-5", "m-4-6").is_err());
        assert!(verify_canonical_model("m-4", "m-4-5").is_err());
        assert!(verify_canonical_model("m-4-5", "m-4-5-fast").is_err());
        assert!(verify_canonical_model("m-4-5-20251001", "m-4-5-20250801").is_err());
        assert!(verify_canonical_model("m-4-5[beta]", "m-4-5").is_err());
    }

    #[test]
    fn h_clamp_effort_and_cache_read_breaker() {
        assert_eq!(clamp_effort("high", Some("medium")), ("medium".into(), true));
        assert_eq!(clamp_effort("xhigh", Some("medium")), ("medium".into(), true));
        assert_eq!(clamp_effort("low", Some("medium")), ("low".into(), false));
        assert_eq!(clamp_effort("medium", Some("medium")), ("medium".into(), false));
        assert_eq!(clamp_effort("high", None), ("high".into(), false));
        assert_eq!(clamp_effort("unknown", Some("medium")), ("unknown".into(), false));

        assert!(check_cache_read_breaker(20_000_000, MAX_CACHE_READ_TOKENS_CIRCUIT_BREAKER).is_ok());
        assert!(check_cache_read_breaker(0, 0).is_ok());
        let err = check_cache_read_breaker(20_000_001, MAX_CACHE_READ_TOKENS_CIRCUIT_BREAKER).unwrap_err();
        assert!(err.contains("circuit breaker"), "{err}");
        assert!(err.contains("tokens"), "{err}");
    }

    #[test]
    fn i_record_drift_event_appends_compact_jsonl() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested").join("routing-drift.jsonl");
        record_drift_event(&path, &json!({"kind": "effort_capped", "model": "claude-sonnet-5-6"})).unwrap();
        record_drift_event(&path, &json!({"kind": "model_mismatch", "requested": "a", "actual": "b"})).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2, "{text}");
        let v0: Value = serde_json::from_str(lines[0]).unwrap();
        let v1: Value = serde_json::from_str(lines[1]).unwrap();
        assert_eq!(v0["kind"], "effort_capped");
        assert_eq!(v1["kind"], "model_mismatch");
    }

    fn used(pairs: &[(&str, Option<u8>)]) -> BTreeMap<String, Option<u8>> {
        pairs.iter().map(|(id, pct)| (id.to_string(), *pct)).collect()
    }

    fn order(candidates: &[Candidate]) -> Vec<&str> {
        candidates.iter().map(|c| c.carrier).collect()
    }

    #[test]
    fn j_quota_unknown_meter_is_neutral() {
        let all = shipped_candidates(TaskClass::BugHunt);
        let caps = QuotaCaps::default();
        assert_eq!(apply_quota_headroom(all, &BTreeMap::new(), caps), all);
        assert_eq!(apply_quota_headroom(all, &used(&[("copilot", None), ("agy", Some(84))]), caps), all);
    }

    #[test]
    fn k_quota_soft_cap_demotes_and_keeps_relative_order() {
        let all = shipped_candidates(TaskClass::BugHunt);
        // BugHunt ships as copilot, claude, agy, claude; the alias must match `claude`.
        let got = apply_quota_headroom(all, &used(&[("claude-code", Some(85))]), QuotaCaps::default());
        assert_eq!(order(&got), ["copilot", "agy", "claude", "claude"]);
        assert_eq!((got[2].model, got[3].model), ("claude-sonnet-5-6", "claude-opus-5-6"));
    }

    #[test]
    fn l_quota_hard_cap_skips() {
        let all = shipped_candidates(TaskClass::BugHunt);
        let got = apply_quota_headroom(all, &used(&[("claude", Some(92)), ("agy", Some(91))]), QuotaCaps::default());
        assert_eq!(order(&got), ["copilot", "agy"]);
    }

    #[test]
    fn m_quota_toml_defaults_and_rejects_invalid() {
        assert_eq!(Overrides::parse_toml("").unwrap().quota, QuotaCaps { soft_cap_pct: 85, hard_cap_pct: 92 });
        assert_eq!(
            Overrides::parse_toml("[quota]\nsoft_cap_pct = 50\n").unwrap().quota,
            QuotaCaps { soft_cap_pct: 50, hard_cap_pct: 92 }
        );
        assert!(Overrides::parse_toml("[quota]\nsoft_cap_pct = 100\nhard_cap_pct = 100\n").is_ok());
        for bad in [
            "quota = 5",
            "[quota]\nsoft_cap_pct = 93",
            "[quota]\nsoft_cap_pct = 90\nhard_cap_pct = 80",
            "[quota]\nhard_cap_pct = 101",
            "[quota]\nsoft_cap_pct = -1",
            "[quota]\nsoft_cap_pct = 300",
            "[quota]\nsoft_cap_pct = \"80\"",
            "[quota]\nsoft_cap = 80",
        ] {
            assert!(Overrides::parse_toml(bad).is_err(), "expected error for {bad:?}");
        }
    }

    fn bug_hunt_with(inv: &Inventory, ov: &Overrides, pairs: &[(&str, u8)]) -> ResolvedRoute {
        let headroom = pairs.iter().map(|(id, pct)| (id.to_string(), *pct)).collect();
        resolve_all_with_headroom(inv, ov, &headroom)
            .into_iter()
            .find(|r| r.task_class == TaskClass::BugHunt)
            .expect("bug_hunt route")
    }

    #[test]
    fn n_resolution_soft_cap_shifts_primary() {
        let inv = inv_with(&["claude", "agy", "copilot"]);
        let r = bug_hunt_with(&inv, &Overrides::default(), &[("copilot", 85)]);
        let p = r.primary.expect("primary");
        assert_eq!((p.carrier.as_str(), p.model.as_str()), ("claude", "claude-sonnet-5-6"));
        // Demoted, not skipped.
        assert!(r.skipped.is_empty(), "{:?}", r.skipped);
    }

    #[test]
    fn o_resolution_hard_cap_skips_unless_pinned() {
        let inv = inv_with(&["claude", "agy", "copilot"]);
        let r = bug_hunt_with(&inv, &Overrides::default(), &[("copilot", 92)]);
        assert_eq!(r.primary.expect("primary").carrier, "claude");
        assert!(r.skipped.iter().any(|s| s.target.starts_with("copilot/") && s.reason.contains("hard_cap_pct")));
        assert!(matches!(&r.peer, PeerChoice::CrossFamily(p) if p.carrier != "copilot"), "{:?}", r.peer);

        let ov = Overrides::parse_toml("[pin]\nbug_hunt = \"copilot/gpt-6.1-terra\"\n").unwrap();
        let p = bug_hunt_with(&inv, &ov, &[("copilot", 99)]).primary.expect("pinned primary");
        assert!(p.pinned);
        assert_eq!(p.carrier, "copilot");
    }

    #[test]
    fn p_pinned_hard_capped_primary_is_not_reused_as_same_family_peer() {
        let inv = inv_with(&["claude"]);
        let ov = Overrides::parse_toml("[pin]\nbug_hunt = \"claude/claude-sonnet-5-6\"\n").unwrap();
        let r = bug_hunt_with(&inv, &ov, &[("claude", 92)]);
        assert!(r.primary.expect("pinned primary").pinned);
        assert_eq!(r.peer, PeerChoice::None);

        let under = bug_hunt_with(&inv, &ov, &[("claude", 91)]);
        assert!(matches!(under.peer, PeerChoice::SameFamilyOnly { .. }), "{:?}", under.peer);
    }
}
