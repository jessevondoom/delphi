//! Quota readings (`specs/051` §6): what a vendor's own meter says about a seat, without a model call.
//!
//! The two meters are different kinds. Codex reports a **percentage of a window** (its length and reset time, never the absolute
//! allowance); Copilot reports an **absolute pool** (and lags). So a [`Reading`] has every field optional, and a missing one is
//! *unknown*, not empty. Nothing here branches on a plan name: `free`, `business` and the rest are shown, never decided on.
//!
//! The readers are read-only: Codex's `app-server --stdio` (`account/rateLimits/read`) and, only when the operator turned it on, the
//! account endpoint behind Copilot's own CLI, read through `gh`. Neither starts a model turn.

use delphi_adapter::exhaust::Exhaustion;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

/// `(exit code, stdout)` of a command, or `None` when it could not be started.
pub type CliOutput = Option<(i32, String)>;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Reading {
    /// The vendor's own plan label, shown and never branched on.
    pub plan: Option<String>,
    /// Share of the window or pool used, 0 to 1.
    pub used_fraction: Option<f64>,
    pub remaining: Option<f64>,
    pub entitlement: Option<f64>,
    /// What `remaining` and `entitlement` count (`credits`).
    pub unit: Option<String>,
    pub window_mins: Option<i64>,
    /// Unix seconds.
    pub resets_at: Option<i64>,
    /// The vendor's own reason, when it says the limit is reached.
    pub reached: Option<String>,
    /// Whether going past the pool is billed to the account instead of stopping (Copilot).
    pub overage_ok: Option<bool>,
}

/// Codex's `account/rateLimits/read` result (`{ordinaryUsageAllowed, rateLimits: {primary: {usedPercent, windowDurationMins,
/// resetsAt}, planType, rateLimitReachedType, spendControlReached}}`).
pub fn codex_reading(v: &Value) -> Option<Reading> {
    let rl = v.get("rateLimits").filter(|r| r.is_object())?;
    let p = &rl["primary"];
    let reached = rl["rateLimitReachedType"].as_str().map(String::from).or_else(|| (rl["spendControlReached"] == true).then(|| "spend_control_reached".into())).or_else(|| (v["ordinaryUsageAllowed"] == false).then(|| "usage_not_allowed".into()));
    Some(Reading {
        plan: rl["planType"].as_str().map(String::from),
        used_fraction: p["usedPercent"].as_f64().map(|x| (x / 100.0).clamp(0.0, 1.0)),
        window_mins: p["windowDurationMins"].as_i64(),
        resets_at: p["resetsAt"].as_i64(),
        reached,
        ..Default::default()
    })
}

/// The account endpoint behind Copilot's own CLI (`quota_snapshots.premium_interactions`, `copilot_plan`, `quota_reset_date_utc`).
/// An `unlimited` pool has no fraction and no remainder.
pub fn copilot_reading(v: &Value) -> Option<Reading> {
    let q = v.get("quota_snapshots")?.get("premium_interactions").filter(|q| q.is_object())?;
    let unlimited = q["unlimited"] == true;
    let (entitlement, remaining) = (q["entitlement"].as_f64(), q["remaining"].as_f64());
    let used_fraction = if unlimited {
        None
    } else {
        q["percent_remaining"].as_f64().map(|p| (1.0 - p / 100.0).clamp(0.0, 1.0)).or_else(|| entitlement.zip(remaining).filter(|(e, _)| *e > 0.0).map(|(e, r)| (1.0 - r / e).clamp(0.0, 1.0)))
    };
    let overage_ok = q["overage_permitted"].as_bool();
    let reached = (!unlimited && remaining.is_some_and(|r| r <= 0.0) && entitlement.is_some_and(|e| e > 0.0)).then(|| "pool_used_up".to_string());
    Some(Reading {
        plan: v["copilot_plan"].as_str().map(String::from),
        used_fraction,
        remaining: if unlimited { None } else { remaining },
        entitlement: if unlimited { None } else { entitlement },
        unit: (!unlimited).then(|| "credits".to_string()),
        resets_at: v["quota_reset_date_utc"].as_str().or_else(|| v["quota_reset_date"].as_str()).and_then(parse_utc),
        reached,
        overage_ok,
        ..Default::default()
    })
}

/// `YYYY-MM-DD` with an optional `Thh:mm:ss[.fff]Z`, as Unix seconds. Offsets other than `Z` are not read (the vendor sends UTC).
fn parse_utc(s: &str) -> Option<i64> {
    let (date, time) = s.split_once('T').unwrap_or((s, "00:00:00"));
    let mut d = date.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    if !(1..=12).contains(&m) || !(1..=31).contains(&day) {
        return None;
    }
    let mut t = time.trim_end_matches('Z').split(':').map(|x| x.split('.').next().and_then(|n| n.parse::<i64>().ok()));
    let (hh, mm, ss) = (t.next().flatten().unwrap_or(0), t.next().flatten().unwrap_or(0), t.next().flatten().unwrap_or(0));
    // Days from the civil date (Howard Hinnant's algorithm), then the time of day.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146_097 + doe - 719_468) * 86_400 + hh * 3600 + mm * 60 + ss)
}

/// One line for `delphi doctor`: what the meter says, and what it does not.
pub fn describe(r: &Reading, now: i64) -> String {
    let mut parts = Vec::new();
    parts.push(match &r.plan {
        Some(p) => format!("{} plan", p.replace('_', " ")),
        None => "plan not reported".into(),
    });
    match (r.used_fraction, r.entitlement, r.remaining, r.window_mins) {
        (Some(u), Some(e), Some(rem), _) => parts.push(format!("{:.0}% of {:.0} {} used ({:.0} left)", u * 100.0, e, r.unit.as_deref().unwrap_or("units"), rem)),
        (Some(u), _, _, Some(w)) => parts.push(format!("{:.0}% of a {}-day window used (the allowance itself is not disclosed)", u * 100.0, (w as f64 / 1440.0).round())),
        (Some(u), ..) => parts.push(format!("{:.0}% used", u * 100.0)),
        (None, ..) => parts.push("no usage figure (unlimited, or not reported)".into()),
    }
    if let Some(t) = r.resets_at {
        parts.push(if t > now { format!("resets in {}", crate::pool::fmt_secs(t - now)) } else { "reset time has passed".into() });
    }
    match r.overage_ok {
        Some(true) => parts.push("going past the pool is billed, not stopped".into()),
        Some(false) => parts.push("the pool is a hard limit".into()),
        None => {}
    }
    if let Some(why) = &r.reached {
        parts.push(format!("LIMIT REACHED ({})", why));
    }
    parts.join("; ")
}

