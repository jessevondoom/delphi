//! Host usage meters (`quota`, HOST-16): read each host's own usage meter without storing readings or reading credentials.
//!
//! Each window carries its share used (`None` is unknown, never empty or full), when it resets, and how it was read.
//! A bare command reads each meter that needs no model call, `--host` only that host's; `--probe` allows Claude Code's small model call.
//! Copilot's old reader used the operator's `gh` login, a credential path HOST-16 does not allow, so Copilot is reported unknown.

use crate::cli::Outcome;
use crate::wait::End;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// Canonical hosts reported by `quota` when `--host` is omitted.
pub const HOSTS: [&str; 4] = ["antigravity", "claude-code", "codex", "copilot"];

/// Default timeout for non-model CLI meter reads (`agy usage`, `codex app-server`).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(10);

/// Default timeout for `--probe` (`claude -p ... --model haiku`).
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(30);

/// Smallest-model call used for `quota --probe` on Claude Code.
pub const CLAUDE_PROBE_ARGS: &[&str] = &[
    "-p",
    "Reply with exactly: OK",
    "--model",
    "haiku",
    "--output-format",
    "stream-json",
    "--verbose",
    "--max-turns",
    "1",
    "--tools",
    "",
    "--system-prompt",
    "Reply briefly.",
    "--no-session-persistence",
    "--disable-slash-commands",
    "--strict-mcp-config",
];

/// Map a host name or CLI alias to its canonical host name.
pub fn canonical_host(name: &str) -> Option<&'static str> {
    match name.to_ascii_lowercase().as_str() {
        "antigravity" | "agy" => Some("antigravity"),
        "claude-code" | "claude" => Some("claude-code"),
        "codex" => Some("codex"),
        "copilot" => Some("copilot"),
        _ => None,
    }
}

/// A single-window reading from a vendor meter (Codex or Copilot). Every field is optional; a missing one is unknown, never empty.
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

/// One window of a vendor's meter: a share used (unknown when the vendor gives none) and when it resets.
#[derive(Debug, Clone, PartialEq)]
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

/// What a host's meter says: its windows, whether going past them is billed, and how it was read.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Meter {
    pub carrier: String,
    /// The vendor's own plan label, shown and never branched on.
    pub plan: Option<String>,
    pub windows: Vec<Window>,
    /// `Some(true)` when going past the windows is billed instead of stopping.
    pub overage_ok: Option<bool>,
    /// How the figures were read: `agy usage`, `claude --probe (model call)`, `codex app-server`, `last run`.
    pub source: String,
}

impl Meter {
    /// The window with the highest known use. When `scope` is `Some(s)`, considers windows covering `all` or `s`;
    /// when `scope` is `None`, considers every window on the meter. `None` when no matching window has a figure.
    pub fn tightest(&self, scope: Option<&str>) -> Option<&Window> {
        self.windows.iter().filter(|w| w.used_fraction.is_some() && scope.is_none_or(|s| w.scope == "all" || w.scope == s)).max_by(|a, b| a.used_fraction.partial_cmp(&b.used_fraction).unwrap_or(std::cmp::Ordering::Equal))
    }

    /// The tightest window's use in percent, `None` when no window has a figure.
    pub fn used_pct(&self) -> Option<u32> {
        self.tightest(None).and_then(|w| w.used_fraction).map(|u| (u * 100.0).round().clamp(0.0, 100.0) as u32)
    }

    fn has_unknown_window(&self, scope: Option<&str>) -> bool {
        self.windows.iter().any(|w| w.used_fraction.is_none() && scope.is_none_or(|s| w.scope == "all" || w.scope == s))
    }

    /// Convert a single-window reading (Codex or Copilot) into the shared meter shape.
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

/// Codex's `account/rateLimits/read` result (`{ordinaryUsageAllowed, rateLimits: {primary: {usedPercent, windowDurationMins,
/// resetsAt}, planType, rateLimitReachedType, spendControlReached}}`).
pub fn codex_reading(v: &Value) -> Option<Reading> {
    let rl = v.get("rateLimits").filter(|r| r.is_object())?;
    let p = &rl["primary"];
    let reached =
        rl["rateLimitReachedType"].as_str().map(String::from).or_else(|| (rl["spendControlReached"] == true).then(|| "spend_control_reached".into())).or_else(|| (v["ordinaryUsageAllowed"] == false).then(|| "usage_not_allowed".into()));
    Some(Reading {
        plan: rl["planType"].as_str().map(String::from),
        used_fraction: p["usedPercent"].as_f64().filter(|x| x.is_finite()).map(|x| (x / 100.0).clamp(0.0, 1.0)),
        window_mins: p["windowDurationMins"].as_i64(),
        resets_at: p["resetsAt"].as_i64(),
        reached,
        ..Default::default()
    })
}

fn window_name(window_mins: Option<i64>) -> &'static str {
    match window_mins {
        Some(m) if m >= 40_000 => "monthly",
        Some(m) if m >= 9_000 => "weekly",
        Some(m) if m >= 250 => "five_hour",
        Some(_) => "session",
        None => "pool",
    }
}

fn codex_window(value: &Value, reached: &Option<String>) -> Option<Window> {
    value.as_object()?;
    let window_mins = value["windowDurationMins"].as_i64();
    Some(Window {
        name: window_name(window_mins).into(),
        scope: "all".into(),
        used_fraction: value["usedPercent"].as_f64().filter(|x| x.is_finite()).map(|x| (x / 100.0).clamp(0.0, 1.0)),
        resets_at: value["resetsAt"].as_i64(),
        reached: reached.clone(),
    })
}

