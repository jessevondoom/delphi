//! `delphi quota [--refresh] [--json]` (`specs/149` §4.7): what each carrier's own meter says, from `local/quota.json`. Reads no
//! model. A refresh reads only the carriers the workspace has an endpoint for, and Claude's account endpoint only when the operator
//! opted in with `[harness.claude] quota_source = "oauth"`.

use delphi_engine::quota::{self, Cache, Wants};
use std::path::Path;
use std::time::Duration;

const CARRIERS: [&str; 4] = ["agy", "claude", "codex", "copilot"];

/// Why a carrier has no meter, in words the operator can act on.
fn why_none(carrier: &str, wants: &Wants, has_endpoint: bool) -> &'static str {
    match (carrier, has_endpoint) {
        (_, false) => "no endpoint configured",
        ("claude", _) if !wants.claude_oauth => "not read: `[harness.claude] quota_source = \"oauth\"` turns on the account read; a Claude run also fills it",
        ("copilot", _) if !wants.copilot_gh => "not read: `[harness.copilot] quota_source = \"gh\"` turns on the pool read",
        _ => "no reading yet: unknown",
    }
}

pub fn render(cache: &Cache, wants: &Wants, endpoints: &[&str], now: i64, max_age: i64) -> String {
    let mut out = String::new();
    for c in CARRIERS {
        match cache.get(c, now) {
            Some((m, age)) => {
                let stale = if age > max_age { ", stale: not used by routing" } else { "" };
                out.push_str(&format!("{c}: {} (read {} ago{stale})\n", quota::describe_meter(m, now), delphi_engine::pool::fmt_secs(age)));
            }
            None => out.push_str(&format!("{c}: {}\n", why_none(c, wants, endpoints.contains(&c)))),
        }
    }
    out
}

pub fn cli(args: &[String], ws_dir: &Path) -> i32 {
    let has = |n: &str| args.iter().any(|a| a == n);
    let cfg_text = std::fs::read_to_string(ws_dir.join("config.toml")).unwrap_or_default();
    let cfg = match delphi_adapter::config::Config::parse(&cfg_text) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("delphi quota: config.toml: {}", e.join("; "));
            return 1;
        }
    };
    let wants = quota::wants_of(&cfg);
    let local = ws_dir.join("local");
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let max_age = cfg.quota.max_age_secs.unwrap_or(quota::MAX_AGE_SECS);
    let mut cache = Cache::load(&local);
    if has("--refresh") {
        let claude = || quota::read_claude(&quota::claude_token, &|t| quota::fetch_claude_usage(t, Duration::from_secs(10)));
        let codex = || quota::read_codex("codex", Duration::from_secs(8));
        quota::refresh(&mut cache, wants, now, max_age, true, &quota::run_cli, &claude, &codex);
        if let Err(e) = cache.save(&local) {
            eprintln!("delphi quota: cannot write {}: {e}", quota::cache_path(&local).display());
            return 1;
        }
    }
    if has("--json") {
        println!("{}", serde_json::to_string_pretty(&cache).unwrap_or_default());
        return 0;
    }
    let endpoints: Vec<&str> = cfg.endpoints.iter().filter(|e| cfg.is_allowed(&e.id)).filter_map(quota::carrier_of).collect();
    print!("{}", render(&cache, &wants, &endpoints, now, max_age));
    if !has("--refresh") && cache.meters.is_empty() {
        println!("nothing cached yet: `delphi quota --refresh` reads the meters now; the daemon refreshes them while it runs");
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_carrier_shows_its_meter_with_its_age_or_says_why_it_has_none() {
        let mut c = Cache::default();
        let m = quota::agy_meter("Gemini Models\tWeekly\t32%\t2026-12-11T00:00:00Z\n").unwrap();
        c.meters.insert("agy".into(), quota::Cached { meter: m, read_at: 1_000 });
        let w = Wants { agy: true, ..Default::default() };
        let s = render(&c, &w, &["agy", "claude"], 1_090, 600);
        assert!(s.contains("agy: ") && s.contains("68% used") && s.contains("read 1m ago") && !s.contains("stale"), "{s}");
        assert!(s.contains("claude: not read") && s.contains("codex: no endpoint configured"), "{s}");
        assert!(render(&c, &w, &["agy"], 2_000, 600).contains("stale: not used by routing"));
    }
}