/// Whether the meter says Delphi should treat the seat as out. A pool that bills on overage is not out: the spend continues, and
/// whether that is acceptable is the operator's, not an exhaustion.
pub fn exhaustion(r: &Reading) -> Option<Exhaustion> {
    let why = r.reached.as_ref()?;
    if r.overage_ok == Some(true) {
        return None;
    }
    Some(Exhaustion { reason: format!("the account's own meter reports its limit reached ({})", why), reset_at: r.resets_at, raw: why.clone() })
}

/// Ask `codex app-server --stdio` for the account's rate limits, with no model call and no attachment to the operator's shared
/// server. `None` if it cannot be started, does not answer within `timeout`, or answers something else.
pub fn read_codex(program: &str, timeout: Duration) -> Option<Value> {
    let mut child = Command::new(program).args(["app-server", "--stdio"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut stdin = child.stdin.take()?;
    let stdout = child.stdout.take()?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Ok(v) = serde_json::from_str::<Value>(&line) {
                if tx.send(v).is_err() {
                    break;
                }
            }
        }
    });
    let send = |stdin: &mut std::process::ChildStdin, v: Value| writeln!(stdin, "{}", v).and_then(|_| stdin.flush());
    let mut out = None;
    if send(&mut stdin, json!({"id": 1, "method": "initialize", "params": {"clientInfo": {"name": "delphi", "version": env!("CARGO_PKG_VERSION")}}})).is_ok() {
        let deadline = std::time::Instant::now() + timeout;
        let mut asked = false;
        while let Some(left) = deadline.checked_duration_since(std::time::Instant::now()) {
            let Ok(m) = rx.recv_timeout(left) else { break };
            match m["id"].as_i64() {
                Some(1) if !asked => {
                    asked = true;
                    if send(&mut stdin, json!({"method": "initialized"})).and_then(|_| send(&mut stdin, json!({"id": 2, "method": "account/rateLimits/read"}))).is_err() {
                        break;
                    }
                }
                Some(2) => {
                    out = m.get("result").cloned();
                    break;
                }
                _ => {}
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    out
}

/// The account endpoint behind Copilot's CLI, read with the operator's `gh` token (a credential Delphi does not otherwise hold, and
/// an undocumented endpoint: it is opt-in, `[harness.copilot] quota_source = "gh"`, and read-only).
pub fn read_copilot_via_gh(run: &dyn Fn(&str, &[&str]) -> CliOutput) -> Option<Value> {
    let (code, out) = run("gh", &["api", "/copilot_internal/user"])?;
    if code != 0 {
        return None;
    }
    serde_json::from_str(&out).ok()
}

// ---- `specs/149` §3: one meter shape for every carrier ----

/// One window of a vendor's meter: a share used (unknown when the vendor gives none) and when it resets.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Window {
    /// `session`, `five_hour`, `weekly`, `monthly` or `pool`.
    pub name: String,
    /// The vendor's own grouping of models (`Gemini Models`), or `all`.
    pub scope: String,
    /// 0 to 1; `None` is unknown, never empty.
    pub used_fraction: Option<f64>,
    /// Unix seconds.
    pub resets_at: Option<i64>,
    /// The vendor's own reason, when it says the limit is reached.
    pub reached: Option<String>,
}

/// What a carrier's meter says: its windows, and whether going past them is billed.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Meter {
    pub carrier: String,
    /// The vendor's own plan label, shown and never branched on.
    pub plan: Option<String>,
    pub windows: Vec<Window>,
    /// `Some(true)` when going past the windows is billed instead of stopping.
    pub overage_ok: Option<bool>,
    /// Where the figures came from: `account endpoint`, `agy usage`, `last run`.
    pub source: String,
}

impl Meter {
    /// The window with the highest known use among those covering `scope` (a group name, or any `all` window). `None` when no
    /// covering window has a figure: unknown.
    pub fn tightest(&self, scope: Option<&str>) -> Option<&Window> {
        self.windows
            .iter()
            .filter(|w| w.used_fraction.is_some() && (w.scope == "all" || scope.is_some_and(|s| w.scope == s)))
            .max_by(|a, b| a.used_fraction.partial_cmp(&b.used_fraction).unwrap_or(std::cmp::Ordering::Equal))
    }

    /// The tightest window's use in percent, `None` when no window has a figure.
    pub fn used_pct(&self) -> Option<u32> {
        self.tightest(None).and_then(|w| w.used_fraction).map(|u| (u * 100.0).round().clamp(0.0, 100.0) as u32)
    }

    /// A reached window that covers every model, not billable overage: the pair rests until it resets (`specs/149` §5). A window
    /// scoped to one model group rests nothing, since other models on the carrier still serve.
    pub fn exhaustion(&self) -> Option<Exhaustion> {
        if self.overage_ok == Some(true) {
            return None;
        }
        let w = self.windows.iter().find(|w| w.scope == "all" && w.reached.is_some())?;
        let why = w.reached.clone()?;
        Some(Exhaustion { reason: format!("the account's own meter reports its {} window reached ({})", w.name.replace('_', " "), why), reset_at: w.resets_at, raw: why })
    }