/// Parse every recognized Codex rate-limit window, retaining unreadable windows as unknown.
pub fn codex_meter(v: &Value) -> Option<Meter> {
    let rl = v.get("rateLimits").filter(|r| r.is_object())?;
    let reached =
        rl["rateLimitReachedType"].as_str().map(String::from).or_else(|| (rl["spendControlReached"] == true).then(|| "spend_control_reached".into())).or_else(|| (v["ordinaryUsageAllowed"] == false).then(|| "usage_not_allowed".into()));
    let windows: Vec<Window> = ["primary", "secondary"].into_iter().filter_map(|key| codex_window(&rl[key], &reached)).collect();
    (!windows.is_empty()).then(|| Meter { carrier: "codex".into(), plan: rl["planType"].as_str().map(String::from), windows, source: "codex app-server".into(), ..Default::default() })
}

/// The account endpoint behind Copilot's CLI (`quota_snapshots.premium_interactions`, `copilot_plan`, `quota_reset_date_utc`).
/// Kept as a pure parser; `quota` does not invoke `gh` because HOST-16 forbids reading credentials.
/// An `unlimited` pool has no fraction and no remainder.
pub fn copilot_reading(v: &Value) -> Option<Reading> {
    let q = v.get("quota_snapshots")?.get("premium_interactions").filter(|q| q.is_object())?;
    let unlimited = q["unlimited"] == true;
    let (entitlement, remaining) = (q["entitlement"].as_f64(), q["remaining"].as_f64());
    let used_fraction = if unlimited {
        None
    } else {
        q["percent_remaining"].as_f64().filter(|p| p.is_finite()).map(|p| ((100.0 - p) / 100.0).clamp(0.0, 1.0)).or_else(|| entitlement.zip(remaining).filter(|(e, _)| *e > 0.0).map(|(e, r)| (1.0 - r / e).clamp(0.0, 1.0)))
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

/// `agy usage`: tab-separated `<group>\t<window>\t<percent remaining>\t<reset UTC time or empty>`.
/// Percent remaining is converted to share used (`(100 - remaining) / 100`). A recognized line with an unreadable
/// percentage is retained as an unknown window; a line that does not identify a supported window is skipped.
/// An empty reset is retained and reported as unknown.
pub fn agy_meter(text: &str) -> Option<Meter> {
    let mut windows = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').map(str::trim).collect();
        if f.len() < 3 || f[0].is_empty() {
            continue;
        }
        let name = match f[1] {
            w if w.starts_with("Weekly") => "weekly",
            w if w.starts_with("Five Hour") => "five_hour",
            _ => continue,
        };
        let left = f[2].strip_suffix('%').and_then(|p| p.trim().parse::<f64>().ok()).filter(|p| p.is_finite() && (0.0..=100.0).contains(p));
        let reached = left.is_some_and(|left| left <= 0.0).then(|| "window_used_up".to_string());
        let resets_at = f.get(3).copied().filter(|t| !t.is_empty()).and_then(parse_utc);
        windows.push(Window { name: name.into(), scope: f[0].into(), used_fraction: left.map(|left| ((100.0 - left) / 100.0).clamp(0.0, 1.0)), resets_at, reached });
    }
    (!windows.is_empty()).then(|| Meter { carrier: "agy".into(), windows, source: "agy usage".into(), ..Default::default() })
}

fn single_claude_window(info: &Value) -> Option<Window> {
    let utilization = info.get("utilization")?;
    let used_fraction = utilization.as_f64().filter(|x| x.is_finite()).map(|u| u.clamp(0.0, 1.0));
    let name = match info.get("rateLimitType").and_then(Value::as_str) {
        Some("seven_day") => "weekly",
        Some(other) if !other.is_empty() => other,
        _ => "session",
    };
    Some(Window { name: name.into(), scope: "all".into(), used_fraction, resets_at: info.get("resetsAt").and_then(Value::as_i64), reached: (info.get("status").and_then(Value::as_str) == Some("rejected")).then(|| "rejected".to_string()) })
}

/// The `rate_limit_event` emitted by Claude Code (`unifiedWindows.five_hour|seven_day`: `utilization` 0 to 1, `resetsAt` seconds).
pub fn claude_stream_meter(ev: &Value) -> Option<Meter> {
    if ev.get("type").and_then(Value::as_str).is_some_and(|t| t != "rate_limit_event") {
        return None;
    }
    let info = ev.get("rate_limit_info")?;
    let mut windows = Vec::new();
    if let Some(uw) = info.get("unifiedWindows").filter(|u| u.is_object()) {
        for (key, name) in [("five_hour", "five_hour"), ("seven_day", "weekly")] {
            let Some(window) = uw.get(key).filter(|w| w.is_object()) else {
                continue;
            };
            windows.push(Window {
                name: name.into(),
                scope: "all".into(),
                used_fraction: window["utilization"].as_f64().filter(|x| x.is_finite()).map(|u| u.clamp(0.0, 1.0)),
                resets_at: window["resetsAt"].as_i64(),
                reached: (window["status"].as_str() == Some("rejected")).then(|| "rejected".to_string()),
            });
        }
    }
    if windows.is_empty() {
        windows.extend(single_claude_window(info));
    }
    (!windows.is_empty()).then(|| Meter { carrier: "claude".into(), windows, source: "last run".into(), ..Default::default() })
}

/// Scan newline-delimited `stream-json` output from `claude` and parse the `rate_limit_event` line.
pub fn claude_stream_output(stdout: &str) -> Option<Meter> {
    let mut found = None;
    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        if v.get("type").and_then(Value::as_str) != Some("rate_limit_event") {
            continue;
        }
        if let Some(m) = claude_stream_meter(&v) {
            found = Some(m);
        }
    }
    found
}

/// `YYYY-MM-DD` with an optional `Thh:mm:ss[.fff]Z` (or `+00:00`), as Unix seconds.
pub fn parse_utc(s: &str) -> Option<i64> {
    let (date, time) = s.split_once('T').unwrap_or((s, "00:00:00"));
    let mut d = date.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, day) = (d.next()??, d.next()??, d.next()??);
    if d.next().is_some() || !(1..=12).contains(&m) {
        return None;
    }
    let leap = y.rem_euclid(4) == 0 && (y.rem_euclid(100) != 0 || y.rem_euclid(400) == 0);
    let days_in_month = match m {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    if !(1..=days_in_month).contains(&day) {
        return None;
    }
    let time = time.trim_end_matches("+00:00").trim_end_matches('Z');
    let mut t = time.split(':').map(|x| x.split('.').next().and_then(|n| n.parse::<i64>().ok()));
    let (hh, mm, ss) = (t.next().flatten().unwrap_or(0), t.next().flatten().unwrap_or(0), t.next().flatten().unwrap_or(0));
    if !(0..=23).contains(&hh) || !(0..=59).contains(&mm) || !(0..=59).contains(&ss) {
        return None;
    }
    // Days from the civil date (Howard Hinnant's algorithm), then the time of day.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146_097 + doe - 719_468) * 86_400 + hh * 3600 + mm * 60 + ss)
}

/// Format Unix seconds as UTC `YYYY-MM-DDThh:mm:ssZ`.
pub fn fmt_utc(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let hh = rem / 3600;
    let mm = (rem % 3600) / 60;
    let ss = rem % 60;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// Format a non-negative duration in seconds for human display.
pub fn fmt_secs(secs: i64) -> String {
    let s = secs.max(0);
    let d = s / 86_400;
    let h = (s % 86_400) / 3_600;
    let m = (s % 3_600) / 60;
    if d > 0 {
        format!("{d}d {h}h")
    } else if h > 0 {
        format!("{h}h {m}m")
    } else if m > 0 {
        format!("{m}m")
    } else {
        format!("{s}s")
    }
}

/// Outcome of running a child CLI under a hard time limit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunOutput {
    pub code: i32,
    pub stdout: String,
}

/// Why a child process did not finish cleanly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunError {
    NotFound,
    Spawn(String),
    TimedOut,
    Failed,
}

/// Run `program` with `args` under `timeout`. Ends and reaps the child when the limit passes.
pub fn run_with_timeout(program: &str, args: &[&str], timeout: Duration) -> Result<RunOutput, RunError> {
    let bounds = crate::wait::Bounds { input: &[], limit: timeout, max_bytes: u64::MAX, stop: None, into: None };
    match crate::wait::run(Command::new(program).args(args), &bounds) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(RunError::NotFound),
        Err(e) => Err(RunError::Spawn(e.to_string())),
        Ok(ran) => match ran.end {
            End::Exited(status) => Ok(RunOutput { code: status.code().unwrap_or(-1), stdout: String::from_utf8_lossy(&ran.stdout).into_owned() }),
            End::Limit => Err(RunError::TimedOut),
            _ => Err(RunError::Failed),
        },
    }
}

/// Ask `codex app-server --stdio` for the account's rate limits with no model call.
/// Ends and reaps the child when `timeout` passes or once the result arrives.
pub fn read_codex(program: &str, timeout: Duration) -> Result<Value, RunError> {
    let _hold = crate::wait::hold();
    if crate::wait::stopped() {
        return Err(RunError::Failed);
    }
    // `codex` may be a launcher: in a session of its own, what it starts ends with it.
    let mut cmd = Command::new(program);
    crate::wait::own_session(&mut cmd, true);
    let mut child = match cmd.args(["app-server", "--stdio"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(RunError::NotFound),
        Err(e) => return Err(RunError::Spawn(e.to_string())),
    };
    let Some(mut stdin) = child.stdin.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(RunError::Spawn("no stdin pipe".into()));
    };
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(RunError::Spawn("no stdout pipe".into()));
    };
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let Ok(v) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            if tx.send(v).is_err() {
                break;
            }
        }
    });
    let send = |stdin: &mut std::process::ChildStdin, v: Value| writeln!(stdin, "{v}").and_then(|_| stdin.flush());
    let mut out = None;
    let mut timed_out = false;
    if send(&mut stdin, json!({"id": 1, "method": "initialize", "params": {"clientInfo": {"name": "delphi", "version": env!("CARGO_PKG_VERSION")}}})).is_ok() {
        let deadline = Instant::now() + timeout;
        let mut asked = false;
        loop {
            let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                timed_out = true;
                break;
            };
            if crate::wait::stopped() {
                break;
            }
            match rx.recv_timeout(left.min(Duration::from_millis(50))) {
                Ok(m) => match m["id"].as_i64() {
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
                },
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    }
    drop(stdin);
    crate::wait::signal_group(child.id(), 9);
    let _ = child.kill();
    let _ = child.wait();
    match out {
        Some(v) => Ok(v),
        None if timed_out => Err(RunError::TimedOut),
        None => Err(RunError::Failed),
    }
}