    /// The one-window meters of Codex and Copilot, in the shared shape.
    pub fn from_reading(carrier: &str, r: &Reading, source: &str) -> Meter {
        let name = match r.window_mins {
            Some(m) if m >= 40_000 => "monthly",
            Some(m) if m >= 9_000 => "weekly",
            Some(m) if m >= 250 => "five_hour",
            Some(_) => "session",
            None => "pool",
        };
        Meter {
            carrier: carrier.into(),
            plan: r.plan.clone(),
            windows: vec![Window { name: name.into(), scope: "all".into(), used_fraction: r.used_fraction, resets_at: r.resets_at, reached: r.reached.clone() }],
            overage_ok: r.overage_ok,
            source: source.into(),
        }
    }
}

/// `agy usage`: tab-separated `<group>\t<window>\t<percent remaining>\t<reset UTC time or empty>`. A line that does not fit is skipped.
/// An empty reset means the window is full and has not started.
pub fn agy_meter(text: &str) -> Option<Meter> {
    let mut windows = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').map(str::trim).collect();
        if f.len() < 3 {
            continue;
        }
        let name = match f[1] {
            w if w.starts_with("Weekly") => "weekly",
            w if w.starts_with("Five Hour") => "five_hour",
            _ => continue,
        };
        let Some(left) = f[2].strip_suffix('%').and_then(|p| p.trim().parse::<f64>().ok()).filter(|p| (0.0..=100.0).contains(p)) else { continue };
        let reached = (left <= 0.0).then(|| "window_used_up".to_string());
        windows.push(Window { name: name.into(), scope: f[0].into(), used_fraction: Some((1.0 - left / 100.0).clamp(0.0, 1.0)), resets_at: f.get(3).and_then(|t| parse_utc(t)), reached });
    }
    (!windows.is_empty()).then(|| Meter { carrier: "agy".into(), windows, source: "agy usage".into(), ..Default::default() })
}

/// Anthropic's OAuth usage body (`five_hour`, `seven_day`, `seven_day_opus`, `seven_day_sonnet`: `utilization` 0 to 100, `resets_at`;
/// `extra_usage.is_enabled`). Unofficial: an unknown field is ignored, and a body with none of the known windows is no reading.
pub fn claude_oauth_meter(v: &Value) -> Option<Meter> {
    let mut windows = Vec::new();
    for (key, name, scope) in [("five_hour", "five_hour", "all"), ("seven_day", "weekly", "all"), ("seven_day_opus", "weekly", "opus"), ("seven_day_sonnet", "weekly", "sonnet")] {
        let w = &v[key];
        let Some(u) = w["utilization_precise"].as_f64().or_else(|| w["utilization"].as_f64()) else { continue };
        let used = (u / 100.0).clamp(0.0, 1.0);
        windows.push(Window { name: name.into(), scope: scope.into(), used_fraction: Some(used), resets_at: w["resets_at"].as_str().and_then(parse_utc), reached: (used >= 1.0).then(|| "window_used_up".to_string()) });
    }
    (!windows.is_empty()).then(|| Meter { carrier: "claude".into(), windows, overage_ok: v["extra_usage"]["is_enabled"].as_bool(), source: "account endpoint (unofficial)".into(), ..Default::default() })
}

/// The `rate_limit_event` a Claude span already emits (`unifiedWindows.five_hour|seven_day`: `utilization` 0 to 1, `resetsAt` seconds).
/// No extra call: the figures are as old as the run that produced them.
pub fn claude_stream_meter(ev: &Value) -> Option<Meter> {
    let uw = ev.get("rate_limit_info")?.get("unifiedWindows")?;
    let mut windows = Vec::new();
    for (key, name) in [("five_hour", "five_hour"), ("seven_day", "weekly")] {
        let Some(u) = uw[key]["utilization"].as_f64() else { continue };
        let used = u.clamp(0.0, 1.0);
        windows.push(Window { name: name.into(), scope: "all".into(), used_fraction: Some(used), resets_at: uw[key]["resetsAt"].as_i64(), reached: (uw[key]["status"].as_str() == Some("rejected")).then(|| "rejected".to_string()) });
    }
    (!windows.is_empty()).then(|| Meter { carrier: "claude".into(), windows, source: "last run".into(), ..Default::default() })
}

/// One line for `delphi doctor` per meter: every window with its share and reset, the tightest first.
pub fn describe_meter(m: &Meter, now: i64) -> String {
    let mut ws: Vec<&Window> = m.windows.iter().collect();
    ws.sort_by(|a, b| b.used_fraction.partial_cmp(&a.used_fraction).unwrap_or(std::cmp::Ordering::Equal));
    let mut parts: Vec<String> = ws
        .iter()
        .map(|w| {
            let used = w.used_fraction.map(|u| format!("{:.0}% used", u * 100.0)).unwrap_or_else(|| "no figure".into());
            let scope = if w.scope == "all" { String::new() } else { format!(" ({})", w.scope) };
            let reset = match w.resets_at {
                Some(t) if t > now => format!(", resets in {}", crate::pool::fmt_secs(t - now)),
                Some(_) => ", reset time has passed".into(),
                None => String::new(),
            };
            format!("{}{}: {}{}", w.name.replace('_', " "), scope, used, reset)
        })
        .collect();
    if let Some(p) = &m.plan {
        parts.insert(0, format!("{} plan", p.replace('_', " ")));
    }
    if let Some(w) = m.windows.iter().find_map(|w| w.reached.as_ref()) {
        parts.push(format!("LIMIT REACHED ({})", w));
    }
    match m.overage_ok {
        Some(true) => parts.push("going past is billed, not stopped".into()),
        Some(false) => parts.push("a hard limit".into()),
        None => {}
    }
    format!("{} [{}]", parts.join("; "), m.source)
}

/// `agy usage`, with no model call and no credential.
pub fn read_agy(run: &dyn Fn(&str, &[&str]) -> CliOutput) -> Option<Meter> {
    let (code, out) = run("agy", &["usage"])?;
    if code != 0 {
        return None;
    }
    agy_meter(&out)
}

/// What one request to the usage endpoint came back as. The token is never part of it.
#[derive(Debug, Clone, PartialEq)]
pub enum UsageFetch {
    Body(String),
    /// 401 or 403: the login is expired or not allowed. Delphi never refreshes it.
    Unauthorized,
    /// 429, with the `Retry-After` seconds when sent.
    RateLimited(Option<u64>),
    Failed,
}

/// Why a Claude read gave no meter, for the doctor line. None of these carries the token.
#[derive(Debug, Clone, PartialEq)]
pub enum ClaudeRead {
    Meter(Meter),
    NoLogin,
    Unauthorized,
    RateLimited(Option<u64>),
    Unreadable,
}

/// The Claude usage read (`specs/149` §4.2). The token is fetched for this one request and dropped; `get` receives it and returns
/// only the outcome, so nothing here logs, stores or returns it.
pub fn read_claude(token: &dyn Fn() -> Option<String>, get: &dyn Fn(&str) -> UsageFetch) -> ClaudeRead {
    let Some(t) = token() else { return ClaudeRead::NoLogin };
    match get(&t) {
        UsageFetch::Body(b) => serde_json::from_str::<Value>(&b).ok().and_then(|v| claude_oauth_meter(&v)).map_or(ClaudeRead::Unreadable, ClaudeRead::Meter),
        UsageFetch::Unauthorized => ClaudeRead::Unauthorized,
        UsageFetch::RateLimited(s) => ClaudeRead::RateLimited(s),
        UsageFetch::Failed => ClaudeRead::Unreadable,
    }
}

/// The access token out of Claude's credential JSON (`claudeAiOauth.accessToken`).
fn token_from_credentials(json: &str) -> Option<String> {
    serde_json::from_str::<Value>(json).ok()?["claudeAiOauth"]["accessToken"].as_str().filter(|t| !t.is_empty()).map(String::from)
}

/// Claude's own login token: the macOS Keychain item `Claude Code-credentials`, else `~/.claude/.credentials.json`. Read-only;
/// the credential store is never written.
pub fn claude_token() -> Option<String> {
    if cfg!(target_os = "macos") {
        if let Ok(o) = Command::new("security").args(["find-generic-password", "-s", "Claude Code-credentials", "-w"]).stdin(Stdio::null()).stderr(Stdio::null()).output() {
            if o.status.success() {
                if let Some(t) = token_from_credentials(String::from_utf8_lossy(&o.stdout).trim()) {
                    return Some(t);
                }
            }
        }
    }
    let home = std::env::var_os("HOME")?;
    token_from_credentials(&std::fs::read_to_string(std::path::Path::new(&home).join(".claude/.credentials.json")).ok()?)
}

/// One GET of the usage endpoint. The token goes only into the `Authorization` header of this request, to `api.anthropic.com`.
pub fn fetch_claude_usage(token: &str, timeout: Duration) -> UsageFetch {
    let Ok(client) = reqwest::blocking::Client::builder().timeout(timeout).build() else { return UsageFetch::Failed };
    let Ok(resp) = client.get("https://api.anthropic.com/api/oauth/usage").header("Authorization", format!("Bearer {}", token)).header("anthropic-beta", "oauth-2025-04-20").send() else { return UsageFetch::Failed };
    match resp.status().as_u16() {
        200 => resp.text().map(UsageFetch::Body).unwrap_or(UsageFetch::Failed),
        401 | 403 => UsageFetch::Unauthorized,
        429 => UsageFetch::RateLimited(resp.headers().get("retry-after").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok())),
        _ => UsageFetch::Failed,
    }
}

// ---- `specs/149` §4.5-4.6: the cache and its refresh ----

/// The default `[quota] max_age_secs`: a meter older than this is stale.
pub const MAX_AGE_SECS: i64 = 600;
/// How long a Claude read rests after a 429 that sent no `Retry-After`.
const BACKOFF_SECS: i64 = 600;

/// One carrier's last meter and when it was read. Derived data: no credential, account id or email is ever put in it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Cached {
    pub meter: Meter,
    pub read_at: i64,
}

/// `local/quota.json`: per carrier (`agy`, `claude`, `codex`, `copilot`) the last meter, and for Claude when it may be asked again.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct Cache {
    #[serde(default)]
    pub meters: std::collections::BTreeMap<String, Cached>,
    #[serde(default)]
    pub backoff_until: std::collections::BTreeMap<String, i64>,
}

/// What a refresh may read: the carriers with a configured endpoint, and the two operator opt-ins.
#[derive(Debug, Clone, Copy, Default)]
pub struct Wants {
    pub agy: bool,
    pub codex: bool,
    pub copilot_gh: bool,
    pub claude_oauth: bool,
}

/// The carrier an endpoint rides, as the cache names it: a harness endpoint's harness (`claude` when unset); `None` for an API endpoint.
pub fn carrier_of(e: &delphi_adapter::config::Endpoint) -> Option<&str> {
    (e.path == delphi_adapter::config::AccessPath::Harness).then(|| e.harness.as_deref().unwrap_or("claude"))
}

/// What to read for a configuration: the carriers with an allowed endpoint, and the two operator opt-ins.
pub fn wants_of(cfg: &delphi_adapter::config::Config) -> Wants {
    let has = |c: &str| cfg.endpoints.iter().any(|e| cfg.is_allowed(&e.id) && carrier_of(e) == Some(c));
    let opt = |c: &str, v: &str| cfg.harness.get(c).and_then(|h| h.quota_source.as_deref()) == Some(v);
    Wants { agy: has("agy"), codex: has("codex"), copilot_gh: has("copilot") && opt("copilot", "gh"), claude_oauth: has("claude") && opt("claude", "oauth") }
}

pub fn cache_path(local_dir: &std::path::Path) -> std::path::PathBuf {
    local_dir.join("quota.json")
}