/// One host's quota report: either a parsed meter or an explicit unknown with the reason why.
#[derive(Debug, Clone, PartialEq)]
pub struct HostQuota {
    pub host: String,
    pub meter: Option<Meter>,
    pub reason: Option<String>,
}

impl HostQuota {
    fn known(host: &str, meter: Meter) -> Self {
        Self { host: host.into(), meter: Some(meter), reason: None }
    }

    fn unknown(host: &str, reason: impl Into<String>) -> Self {
        Self { host: host.into(), meter: None, reason: Some(reason.into()) }
    }
}

fn timeout_from_env(default: Duration) -> Duration {
    std::env::var("DELPHI_NEXT_QUOTA_TIMEOUT_MS").ok().and_then(|s| s.parse::<u64>().ok()).filter(|ms| *ms > 0).map_or(default, Duration::from_millis)
}

fn read_antigravity(timeout: Duration) -> HostQuota {
    match run_with_timeout("agy", &["usage"], timeout) {
        Err(RunError::NotFound) => HostQuota::unknown("antigravity", "program `agy` not found"),
        Err(RunError::TimedOut) => HostQuota::unknown("antigravity", "agy usage timed out"),
        Err(RunError::Spawn(e)) => HostQuota::unknown("antigravity", format!("cannot run `agy`: {e}")),
        Err(RunError::Failed) => HostQuota::unknown("antigravity", if crate::wait::stopped() { "stopped before it answered" } else { "agy usage failed" }),
        Ok(out) if out.code != 0 => HostQuota::unknown("antigravity", format!("agy usage exited with status {}", out.code)),
        Ok(out) => match agy_meter(&out.stdout) {
            Some(m) => HostQuota::known("antigravity", m),
            None => HostQuota::unknown("antigravity", "agy usage output had no readable windows"),
        },
    }
}

fn read_claude_code(probe: bool, timeout: Duration) -> HostQuota {
    if !probe {
        return HostQuota::unknown("claude-code", "not read: its meter needs one small model call; pass --probe to make it");
    }
    match run_with_timeout("claude", CLAUDE_PROBE_ARGS, timeout) {
        Err(RunError::NotFound) => HostQuota::unknown("claude-code", "program `claude` not found"),
        Err(RunError::TimedOut) => HostQuota::unknown("claude-code", "claude probe timed out"),
        Err(RunError::Spawn(e)) => HostQuota::unknown("claude-code", format!("cannot run `claude`: {e}")),
        Err(RunError::Failed) => HostQuota::unknown("claude-code", "claude probe failed"),
        Ok(out) => {
            if let Some(mut m) = claude_stream_output(&out.stdout) {
                m.source = "claude --probe (model call)".into();
                HostQuota::known("claude-code", m)
            } else if out.code != 0 {
                HostQuota::unknown("claude-code", format!("claude probe exited with status {}", out.code))
            } else {
                HostQuota::unknown("claude-code", "claude probe output had no rate_limit_event")
            }
        }
    }
}

fn read_codex_host(timeout: Duration) -> HostQuota {
    match read_codex("codex", timeout) {
        Err(RunError::NotFound) => HostQuota::unknown("codex", "program `codex` not found"),
        Err(RunError::TimedOut) => HostQuota::unknown("codex", "codex app-server timed out"),
        Err(RunError::Spawn(e)) => HostQuota::unknown("codex", format!("cannot run `codex`: {e}")),
        Err(RunError::Failed) => HostQuota::unknown("codex", "codex app-server returned no rate limits"),
        Ok(v) => match codex_meter(&v) {
            Some(m) => HostQuota::known("codex", m),
            None => HostQuota::unknown("codex", "codex app-server returned unreadable rate limits"),
        },
    }
}

fn read_copilot_host() -> HostQuota {
    HostQuota::unknown("copilot", "not read: the old gh reader used the operator's login credential (HOST-16)")
}

/// Read the meter for a single canonical host.
pub fn read_host(host: &str, probe: bool) -> HostQuota {
    let limit = query_limit(host, probe);
    let step = limit.map(|_| crate::wait::start(format!("asking {} for its usage", shown(host)), limit).kept(format!("Nothing is lost. To ask only it again: `delphi quota --host {host}{}`.", if probe { " --probe" } else { "" })));
    let read = read_meter(host, probe);
    if let Some(step) = step.filter(|_| read.reason.as_deref().is_some_and(|r| r.ends_with(" timed out"))) {
        step.gave_up();
    }
    read
}

fn shown(host: &str) -> &str {
    match host {
        "antigravity" => "Antigravity",
        "claude-code" => "Claude Code",
        "codex" => "Codex",
        other => other,
    }
}

/// How long asking a host may take; `None` when no program is started for it.
fn query_limit(host: &str, probe: bool) -> Option<Duration> {
    match host {
        "antigravity" | "codex" => Some(timeout_from_env(DEFAULT_TIMEOUT)),
        "claude-code" if probe => Some(timeout_from_env(PROBE_TIMEOUT)),
        _ => None,
    }
}

fn read_meter(host: &str, probe: bool) -> HostQuota {
    match host {
        "antigravity" => read_antigravity(timeout_from_env(DEFAULT_TIMEOUT)),
        "claude-code" => read_claude_code(probe, timeout_from_env(PROBE_TIMEOUT)),
        "codex" => read_codex_host(timeout_from_env(DEFAULT_TIMEOUT)),
        "copilot" => read_copilot_host(),
        other => HostQuota::unknown(other, format!("unknown host `{other}`")),
    }
}