impl Cache {
    pub fn load(local_dir: &std::path::Path) -> Cache {
        std::fs::read_to_string(cache_path(local_dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, local_dir: &std::path::Path) -> std::io::Result<()> {
        std::fs::create_dir_all(local_dir)?;
        let path = cache_path(local_dir);
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self).unwrap_or_default())?;
        std::fs::rename(tmp, path)
    }

    /// The meter, with its age in seconds, when one is cached.
    pub fn get(&self, carrier: &str, now: i64) -> Option<(&Meter, i64)> {
        self.meters.get(carrier).map(|c| (&c.meter, (now - c.read_at).max(0)))
    }

    /// A meter young enough for routing to use; a stale one is shown with its age and never used.
    pub fn fresh(&self, carrier: &str, now: i64, max_age: i64) -> Option<&Meter> {
        self.get(carrier, now).filter(|(_, age)| *age <= max_age).map(|(m, _)| m)
    }

    /// Whether `carrier` is due: wanted, not resting after a 429, and either unread or older than `max_age`.
    fn due(&self, carrier: &str, now: i64, max_age: i64) -> bool {
        self.backoff_until.get(carrier).is_none_or(|t| *t <= now) && self.get(carrier, now).is_none_or(|(_, age)| age >= max_age)
    }

    fn put(&mut self, carrier: &str, meter: Meter, now: i64) {
        self.meters.insert(carrier.into(), Cached { meter, read_at: now });
    }

    /// Record a Claude stream `rate_limit_event` (`specs/149` §4.3) unless a fresher account-endpoint read is held.
    pub fn record_claude_stream(&mut self, ev: &Value, now: i64) {
        let Some(m) = claude_stream_meter(ev) else { return };
        let keep = self.get("claude", now).is_some_and(|(held, age)| held.source != "last run" && age < MAX_AGE_SECS);
        if !keep {
            self.put("claude", m, now);
        }
    }
}

/// Read what is due (all of it when `force`) and update the cache in memory. The readers are the ones `delphi doctor` uses; none calls
/// a model. Returns the carriers read.
#[allow(clippy::too_many_arguments)]
pub fn refresh(cache: &mut Cache, wants: Wants, now: i64, max_age: i64, force: bool, run: &dyn Fn(&str, &[&str]) -> CliOutput, claude: &dyn Fn() -> ClaudeRead, codex: &dyn Fn() -> Option<Value>) -> Vec<&'static str> {
    let due = |c: &Cache, k: &str| force && c.backoff_until.get(k).is_none_or(|t| *t <= now) || c.due(k, now, max_age);
    let mut read = Vec::new();
    if wants.agy && due(cache, "agy") {
        if let Some(m) = read_agy(run) {
            cache.put("agy", m, now);
            read.push("agy");
        }
    }
    if wants.codex && due(cache, "codex") {
        if let Some(r) = codex().and_then(|v| codex_reading(&v)) {
            cache.put("codex", Meter::from_reading("codex", &r, "account endpoint"), now);
            read.push("codex");
        }
    }
    if wants.copilot_gh && due(cache, "copilot") {
        if let Some(r) = read_copilot_via_gh(run).and_then(|v| copilot_reading(&v)) {
            cache.put("copilot", Meter::from_reading("copilot", &r, "account endpoint"), now);
            read.push("copilot");
        }
    }
    if wants.claude_oauth && due(cache, "claude") {
        match claude() {
            ClaudeRead::Meter(m) => {
                cache.put("claude", m, now);
                read.push("claude");
            }
            ClaudeRead::RateLimited(s) => {
                cache.backoff_until.insert("claude".into(), now + s.map_or(BACKOFF_SECS, |s| s as i64));
            }
            _ => {}
        }
    }
    read
}

/// A carrier's headroom for display: the tightest window's share left, and the age of the reading. `about`, never exact.
pub fn headroom_line(cache: &Cache, carrier: &str, now: i64, max_age: i64) -> Option<String> {
    let (m, age) = cache.get(carrier, now)?;
    let stale = if age > max_age { " (stale)" } else { "" };
    let ago = format!("read {} ago{}", crate::pool::fmt_secs(age), stale);
    let tightest = m.windows.iter().filter(|w| w.used_fraction.is_some()).max_by(|a, b| a.used_fraction.partial_cmp(&b.used_fraction).unwrap_or(std::cmp::Ordering::Equal));
    Some(match tightest {
        Some(w) => format!("about {:.0}% of the {} window left, {}", ((1.0 - w.used_fraction.unwrap_or(0.0)) * 100.0).max(0.0), w.name.replace('_', " "), ago),
        None => format!("no figure, {}", ago),
    })
}

/// Record a stream `rate_limit_event` seen in a span into `<local_dir>/quota.json`. Best effort: a failed write is not an error.
pub fn record_stream(local_dir: &std::path::Path, ev: &Value) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let mut c = Cache::load(local_dir);
    c.record_claude_stream(ev, now);
    let _ = c.save(local_dir);
}

/// `std::process` runner for the readers that run a CLI, with no input and no stderr.
pub fn run_cli(program: &str, args: &[&str]) -> CliOutput {
    let out = Command::new(program).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    Some((out.status.code().unwrap_or(-1), String::from_utf8_lossy(&out.stdout).into_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A trimmed `account/rateLimits/read` result from `codex-cli 0.165.0` on a Free plan (`specs/051` §6.1).
    fn codex_sample() -> Value {
        serde_json::from_str(r#"{"ordinaryUsageAllowed":true,"rateLimits":{"limitId":"codex","primary":{"usedPercent":0,"windowDurationMins":43200,"resetsAt":1795765748},"secondary":null,"credits":{"hasCredits":false,"unlimited":false,"balance":null},"spendControlReached":false,"planType":"free","rateLimitReachedType":null}}"#).unwrap()
    }

    /// A trimmed `/copilot_internal/user` body for an organization-granted Business seat.
    fn copilot_sample() -> Value {
        serde_json::from_str(r#"{"copilot_plan":"business","quota_reset_date_utc":"2026-11-01T00:00:00.000Z","quota_snapshots":{"chat":{"unlimited":true},"premium_interactions":{"entitlement":100000,"remaining":99000,"percent_remaining":99.0,"overage_permitted":true,"unlimited":false}}}"#).unwrap()
    }

    #[test]
    fn a_codex_reading_is_a_percent_of_a_window_with_no_allowance() {
        let r = codex_reading(&codex_sample()).unwrap();
        assert_eq!((r.plan.as_deref(), r.used_fraction, r.window_mins, r.resets_at), (Some("free"), Some(0.0), Some(43_200), Some(1_795_765_748)));
        assert!(r.entitlement.is_none() && r.remaining.is_none() && r.reached.is_none());
        let d = describe(&r, 1_793_000_000);
        assert!(d.contains("free plan") && d.contains("0% of a 30-day window") && d.contains("not disclosed") && d.contains("resets in"), "{}", d);
        assert!(exhaustion(&r).is_none());
        assert!(codex_reading(&json!({})).is_none() && codex_reading(&json!("x")).is_none());
    }

    #[test]
    fn codex_says_why_a_limit_is_reached_and_that_is_an_exhaustion_with_the_reset_time() {
        let mut v = codex_sample();
        v["rateLimits"]["primary"]["usedPercent"] = json!(100);
        v["rateLimits"]["rateLimitReachedType"] = json!("rate_limit_reached");
        let r = codex_reading(&v).unwrap();
        assert_eq!(r.used_fraction, Some(1.0));
        let x = exhaustion(&r).unwrap();
        assert!(x.reason.contains("rate_limit_reached") && x.reset_at == Some(1_795_765_748), "{:?}", x);
        // Spend control and a refused "ordinary usage" are the same kind of answer.
        let mut w = codex_sample();
        w["rateLimits"]["spendControlReached"] = json!(true);
        assert_eq!(codex_reading(&w).unwrap().reached.as_deref(), Some("spend_control_reached"));
        let mut z = codex_sample();
        z["ordinaryUsageAllowed"] = json!(false);
        assert_eq!(codex_reading(&z).unwrap().reached.as_deref(), Some("usage_not_allowed"));
    }

    #[test]
    fn a_copilot_reading_is_an_absolute_pool_and_a_pool_that_bills_past_its_end_is_not_an_exhaustion() {
        let r = copilot_reading(&copilot_sample()).unwrap();
        assert_eq!((r.plan.as_deref(), r.entitlement, r.remaining, r.unit.as_deref(), r.overage_ok), (Some("business"), Some(100_000.0), Some(99_000.0), Some("credits"), Some(true)));
        assert!((r.used_fraction.unwrap() - 0.01).abs() < 1e-9);
        assert_eq!(r.resets_at, Some(1_793_491_200), "2026-11-01T00:00:00Z");
        let d = describe(&r, 1_793_000_000);
        assert!(d.contains("business plan") && d.contains("1% of 100000 credits used (99000 left)") && d.contains("billed, not stopped"), "{}", d);
        let mut v = copilot_sample();
        v["quota_snapshots"]["premium_interactions"]["remaining"] = json!(0);
        v["quota_snapshots"]["premium_interactions"]["percent_remaining"] = json!(0.0);
        let spent = copilot_reading(&v).unwrap();
        assert_eq!(spent.reached.as_deref(), Some("pool_used_up"));
        assert!(exhaustion(&spent).is_none(), "overage is permitted: the spend continues, which is the operator's call");
        v["quota_snapshots"]["premium_interactions"]["overage_permitted"] = json!(false);
        assert!(exhaustion(&copilot_reading(&v).unwrap()).unwrap().reason.contains("pool_used_up"));
    }

    #[test]
    fn an_unlimited_or_missing_pool_is_unknown_not_empty() {
        let mut v = copilot_sample();
        v["quota_snapshots"]["premium_interactions"] = json!({"unlimited": true, "entitlement": 0, "remaining": 0});
        let r = copilot_reading(&v).unwrap();
        assert!(r.used_fraction.is_none() && r.remaining.is_none() && r.reached.is_none(), "{:?}", r);
        assert!(describe(&r, 0).contains("no usage figure"));
        assert!(copilot_reading(&json!({"copilot_plan": "free"})).is_none(), "no snapshot: no reading");
    }

    #[test]
    fn dates_convert_to_unix_seconds() {
        assert_eq!(parse_utc("1970-01-01"), Some(0));
        assert_eq!(parse_utc("2026-11-01T00:00:00.000Z"), Some(1_793_491_200));
        assert_eq!(parse_utc("2024-03-01T12:30:15Z"), Some(1_709_296_215));
        assert_eq!(parse_utc("2026-13-01"), None);
        assert_eq!(parse_utc("soon"), None);
    }

    #[test]
    fn the_gh_reader_returns_json_only_on_success() {
        let ok = |_: &str, a: &[&str]| -> Option<(i32, String)> {
            assert_eq!(a, ["api", "/copilot_internal/user"]);
            Some((0, copilot_sample().to_string()))
        };
        assert!(read_copilot_via_gh(&ok).is_some());
        assert!(read_copilot_via_gh(&|_: &str, _: &[&str]| Some((1, "{}".into()))).is_none());
        assert!(read_copilot_via_gh(&|_: &str, _: &[&str]| None).is_none());
        assert!(read_copilot_via_gh(&|_: &str, _: &[&str]| Some((0, "not json".into()))).is_none());
    }

    #[test]
    fn the_codex_reader_speaks_the_handshake_and_gives_up_on_silence() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let prog = d.path().join("fake-codex");
        // Answers the initialize, then the rate-limit read, the way `app-server --stdio` does; the id of each is echoed.
        let body = "#!/bin/sh\nread a\necho '{\"id\":1,\"result\":{}}'\nread b\nread c\necho '{\"id\":2,\"result\":{\"rateLimits\":{\"primary\":{\"usedPercent\":12,\"windowDurationMins\":300,\"resetsAt\":1795000000},\"planType\":\"plus\"}}}'\n";
        std::fs::write(&prog, body).unwrap();
        std::fs::set_permissions(&prog, std::fs::Permissions::from_mode(0o755)).unwrap();
        let v = read_codex(&prog.display().to_string(), Duration::from_secs(10)).expect("a result");
        let r = codex_reading(&v).unwrap();
        assert_eq!((r.plan.as_deref(), r.used_fraction, r.window_mins), (Some("plus"), Some(0.12), Some(300)));
        let silent = d.path().join("silent-codex");
        std::fs::write(&silent, "#!/bin/sh\nsleep 30\n").unwrap();
        std::fs::set_permissions(&silent, std::fs::Permissions::from_mode(0o755)).unwrap();
        let t = std::time::Instant::now();
        assert!(read_codex(&silent.display().to_string(), Duration::from_millis(400)).is_none());
        assert!(t.elapsed() < Duration::from_secs(5), "it gave up at the timeout");
        assert!(read_codex("/nonexistent/codex", Duration::from_secs(1)).is_none());
    }

    const AGY: &str = "Gemini Models\tWeekly Limit Remaining\t32%\t2026-12-13T01:22:10Z\nGemini Models\tFive Hour Limit Remaining\t32%\t2026-12-09T17:27:42Z\nClaude and GPT models\tWeekly Limit Remaining\t50%\t2026-12-16T04:40:35Z\nClaude and GPT models\tFive Hour Limit Remaining\t100%\t\nnoise line\nGemini Models\tWeekly Limit Remaining\tmany%\t\n";

    #[test]
    fn agy_usage_is_two_groups_of_two_windows_and_a_bad_line_is_skipped() {
        let m = agy_meter(AGY).unwrap();
        assert_eq!(m.windows.len(), 4);
        let g = &m.windows[0];
        assert_eq!((g.name.as_str(), g.scope.as_str(), g.resets_at), ("weekly", "Gemini Models", parse_utc("2026-12-13T01:22:10Z")));
        assert!((g.used_fraction.unwrap() - 0.68).abs() < 1e-9);
        assert_eq!((m.windows[3].used_fraction, m.windows[3].resets_at), (Some(0.0), None), "a full window has no reset");
        assert_eq!(m.tightest(Some("Gemini Models")).unwrap().used_fraction.map(|f| (f * 100.0).round()), Some(68.0));
        assert_eq!(m.tightest(Some("Claude and GPT models")).unwrap().name, "weekly");
        assert!(m.tightest(Some("other group")).is_none(), "a model with no mapped group has no figure");
        assert!(agy_meter("").is_none() && agy_meter("not a table\n").is_none());
        let used_up = agy_meter("G\tWeekly Limit Remaining\t0%\t2026-12-13T01:22:10Z").unwrap();
        assert_eq!(used_up.windows[0].reached.as_deref(), Some("window_used_up"));
        assert!(describe_meter(&m, 1_796_000_000).contains("[agy usage]"));
    }

    fn claude_body() -> Value {
        json!({"five_hour": {"utilization": 0.0, "utilization_precise": 0.0, "resets_at": "2026-12-09T19:30:00.017631+00:00"},
               "seven_day": {"utilization": 99.0, "utilization_precise": 98.2, "resets_at": "2026-12-11T13:00:00.017653+00:00"},
               "seven_day_opus": null, "tangelo": null, "extra_usage": {"is_enabled": false, "disabled_reason": "out_of_credits"}})
    }

    #[test]
    fn the_claude_usage_body_is_scaled_to_a_fraction_and_unknown_fields_are_ignored() {
        let m = claude_oauth_meter(&claude_body()).unwrap();
        assert_eq!(m.windows.len(), 2);
        assert!((m.windows[1].used_fraction.unwrap() - 0.982).abs() < 1e-9, "utilization_precise wins");
        assert_eq!(m.windows[1].resets_at, Some(1_796_994_000), "2026-12-11T13:00:00Z");
        assert_eq!(m.overage_ok, Some(false));
        assert_eq!(m.tightest(None).unwrap().name, "weekly");
        let d = describe_meter(&m, 1_796_900_000);
        assert!(d.starts_with("weekly: 98% used, resets in") && d.contains("unofficial") && d.contains("a hard limit"), "{}", d);
        assert!(claude_oauth_meter(&json!({"surprise": 1})).is_none() && claude_oauth_meter(&json!("x")).is_none(), "a changed shape is no reading");
    }

    #[test]
    fn the_claude_stream_event_is_a_free_meter_labelled_from_the_last_run() {
        let ev = json!({"type": "rate_limit_event", "rate_limit_info": {"status": "allowed_warning", "unifiedWindows": {
            "five_hour": {"utilization": 0, "resetsAt": 1796844600, "status": "allowed"},
            "seven_day": {"utilization": 0.98, "resetsAt": 1796994000, "status": "allowed_warning"}}}});
        let m = claude_stream_meter(&ev).unwrap();
        assert_eq!((m.source.as_str(), m.windows[1].used_fraction, m.windows[1].resets_at), ("last run", Some(0.98), Some(1_796_994_000)));
        assert!(claude_stream_meter(&json!({"type": "rate_limit_event"})).is_none());
    }

    #[test]
    fn codex_and_copilot_readings_become_one_window_meters() {
        let c = Meter::from_reading("codex", &codex_reading(&codex_sample()).unwrap(), "app-server");
        assert_eq!((c.windows[0].name.as_str(), c.windows[0].scope.as_str()), ("monthly", "all"));
        let p = Meter::from_reading("copilot", &copilot_reading(&copilot_sample()).unwrap(), "account endpoint");
        assert_eq!((p.windows[0].name.as_str(), p.overage_ok), ("pool", Some(true)));
    }

    #[test]
    fn the_claude_read_hands_the_token_only_to_the_request_and_reports_why_it_failed_without_it() {
        const TOKEN: &str = "sk-ant-oat01-SECRET";
        let seen = std::cell::RefCell::new(Vec::new());
        let tok = || Some(TOKEN.to_string());
        let get = |t: &str| {
            seen.borrow_mut().push(t.to_string());
            UsageFetch::Body(claude_body().to_string())
        };
        let r = read_claude(&tok, &get);
        assert!(matches!(r, ClaudeRead::Meter(_)));
        assert_eq!(*seen.borrow(), vec![TOKEN.to_string()]);
        assert!(!format!("{:?}", r).contains("SECRET"), "the outcome carries no token");
        assert_eq!(read_claude(&|| None, &|_| panic!("no token, no request")), ClaudeRead::NoLogin);
        for (fetch, want) in [(UsageFetch::Unauthorized, ClaudeRead::Unauthorized), (UsageFetch::RateLimited(Some(30)), ClaudeRead::RateLimited(Some(30))), (UsageFetch::Failed, ClaudeRead::Unreadable), (UsageFetch::Body("{".into()), ClaudeRead::Unreadable)] {
            let out = read_claude(&tok, &|_| fetch.clone());
            assert_eq!(out, want);
            assert!(!format!("{:?}", out).contains("SECRET"));
        }
        assert_eq!(token_from_credentials(r#"{"claudeAiOauth":{"accessToken":"abc","refreshToken":"r"}}"#).as_deref(), Some("abc"));
        assert!(token_from_credentials("{}").is_none() && token_from_credentials("nope").is_none() && token_from_credentials(r#"{"claudeAiOauth":{"accessToken":""}}"#).is_none());
    }

    #[test]
    fn the_agy_reader_needs_a_clean_exit() {
        assert!(read_agy(&|_: &str, a: &[&str]| { assert_eq!(a, ["usage"]); Some((0, AGY.into())) }).is_some());
        assert!(read_agy(&|_: &str, _: &[&str]| Some((1, AGY.into()))).is_none() && read_agy(&|_: &str, _: &[&str]| None).is_none());
    }
    #[test]
    fn the_cache_round_trips_holds_no_token_and_marks_a_stale_meter() {
        let dir = tempfile::tempdir().unwrap();
        let m = claude_oauth_meter(&serde_json::json!({"seven_day": {"utilization": 98.2, "resets_at": "2026-12-11T13:00:00Z"}})).unwrap();
        let mut c = Cache::default();
        c.put("claude", m, 1_000);
        c.save(dir.path()).unwrap();
        let text = std::fs::read_to_string(cache_path(dir.path())).unwrap();
        assert!(!text.to_lowercase().contains("token") && !text.contains("Bearer"));
        let back = Cache::load(dir.path());
        assert_eq!(back, c);
        assert!(back.fresh("claude", 1_500, MAX_AGE_SECS).is_some());
        assert!(back.fresh("claude", 1_700, MAX_AGE_SECS).is_none(), "older than max_age is stale and not used");
        assert!(headroom_line(&back, "claude", 1_700, MAX_AGE_SECS).unwrap().contains("(stale)"));
        assert!(headroom_line(&back, "claude", 1_500, MAX_AGE_SECS).unwrap().starts_with("about 2% of the weekly window left"));
        assert!(Cache::load(&dir.path().join("none")).meters.is_empty(), "a missing or damaged file reads as empty");
    }

    #[test]
    fn a_refresh_reads_only_what_is_wanted_and_due_and_rests_after_a_429() {
        let agy_text = "Gemini Models\tWeekly\t32%\t2026-12-11T00:00:00Z\n";
        let run = |p: &str, _: &[&str]| if p == "agy" { Some((0, agy_text.to_string())) } else { None };
        let calls = std::cell::Cell::new(0);
        let limited = || {
            calls.set(calls.get() + 1);
            ClaudeRead::RateLimited(Some(120))
        };
        let codex = || None;
        let mut c = Cache::default();
        let w = Wants { agy: true, claude_oauth: true, ..Default::default() };
        assert_eq!(refresh(&mut c, w, 1_000, 600, false, &run, &limited, &codex), vec!["agy"]);
        assert_eq!(calls.get(), 1);
        assert_eq!(c.backoff_until["claude"], 1_120);
        // fresh agy is not read again; Claude is resting even when forced
        assert!(refresh(&mut c, w, 1_060, 600, true, &run, &limited, &codex).len() == 1 && calls.get() == 1);
        assert!(!refresh(&mut c, Wants::default(), 9_000, 600, true, &run, &limited, &codex).contains(&"agy"), "an unwanted carrier is never read");
    }

    #[test]
    fn a_stream_event_fills_claude_only_when_no_fresher_account_read_is_held() {
        let ev = serde_json::json!({"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {"seven_day": {"utilization": 0.5, "resetsAt": 1_795_000_000, "status": "allowed"}}}});
        let mut c = Cache::default();
        c.record_claude_stream(&ev, 1_000);
        let from_run = c.meters.get("claude").map(|x| x.meter.source.clone());
        assert_eq!(from_run.as_deref(), Some("last run"));
        let acct = claude_oauth_meter(&serde_json::json!({"seven_day": {"utilization": 98.2}})).unwrap();
        c.put("claude", acct, 1_100);
        c.record_claude_stream(&ev, 1_200);
        assert_eq!(c.meters["claude"].meter.source, "account endpoint (unofficial)");
    }

    #[test]
    fn only_an_all_model_window_that_is_reached_rests_the_carrier() {
        let w = |scope: &str, reached: bool| Window { name: "weekly".into(), scope: scope.into(), used_fraction: Some(1.0), resets_at: Some(5000), reached: reached.then(|| "window_used_up".to_string()) };
        let mut m = Meter { carrier: "agy".into(), windows: vec![w("Gemini Models", true)], ..Default::default() };
        assert!(m.exhaustion().is_none(), "one model group does not rest the carrier");
        m.windows.push(w("all", true));
        assert_eq!(m.exhaustion().and_then(|x| x.reset_at), Some(5000));
        m.overage_ok = Some(true);
        assert!(m.exhaustion().is_none(), "billable overage is not an exhaustion");
    }
}