fn sorted_windows(m: &Meter) -> Vec<&Window> {
    let mut ws: Vec<&Window> = m.windows.iter().collect();
    ws.sort_by(|a, b| b.used_fraction.partial_cmp(&a.used_fraction).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.name.cmp(&b.name)).then_with(|| a.scope.cmp(&b.scope)));
    ws
}

fn round_pct(u: f64) -> f64 {
    (u * 10_000.0).round() / 100.0
}

fn fmt_pct(p: f64) -> String {
    if (p - p.round()).abs() < 1e-9 {
        format!("{:.0}", p.round())
    } else {
        format!("{p}")
    }
}

fn format_host_text(hq: &HostQuota, now: i64) -> String {
    let Some(m) = &hq.meter else {
        return format!("{}: unknown ({})\n", hq.host, hq.reason.as_deref().unwrap_or("unreadable"));
    };
    let mut out = String::new();
    let plan = m.plan.as_ref().map_or(String::new(), |p| format!(" ({} plan)", p.replace('_', " ")));
    let overage = match m.overage_ok {
        Some(true) => " [overage billed]",
        Some(false) => " [hard limit]",
        None => "",
    };
    out.push_str(&format!("{}{} [{}]{}\n", hq.host, plan, m.source, overage));
    for w in sorted_windows(m) {
        let scope = if w.scope == "all" { String::new() } else { format!(" ({})", w.scope) };
        let used = w.used_fraction.map_or_else(|| "unknown".to_string(), |u| format!("{:.0}% used", round_pct(u)));
        let reset = match w.resets_at {
            Some(t) if t > now => format!(", resets {} (in {})", fmt_utc(t), fmt_secs(t - now)),
            Some(t) => format!(", resets {} (reset time has passed)", fmt_utc(t)),
            None => ", reset unknown".to_string(),
        };
        let reached = w.reached.as_ref().map_or(String::new(), |why| format!(", LIMIT REACHED ({why})"));
        out.push_str(&format!("  {}{}: {}{}{}\n", w.name, scope, used, reset, reached));
    }
    out
}

fn host_to_json(hq: &HostQuota) -> Value {
    match &hq.meter {
        Some(m) => {
            let tightest = m.tightest(None).and_then(|w| w.used_fraction).map(round_pct);
            let windows: Vec<Value> = sorted_windows(m)
                .into_iter()
                .map(|w| {
                    json!({
                        "name": w.name,
                        "scope": w.scope,
                        "used_fraction": w.used_fraction,
                        "used_percent": w.used_fraction.map(round_pct),
                        "resets_at": w.resets_at,
                        "resets_at_utc": w.resets_at.map(fmt_utc),
                        "reached": w.reached,
                    })
                })
                .collect();
            json!({
                "host": hq.host,
                "status": "known",
                "source": m.source,
                "reason": Value::Null,
                "plan": m.plan,
                "overage_ok": m.overage_ok,
                "tightest_used_percent": tightest,
                "windows": windows,
            })
        }
        None => json!({
            "host": hq.host,
            "status": "unknown",
            "source": Value::Null,
            "reason": hq.reason,
            "plan": Value::Null,
            "overage_ok": Value::Null,
            "tightest_used_percent": Value::Null,
            "windows": [],
        }),
    }
}

fn now_unix_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn err_outcome(verdict: impl Into<String>, next: impl Into<String>) -> Outcome {
    Outcome { code: 2, verdict: verdict.into(), next: next.into(), data: Value::Null, ..Default::default() }
}

/// Entry point for `delphi quota [--probe] [--host <name>] [--at <percent>]`.
pub fn run_command(host: Option<&str>, probe: bool, at: Option<f64>, extra_args: &[String]) -> Outcome {
    if let Some(bad) = extra_args.first() {
        return err_outcome(format!("unexpected argument `{bad}`"), "run `delphi quota [--probe] [--host <name>] [--at <percent>]`");
    }
    let targets: Vec<&str> = match host {
        Some(h) => match canonical_host(h) {
            Some(c) => vec![c],
            None => {
                return err_outcome(format!("unknown host `{h}`; known hosts: {}", HOSTS.join(", ")), "pass --host with one of: antigravity, claude-code, codex, copilot");
            }
        },
        None if at.is_some() => {
            return err_outcome("--at requires --host <name> (HOST-16)", "run `delphi quota --host <name> --at <percent>`");
        }
        None => HOSTS.to_vec(),
    };
    let _all = (targets.len() > 1).then(|| crate::wait::start("asking each host in turn for its usage", Some(targets.iter().filter_map(|h| query_limit(h, probe)).sum())));
    let results: Vec<HostQuota> = targets.iter().map(|h| read_host(h, probe)).collect();
    let now = now_unix_secs();
    let text: String = results.iter().map(|r| format_host_text(r, now)).collect();
    let data = json!({
        "probe": probe,
        "at": at,
        "hosts": results.iter().map(host_to_json).collect::<Vec<_>>(),
    });
    if let Some(threshold) = at {
        let hq = &results[0];
        let has_unknown_window = hq.meter.as_ref().is_some_and(|m| m.has_unknown_window(None));
        let tightest = hq.meter.as_ref().and_then(|m| m.tightest(None)).and_then(|w| w.used_fraction.map(|u| (w, u)));
        return match tightest {
            Some((w, used_frac)) => {
                let used_pct = used_frac * 100.0;
                let label = if w.scope == "all" { w.name.clone() } else { format!("{} ({})", w.name, w.scope) };
                if used_pct + 1e-9 >= threshold {
                    Outcome {
                        code: 1,
                        text,
                        verdict: format!("{} tightest window ({}) is at {}% used, at or above {}%", hq.host, label, fmt_pct(round_pct(used_frac)), fmt_pct(threshold)),
                        next: "read `delphi skill show quota` and hand remaining work to a host with room".into(),
                        data,
                        word: None,
                        exact: false,
                    }
                } else if has_unknown_window {
                    Outcome {
                        code: 2,
                        text,
                        verdict: format!("{} quota is unknown: at least one recognized window has no readable usage share", hq.host),
                        next: "run `delphi quota` to check another host".into(),
                        data,
                        word: None,
                        exact: false,
                    }
                } else {
                    Outcome {
                        code: 0,
                        text,
                        verdict: format!("{} tightest window ({}) is at {}% used, below {}%", hq.host, label, fmt_pct(round_pct(used_frac)), fmt_pct(threshold)),
                        next: format!("room remains on {}", hq.host),
                        data,
                        word: None,
                        exact: false,
                    }
                }
            }
            None => {
                let why = hq.reason.as_deref().unwrap_or("no window reports a usage share");
                let next = if hq.host == "claude-code" && !probe {
                    format!("run `delphi quota --host claude-code --probe --at {}` (costs one small model call)", fmt_pct(threshold))
                } else {
                    "run `delphi quota` to check another host".into()
                };
                Outcome { code: 2, text, verdict: format!("{} quota is unknown: {}", hq.host, why), next, data, word: None, exact: false }
            }
        };
    }
    let known = results.iter().filter(|r| r.meter.is_some()).count();
    let unknown = results.len() - known;
    let next = if !probe && results.iter().any(|r| r.host == "claude-code" && r.meter.is_none()) {
        "run `delphi quota --probe` to read Claude Code (costs one small model call), or pass `--host <name> --at <percent>`".into()
    } else {
        "pass `--host <name> --at <percent>` to check against your threshold".into()
    };
    Outcome { code: 0, text, verdict: format!("{} host(s) read, {} unknown", known, unknown), next, data, word: if unknown > 0 { Some("noted") } else { None }, exact: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A trimmed `account/rateLimits/read` result from `codex-cli`.
    fn codex_sample() -> Value {
        serde_json::from_str(r#"{"ordinaryUsageAllowed":true,"rateLimits":{"limitId":"codex","primary":{"usedPercent":0,"windowDurationMins":43200,"resetsAt":1795765748},"secondary":null,"credits":{"hasCredits":false,"unlimited":false,"balance":null},"spendControlReached":false,"planType":"free","rateLimitReachedType":null}}"#).unwrap()
    }

    /// A trimmed `/copilot_internal/user` body for a Business seat.
    fn copilot_sample() -> Value {
        serde_json::from_str(r#"{"copilot_plan":"business","quota_reset_date_utc":"2026-11-01T00:00:00.000Z","quota_snapshots":{"chat":{"unlimited":true},"premium_interactions":{"entitlement":100000,"remaining":99000,"percent_remaining":99.0,"overage_permitted":true,"unlimited":false}}}"#).unwrap()
    }

    #[test]
    fn host_16_agy_parser_converts_remaining_to_used_and_skips_malformed() {
        // Sample from HOST-16 task: 90% remaining -> 10% used.
        let one = "Gemini Models\tFive Hour Limit Remaining\t90%\t2026-12-25T17:39:26Z\n";
        let m1 = agy_meter(one).unwrap();
        assert_eq!(m1.windows.len(), 1);
        assert_eq!((m1.windows[0].name.as_str(), m1.windows[0].scope.as_str()), ("five_hour", "Gemini Models"));
        assert!((m1.windows[0].used_fraction.unwrap() - 0.10).abs() < 1e-9);
        assert_eq!(fmt_utc(m1.windows[0].resets_at.unwrap()), "2026-12-25T17:39:26Z");
        assert_eq!(m1.used_pct(), Some(10));

        // Multi-group table with empty reset and malformed lines.
        let agy = "Gemini Models\tWeekly Limit Remaining\t32%\t2026-12-13T01:22:10Z\n\
                   Gemini Models\tFive Hour Limit Remaining\t32%\t2026-12-09T17:27:42Z\n\
                   Claude and GPT models\tWeekly Limit Remaining\t50%\t2026-12-16T04:40:35Z\n\
                   Claude and GPT models\tFive Hour Limit Remaining\t100%\t\n\
                   noise line\n\
                   Gemini Models\tWeekly Limit Remaining\tmany%\t\n\
                   Gemini Models\tWeekly Limit Remaining\t105%\t\n\
                   Gemini Models\tWeekly Limit Remaining\t-1%\t\n\
                   \tWeekly Limit Remaining\t50%\t\n";
        let m = agy_meter(agy).unwrap();
        assert_eq!(m.windows.len(), 7);
        assert!((m.windows[0].used_fraction.unwrap() - 0.68).abs() < 1e-9);
        assert_eq!((m.windows[3].used_fraction, m.windows[3].resets_at), (Some(0.0), None));
        assert!(m.windows[4..].iter().all(|w| w.used_fraction.is_none()));
        assert_eq!(m.tightest(None).unwrap().used_fraction.map(|f| (f * 100.0).round()), Some(68.0));
        assert_eq!(m.tightest(Some("Gemini Models")).unwrap().used_fraction.map(|f| (f * 100.0).round()), Some(68.0));
        assert_eq!(m.tightest(Some("Claude and GPT models")).unwrap().name, "weekly");
        assert!(m.tightest(Some("other group")).is_none());
        assert!(agy_meter("").is_none() && agy_meter("not a table\n").is_none());

        let used_up = agy_meter("G\tWeekly Limit Remaining\t0%\t2026-12-13T01:22:10Z").unwrap();
        assert_eq!(used_up.windows[0].reached.as_deref(), Some("window_used_up"));
        assert_eq!(used_up.used_pct(), Some(100));
    }

    #[test]
    fn host_16_claude_stream_parser_reads_rate_limit_event_and_skips_malformed() {
        // Exact sample from HOST-16 task.
        let sample = r#"{"type":"rate_limit_event","rate_limit_info":{"utilization":0.94,"unifiedWindows":{"five_hour":{"utilization":0.94,"resetsAt":1798219200},"seven_day":{"utilization":0.02,"resetsAt":1798808400}}}}"#;
        let ev: Value = serde_json::from_str(sample).unwrap();
        let m = claude_stream_meter(&ev).unwrap();
        assert_eq!(m.windows.len(), 2);
        assert_eq!((m.windows[0].name.as_str(), m.windows[0].resets_at), ("five_hour", Some(1_798_219_200)));
        assert!((m.windows[0].used_fraction.unwrap() - 0.94).abs() < 1e-9);
        assert_eq!((m.windows[1].name.as_str(), m.windows[1].resets_at), ("weekly", Some(1_798_808_400)));
        assert!((m.windows[1].used_fraction.unwrap() - 0.02).abs() < 1e-9);
        assert_eq!(m.tightest(None).unwrap().name, "five_hour");

        // Multi-line stream-json with unrelated lines and broken JSON.
        let stream = format!("{{\"type\":\"system\",\"subtype\":\"init\"}}\nnot json\n{sample}\n{{\"type\":\"result\",\"result\":\"OK\"}}\n");
        let parsed = claude_stream_output(&stream).unwrap();
        assert_eq!(parsed.used_pct(), Some(94));

        // Rejected status and zero integer utilization.
        let rejected = json!({"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {
            "five_hour": {"utilization": 0, "resetsAt": 1_796_844_600, "status": "allowed"},
            "seven_day": {"utilization": 1.0, "resetsAt": 1_796_994_000, "status": "rejected"}
        }}});
        let mr = claude_stream_meter(&rejected).unwrap();
        assert_eq!(mr.windows[0].used_fraction, Some(0.0));
        assert_eq!(mr.windows[1].reached.as_deref(), Some("rejected"));

        // Unrecognized events yield None; recognized unreadable windows remain unknown.
        assert!(claude_stream_meter(&json!({"type": "rate_limit_event"})).is_none());
        assert!(claude_stream_meter(&json!({"type": "assistant", "rate_limit_info": {"utilization": 0.5}})).is_none());
        let unreadable = claude_stream_meter(&json!({"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {"five_hour": {"utilization": "high"}}}})).unwrap();
        assert_eq!(unreadable.windows.len(), 1);
        assert!(unreadable.windows[0].used_fraction.is_none());
        assert!(claude_stream_output("{\"type\":\"result\"}\n").is_none());
    }

    #[test]
    fn host_16_codex_parser_reads_window_and_limit_reached() {
        let r = codex_reading(&codex_sample()).unwrap();
        assert_eq!((r.plan.as_deref(), r.used_fraction, r.window_mins, r.resets_at), (Some("free"), Some(0.0), Some(43_200), Some(1_795_765_748)));
        assert!(r.entitlement.is_none() && r.remaining.is_none() && r.reached.is_none());
        assert!(codex_reading(&json!({})).is_none() && codex_reading(&json!("x")).is_none());

        let m = Meter::from_reading("codex", &r, "codex app-server");
        assert_eq!((m.windows[0].name.as_str(), m.windows[0].scope.as_str()), ("monthly", "all"));

        let mut two = codex_sample();
        two["rateLimits"]["primary"] = json!({"usedPercent": 10, "windowDurationMins": 300, "resetsAt": 1_795_000_000});
        two["rateLimits"]["secondary"] = json!({"usedPercent": 85, "windowDurationMins": 10080, "resetsAt": 1_795_600_000});
        let meter = codex_meter(&two).unwrap();
        assert_eq!(meter.windows.len(), 2);
        assert_eq!(meter.tightest(None).map(|w| w.name.as_str()), Some("weekly"));
        assert_eq!(meter.used_pct(), Some(85));

        two["rateLimits"]["secondary"]["usedPercent"] = json!("unknown");
        let partial = codex_meter(&two).unwrap();
        assert_eq!(partial.windows.len(), 2);
        assert!(partial.windows[1].used_fraction.is_none());

        let mut v = codex_sample();
        v["rateLimits"]["primary"]["usedPercent"] = json!(100);
        v["rateLimits"]["rateLimitReachedType"] = json!("rate_limit_reached");
        let reached = codex_reading(&v).unwrap();
        assert_eq!(reached.used_fraction, Some(1.0));
        assert_eq!(reached.reached.as_deref(), Some("rate_limit_reached"));

        let mut w = codex_sample();
        w["rateLimits"]["spendControlReached"] = json!(true);
        assert_eq!(codex_reading(&w).unwrap().reached.as_deref(), Some("spend_control_reached"));

        let mut z = codex_sample();
        z["ordinaryUsageAllowed"] = json!(false);
        assert_eq!(codex_reading(&z).unwrap().reached.as_deref(), Some("usage_not_allowed"));
    }

    #[test]
    fn host_16_copilot_parser_reads_pool_and_handles_unlimited() {
        let r = copilot_reading(&copilot_sample()).unwrap();
        assert_eq!((r.plan.as_deref(), r.entitlement, r.remaining, r.unit.as_deref(), r.overage_ok), (Some("business"), Some(100_000.0), Some(99_000.0), Some("credits"), Some(true)));
        assert!((r.used_fraction.unwrap() - 0.01).abs() < 1e-9);
        assert_eq!(r.resets_at, Some(1_793_491_200));

        let m = Meter::from_reading("copilot", &r, "account endpoint");
        assert_eq!((m.windows[0].name.as_str(), m.overage_ok), ("pool", Some(true)));

        let mut v = copilot_sample();
        v["quota_snapshots"]["premium_interactions"]["remaining"] = json!(0);
        v["quota_snapshots"]["premium_interactions"]["percent_remaining"] = json!(0.0);
        assert_eq!(copilot_reading(&v).unwrap().reached.as_deref(), Some("pool_used_up"));

        // An unlimited pool has no fraction and is unknown, not empty.
        v["quota_snapshots"]["premium_interactions"] = json!({"unlimited": true, "entitlement": 0, "remaining": 0});
        let u = copilot_reading(&v).unwrap();
        assert!(u.used_fraction.is_none() && u.remaining.is_none() && u.reached.is_none());
        assert!(copilot_reading(&json!({"copilot_plan": "free"})).is_none());
    }

    #[test]
    fn host_16_utc_dates_parse_and_format() {
        assert_eq!(parse_utc("1970-01-01"), Some(0));
        assert_eq!(fmt_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(parse_utc("2026-11-01T00:00:00.000Z"), Some(1_793_491_200));
        assert_eq!(fmt_utc(1_793_491_200), "2026-11-01T00:00:00Z");
        assert_eq!(parse_utc("2024-03-01T12:30:15Z"), Some(1_709_296_215));
        assert_eq!(fmt_utc(1_709_296_215), "2024-03-01T12:30:15Z");
        assert_eq!(parse_utc("2026-12-09T19:30:00.017631+00:00").map(fmt_utc).as_deref(), Some("2026-12-09T19:30:00Z"));
        assert_eq!(parse_utc("2026-13-01"), None);
        assert_eq!(parse_utc("2026-02-29"), None);
        assert_eq!(parse_utc("2024-02-29").map(fmt_utc).as_deref(), Some("2024-02-29T00:00:00Z"));
        assert_eq!(parse_utc("2026-04-31"), None);
        assert_eq!(parse_utc("soon"), None);
        assert_eq!(parse_utc(""), None);
    }

    #[cfg(unix)]
    #[test]
    fn host_16_codex_reader_speaks_handshake_and_ends_hung_program() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let prog = d.path().join("fake-codex");
        let body =
            "#!/bin/sh\nread a\necho '{\"id\":1,\"result\":{}}'\nread b\nread c\necho '{\"id\":2,\"result\":{\"rateLimits\":{\"primary\":{\"usedPercent\":12,\"windowDurationMins\":300,\"resetsAt\":1795000000},\"planType\":\"plus\"}}}'\n";
        std::fs::write(&prog, body).unwrap();
        std::fs::set_permissions(&prog, std::fs::Permissions::from_mode(0o755)).unwrap();
        let v = read_codex(&prog.display().to_string(), Duration::from_secs(10)).expect("codex result");
        let r = codex_reading(&v).unwrap();
        assert_eq!((r.plan.as_deref(), r.used_fraction, r.window_mins), (Some("plus"), Some(0.12), Some(300)));

        let silent = d.path().join("silent-codex");
        std::fs::write(&silent, "#!/bin/sh\nexec /bin/sleep 30\n").unwrap();
        std::fs::set_permissions(&silent, std::fs::Permissions::from_mode(0o755)).unwrap();
        let t = Instant::now();
        assert_eq!(read_codex(&silent.display().to_string(), Duration::from_millis(300)), Err(RunError::TimedOut));
        assert!(t.elapsed() < Duration::from_secs(5), "hung codex was ended at the timeout");
        assert_eq!(read_codex("/nonexistent-delphi-codex", Duration::from_secs(1)), Err(RunError::NotFound));
    }

    #[cfg(unix)]
    #[test]
    fn host_16_run_with_timeout_ends_hung_program_and_reports_missing() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let hung = d.path().join("hung");
        std::fs::write(&hung, "#!/bin/sh\nexec /bin/sleep 30\n").unwrap();
        std::fs::set_permissions(&hung, std::fs::Permissions::from_mode(0o755)).unwrap();
        let t = Instant::now();
        assert_eq!(run_with_timeout(&hung.display().to_string(), &[], Duration::from_millis(300)), Err(RunError::TimedOut));
        assert!(t.elapsed() < Duration::from_secs(5), "hung process was ended at the timeout");
        assert_eq!(run_with_timeout("/nonexistent-delphi-bin", &[], Duration::from_secs(1)), Err(RunError::NotFound));
    }
}
