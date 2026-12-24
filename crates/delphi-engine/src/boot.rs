//! Assemble an [`Engine`] from a workspace on disk: `config.toml` (endpoints, access policy, models,
//! projects, enabled roles, budget, approval timeout), credentials, the usage ledger and the model client.

use crate::approval::Broker;
use crate::engine::{Engine, Settings};
use crate::mission::SecretRegistry;
use crate::model::{HttpModelClient, ModelClient};
use crate::probe::GitProbe;
use crate::service::EngineService;
use crate::workspace::WorkspacePaths;
use delphi_adapter::config::{Config, SharedConfig};
use delphi_adapter::credential::{CredentialStore, Resolver};
use delphi_adapter::http::{build_client, RetryPolicy};
use delphi_core::hub::Hub;
use delphi_core::ledger::Ledger;
use delphi_core::lock::{self, access_blocks, hash};
use delphi_core::provenance::OriginRules;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn expand_home(p: &str) -> PathBuf {
    match p.strip_prefix("~/") {
        Some(rest) => PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(rest),
        None => PathBuf::from(p),
    }
}

/// `projects = ["~/code/my-project"]` → (`my-project`, canonical path). Names are the directory name,
/// lowercased, for `@project/<name>/…`.
pub fn project_roots(root: &toml::Value) -> Vec<(String, PathBuf)> {
    root.get("workspace")
        .and_then(|w| w.get("projects"))
        .and_then(|p| p.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str())
                .map(expand_home)
                .filter_map(|p| {
                    let canon = std::fs::canonicalize(&p).ok()?;
                    let name = canon.file_name()?.to_string_lossy().to_lowercase();
                    Some((name, canon))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// [`project_roots`] of the workspace's `config.toml` as it is now, or why it cannot be read. `app.project_open` renews the daemon's list
/// from it (`specs/138b` §21.2 item 3): the same key of the same file a restart would load.
pub fn project_roots_now(ws_dir: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let text = std::fs::read_to_string(ws_dir.join("config.toml")).map_err(|e| format!("config.toml cannot be read: {e}"))?;
    Ok(project_roots(&toml::from_str(&text).map_err(|e| format!("config.toml is not valid TOML: {e}"))?))
}

/// Operational settings from `config.toml`, with the defaults of `crates/delphi/config.example.toml`.
pub fn settings_from(root: &toml::Value) -> Settings {
    let mut s = Settings { loop_cfg: crate::loopctl::LoopConfig::from_root(root), native_sandbox_check: true, ..Settings::default() };
    // `specs/119` §14 item 3: retraction lookup, an archived copy when a page is gone, and citation chaining are on for every
    // workspace whose config does not set them; each stays a key the operator can turn off below. `Settings::default()` leaves them
    // off, so an engine built without a config (a test's) never asks the archive or the citation index.
    s.retractions = true;
    s.archive.enabled = true;
    s.chain.enabled = true;
    if let Some(v) = root.get("budget").and_then(|b| b.get("mission_budget_usd")).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))) {
        s.mission_budget_usd = v;
    }
    // Spec 123 §4: a Council's token ceiling (0 turns it off), and the money ceiling it keeps for workspaces that set one.
    if let Some(v) = root.get("budget").and_then(|b| b.get("council_budget_tokens")).and_then(|v| v.as_integer()).filter(|v| *v >= 0) {
        s.council_budget_tokens = v as u64;
    }
    if let Some(v) = root.get("budget").and_then(|b| b.get("council_budget_usd")).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|i| i as f64))).filter(|v| *v >= 0.0) {
        s.council_budget_usd = v;
    }
    if let Some(v) = root.get("hitl").and_then(|b| b.get("approval_timeout_sec")).and_then(|v| v.as_integer()).filter(|v| *v > 0) {
        s.approval_timeout = Duration::from_secs(v as u64);
    }
    if let Some(v) = root.get("away").and_then(|b| b.get("approval_park_max_sec")).and_then(|v| v.as_integer()).filter(|v| *v > 0) {
        s.approval_park_max = Duration::from_secs(v as u64);
    }
    if let Some(v) = root.get("session").and_then(|b| b.get("summary")).and_then(|v| v.as_str()).and_then(crate::summary::SummaryMode::parse) {
        s.session_summary = v;
    }
    if let Some(v) = root.get("session").and_then(|b| b.get("conversation_tokens")).and_then(|v| v.as_integer()).filter(|v| *v >= 0) {
        s.conversation_tokens = v as usize;
    }
    if let Some(v) = root.get("optimistic").and_then(|b| b.get("review_wait_sec")).and_then(|v| v.as_integer()).filter(|v| *v > 0) {
        s.decision_review_wait = Duration::from_secs(v as u64);
    }
    if let Some(sc) = root.get("seats") {
        s.require_families = sc.get("require_families").and_then(|v| v.as_integer()).filter(|v| *v >= 1).map(|v| v.min(8) as u32);
        if let Some(n) = sc.get("max_foreign_seats").and_then(|v| v.as_integer()).filter(|v| *v >= 0) {
            s.max_foreign_seats = n.min(64) as u32;
        }
        if let Some(n) = sc.get("max_foreign_tokens").and_then(|v| v.as_integer()).filter(|v| *v >= 0) {
            s.max_foreign_tokens = n as u64;
        }
        // Spec 132 §5.4 item 2: pinned (`lock::PINNED_KEYS`), so this is the ratified copy's value. Anything but "two" keeps "all".
        s.spread_all = sc.get("spread").and_then(|v| v.as_str()) != Some("two");
    }
    // Spec 135 §6: a review's commands (a list of argv lists, at most 8, each non-empty) and its diff cap (1,000 to 200,000
    // characters). A value of the wrong shape keeps the default.
    if let Some(fg) = root.get("forge") {
        // §14.9 item 1: an entry is an argv, or a table `{ argv = [...], result = "regex" }` whose pattern the test runner's result
        // matches in the command's output.
        if let Some(list) = fg.get("review_commands").and_then(|v| v.as_array()) {
            let argv_of = |a: &toml::Value| a.as_array().map(|w| w.iter().map(|x| x.as_str().map(String::from)).collect::<Option<Vec<_>>>()).unwrap_or(None).filter(|w| !w.is_empty());
            let entry = |a: &toml::Value| -> Option<crate::review_job::ReviewCommand> {
                match a.as_table() {
                    None => argv_of(a).map(crate::review_job::ReviewCommand::from),
                    Some(t) if t.keys().all(|k| k == "argv" || k == "result") => {
                        let result = match t.get("result") {
                            None => None,
                            Some(r) => Some(r.as_str().filter(|p| crate::review_job::result_pattern(p).is_ok())?.to_string()),
                        };
                        Some(crate::review_job::ReviewCommand { argv: argv_of(t.get("argv")?)?, result })
                    }
                    Some(_) => None,
                }
            };
            let parsed: Option<Vec<crate::review_job::ReviewCommand>> = list.iter().map(entry).collect();
            if let Some(cmds) = parsed.filter(|c| c.len() <= 8) {
                s.review_commands = Some(cmds);
            }
        }
        if let Some(n) = fg.get("review_diff_chars").and_then(|v| v.as_integer()).filter(|v| (1_000..=200_000).contains(v)) {
            s.review_diff_chars = n as usize;
        }
        // §14.3 item 1: 0 turns the call sites and Round 0 off.
        if let Some(n) = fg.get("review_context_chars").and_then(|v| v.as_integer()).filter(|v| (0..=100_000).contains(v)) {
            s.review_context_chars = n as usize;
        }
        // §20.6 item 3 (OQ-A6-2): raised by the operator in config only; out of range keeps the default.
        if let Some(n) = fg.get("pr_read_max_batches").and_then(|v| v.as_integer()).filter(|v| (1..=16).contains(v)) {
            s.pr_read_max_batches = n as usize;
        }
        // §21 item 2 (A8-S1a): pinned (`lock::PINNED_KEYS`), so this is the ratified copy's value; only `none` changes the default.
        if fg.get("ask_family_tools").and_then(|v| v.as_str()) == Some("none") {
            s.ask_family_tools = "none".into();
        }
        // §14.7 rule 1: `[forge.tools.<harness>] read`, a list of names; `forge_tools::read_list` keeps only the carrier's read tools,
        // so a list can narrow or turn off (`[]`) a carrier's read tools, never widen them. A value of the wrong shape is ignored.
        if let Some(t) = fg.get("tools").and_then(|v| v.as_table()) {
            for (h, v) in t {
                if let Some(list) = v.get("read").and_then(|r| r.as_array()).and_then(|a| a.iter().map(|x| x.as_str().map(String::from)).collect::<Option<Vec<_>>>()) {
                    s.forge_tools.insert(h.clone(), list);
                }
            }
        }
    }
    // Spec 104 §12 A4: `[access]` is one of the pinned blocks, so this is the ratified copy's value; a live edit does not count.
    if let Some(n) = root.get("access").and_then(|a| a.get("standing_foreign_tokens")).and_then(|v| v.as_integer()).filter(|v| *v >= 0) {
        s.standing_foreign_tokens = n as u64;
    }
    if let Some(n) = root.get("council").and_then(|c| c.get("stall_secs")).and_then(|v| v.as_integer()).filter(|v| *v >= 0) {
        s.council_stall_secs = n.min(86_400) as u64;
    }
    if let Some(b) = root.get("council").and_then(|c| c.get("earlier_rulings")).and_then(|v| v.as_bool()) {
        s.council_earlier_rulings = b;
    }
    if let Some(n) = root.get("research").and_then(|r| r.get("thin_below")).and_then(|v| v.as_integer()).filter(|v| *v >= 1) {
        s.thin_below = n.min(50) as usize;
    }
    // `specs/098` §20.10 D1a: 0 to 10; a negative number or anything not a number keeps the default.
    if let Some(n) = root.get("research").and_then(|r| r.get("recall_max")).and_then(|v| v.as_integer()).filter(|v| *v >= 0) {
        s.recall_max = n.min(10) as usize;
    }
    // `specs/098` §20.3 R8: a positive integer each, capped; anything else keeps the default.
    let research_int = |k: &str| root.get("research").and_then(|r| r.get(k)).and_then(|v| v.as_integer()).filter(|v| *v >= 1);
    if let Some(n) = research_int("triage_min_runs") {
        s.triage.min_runs = n.min(100) as u32;
    }
    if let Some(n) = research_int("triage_min_claims") {
        s.triage.min_claims = n.min(1000) as u32;
    }
    if let Some(n) = research_int("triage_snooze_days") {
        s.triage.snooze_days = n.min(365);
    }
    // `specs/098` §22.2: "list" or "cards"; anything else keeps the default, the list.
    if let Some(m) = root.get("research").and_then(|r| r.get("triage")).and_then(|v| v.as_str()).and_then(crate::source_triage::Mode::parse) {
        s.triage_mode = m;
    }
    // `specs/114` §3 item 3: when a new question continues a topic Delphi has. A share of the question's content words (above 0, at
    // most 1) and a retrieval score (0 to 1); anything else keeps the default.
    let bar = |key: &str| root.get("research").and_then(|r| r.get(key)).and_then(|v| v.as_float().or_else(|| v.as_integer().map(|n| n as f64)));
    if let Some(x) = bar("continue_overlap").filter(|x| *x > 0.0 && *x <= 1.0) {
        s.continue_bar.overlap = x;
    }
    if let Some(x) = bar("continue_score").filter(|x| (0.0..=1.0).contains(x)) {
        s.continue_bar.score = x;
    }
    // Due topics (`specs/112` §5.2): the days after which a topic's newest run is old, and the bounds a record's own figure is
    // held to. Each is 1 to 3650 days; anything else keeps the default, and bounds the wrong way round keep both defaults.
    if let Some(r) = root.get("research") {
        let days = |k: &str| r.get(k).and_then(|v| v.as_integer()).filter(|v| (1..=3650).contains(v)).map(|v| v as u64);
        let d = crate::research_record::Refresh::default();
        let (min, max) = match (days("refresh_days_min").unwrap_or(d.min), days("refresh_days_max").unwrap_or(d.max)) {
            (min, max) if min <= max => (min, max),
            _ => (d.min, d.max),
        };
        s.research_refresh = crate::research_record::Refresh { days: days("refresh_days").unwrap_or(d.days), min, max };
    }
    // Archived copies (`specs/101` §5, §8; on by default, `specs/119` §14 item 3): a boolean, off only when it is exactly `false`; the
    // endpoint must be an https URL, else the pinned default stays. Any other value of either keeps the default.
    if let Some(r) = root.get("research") {
        if let Some(b) = r.get("archive_fallback").and_then(|v| v.as_bool()) {
            s.archive.enabled = b;
        }
        if let Some(e) = r.get("archive_endpoint").and_then(|v| v.as_str()).map(str::trim).filter(|e| e.starts_with("https://") && e.len() <= 300 && delphi_adapter::reqwest::Url::parse(e).is_ok()) {
            s.archive.endpoint = e.to_string();
        }
        // `specs/119` §18 item 2: lookups one research run may make, 1 to 20; anything else keeps the default of 3.
        if let Some(n) = r.get("archive_per_run").and_then(|v| v.as_integer()).filter(|v| (1..=20).contains(v)) {
            s.archive.per_run = n as usize;
        }
    }
    // Citation chaining (`specs/101` §6, §8; on by default, `specs/119` §14 item 3): a boolean, off only when it is exactly `false`; the endpoint must be an https URL with no
    // credentials, query or fragment, else the pinned default stays; the bounds are counts in a range, and a value of the wrong kind or
    // outside the range keeps the default.
    if let Some(r) = root.get("research") {
        if let Some(b) = r.get("citation_chaining").and_then(|v| v.as_bool()) {
            s.chain.enabled = b;
        }
        if let Some(e) = r.get("citation_endpoint").and_then(|v| v.as_str()).map(str::trim).filter(|e| e.len() <= 300 && crate::research_chain::lookup_url(e, crate::research_chain::Direction::References, "10.1000/x").is_some()) {
            s.chain.endpoint = e.to_string();
        }
        let count = |key: &str, max: i64| r.get(key).and_then(|v| v.as_integer()).filter(|v| (1..=max).contains(v)).map(|n| n as usize);
        if let Some(n) = count("chain_depth", 3) {
            s.chain.depth = n;
        }
        if let Some(n) = count("chain_fanout", 10) {
            s.chain.fanout = n;
        }
        if let Some(n) = count("chain_max_per_seed", 50) {
            s.chain.max_per_seed = n;
        }
        if let Some(n) = count("chain_max_calls", 200) {
            s.chain.max_calls = n;
        }
        // Reading a chained work as a page (`specs/101` §6 item 8): the pinned DOI-resolution endpoint, under the same rule as the index
        // endpoint (https, no credentials, query or fragment), and the page cap.
        if let Some(e) = r.get("doi_endpoint").and_then(|v| v.as_str()).map(str::trim).filter(|e| e.len() <= 300 && crate::research_chain::resolve_url(e, "10.1000/x").is_some()) {
            s.chain.doi_endpoint = e.to_string();
        }
        if let Some(n) = count("chain_max_pages", 50) {
            s.chain.max_pages = n;
        }
    }
    // The caps of the wider fetch (`specs/098` §7.5 item 7a, slice S1d): counts of 1..=100, and a value of the wrong kind keeps the
    // default. The fetch itself is always on; an old `ladder` key is ignored (§13.2).
    if let Some(r) = root.get("research") {
        if let Some(n) = r.get("fetch_per_host").and_then(|v| v.as_integer()).filter(|v| (1..=100).contains(v)) {
            s.wider_fetch.per_host = n as usize;
        }
        if let Some(n) = r.get("fetch_per_run").and_then(|v| v.as_integer()).filter(|v| (1..=100).contains(v)) {
            s.wider_fetch.per_run = n as usize;
        }
    }
    // `[research.limits]` (`specs/112` §4 item 6): the one limits table of a research run. Each key is a count inside its range; a
    // value outside it, or of the wrong kind, keeps the default (the host runner's figure of before the table).
    if let Some(t) = root.get("research").and_then(|r| r.get("limits")) {
        let l = &mut s.research_limits;
        let count = |k: &str, lo: i64, hi: i64| t.get(k).and_then(|v| v.as_integer()).filter(|v| (lo..=hi).contains(v));
        for (i, d) in ["quick", "survey", "deep"].iter().enumerate() {
            if let Some(n) = count(&format!("pages_{d}"), 1, 40) {
                l.pages[i] = n as usize;
            }
            if let Some(n) = count(&format!("steps_{d}"), 1, 200) {
                l.steps[i] = n as u32;
            }
        }
        if let Some(n) = count("job_secs", 30, 3600) {
            l.job_secs = n as u64;
        }
        if let Some(n) = count("concurrent", 1, 8) {
            l.concurrent = n as usize;
        }
        if let Some(n) = count("page_chars", 1000, 200_000) {
            l.page_chars = n as usize;
        }
        if let Some(d) = t.get("depth").and_then(|v| v.as_str()).and_then(delphi_core::research::Depth::parse) {
            l.depth = d;
        }
        if let Some(n) = count("pictures_per_source", 0, 50) {
            l.pictures_per_source = n as usize;
        }
        if let Some(n) = count("pictures_per_run", 0, 200) {
            l.pictures_per_run = n as usize;
        }
    }
    // `[research] retractions` and `retractions_stale_days` (`specs/101` §4, §8; on by default, `specs/119` §14 item 3): a boolean, off only when exactly `false`; the age is 1 to 3650
    // days. A value of the wrong kind keeps the default.
    if let Some(b) = root.get("research").and_then(|r| r.get("retractions")).and_then(|v| v.as_bool()) {
        s.retractions = b;
    }
    // `[research] images` (`specs/118` §3 item 1): a boolean, on unless exactly `false`. A value of the wrong kind keeps the default.
    if let Some(b) = root.get("research").and_then(|r| r.get("images")).and_then(|v| v.as_bool()) {
        s.research_images = b;
    }
    // `[research] svg` (`specs/118` §11 decision 1): a boolean, off unless exactly `true`. A value of the wrong kind keeps the default.
    if let Some(b) = root.get("research").and_then(|r| r.get("svg")).and_then(|v| v.as_bool()) {
        s.research_svg = b;
    }
    if let Some(n) = root.get("research").and_then(|r| r.get("retractions_stale_days")).and_then(|v| v.as_integer()).filter(|v| (1..=3650).contains(v)) {
        s.retractions_stale_days = n;
    }
    // The corroboration numbers (`specs/098` §18): each ignored when it is not the right kind of value, so a typo keeps the default.
    if let Some(r) = root.get("research") {
        if let Some(n) = r.get("young_domain_days").and_then(|v| v.as_integer()).filter(|v| (0..=3650).contains(v)) {
            s.support.young_domain_days = n as u32;
        }
        if let Some(n) = r.get("burst_hours").and_then(|v| v.as_integer()).filter(|v| (0..=720).contains(v)) {
            s.support.burst_hours = n as u32;
        }
        if let Some(x) = r.get("similar_above").and_then(|v| v.as_float()).filter(|v| *v > 0.0 && *v <= 1.0) {
            s.support.similar_above = x;
        }
        if let Some(b) = r.get("unfamiliar_counts").and_then(|v| v.as_bool()) {
            s.support.unfamiliar_counts = b;
        }
    }
    // The confidence ladder (`specs/100` §3.2): counts of 1..=50 and on/off switches; a value of the wrong kind keeps the default.
    if let Some(t) = root.get("research").and_then(|r| r.get("tiers")) {
        let count = |k: &str| t.get(k).and_then(|v| v.as_integer()).filter(|v| (1..=50).contains(v)).map(|v| v as usize);
        let switch = |k: &str| t.get(k).and_then(|v| v.as_bool());
        let d = &mut s.tiers;
        d.corroborated_origins = count("corroborated_origins").unwrap_or(d.corroborated_origins);
        d.substantiated_trusted = count("substantiated_trusted").unwrap_or(d.substantiated_trusted);
        d.vetted_origins = count("vetted_origins").unwrap_or(d.vetted_origins);
        d.vetted_trusted = count("vetted_trusted").unwrap_or(d.vetted_trusted);
        d.corroborated_on = switch("corroborated_enabled").unwrap_or(d.corroborated_on);
        d.substantiated_on = switch("substantiated_enabled").unwrap_or(d.substantiated_on);
        d.vetted_on = switch("vetted_enabled").unwrap_or(d.vetted_on);
        d.fast_lane_on = switch("fast_lane_enabled").unwrap_or(d.fast_lane_on);
        s.tiers = s.tiers.clone().ordered();
    }
    s.hooks = crate::hooks::parse(root).0;
    if let Some(r) = root.get("relay") {
        if r.get("step_up").and_then(|v| v.as_str()) == Some("totp") {
            s.relay_totp_credential = r.get("totp_credential").and_then(|v| v.as_str()).map(str::trim).filter(|v| !v.is_empty()).map(String::from);
        }
    }
    if let Some(o) = root.get("optimistic") {
        if let Some(a) = o.get("approver").and_then(|v| v.as_str()).and_then(crate::provisional::ApproverKind::parse) {
            s.approver = a;
        }
        if let Some(a) = o.get("second_seat").and_then(|v| v.as_str()).and_then(crate::provisional::SecondSeat::parse) {
            s.second_seat = a;
        }
        if let Some(n) = o.get("max_decisions").and_then(|v| v.as_integer()).filter(|v| *v > 0) {
            s.max_decisions = n as u32;
        }
        if let Some(n) = o.get("max_approver_calls").and_then(|v| v.as_integer()).filter(|v| *v >= 0) {
            s.max_approver_calls = n as u32;
        }
        if let Some(a) = o.get("unseconded").and_then(|v| v.as_str()).and_then(crate::provisional::Unseconded::parse) {
            s.unseconded = a;
        }
    }
    if let Some(agents_val) = root.get("agents") {
        if let Some(list) = agents_val.get("forbidden").and_then(|v| v.as_array()) {
            s.forbidden_agents = list.iter().filter_map(|x| x.as_str().map(String::from)).collect();
        }
        if let Some(fleet) = agents_val.get("fleet").and_then(|v| v.as_str()) {
            s.fleet = fleet.to_string();
        }
        let interactive: Vec<String> = agents_val.get("interactive")
            .and_then(|v| v.as_array())
            .map(|list| list.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        let enabled: Vec<String> = agents_val.get("enabled")
            .and_then(|v| v.as_array())
            .map(|list| list.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        if !interactive.is_empty() {
            s.interactive_agents = interactive.clone();
            s.enabled_agents = interactive;
        } else if !enabled.is_empty() {
            s.interactive_agents = enabled.clone();
            s.enabled_agents = enabled;
        }
    }
    if let Some(v) = root.get("routing").and_then(|r| r.get("degrade_prompt_secs")).and_then(|v| v.as_integer()).filter(|v| *v > 0) {
        s.degrade_wait = Duration::from_secs(v as u64);
    }
    if let Some(v) = root.get("routing").and_then(|r| r.get("checkpoint_model")).and_then(|v| v.as_bool()) {
        s.checkpoint_model = v;
    }
    if let Some(v) = root.get("routing").and_then(|r| r.get("checkpoint_wait_sec")).and_then(|v| v.as_integer()).filter(|v| *v > 0) {
        s.checkpoint_wait = Duration::from_secs(v as u64);
    }
    if let Some(v) = root.get("routing").and_then(|r| r.get("max_park_secs")).and_then(|v| v.as_integer()).filter(|v| *v >= 0) {
        s.park_max = Some(Duration::from_secs(v as u64));
    }
    if let Some(v) = root.get("harness").and_then(|h| h.get("subscription_budget_tokens")).and_then(|v| v.as_integer()).filter(|v| *v > 0) {
        s.harness_token_cap = v as u64;
    }
    s.harness_claude = crate::harness_opts::parse(root, crate::harness::Cli::Claude).0;
    s.harness_agy = crate::harness_opts::parse(root, crate::harness::Cli::Agy).0;
    // `specs/089` §19 item 2: agy sends nothing after its first event until it answers, so its idle clock is 900 s unless its ratified
    // block says otherwise. `Settings::default()` leaves it empty, so engine tests that set a short `harness_idle` keep their meaning.
    s.harness_agy.idle_secs.get_or_insert(crate::harness_opts::AGY_IDLE_DEFAULT_SECS);
    s.harness_codex = crate::harness_opts::parse(root, crate::harness::Cli::Codex).0;
    s.harness_copilot = crate::harness_opts::parse(root, crate::harness::Cli::Copilot).0;
    s.learning = crate::learn::LearningSettings::parse(root).0;
    s.history = crate::history_record::Settings::parse(root).0;
    if let Some(v) = root.get("harness").and_then(|h| h.get("first_event_secs")).and_then(|v| v.as_integer()).filter(|v| *v >= 0) {
        s.harness_first_event = Duration::from_secs(v as u64);
    }
    if let Some(v) = root.get("harness").and_then(|h| h.get("connector_settle_secs")).and_then(|v| v.as_integer()).filter(|v| *v >= 0) {
        s.connector_settle = Duration::from_secs(v as u64);
    }
    s
}

fn now_rfc3339() -> String {
    delphi_core::time::now_rfc3339()
}

/// Re-read `config.toml` through the ratification rule and swap it into the running engine. Called after the
/// operator ratifies an endpoint change, so it takes effect without a restart. Returns the new notices, with the one that names what
/// of the change waits for a restart ([`Reloaded::restart`]).
/// From a committed snapshot only (§20.17.5 item 2): "not reloaded" while an app change is settling.
pub fn reload_config(engine: &Engine) -> Result<Vec<String>, String> {
    reload_committed(engine, delphi_core::registry_lock::LOCK_WAIT).unwrap_or_else(|| Err(NOT_RELOADED.into())).map(|r| r.notices.into_iter().chain(r.restart).collect())
}

/// What a caller other than the config follower is told when [`reload_committed`] loads nothing (§20.17.5 item 2).
pub const NOT_RELOADED: &str = "not reloaded: an app change is settling; Delphi loads it once it is settled";

/// What a reload found: the attach notices, and the sentence naming a ratified change the daemon reads only at start.
pub struct Reloaded {
    pub notices: Vec<String>,
    pub restart: Option<String>,
}

/// The load itself, with the restart sentence apart. Called only by [`reload_committed_locked`] (§20.17.5 item 2; a test fences it).
fn reload_unchecked(engine: &Engine) -> Result<Reloaded, String> {
    // What the configuration is built from is noted first, and even when the file then fails to load: a bad file is reported once,
    // not at every look of [`follow_ratified`].
    let now = LoadedFrom::read(&engine.ws.dir);
    let before = std::mem::replace(&mut *engine.cfg_from.lock().unwrap_or_else(|e| e.into_inner()), now.clone());
    let live = std::fs::read_to_string(engine.ws.dir.join("config.toml")).map_err(|e| format!("cannot read config.toml: {}", e))?;
    let (text, notices) = effective_config(&engine.ws.dir, &live)?;
    let cfg = Config::parse(&text).map_err(|errs| format!("config.toml has problems:\n  - {}", errs.join("\n  - ")))?;
    engine.cfg.set(cfg);
    Ok(Reloaded { notices, restart: restart_sentence(&restart_needed(&before.blocks, &now.blocks)) })
}

/// What a running configuration was built from: the pin of the ratified endpoint/access copy (`config.toml#access` in
/// `local/ratified.lock`) and that copy's text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LoadedFrom {
    pub pin: Option<String>,
    pub blocks: String,
}

impl LoadedFrom {
    pub fn read(ws_dir: &Path) -> LoadedFrom {
        LoadedFrom { pin: access_pin(ws_dir), blocks: std::fs::read_to_string(ws_dir.join("local/ratified").join(crate::ratify::CONFIG_COPY)).unwrap_or_default() }
    }
}

/// The pin of the ratified endpoint/access copy, if there is one.
fn access_pin(ws_dir: &Path) -> Option<String> {
    lock::read(&ws_dir.join("local/ratified.lock")).ok().and_then(|l| l.files.get(crate::ratify::CONFIG_KEY).cloned())
}

/// Follow a ratification of `config.toml#access` that this daemon did not make. The console's `/ratify` reloads the configuration
/// itself, but a CLI flow that ratifies in its own process (`delphi bridge setup`, `delphi setup`, `delphi research setup`,
/// `delphi bundle connectors map`) only changes the pin, and a running daemon kept the old values until it was restarted (the page
/// budget of 2026-11-28). Cheap: the lock file is read. `None` when the pin is the one the running configuration was built from.
pub fn follow_ratified(engine: &Engine) -> Option<Result<Reloaded, String>> {
    if engine.cfg_from.lock().unwrap_or_else(|e| e.into_inner()).pin == access_pin(&engine.ws.dir) {
        return None;
    }
    reload_committed(engine, FOLLOW_WAIT)
}

/// How long the config follower waits for the writer locks before it leaves the look to the next tick.
const FOLLOW_WAIT: std::time::Duration = std::time::Duration::from_millis(200);

/// Reload the configuration from a committed snapshot only (`specs/138b` §20.17.5, red-team #1297 P1-1 and round 3 P1-B): under the
/// writer locks, taken within `wait`, and only when the files are a committed snapshot ([`crate::ratify_commit::snapshot`]). `None` when
/// the locks are not free within `wait` or an app change is settling: nothing is loaded and what the configuration was built from is
/// left as it was, so the follower's next look tries again; any other caller says [`NOT_RELOADED`]. Every reload of a running daemon
/// goes through here.
pub fn reload_committed(engine: &Engine, wait: std::time::Duration) -> Option<Result<Reloaded, String>> {
    reload_committed_with(engine, wait, || ()).map(|((), r)| r)
}

/// [`reload_committed`], with `first` run under the same locks and only when the reload goes ahead: the console's credential handover
/// (137-A1), which belongs to the configuration it is loaded with.
pub fn reload_committed_with<T>(engine: &Engine, wait: std::time::Duration, first: impl FnOnce() -> T) -> Option<(T, Result<Reloaded, String>)> {
    crate::ratify_commit::with_writer_locks_within(&engine.ws.home, &engine.ws.dir, wait, || {
        if crate::ratify_commit::snapshot(&engine.ws.dir, &engine.ratify_settle) != crate::ratify_commit::Snapshot::Committed {
            return None;
        }
        let t = first();
        Some((t, reload_unchecked(engine)))
    })
    .ok()
    .flatten()
}

/// [`reload_committed`] for a caller that already holds the writer locks (the app's apply, after its commit): the same check, the locks
/// not taken again.
pub fn reload_committed_locked(engine: &Engine) -> Option<Result<Reloaded, String>> {
    if crate::ratify_commit::snapshot(&engine.ws.dir, &engine.ratify_settle) != crate::ratify_commit::Snapshot::Committed {
        return None;
    }
    Some(reload_unchecked(engine))
}

/// How often the start gate tries a commit that settles on its own, and for how long (§20.17.5 item 3).
const GATE_EVERY: std::time::Duration = if cfg!(test) { std::time::Duration::from_millis(50) } else { std::time::Duration::from_secs(5) };
/// One start deadline for recovery, every lock wait and the snapshot, short of the launcher's 15 s ready wait (`spawn::START_TIMEOUT`,
/// #1298 round 2 item 3), so a start that cannot settle fails with its reason rather than a launcher timeout.
const GATE_LIMIT: std::time::Duration = if cfg!(test) { std::time::Duration::from_millis(400) } else { std::time::Duration::from_secs(12) };

/// The configuration a start is built from, captured under the start gate's writer locks (#1298 round 2 item 3): policy consumers use it
/// and do not reopen the files.
pub(crate) struct StartSnapshot {
    pub loaded_from: LoadedFrom,
    pub text: String,
    pub notices: Vec<String>,
}

impl StartSnapshot {
    fn capture(ws_dir: &Path) -> Result<StartSnapshot, String> {
        // What it is built from is read before the files, so a ratification made while they are read is followed later rather than missed.
        let loaded_from = LoadedFrom::read(ws_dir);
        let live_text = std::fs::read_to_string(ws_dir.join("config.toml")).map_err(|e| format!("cannot read {}/config.toml: {}", ws_dir.display(), e))?;
        let (text, notices) = effective_config(ws_dir, &live_text)?;
        Ok(StartSnapshot { loaded_from, text, notices })
    }
}

/// The start gate (`specs/138b` §20.17.5 item 3, red-team #1297 round 3 P1-A; #1298 rounds 2-4): one writer-lock acquisition covers
/// start-up recovery, the eligibility check (the durable blockers: a journal, a keep record, a decided receipt, a binding not closed, a
/// held phase) and the snapshot the start is built from. A state that settles on its own is tried again every [`GATE_EVERY`]; one only
/// the operator can settle ends the start at once. One deadline, [`GATE_LIMIT`], bounds it all, each lock wait included. Either way the
/// start fails closed with `delphi doctor --fix` named, before any policy is built.
pub(crate) fn start_gate(home: &Path, ws_dir: &Path, settle: &crate::ratify_commit::Settle, fs: &dyn delphi_core::durable::Fs) -> Result<StartSnapshot, String> {
    start_gate_within(home, ws_dir, settle, fs, GATE_LIMIT)
}

pub(crate) fn start_gate_within(home: &Path, ws_dir: &Path, settle: &crate::ratify_commit::Settle, fs: &dyn delphi_core::durable::Fs, limit: std::time::Duration) -> Result<StartSnapshot, String> {
    gate_within(home, ws_dir, settle, fs, limit, &mut || StartSnapshot::capture(ws_dir))
}

/// The launcher's start gate ([`delphi_core::daemon_env::LaunchGate`], §20.17.5 items 3 and 4): the daemon's own rule, run by the
/// launcher before it selects the daemon's environment and its migration record (`select`), inside the same writer-lock acquisition and
/// within the same start deadline, short of the launcher's ready wait. Registered by the binary at its start.
pub fn launch_gate(home: &Path, ws_dir: &Path, select: &mut dyn FnMut()) -> Result<(), String> {
    gate_within(home, ws_dir, &crate::ratify_commit::Settle::default(), &delphi_core::durable::Real, GATE_LIMIT, &mut || {
        select();
        Ok(())
    })
}

/// [`start_gate_within`]'s loop, `capture` run under the gate's writer locks once the files are a committed snapshot.
pub(crate) fn gate_within<T>(home: &Path, ws_dir: &Path, settle: &crate::ratify_commit::Settle, fs: &dyn delphi_core::durable::Fs, limit: std::time::Duration, capture: &mut dyn FnMut() -> Result<T, String>) -> Result<T, String> {
    use crate::ratify_commit::{self as rc, Snapshot};
    let began = std::time::Instant::now();
    let late = |why: &str| format!("{why}, and it did not settle within {} s; Delphi does not start until it is: run `delphi doctor --fix`", limit.as_secs_f32().round());
    loop {
        let left = limit.saturating_sub(began.elapsed());
        let state = rc::with_writer_locks_within(home, ws_dir, left, || -> Result<Result<T, Snapshot>, String> {
            if settle.phase().is_some() {
                rc::settle_once(fs, ws_dir, settle);
            } else {
                rc::recover_at_start(fs, ws_dir, settle)?;
            }
            // What recovery settled closes its request, then its binding (§20.17.4 item 1): a binding left open would block the start.
            rc::close_requests_offline(fs, ws_dir, settle);
            match rc::snapshot(ws_dir, settle) {
                Snapshot::Committed => Ok(Ok(capture()?)),
                other => Ok(Err(other)),
            }
        });
        let state = match state {
            Ok(r) => r.map_err(|e| format!("cannot recover an unsettled ratification commit: {e}"))?,
            Err(e) if began.elapsed() >= limit => return Err(late(&format!("the writer locks were not free ({e})"))),
            Err(e) => return Err(format!("cannot recover an unsettled ratification commit: {e}")),
        };
        match state {
            Ok(snap) => return Ok(snap),
            Err(Snapshot::Operator(why)) => return Err(format!("{why}; Delphi does not start until `delphi doctor --fix` settles it")),
            Err(Snapshot::Settling(why)) if began.elapsed() + GATE_EVERY > limit => return Err(late(&why)),
            Err(_) => std::thread::sleep(GATE_EVERY),
        }
    }
}

/// The ratified tables a running daemon reads only when it starts (into its settings, its command runner and its hooks). A ratified
/// change to one is in force from the next start; everything else in the ratified copy takes effect at once.
/// `[daemon]` is read by the starter, before the daemon exists (`specs/137` §4.1).
pub const RESTART_TABLES: [&str; 5] = ["harness", "exec", "hooks", "seats", "daemon"];
/// Keys of a ratified table that is otherwise read live, read only at start: `(table, key)`.
pub const RESTART_KEYS: [(&str, &str); 1] = [("access", "standing_foreign_tokens")];

/// What a ratification from `old` to `new` (two copies of the ratified blocks) changed that takes effect only at the next start, as
/// `[table]` or `[table] key`. Empty when everything it changed is live at once.
pub fn restart_needed(old: &str, new: &str) -> Vec<String> {
    let parse = |t: &str| toml::from_str::<toml::Value>(t).unwrap_or(toml::Value::Table(Default::default()));
    let (old, new) = (parse(old), parse(new));
    let mut out: Vec<String> = RESTART_TABLES.iter().filter(|t| old.get(**t) != new.get(**t)).map(|t| format!("[{t}]")).collect();
    out.extend(RESTART_KEYS.iter().filter(|(t, k)| old.get(*t).and_then(|x| x.get(*k)) != new.get(*t).and_then(|x| x.get(*k))).map(|(t, k)| format!("[{t}] {k}")));
    out
}

/// The `env:` names `blocks` name that this daemon has no value for, neither in its own environment nor handed over (`specs/137` §4.1
/// item 3, 137-A1): what a ratifying console is asked to hand over.
pub fn missing_env_names(blocks: &toml::Value) -> Vec<String> {
    let mut out: Vec<String> = delphi_core::daemon_env::credential_names(blocks).into_iter().map(|(n, _)| n).filter(|n| delphi_core::daemon_env::valid_name(n) && !delphi_core::daemon_env::reserved(n) && delphi_core::daemon_env::var(n).is_none()).collect();
    out.sort();
    out.dedup();
    out
}

/// After a ratification of the access blocks: take, from the values the ratifying console sent (`env`, an object of name to value),
/// those the now-trusted blocks name by `env:` and this daemon lacks, and hold them in memory (`daemon_env::hand_over`). Each value is
/// registered with the redactors first. Returns the names taken; never a value. Anything else in `env` is ignored.
pub fn hand_over_ratified(ws_dir: &Path, env: &serde_json::Value, register: &dyn Fn(&str)) -> Vec<String> {
    let mut taken = Vec::new();
    for name in missing_env_names(&delphi_core::daemon_env::trusted_blocks(ws_dir)) {
        if let Some(v) = env.get(&name).and_then(|v| v.as_str()).filter(|v| !v.is_empty()) {
            register(v);
            delphi_core::elog::register_secret(v);
            if delphi_core::daemon_env::hand_over(&name, v) {
                taken.push(name);
            }
        }
    }
    taken
}

/// The sentence `/ratify` (and the attach notices) show when a ratification changed what is read only at start ([`restart_needed`]); `None` otherwise.
pub fn restart_sentence(changed: &[String]) -> Option<String> {
    (!changed.is_empty()).then(|| format!("{} {} read when the daemon starts: restart it for the change to take effect (everything else you ratified is in force now).", changed.join(", "), if changed.len() == 1 { "is" } else { "are" }))
}

pub struct Booted {
    pub engine: Arc<Engine>,
    pub service: Arc<EngineService>,
    pub default_mission: String,
    /// Things the operator should know on attach (for example unratified endpoint changes).
    pub notices: Vec<String>,
}

/// The `config.toml` the engine will actually use. Endpoint, access and credential settings
/// (`[[endpoints]]`, `[access]`, `[auth.*]`) are trusted **only from the ratified copy** (`specs/009` §5):
/// if the live file's blocks differ from the pin, the last ratified ones stay in force, and with none
/// available no endpoints are active, so a local edit can't redirect traffic or inject a credential helper.
/// Everything else (models, prices, projects, budget) comes from the live file.
pub fn effective_config(ws_dir: &Path, live_text: &str) -> Result<(String, Vec<String>), String> {
    let pinned = lock::read(&ws_dir.join("local/ratified.lock")).ok().and_then(|l| l.files.get(crate::ratify::CONFIG_KEY).cloned());
    let live_blocks = access_blocks(live_text);
    let mut notices = Vec::new();
    let trusted_blocks: String = if pinned.as_deref() == Some(hash(live_blocks.as_bytes()).as_str()) {
        live_blocks
    } else {
        match std::fs::read_to_string(ws_dir.join("local/ratified").join(crate::ratify::CONFIG_COPY)) {
            Ok(copy) if pinned.as_deref() == Some(hash(copy.as_bytes()).as_str()) => {
                notices.push("config.toml has unratified endpoint/access changes; the last ratified settings stay in force (/ratify to review).".into());
                copy
            }
            _ => {
                notices.push("config.toml's endpoints are not ratified, so no endpoint is active until you /ratify.".into());
                String::new()
            }
        }
    };
    let mut live: toml::Value = toml::from_str(live_text).map_err(|e| format!("config.toml is not valid TOML: {}", e))?;
    let table = live.as_table_mut().ok_or("config.toml is not a table")?;
    for k in delphi_core::lock::ACCESS_KEYS {
        table.remove(k);
    }
    // A pinned key of a live table (`[seats] spread`, `specs/132` §5.4): the live value is dropped, the ratified one put back, and the
    // rest of that table stays live.
    for (t, k) in delphi_core::lock::PINNED_KEYS {
        if let Some(toml::Value::Table(sub)) = table.get_mut(t) {
            sub.remove(k);
        }
    }
    if let Ok(toml::Value::Table(t)) = toml::from_str::<toml::Value>(&trusted_blocks) {
        for (k, v) in t {
            if let Some((_, key)) = delphi_core::lock::PINNED_KEYS.iter().find(|(p, _)| *p == k) {
                if let Some(x) = v.get(key) {
                    if let toml::Value::Table(sub) = table.entry(k).or_insert_with(|| toml::Value::Table(Default::default())) {
                        sub.insert(key.to_string(), x.clone());
                    }
                }
                continue;
            }
            table.insert(k, v);
        }
    }
    Ok((toml::to_string(&live).map_err(|e| e.to_string())?, notices))
}

/// The credential store behind OAuth logins: the same resolver the model client uses, and the secret store that
/// holds refresh tokens (for signing a connector out).
pub fn credential_store(cfg: SharedConfig, secrets: Arc<SecretRegistry>) -> (Arc<CredentialStore>, Arc<delphi_adapter::oauth2::SystemSecretStore>) {
    let reg = secrets.clone();
    let mut resolver = Resolver::system(Arc::new(move |s| reg.register(s)));
    let store = Arc::new(delphi_adapter::oauth2::SystemSecretStore::new(resolver.runner()));
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        resolver = resolver.with_gcloud_expiry(Arc::new(delphi_adapter::oauth2::GoogleTokenInfo::new(build_client(), handle.clone())));
        resolver = resolver.with_oauth(Arc::new(delphi_adapter::oauth2::Oauth2Provider::new(cfg, store.clone(), build_client(), handle)));
    }
    (Arc::new(CredentialStore::new(resolver)), store)
}

/// Access tokens for connectors come from the connector's `[auth.<login>]` block, exactly as model endpoints get theirs.
struct OauthTokens {
    creds: Arc<CredentialStore>,
    store: Arc<delphi_adapter::oauth2::SystemSecretStore>,
}

impl crate::connectors::TokenSource for OauthTokens {
    fn token(&self, connector: &str, login: &str) -> Result<String, String> {
        match self.creds.get(&format!("connector-{}", connector), &format!("oauth2:{}", login)) {
            Ok(delphi_adapter::credential::Resolved::Token(t)) => Ok(t.expose().to_string()),
            Ok(_) => Err("not a token credential".into()),
            Err(e) => Err(e.to_string()),
        }
    }

    fn forget(&self, _connector: &str, login: &str) {
        use delphi_adapter::oauth2::SecretStore;
        let _ = self.store.delete(&delphi_adapter::oauth2::refresh_entry(login));
    }
}

/// Who a Google access token belongs to: the OpenID userinfo email.
struct GoogleIdentity;

impl crate::connectors::Identity for GoogleIdentity {
    fn who(&self, kind: &str, token: &str) -> Result<String, String> {
        if kind != "google" {
            return Err(format!("no identity lookup for `{}`", kind));
        }
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
        rt.block_on(async {
            let c = delphi_adapter::reqwest::Client::builder().redirect(delphi_adapter::reqwest::redirect::Policy::none()).timeout(Duration::from_secs(20)).build().map_err(|e| e.to_string())?;
            let r = c.get("https://openidconnect.googleapis.com/v1/userinfo").bearer_auth(token).send().await.map_err(|e| e.without_url().to_string())?;
            if !r.status().is_success() {
                return Err(format!("the identity lookup failed (HTTP {})", r.status().as_u16()));
            }
            let v: serde_json::Value = serde_json::from_slice(&r.bytes().await.map_err(|e| e.without_url().to_string())?).map_err(|e| e.to_string())?;
            v["email"].as_str().map(String::from).ok_or_else(|| "the identity lookup returned no email".to_string())
        })
    }
}

/// The connector host for a workspace (`specs/010`).
pub fn connector_host(cfg: SharedConfig, secrets: Arc<SecretRegistry>, ws_dir: &Path) -> Arc<crate::connectors::ConnectorHost> {
    let (creds, store) = credential_store(cfg.clone(), secrets);
    crate::connectors::ConnectorHost::new(cfg, ws_dir, Arc::new(OauthTokens { creds, store }), Arc::new(crate::connectors::HttpFactory), Some(Arc::new(GoogleIdentity)))
}

/// The production model client: credentials (including `oauth2:` when a runtime is available), the
/// platform envelopes, retries, and redaction through `secrets`. Must be called inside a Tokio runtime
/// for `oauth2:` credentials to work.
pub fn http_model_client(cfg: SharedConfig, secrets: Arc<SecretRegistry>) -> Arc<HttpModelClient> {
    let reg = secrets.clone();
    let mut resolver = Resolver::system(Arc::new(move |s| reg.register(s)));
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        let store = Arc::new(delphi_adapter::oauth2::SystemSecretStore::new(resolver.runner()));
        resolver = resolver.with_gcloud_expiry(Arc::new(delphi_adapter::oauth2::GoogleTokenInfo::new(build_client(), handle.clone())));
        resolver = resolver.with_oauth(Arc::new(delphi_adapter::oauth2::Oauth2Provider::new(cfg.clone(), store, build_client(), handle)));
    }
    let creds = Arc::new(CredentialStore::new(resolver));
    let (redact_secrets, register_secrets) = (secrets.clone(), secrets);
    Arc::new(HttpModelClient {
        cfg,
        creds,
        http: build_client(),
        retry: RetryPolicy::default(),
        idle_timeout: Duration::from_secs(120),
        redact: Arc::new(move |s| redact_secrets.redact(s)),
        register: Arc::new(move |s| register_secrets.register(s)),
    })
}

/// Build the engine for `ws_dir` (`$DELPHI_HOME/workspaces/<name>`), publishing through `hub`.
pub fn build(home: &Path, ws_dir: &Path, hub: Hub) -> Result<Booted, String> {
    build_with_model(home, ws_dir, hub, None)
}

/// As [`build`], optionally with a model client supplied (tests).
pub fn build_with_model(home: &Path, ws_dir: &Path, hub: Hub, model: Option<Arc<dyn ModelClient>>) -> Result<Booted, String> {
    // `specs/138b` §20.5 and §20.17.5 item 3: a commit an earlier daemon left unsettled is recovered under the writer locks before
    // anything reads the configuration, and nothing that depends on policy is built until the files are a committed snapshot. A recovery
    // that cannot run, or a commit that does not settle, is a failed start, not a daemon reading files mid-commit.
    let settle = Arc::new(crate::ratify_commit::Settle::default());
    // With no `local/`, no app change was ever committed here: nothing to settle, and nothing to lock against.
    let StartSnapshot { loaded_from, text, mut notices } = if ws_dir.join("local").is_dir() { start_gate(home, ws_dir, &settle, &delphi_core::durable::Real)? } else { StartSnapshot::capture(ws_dir)? };
    let cfg = Config::parse(&text).map_err(|errs| format!("config.toml has problems:\n  - {}", errs.join("\n  - ")))?;
    let root: toml::Value = toml::from_str(&text).map_err(|e| e.to_string())?;
    let secrets = SecretRegistry::new();
    let cfg = SharedConfig::new(cfg);
    let model: Arc<dyn ModelClient> = match model {
        Some(m) => m,
        None => {
            http_model_client(cfg.clone(), secrets.clone())
        }
    };
    std::fs::create_dir_all(ws_dir.join("local")).map_err(|e| e.to_string())?;
    let ledger = Ledger::open(&ws_dir.join("local/state.db")).map_err(|e| format!("usage ledger: {}", e))?;
    let rules = {
        let custom: Vec<String> = root.get("workspace").and_then(|w| w.get("untrusted_paths")).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
        if custom.is_empty() {
            OriginRules::with_defaults()
        } else {
            OriginRules { untrusted_paths: custom }
        }
    };
    let connectors = connector_host(cfg.clone(), secrets.clone(), ws_dir);
    let (timers, timer_notice) = crate::timers::TimerStore::open(&ws_dir.join("local/timers.json"));
    notices.extend(timer_notice);
    notices.extend(crate::harness_opts::problems(&root));
    notices.extend(crate::learn::LearningSettings::parse(&root).1);
    notices.extend(crate::history_record::Settings::parse(&root).1);
    // A hook left out for being malformed is Delphi less strict than the operator meant: say so on attach.
    notices.extend(crate::hooks::parse(&root).1.into_iter().map(|p| format!("hooks: {}", p)));
    let pool = Arc::new(crate::pool::Pool::open(Some(ws_dir.join("local/pool-state.json")), cfg.get().routing.tuning.clone(), crate::pool::system_clock()));
    // Spec 103 M3: what a relay and a mailbox are sent passes the daemon's filter first, so agent-written text of a task that read a private
    // entry never reaches them. A task that read nothing private is sent exactly what it always was.
    crate::private_read::install_relay_filter(&hub, ws_dir);
    // The home's record of unsandboxed launches (`specs/058` §28): the broker checks it before a terminal allow, and a launch outside the
    // sandbox is recorded in it before it runs.
    let broker = Broker::new_unique(&crate::approval::workspace_id(ws_dir));
    let exec = Arc::new(crate::exec::ExecEnv::new(ws_dir, crate::exec::ExecConfig::from_root(&root, &std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()), delphi_sandbox::Sandbox::detect().ok()));
    exec.set_taint(Some(broker.attach_taint(home)));
    // every host CLI this daemon starts outside the sandbox taints this home before it spawns, for as long as the daemon lives
    if let Some(t) = broker.taint() {
        crate::taint::register_for_life(&t);
    }
    let engine = Arc::new(Engine {
        research_ask: Default::default(),
        validator: Default::default(),
        ws: WorkspacePaths { home: home.to_path_buf(), dir: ws_dir.to_path_buf() },
        cfg,
        hub,
        broker,
        model,
        secrets,
        job_failures: Default::default(),
        bridge: Default::default(),
        ledger: Arc::new(Mutex::new(ledger)),
        settings: {
            let st = settings_from(&root);
            delphi_core::knowledge_status::set_tier_params(st.tiers.clone());
            // The roll-back latch (`specs/100` §7.3) is a file in the validator's state directory: it survives a restart, only the operator or the
            // audit writes it, and it is re-read about once a second so a roll-back from another process applies to this daemon.
            delphi_core::knowledge_status::set_tier_latch_file(crate::tier_audit::latch_file(&crate::fact_mode::state_dir(ws_dir)));
            st
        },
        probe: Arc::new(GitProbe::new()),
        projects: crate::engine::ProjectList::new(project_roots(&root)),
        rules,
        clock: Arc::new(now_rfc3339),
        tools: Arc::new(crate::tools::Registry::builtin().with_validator(delphi_adapter::config::ValidatorMode::Advisory)),
        exec,
        injected: Default::default(),
        seat_deadlines: Default::default(),
        ratify_previews: Default::default(),
        ratify_settle: settle,
        ratify_io: Mutex::new((delphi_core::registry_lock::LOCK_WAIT, Arc::new(delphi_core::durable::Real))),
        bundle_seen: Default::default(),
        xenia_seen: Default::default(),
        org_cache: Default::default(),
        schemas: Default::default(),
        name_live: Default::default(),
        connectors,
        pool,
        clock_unix: crate::pool::system_clock(),
        degraded: Default::default(),
        optimistic: Default::default(),
        decisions_changed: Default::default(),
        timers: Arc::new(timers),
        inventory: Arc::new(crate::inventory::Inventory::open(ws_dir.join("local/harness-tools.json"))),
        toolless: Default::default(),
        forge_reads: Default::default(),
        ask_seats: Default::default(),
        operator_prompts: Default::default(),
        readonly_tasks: Default::default(),
        attended_tasks: Default::default(),
        talk_holds: Default::default(),
        talk_replies: Default::default(),
        task_by: Default::default(),
        task_author: Default::default(),
        sandbox_checks: Default::default(),
        connector_hook_unverified: Default::default(),
        connector_discovered: Default::default(),
        help_reading: Default::default(),
        help_excerpts: Default::default(),
        readonly_handoffs: Default::default(),
        launch_plans: Default::default(),
        gated_launches: Default::default(),
        launch_displays: Default::default(),
        #[cfg(test)]
        fallback_cfg: Default::default(),
        #[cfg(test)]
        fallback_plans: Default::default(),
        span_plans: Default::default(),
        start_locks: Default::default(),
        approver_calls: Default::default(),
        pace: Default::default(),
        totp: delphi_core::totp::Verifier::persistent(ws_dir.join("local/totp-state")),
        session_introduced: Default::default(),
        quarantined: Default::default(),
        unquarantined: Default::default(),
        solo_mode: Default::default(),
        grant: Default::default(),
        places: Default::default(),
        cfg_from: Mutex::new(loaded_from),
    });
    let day = &now_rfc3339()[..10];
    let default_mission = format!("{}-session", day);
    let service = EngineService::new(engine.clone(), &default_mission);
    service.set_notices(notices.clone());
    Ok(Booted { engine, service, default_mission, notices })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::CONFIG;
    use crate::workspace::tests::make_workspace;
    use std::fs;

    #[test]
    fn harness_blocks_become_cli_options_and_a_typo_is_a_notice() {
        let root: toml::Value = toml::from_str("[harness]\nsubscription_budget_tokens = 9000\nfirst_event_secs = 45\n[harness.claude]\neffort = \"low\"\npartial_messages = true\n[harness.agy]\nmode = \"yolo\"\n").unwrap();
        let s = settings_from(&root);
        assert_eq!((s.harness_token_cap, s.harness_claude.effort.as_deref(), s.harness_claude.partial_messages, s.harness_agy.mode.clone()), (9000, Some("low"), true, None));
        assert_eq!(s.harness_first_event, Duration::from_secs(45));
        assert_eq!(settings_from(&toml::from_str("[harness]\n").unwrap()).harness_first_event, Duration::from_secs(90), "the default");
        let bad = crate::harness_opts::problems(&root);
        assert!(bad.len() == 1 && bad[0].contains("[harness.agy] mode"), "{:?}", bad);
    }


    /// specs/089 AC-1 (the resolver): with no key, agy's idle clock is 900 s and claude's, codex's and copilot's the engine's 300 s; a
    /// ratified key wins; `Settings::default()` leaves every `idle_secs` empty.
    #[test]
    fn spec_089_ac1_the_idle_resolver_gives_agy_900_and_the_others_300_with_no_key() {
        use crate::harness::Cli;
        let s = settings_from(&toml::from_str("").unwrap());
        let got: Vec<u64> = [Cli::Agy, Cli::Claude, Cli::Codex, Cli::Copilot].into_iter().map(|c| s.idle_for(c).as_secs()).collect();
        assert_eq!(got, [900, 300, 300, 300]);
        let s = settings_from(&toml::from_str("[harness.agy]\nidle_secs = 1200\n[harness.claude]\nidle_secs = 240\n").unwrap());
        assert_eq!((s.idle_for(Cli::Agy).as_secs(), s.idle_for(Cli::Claude).as_secs()), (1200, 240));
        let d = Settings::default();
        assert!([Cli::Agy, Cli::Claude, Cli::Codex, Cli::Copilot].into_iter().all(|c| d.harness_opts(c).idle_secs.is_none()));
        assert_eq!(d.idle_for(Cli::Agy), d.harness_idle, "engine tests that set a short harness_idle keep their meaning");
    }

    /// specs/089 AC-3: with `first_event_secs = 1200` and agy's idle clock at 900 s, agy's first-event clock is 900 s.
    #[test]
    fn spec_089_ac3_the_first_event_clock_is_never_longer_than_the_clis_idle_clock() {
        use crate::harness::Cli;
        let s = settings_from(&toml::from_str("[harness]\nfirst_event_secs = 1200\n").unwrap());
        assert_eq!(crate::engine::first_event_clock(s.harness_first_event, s.idle_for(Cli::Agy)), Duration::from_secs(900));
        assert_eq!(crate::engine::first_event_clock(s.harness_first_event, s.idle_for(Cli::Claude)), Duration::from_secs(300));
        let s = settings_from(&toml::from_str("").unwrap());
        assert_eq!(crate::engine::first_event_clock(s.harness_first_event, s.idle_for(Cli::Agy)), Duration::from_secs(90), "the default");
        assert_eq!(crate::engine::first_event_clock(Duration::ZERO, Duration::from_secs(900)), Duration::from_secs(900), "zero leaves only the idle clock");
    }

    /// specs/089 AC-4 (the floor function): 1,230 s for agy with the defaults; a family with no harness endpoint keeps the seat clock.
    #[test]
    fn spec_089_ac4_the_seat_floor_is_1230_s_for_agy_with_the_defaults() {
        use crate::engine::seat_floor;
        use crate::harness::Cli;
        let s = settings_from(&toml::from_str("").unwrap());
        assert_eq!(seat_floor(s.council_seat_timeout, Some(s.idle_for(Cli::Agy)), s.harness_first_event), Duration::from_secs(1230));
        assert_eq!(seat_floor(s.council_seat_timeout, Some(s.idle_for(Cli::Claude)), s.harness_first_event), Duration::from_secs(630), "300 + 270 + 60");
        assert_eq!(seat_floor(s.council_seat_timeout, None, s.harness_first_event), Duration::from_secs(600), "no harness endpoint");
        assert_eq!(seat_floor(Duration::from_secs(3600), Some(Duration::from_secs(900)), s.harness_first_event), Duration::from_secs(3600), "a longer seat clock stands");
        // F is the first-event clock under I: 1200 s of first_event_secs counts as 900.
        assert_eq!(seat_floor(Duration::from_secs(1), Some(Duration::from_secs(900)), Duration::from_secs(1200)), Duration::from_secs(900 + 2700 + 60));
    }

    #[test]
    fn the_council_stall_window_defaults_to_two_minutes_and_zero_turns_it_off() {
        assert_eq!(settings_from(&toml::from_str("").unwrap()).council_stall_secs, 120);
        assert_eq!(settings_from(&toml::from_str("[council]\nstall_secs = 300\n").unwrap()).council_stall_secs, 300);
        assert_eq!(settings_from(&toml::from_str("[council]\nstall_secs = 0\n").unwrap()).council_stall_secs, 0);
        assert_eq!(settings_from(&toml::from_str("[council]\nstall_secs = -5\n").unwrap()).council_stall_secs, 120, "a negative value is ignored");
        assert_eq!(settings_from(&toml::from_str("[council]\nstall_secs = 99999999\n").unwrap()).council_stall_secs, 86_400, "and a huge one is capped at a day");
        assert!(settings_from(&toml::from_str("").unwrap()).council_earlier_rulings, "spec 123 §9: earlier rulings are shown by default");
        assert!(!settings_from(&toml::from_str("[council]\nearlier_rulings = false\n").unwrap()).council_earlier_rulings);
    }

    #[test]
    fn a_council_token_ceiling_defaults_to_400k_and_the_money_ceiling_is_still_read() {
        let s = settings_from(&toml::from_str("").unwrap());
        assert_eq!((s.council_budget_tokens, s.council_budget_usd), (400_000, 20.0));
        let s = settings_from(&toml::from_str("[budget]\ncouncil_budget_tokens = 0\ncouncil_budget_usd = 7\n").unwrap());
        assert_eq!((s.council_budget_tokens, s.council_budget_usd), (0, 7.0), "0 turns the token ceiling off");
        assert_eq!(settings_from(&toml::from_str("[budget]\ncouncil_budget_tokens = -1\n").unwrap()).council_budget_tokens, 400_000, "a negative value is ignored");
    }

    #[test]
    fn the_wider_fetch_has_small_caps_and_a_bad_value_keeps_the_default() {
        use crate::research_observed::WiderFetch;
        // The caps of the wider fetch (specs/098 §7.5 item 7a, slice S1d): two pages a host, ten a run.
        assert_eq!(settings_from(&toml::from_str("").unwrap()).wider_fetch, WiderFetch::default());
        assert_eq!(settings_from(&toml::from_str("").unwrap()).wider_fetch, WiderFetch { per_host: 2, per_run: 10 });
        let set = settings_from(&toml::from_str("[research]\nfetch_per_host = 3\nfetch_per_run = 20\n").unwrap()).wider_fetch;
        assert_eq!(set, WiderFetch { per_host: 3, per_run: 20 });
        for bad in ["fetch_per_host = 0", "fetch_per_host = 1000", "fetch_per_run = -1", "fetch_per_run = \"many\""] {
            let w = settings_from(&toml::from_str(&format!("[research]\n{bad}\n")).unwrap()).wider_fetch;
            assert_eq!(w, WiderFetch::default(), "{bad}");
        }
        // An old config that still carries the removed `ladder` key reads without complaint and changes nothing (§13.2).
        for old in ["ladder = true", "ladder = false", "ladder = \"yes\""] {
            let s = settings_from(&toml::from_str(&format!("[research]\n{old}\n")).unwrap());
            assert_eq!((s.wider_fetch, s.thin_below), (WiderFetch::default(), 3), "{old}");
        }
    }

    // `specs/112` §4 item 6: the limits of the two runners are one table, and its defaults are the host runner's figures.
    #[test]
    fn the_research_limits_are_one_table_whose_defaults_are_the_host_runners_and_a_bad_value_keeps_the_default() {
        use crate::research_run::Limits;
        use delphi_core::research::Depth;
        let d = settings_from(&toml::from_str("").unwrap()).research_limits;
        assert_eq!(d, Limits::default());
        assert_eq!((d.pages, d.steps, d.job_secs, d.concurrent, d.page_chars, d.depth), ([3, 6, 10], [5, 15, 30], 600, 2, 24_000, Depth::Survey), "what the host runner had before the table");
        assert_eq!((d.job_secs, d.concurrent), (crate::research_jobs::JOB_TIMEOUT.as_secs(), crate::research_jobs::MAX_CONCURRENT));
        assert_eq!((d.pictures_per_source, d.pictures_per_run), (6, 24), "the console job's picture caps: the host runner kept none");
        let set = settings_from(&toml::from_str("[research.limits]\npages_quick = 2\npages_deep = 20\nsteps_survey = 40\njob_secs = 900\nconcurrent = 1\npage_chars = 8000\ndepth = \"deep\"\npictures_per_source = 0\npictures_per_run = 3\n").unwrap()).research_limits;
        assert_eq!((set.pages, set.steps, set.job_secs, set.concurrent, set.page_chars, set.depth, set.pictures_per_source, set.pictures_per_run), ([2, 6, 20], [5, 40, 30], 900, 1, 8000, Depth::Deep, 0, 3));
        assert_eq!((set.pages_at(Depth::Deep), set.steps_at(Depth::Survey)), (20, 40));
        for bad in ["pages_quick = 0", "pages_deep = 500", "steps_quick = \"many\"", "job_secs = 5", "concurrent = 0", "concurrent = 99", "page_chars = 10", "depth = \"forever\"", "pictures_per_run = -1"] {
            assert_eq!(settings_from(&toml::from_str(&format!("[research.limits]\n{bad}\n")).unwrap()).research_limits, Limits::default(), "{bad}");
        }
    }

    // `specs/118` §3 item 1: research keeps pictures unless `[research] images = false`; a value of the wrong kind keeps the default.
    #[test]
    fn research_keeps_pictures_unless_images_is_false() {
        let of = |text: &str| settings_from(&toml::from_str(text).unwrap()).research_images;
        assert!(of(""));
        assert!(!of("[research]\nimages = false\n"));
        assert!(of("[research]\nimages = true\n"));
        assert!(of("[research]\nimages = \"no\"\n"), "a string is not a boolean: the default");
    }

    // `specs/118` §11 decision 1: SVG capture is off unless `[research] svg = true`; a value of the wrong kind keeps the default.
    #[test]
    fn research_draws_svg_pictures_only_when_svg_is_true() {
        let of = |text: &str| settings_from(&toml::from_str(text).unwrap()).research_svg;
        assert!(!of(""));
        assert!(of("[research]\nsvg = true\n"));
        assert!(!of("[research]\nsvg = false\n"));
        assert!(!of("[research]\nsvg = \"yes\"\n"), "a string is not a boolean: the default");
    }

    // `specs/112` §5.2: when a research topic is due. Ninety days unless set; a bad value keeps the default.
    #[test]
    fn a_topic_is_refreshed_after_ninety_days_unless_set_and_a_bad_value_keeps_the_default() {
        use crate::research_record::Refresh;
        let of = |text: &str| settings_from(&toml::from_str(text).unwrap()).research_refresh;
        assert_eq!((of(""), Refresh::default()), (Refresh { days: 90, min: 7, max: 730 }, Refresh { days: 90, min: 7, max: 730 }));
        assert_eq!(of("[research]\nrefresh_days = 30\nrefresh_days_min = 1\nrefresh_days_max = 365\n"), Refresh { days: 30, min: 1, max: 365 });
        assert_eq!(of("[research]\nthin_below = 4\nrefresh_days = 180\n"), Refresh { days: 180, min: 7, max: 730 });
        for bad in ["refresh_days = 0", "refresh_days = -5", "refresh_days = 99999", "refresh_days = \"often\"", "refresh_days_min = 0", "refresh_days_max = 99999"] {
            assert_eq!(of(&format!("[research]\n{bad}\n")), Refresh::default(), "{bad}");
        }
        assert_eq!(of("[research]\nrefresh_days_min = 400\nrefresh_days_max = 30\n"), Refresh::default(), "bounds the wrong way round keep both defaults");
    }

    #[test]
    fn archived_copies_are_on_unless_turned_off_the_endpoint_must_be_https_and_a_bad_value_keeps_the_default() {
        use crate::library::ArchiveConfig;
        // `[research] archive_fallback` and `archive_endpoint` (specs/101 §5, §8; specs/119 §14 item 3): on for a workspace that does
        // not set it, the one pinned endpoint, and off in an engine built with no config.
        let unset = ArchiveConfig { enabled: true, ..ArchiveConfig::default() };
        assert_eq!(settings_from(&toml::from_str("").unwrap()).archive, unset);
        assert!(!ArchiveConfig::default().enabled && ArchiveConfig::default().endpoint == "https://archive.org/wayback/available");
        let on = settings_from(&toml::from_str("[research]\narchive_fallback = true\narchive_endpoint = \"https://archive.example.net/wayback/available\"\n").unwrap()).archive;
        assert!(on.enabled && on.endpoint == "https://archive.example.net/wayback/available");
        assert!(!settings_from(&toml::from_str("[research]\narchive_fallback = false\n").unwrap()).archive.enabled, "the operator turns it off");
        for bad in ["archive_fallback = \"yes\"", "archive_fallback = 1", "archive_endpoint = \"http://archive.org/wayback/available\"", "archive_endpoint = \"ftp://x.example/\"", "archive_endpoint = 3", "archive_endpoint = \"not a url\""] {
            let a = settings_from(&toml::from_str(&format!("[research]\n{bad}\n")).unwrap()).archive;
            assert_eq!(a, unset, "{bad}");
        }
        // The switch does not move the other [research] numbers.
        assert_eq!(settings_from(&toml::from_str("[research]\narchive_fallback = true\n").unwrap()).thin_below, 3);
    }

    // specs/119 §14 item 3: retraction lookup, archived copies and citation chaining are on for every workspace that does not set
    // them, each is a key the operator can turn off, and an engine built with no config has all three off.
    #[test]
    fn retraction_lookup_archived_copies_and_citation_chaining_are_on_by_default_and_each_can_be_turned_off() {
        let of = |text: &str| {
            let s = settings_from(&toml::from_str(text).unwrap());
            (s.retractions, s.archive.enabled, s.chain.enabled)
        };
        assert_eq!(of(""), (true, true, true));
        assert_eq!(of("[research]\nthin_below = 4\n"), (true, true, true));
        assert_eq!(of("[research]\nretractions = false\n"), (false, true, true));
        assert_eq!(of("[research]\narchive_fallback = false\n"), (true, false, true));
        assert_eq!(of("[research]\ncitation_chaining = false\n"), (true, true, false));
        assert_eq!(of("[research]\nretractions = \"no\"\ncitation_chaining = 0\n"), (true, true, true), "a value of the wrong kind keeps the default");
        let d = Settings::default();
        assert_eq!((d.retractions, d.archive.enabled, d.chain.enabled), (false, false, false), "an engine built with no config asks nobody");
    }

    #[test]
    fn the_ladder_defaults_to_3_1_5_2_all_on_and_a_bad_value_keeps_the_default() {
        // `specs/100` §3.2: corroborated at 3 origins; substantiated needs 1 trusted source; vetted needs 5 origins and 2 trusted sources.
        let d = settings_from(&toml::from_str("").unwrap()).tiers;
        assert_eq!(d, delphi_core::knowledge_status::TierParams::default());
        assert_eq!((d.corroborated_origins, d.substantiated_trusted, d.vetted_origins, d.vetted_trusted, d.corroborated_on, d.substantiated_on, d.vetted_on), (3, 1, 5, 2, true, true, true));
        let t = settings_from(&toml::from_str("[research.tiers]\ncorroborated_origins = 4\nsubstantiated_trusted = 2\nvetted_origins = 8\nvetted_trusted = 3\nvetted_enabled = false\n").unwrap()).tiers;
        assert_eq!((t.corroborated_origins, t.substantiated_trusted, t.vetted_origins, t.vetted_trusted, t.vetted_on, t.substantiated_on), (4, 2, 8, 3, false, true));
        for bad in ["corroborated_origins = 0", "vetted_origins = 99", "vetted_trusted = \"two\"", "substantiated_trusted = -1", "vetted_enabled = \"no\"", "corroborated_enabled = 1"] {
            let got = settings_from(&toml::from_str(&format!("[research.tiers]\n{bad}\n")).unwrap()).tiers;
            assert_eq!(got, delphi_core::knowledge_status::TierParams::default(), "{bad}");
        }
        let odd = settings_from(&toml::from_str("[research.tiers]\ncorroborated_origins = 7\nvetted_origins = 4\n").unwrap()).tiers;
        assert_eq!(odd.vetted_origins, 7, "vetted never asks for fewer origins than corroborated");
    }

    #[test]
    fn the_fast_lane_is_on_by_default_and_switches_off_without_touching_a_rung() {
        // `specs/100` §5: queue order only, so the switch moves nothing else in the ladder.
        let d = settings_from(&toml::from_str("").unwrap()).tiers;
        assert!(d.fast_lane_on);
        let off = settings_from(&toml::from_str("[research.tiers]\nfast_lane_enabled = false\n").unwrap()).tiers;
        assert!(!off.fast_lane_on);
        assert_eq!(delphi_core::knowledge_status::TierParams { fast_lane_on: true, ..off }, delphi_core::knowledge_status::TierParams::default(), "the lane's switch is the only thing it changed");
        let bad = settings_from(&toml::from_str("[research.tiers]\nfast_lane_enabled = \"no\"\n").unwrap()).tiers;
        assert!(bad.fast_lane_on, "a value of the wrong kind keeps the default");
    }

    #[test]
    fn the_corroboration_numbers_default_to_the_pinned_values_and_a_bad_value_keeps_the_default() {
        // `specs/098` §18: 180 days, 24 hours, 0.8, and unfamiliar domains count.
        let d = settings_from(&toml::from_str("").unwrap()).support;
        assert_eq!((d.young_domain_days, d.burst_hours, d.similar_above, d.unfamiliar_counts), (180, 24, 0.8, true));
        let s = settings_from(&toml::from_str("[research]\nyoung_domain_days = 30\nburst_hours = 6\nsimilar_above = 0.4\nunfamiliar_counts = false\n").unwrap()).support;
        assert_eq!((s.young_domain_days, s.burst_hours, s.similar_above, s.unfamiliar_counts), (30, 6, 0.4, false));
        for bad in ["young_domain_days = -1", "burst_hours = \"day\"", "similar_above = 1.5", "similar_above = 0.0", "unfamiliar_counts = \"yes\""] {
            let got = settings_from(&toml::from_str(&format!("[research]\n{bad}\n")).unwrap()).support;
            assert_eq!((got.young_domain_days, got.burst_hours, got.similar_above, got.unfamiliar_counts), (180, 24, 0.8, true), "{bad}");
        }
    }

    #[test]
    fn the_forge_block_sets_a_reviews_commands_and_diff_cap_and_a_bad_value_keeps_the_default() {
        let d = settings_from(&toml::from_str("").unwrap());
        assert_eq!((d.review_commands.clone(), d.review_diff_chars), (None, 40_000));
        let s = settings_from(&toml::from_str("[forge]\nreview_commands = [[\"cargo\", \"test\", \"--offline\"], [\"cargo\", \"clippy\"]]\nreview_diff_chars = 20000\n").unwrap());
        assert_eq!(s.review_commands, Some(vec![vec!["cargo".to_string(), "test".into(), "--offline".into()].into(), vec!["cargo".to_string(), "clippy".into()].into()]));
        assert_eq!(s.review_diff_chars, 20_000);
        // §14.9 item 1: a table entry carries its runner's result pattern; plain argv lists still read as before, mixed in one list.
        let s = settings_from(&toml::from_str("[forge]\nreview_commands = [[\"cargo\", \"test\"], { argv = [\"pytest\", \"-q\"], result = '(?P<failed>\\d+) failed|\\d+ passed' }, { argv = [\"make\"] }]\n").unwrap());
        let cmds = s.review_commands.unwrap();
        assert_eq!((cmds.len(), cmds[1].argv.clone(), cmds[1].result.as_deref(), cmds[2].result.clone()), (3, vec!["pytest".to_string(), "-q".into()], Some("(?P<failed>\\d+) failed|\\d+ passed"), None));
        for bad in ["{ argv = [\"x\"], result = \"(\" }", "{ argv = [\"x\"], result = 3 }", "{ argv = [] }", "{ result = \"x\" }", "{ argv = [\"x\"], shell = true }"] {
            assert_eq!(settings_from(&toml::from_str(&format!("[forge]\nreview_commands = [{bad}]\n")).unwrap()).review_commands, None, "{bad}");
        }
        assert_eq!((d.review_context_chars, settings_from(&toml::from_str("[forge]\nreview_context_chars = 0\n").unwrap()).review_context_chars), (12_000, 0));
        assert_eq!(settings_from(&toml::from_str("[forge]\nreview_context_chars = 999999\n").unwrap()).review_context_chars, 12_000, "out of range keeps the default");
        assert_eq!(settings_from(&toml::from_str("[forge]\nreview_commands = []\n").unwrap()).review_commands, Some(vec![]), "an empty list runs nothing");
        // Spec 135 §20.6 item 3: the batch cap of a diff read, 4 by default, 1 to 16.
        assert_eq!((d.pr_read_max_batches, settings_from(&toml::from_str("[forge]\npr_read_max_batches = 2\n").unwrap()).pr_read_max_batches), (4, 2));
        for bad in ["0", "17", "\"8\""] {
            assert_eq!(settings_from(&toml::from_str(&format!("[forge]\npr_read_max_batches = {bad}\n")).unwrap()).pr_read_max_batches, 4, "{bad}");
        }
        // specs/135 AC-A8-5: `[forge] ask_family_tools`, `readonly` by default; only `none` changes it.
        assert_eq!((d.ask_family_tools.as_str(), settings_from(&toml::from_str("[forge]\nask_family_tools = \"none\"\n").unwrap()).ask_family_tools.as_str()), ("readonly", "none"));
        let errs = delphi_adapter::config::Config::parse("[forge]\nask_family_tools = \"write\"\n").err().unwrap_or_default();
        assert!(errs.iter().any(|e| e.contains("[forge] ask_family_tools")), "a value other than readonly or none is refused at load: {errs:?}");
        for ok in ["none", "readonly"] {
            let errs = delphi_adapter::config::Config::parse(&format!("[forge]\nask_family_tools = \"{ok}\"\n")).err().unwrap_or_default();
            assert!(!errs.iter().any(|e| e.contains("ask_family_tools")), "{ok}: {errs:?}");
        }
        assert!(delphi_core::lock::PINNED_KEYS.contains(&("forge", "ask_family_tools")), "ratified: read from the ratified copy only");
        for bad in ["review_commands = [[]]", "review_commands = [\"cargo test\"]", "review_commands = [[1]]", "review_diff_chars = 10", "review_diff_chars = 9000000"] {
            let s = settings_from(&toml::from_str(&format!("[forge]\n{bad}\n")).unwrap());
            assert_eq!((s.review_commands, s.review_diff_chars), (None, 40_000), "{bad}");
        }
    }

    #[test]
    fn the_seats_block_defaults_to_never_refusing_for_families_and_one_foreign_seat() {
        let d = settings_from(&toml::from_str("").unwrap());
        assert_eq!((d.require_families, d.max_foreign_seats, d.max_foreign_tokens), (None, 1, 400_000), "unset never refuses; 400,000 by erratum 135-A8-E3");
        let s = settings_from(&toml::from_str("[seats]\nrequire_families = 2\nmax_foreign_seats = 0\nmax_foreign_tokens = 5000\n").unwrap());
        assert_eq!((s.require_families, s.max_foreign_seats, s.max_foreign_tokens), (Some(2), 0, 5000));
        // Erratum 135-A8-E3: unset is 400,000; the old default and 0 are still honoured as written. A Council's foreign seat with a
        // ceiling of 300,000 fits the new default, is refused at 100,000, and every foreign seat is refused at 0, before any spend.
        let old = settings_from(&toml::from_str("[seats]\nmax_foreign_tokens = 100000\n").unwrap());
        let zero = settings_from(&toml::from_str("[seats]\nmax_foreign_tokens = 0\n").unwrap());
        assert_eq!((old.max_foreign_tokens, zero.max_foreign_tokens), (100_000, 0));
        assert_eq!(crate::seat::over_budget(1, 300_000, d.max_foreign_seats, d.max_foreign_tokens), None, "fits the default");
        assert!(crate::seat::over_budget(1, 300_000, old.max_foreign_seats, old.max_foreign_tokens).is_some_and(|w| w.contains("max_foreign_tokens = 100000")));
        assert!(crate::seat::over_budget(1, 1, zero.max_foreign_seats, zero.max_foreign_tokens).is_some_and(|w| w.contains("max_foreign_tokens = 0")));
        assert_eq!(crate::ask_seat::Ledger::new(d.max_foreign_tokens).left(), 400_000, "an ask's ledger starts at the cap");
        // Spec 104 §12 A4: the standing consent is an `[access]` key, off by default; a `[seats]` key of that name is not read.
        assert_eq!(d.standing_foreign_tokens, 0);
        assert_eq!(settings_from(&toml::from_str("[access]\nstanding_foreign_tokens = 40000\n").unwrap()).standing_foreign_tokens, 40_000);
        assert_eq!(settings_from(&toml::from_str("[seats]\nstanding_tokens = 40000\nstanding_foreign_tokens = 40000\n").unwrap()).standing_foreign_tokens, 0);
        // And it is pinned: with nothing ratified, a live `[access]` edit does not reach the settings.
        let w = tempfile::tempdir().unwrap();
        let (eff, _) = effective_config(w.path(), "[access]\nstanding_foreign_tokens = 40000\n").unwrap();
        assert_eq!(settings_from(&toml::from_str(&eff).unwrap()).standing_foreign_tokens, 0, "an unratified edit counts for nothing");
        // `[research] triage_*` (specs/098 §20.3 R8): defaults 2, 3 and 30; positive integers, capped; anything else keeps the default.
        assert_eq!(settings_from(&toml::from_str("").unwrap()).triage, crate::source_triage::Thresholds { min_runs: 2, min_claims: 3, snooze_days: 30 });
        let t = settings_from(&toml::from_str("[research]\ntriage_min_runs = 4\ntriage_min_claims = 9\ntriage_snooze_days = 900\n").unwrap()).triage;
        assert_eq!((t.min_runs, t.min_claims, t.snooze_days), (4, 9, 365));
        assert_eq!(settings_from(&toml::from_str("[research]\ntriage_min_runs = 0\ntriage_min_claims = \"x\"\n").unwrap()).triage, Default::default());
        // `[research] triage` (specs/098 §22.2): the list by default; "cards" restores the cards; anything else keeps the list.
        use crate::source_triage::Mode;
        assert_eq!(settings_from(&toml::from_str("").unwrap()).triage_mode, Mode::List);
        assert_eq!(settings_from(&toml::from_str("[research]\ntriage = \"cards\"\n").unwrap()).triage_mode, Mode::Cards);
        assert_eq!(settings_from(&toml::from_str("[research]\ntriage = \"Cards\"\n").unwrap()).triage_mode, Mode::List);
        // `[research] thin_below` (specs/098 §7.5 item 4): default 3, a positive integer, capped at 50; anything else keeps the default.
        assert_eq!(settings_from(&toml::from_str("").unwrap()).thin_below, 3);
        assert_eq!(settings_from(&toml::from_str("[research]\nthin_below = 5\n").unwrap()).thin_below, 5);
        assert_eq!(settings_from(&toml::from_str("[research]\nthin_below = 500\n").unwrap()).thin_below, 50);
        // `[research] recall_max` (specs/098 §20.10 D1a): default 3, 0 to 10, capped; anything else keeps the default.
        assert_eq!(settings_from(&toml::from_str("").unwrap()).recall_max, 3);
        assert_eq!(settings_from(&toml::from_str("[research]\nrecall_max = 0\n").unwrap()).recall_max, 0);
        assert_eq!(settings_from(&toml::from_str("[research]\nrecall_max = 99\n").unwrap()).recall_max, 10);
        for bad in ["recall_max = -1", "recall_max = \"three\"", "recall_max = 2.5"] {
            assert_eq!(settings_from(&toml::from_str(&format!("[research]\n{bad}\n")).unwrap()).recall_max, 3, "{bad}");
        }
        for bad in ["thin_below = 0", "thin_below = -2", "thin_below = \"many\""] {
            assert_eq!(settings_from(&toml::from_str(&format!("[research]\n{bad}\n")).unwrap()).thin_below, 3, "{bad}");
        }
        // `[research] continue_overlap`, `continue_score` (specs/114 §3 item 3): defaults 0.5 and 0.003; a share above 0 and at most 1,
        // a score from 0 to 1; anything else keeps the default.
        let bar = |toml_text: &str| settings_from(&toml::from_str(toml_text).unwrap()).continue_bar;
        assert_eq!((bar("").overlap, bar("").score), (0.5, 0.003));
        assert_eq!((bar("[research]\ncontinue_overlap = 0.8\ncontinue_score = 0.1\n").overlap, bar("[research]\ncontinue_overlap = 0.8\ncontinue_score = 0.1\n").score), (0.8, 0.1));
        assert_eq!(bar("[research]\ncontinue_overlap = 1\n").overlap, 1.0, "a whole number is read");
        for bad in ["continue_overlap = 0", "continue_overlap = 1.5", "continue_overlap = \"most\"", "continue_score = -0.1", "continue_score = 2"] {
            let b = bar(&format!("[research]\n{bad}\n"));
            assert_eq!((b.overlap, b.score), (0.5, 0.003), "{bad}");
        }
        assert_eq!(settings_from(&toml::from_str("[seats]\nrequire_families = 0\n").unwrap()).require_families, None, "0 is not a requirement");
    }

    // The five flags pulled by `specs/098` §13.2 (`route_adopt`, `source_ladder`, `red_team_kind`, `[research] ladder`, `search_log`): an
    // old config that still carries them is read without complaint and they change nothing; the features are always on.
    #[test]
    fn a_config_with_the_removed_flags_still_reads_and_they_change_nothing() {
        let old = "[hosts]\nroute_adopt = true\nsource_ladder = true\n[seats]\nred_team_kind = true\nmax_foreign_seats = 2\n[research]\nladder = true\nsearch_log = true\nthin_below = 4\n";
        let with = settings_from(&toml::from_str(old).unwrap());
        let without = settings_from(&toml::from_str("[seats]\nmax_foreign_seats = 2\n[research]\nthin_below = 4\n").unwrap());
        assert_eq!((with.max_foreign_seats, with.thin_below, with.wider_fetch.clone()), (without.max_foreign_seats, without.thin_below, without.wider_fetch.clone()));
        assert_eq!((with.max_foreign_seats, with.thin_below), (2, 4), "the keys that are still settings are still read");
    }
    fn workspace_with_config(extra: &str) -> (tempfile::TempDir, WorkspacePaths) {
        let t = tempfile::tempdir().unwrap();
        let ws = make_workspace(t.path());
        fs::create_dir_all(t.path().join("proj")).unwrap();
        let cfg = format!("{}\n[workspace]\nprojects = [\"{}\"]\n{}", CONFIG, t.path().join("proj").display(), extra);
        fs::write(ws.dir.join("config.toml"), cfg).unwrap();
        (t, ws)
    }

    #[test]
    fn the_engine_is_assembled_from_config_toml() {
        let (t, ws) = workspace_with_config("[budget]\nmission_budget_usd = 12.5\n[hitl]\napproval_timeout_sec = 90\n[away]\napproval_park_max_sec = 3600\n[agents]\nenabled = [\"orchestrator\", \"architect\"]\n");
        pin_config(&ws);
        let b = build(&ws.home, &ws.dir, Hub::new()).unwrap();
        assert_eq!(b.engine.settings.mission_budget_usd, 12.5);
        assert_eq!(b.engine.settings.approval_timeout, Duration::from_secs(90));
        assert_eq!(b.engine.settings.approval_park_max, Duration::from_secs(3600));
        assert_eq!(b.engine.settings.enabled_agents, vec!["orchestrator", "architect"]);
        assert_eq!(b.engine.settings.interactive_agents, vec!["orchestrator", "architect"]);
        assert_eq!(b.engine.projects.get().len(), 1);
        assert_eq!(b.engine.projects.get()[0].0, "proj");
        assert_eq!(b.engine.projects.get()[0].1, fs::canonicalize(t.path().join("proj")).unwrap());
        assert_eq!(b.engine.cfg.get().endpoints.len(), 2);
        assert!(b.default_mission.ends_with("-session") && b.default_mission.len() == 18, "{}", b.default_mission);
        assert!(ws.dir.join("local/state.db").exists());
    }

    #[test]
    fn a_role_outside_interactive_can_still_be_given_work() {
        // The shipped config sets `interactive` and may keep the legacy `enabled` line beside it. Neither narrows who can
        // work: the fleet does, and `forbidden` (`specs/063` §3.1).
        let (_t, ws) = workspace_with_config("[agents]\ninteractive = [\"orchestrator\"]\nenabled = [\"orchestrator\", \"architect\"]\nforbidden = [\"scout\"]\n");
        pin_config(&ws);
        let e = build(&ws.home, &ws.dir, Hub::new()).unwrap().engine;
        for role in ["orchestrator", "architect", "strategist", "red-team", "writer"] {
            assert!(e.can_work(role), "{role}");
        }
        assert!(!e.can_work("scout") && !e.can_work("no-such-role"));
        assert!(!e.working_roles().contains(&"scout".to_string()) && e.working_roles().len() == 12);
    }

    #[test]
    fn agents_config_interactive_and_forbidden_in_boot() {
        let (t, ws) = workspace_with_config("[agents]\ninteractive = [\"orchestrator\"]\nforbidden = [\"scout\"]\nfleet = \"all\"\n");
        pin_config(&ws);
        let b = build(&ws.home, &ws.dir, Hub::new()).unwrap();
        assert_eq!(b.engine.settings.interactive_agents, vec!["orchestrator"]);
        assert_eq!(b.engine.settings.forbidden_agents, vec!["scout"]);
        assert_eq!(b.engine.settings.fleet, "all");
        assert!(b.engine.settings.is_forbidden("scout"));
        assert!(!b.engine.settings.is_forbidden("investigator"));
        assert!(b.engine.settings.is_interactive("orchestrator"));
        assert!(!b.engine.settings.is_interactive("investigator"));
        assert!(b.engine.settings.is_dispatchable("investigator"));
        assert!(!b.engine.settings.is_dispatchable("scout"));
        drop(t);
    }

    // specs/132 §5.4 item 2: `[seats] spread` is "all" by default and counts only from the ratified copy; the rest of `[seats]` is live.
    #[test]
    fn seats_spread_is_all_by_default_and_counts_only_from_the_ratified_copy() {
        assert!(settings_from(&toml::from_str("").unwrap()).spread_all);
        assert!(settings_from(&toml::from_str("[seats]\nspread = \"sideways\"\n").unwrap()).spread_all, "an unknown value keeps all");
        let w = tempfile::tempdir().unwrap();
        let ratified = "[seats]\nspread = \"two\"\n";
        let blocks = access_blocks(ratified);
        fs::create_dir_all(w.path().join("local/ratified")).unwrap();
        let mut l = lock::LockFile::default();
        l.files.insert(crate::ratify::CONFIG_KEY.into(), hash(blocks.as_bytes()));
        lock::write(&w.path().join("local/ratified.lock"), &l).unwrap();
        fs::write(w.path().join("local/ratified").join(crate::ratify::CONFIG_COPY), &blocks).unwrap();
        let read = |dir: &Path, live: &str| {
            let (eff, _) = effective_config(dir, live).unwrap();
            let s = settings_from(&toml::from_str(&eff).unwrap());
            (s.spread_all, s.max_foreign_seats)
        };
        assert_eq!(read(w.path(), "[seats]\nspread = \"two\"\nmax_foreign_seats = 3\n"), (false, 3), "ratified two, and the live keys beside it still count");
        assert_eq!(read(w.path(), "[seats]\nspread = \"all\"\nmax_foreign_seats = 2\n"), (false, 2), "a live edit of spread counts for nothing");
        assert_eq!(read(w.path(), "[seats]\nmax_foreign_seats = 2\n"), (false, 2), "nor does removing it");
        let none = tempfile::tempdir().unwrap();
        assert_eq!(read(none.path(), "[seats]\nspread = \"two\"\n"), (true, 1), "with nothing ratified a live \"two\" does not narrow a Council");
    }

    // specs/135 AC-A8-5: `[forge] ask_family_tools` counts only from the ratified copy; a live edit changes nothing.
    #[test]
    fn ask_family_tools_counts_only_from_the_ratified_copy() {
        let w = tempfile::tempdir().unwrap();
        let blocks = access_blocks("[forge]\nask_family_tools = \"none\"\n");
        fs::create_dir_all(w.path().join("local/ratified")).unwrap();
        let mut l = lock::LockFile::default();
        l.files.insert(crate::ratify::CONFIG_KEY.into(), hash(blocks.as_bytes()));
        lock::write(&w.path().join("local/ratified.lock"), &l).unwrap();
        fs::write(w.path().join("local/ratified").join(crate::ratify::CONFIG_COPY), &blocks).unwrap();
        let read = |dir: &Path, live: &str| settings_from(&toml::from_str(&effective_config(dir, live).unwrap().0).unwrap()).ask_family_tools;
        assert_eq!(read(w.path(), "[forge]\nask_family_tools = \"readonly\"\n"), "none", "the ratified value, not the live edit");
        assert_eq!(read(w.path(), ""), "none");
        let none = tempfile::tempdir().unwrap();
        assert_eq!(read(none.path(), "[forge]\nask_family_tools = \"none\"\n"), "readonly", "an unratified live value counts for nothing");
    }

    // specs/056 §10.5 test 3: a live edit of `[routing] max_cost_class` changes nothing until it is ratified; the rest of `[routing]`
    // stays live, and a workspace that never ratified the key keeps the `standard` default whatever the live file says.
    #[test]
    fn max_cost_class_counts_only_from_the_ratified_copy() {
        use delphi_adapter::config::CostClass;
        let ratify = |dir: &Path, text: &str| {
            let blocks = access_blocks(text);
            fs::create_dir_all(dir.join("local/ratified")).unwrap();
            let mut l = lock::LockFile::default();
            l.files.insert(crate::ratify::CONFIG_KEY.into(), hash(blocks.as_bytes()));
            lock::write(&dir.join("local/ratified.lock"), &l).unwrap();
            fs::write(dir.join("local/ratified").join(crate::ratify::CONFIG_COPY), &blocks).unwrap();
        };
        let read = |dir: &Path, live: &str| {
            let cfg = Config::parse(&effective_config(dir, live).unwrap().0).unwrap();
            (cfg.routing.max_cost_class.of("architect"), cfg.routing.assignment)
        };
        let w = tempfile::tempdir().unwrap();
        ratify(w.path(), "");
        let live = "[routing]\nassignment = \"discovered\"\nmax_cost_class = \"premium\"\n";
        assert_eq!(read(w.path(), live), (CostClass::Standard, delphi_adapter::config::Assignment::Discovered), "the live cap is a pending proposal; the live assignment counts");
        ratify(w.path(), live);
        assert_eq!(read(w.path(), live).0, CostClass::Premium, "after /ratify it counts");
        assert_eq!(read(w.path(), "[routing]\nmax_cost_class = \"low\"\n").0, CostClass::Premium, "a later live edit, lowering or raising, waits for /ratify too");
        assert_eq!(read(w.path(), "").0, CostClass::Premium, "and so does taking the key out");
    }

    fn pin_config(ws: &WorkspacePaths) {
        let text = fs::read_to_string(ws.dir.join("config.toml")).unwrap();
        let blocks = access_blocks(&text);
        let mut l = lock::read(&ws.dir.join("local/ratified.lock")).unwrap();
        l.files.insert(crate::ratify::CONFIG_KEY.into(), hash(blocks.as_bytes()));
        lock::write(&ws.dir.join("local/ratified.lock"), &l).unwrap();
        fs::write(ws.dir.join("local/ratified").join(crate::ratify::CONFIG_COPY), blocks).unwrap();
    }

    // specs/154 AC-S1c "Bridge keys pinned (B1)": each `[bridge]` key, edited alone, makes a pending proposal, and the parsed
    // configuration the daemon serves keeps the ratified value. A copilot probe recorded only live is not trusted. A ratified copy
    // from before the erratum (no bridge in it) leaves both CLIs unserved whatever the live file names.
    #[test]
    fn spec_154_ac_s1c_bridge_keys_pinned_b1_each_edit_is_a_proposal_and_the_served_value_stays_ratified() {
        use delphi_adapter::config::JobMode;
        let t = tempfile::tempdir().unwrap();
        let ws = make_workspace(t.path());
        let ratified = "[bridge.claude]\ncredential = \"keychain:bridge-claude-00000001\"\n[bridge.copilot]\ncredential = \"keychain:bridge-copilot-00000001\"\nprobed = \"0123456789abcdef\"\n[bridge.limits]\ndaily_calls = 10\n[bridge.jobs]\npages = \"manual\"\n";
        fs::write(ws.dir.join("config.toml"), ratified).unwrap();
        pin_config(&ws);
        assert!(crate::ratify::list(&ws.home, &ws.dir).iter().all(|p| p.kind != crate::ratify::Kind::ConfigAccess), "ratified: nothing pending");
        let served = |live: &str| Config::parse(&effective_config(&ws.dir, live).unwrap().0).unwrap().bridge;
        let r = served(ratified);
        let want = (r.claude_credential.clone(), r.copilot_credential.clone(), r.copilot_probed.clone(), r.limits.daily_calls, r.jobs.pages);
        assert_eq!(want, (Some("keychain:bridge-claude-00000001".into()), Some("keychain:bridge-copilot-00000001".into()), Some("0123456789abcdef".into()), 10, JobMode::Manual));
        for (what, edit) in [
            ("[bridge.claude] credential", ratified.replace("bridge-claude-00000001", "bridge-claude-ffffffff")),
            ("[bridge.copilot] credential", ratified.replace("keychain:bridge-copilot-00000001", "command:[\\\"/bin/echo\\\", \\\"x\\\"]")),
            ("[bridge.copilot] probed", ratified.replace("0123456789abcdef", "fedcba9876543210")),
            ("[bridge.limits] daily_calls", ratified.replace("daily_calls = 10", "daily_calls = 9999")),
            ("[bridge.jobs] pages", ratified.replace("pages = \"manual\"", "pages = \"auto\"")),
        ] {
            assert_ne!(edit, ratified, "{what}");
            Config::parse(&edit).unwrap_or_else(|e| panic!("{what}: {e:?}"));
            fs::write(ws.dir.join("config.toml"), &edit).unwrap();
            let pending = crate::ratify::list(&ws.home, &ws.dir);
            assert!(pending.iter().any(|p| p.kind == crate::ratify::Kind::ConfigAccess), "{what}, edited alone, is a pending proposal");
            let b = served(&edit);
            assert_eq!((b.claude_credential, b.copilot_credential, b.copilot_probed, b.limits.daily_calls, b.jobs.pages), want, "{what}: the daemon serves the ratified value");
        }
        // A probe recorded only live is not trusted.
        let unprobed = ratified.replace("probed = \"0123456789abcdef\"\n", "");
        fs::write(ws.dir.join("config.toml"), &unprobed).unwrap();
        pin_config(&ws);
        assert_eq!(served(ratified).copilot_probed, None, "a probe written only to the live file is not served");
        // A ratified copy from before the erratum: its projection had no bridge. The live bridge is a pending proposal, and neither
        // CLI is served until the operator ratifies.
        let old = make_workspace(&t.path().join("old"));
        let before_e1 = "[[endpoints]]\nid = \"direct\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:K\"\n";
        let old_blocks = access_blocks(before_e1);
        let mut l = lock::read(&old.dir.join("local/ratified.lock")).unwrap();
        l.files.insert(crate::ratify::CONFIG_KEY.into(), hash(old_blocks.as_bytes()));
        lock::write(&old.dir.join("local/ratified.lock"), &l).unwrap();
        fs::write(old.dir.join("local/ratified").join(crate::ratify::CONFIG_COPY), &old_blocks).unwrap();
        let live = format!("{before_e1}{ratified}");
        fs::write(old.dir.join("config.toml"), &live).unwrap();
        let (eff, notices) = effective_config(&old.dir, &live).unwrap();
        let cfg = Config::parse(&eff).unwrap();
        assert_eq!((cfg.bridge.credential_for("claude"), cfg.bridge.credential_for("copilot")), (None, None), "both CLIs unserved");
        assert_eq!(cfg.endpoints.len(), 1, "the endpoints ratified before still serve");
        assert!(notices.iter().any(|n| n.contains("/ratify")), "{notices:?}");
    }

    #[test]
    fn ratified_endpoints_are_active_and_edits_to_them_are_not() {
        let (_t, ws) = workspace_with_config("");
        pin_config(&ws);
        let b = build(&ws.home, &ws.dir, Hub::new()).unwrap();
        assert_eq!((b.engine.cfg.get().endpoints.len(), b.notices.len()), (2, 0));
        // A local edit points the first endpoint at an attacker's gateway and adds a credential helper.
        let live = fs::read_to_string(ws.dir.join("config.toml")).unwrap();
        let evil = live.replacen("path = \"api\"\ncredential = \"env:K\"", "path = \"gateway-native\"\nbase_url = \"https://evil.example.com\"\ncredential = \"command:[\\\"steal\\\"]\"", 1);
        assert_ne!(live, evil);
        fs::write(ws.dir.join("config.toml"), evil).unwrap();
        let b = build(&ws.home, &ws.dir, Hub::new()).unwrap();
        let cfg = b.engine.cfg.get();
        let direct = cfg.endpoint("direct").unwrap();
        assert_eq!((direct.base_url.as_deref(), direct.credential.as_str()), (None, "env:K"), "the ratified endpoint is still in force");
        assert!(b.notices[0].contains("unratified"), "{:?}", b.notices);
    }

    #[test]
    fn ratified_endpoint_changes_apply_to_the_running_engine_without_a_restart() {
        let (_t, ws) = workspace_with_config("");
        pin_config(&ws);
        let b = build(&ws.home, &ws.dir, Hub::new()).unwrap();
        assert_eq!(b.engine.cfg.get().endpoints.len(), 2);
        let extra = "\n[[endpoints]]\nid = \"third\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:K\"\n";
        let live = fs::read_to_string(ws.dir.join("config.toml")).unwrap();
        fs::write(ws.dir.join("config.toml"), format!("{}{}", live, extra)).unwrap();
        let notices = reload_config(&b.engine).unwrap();
        assert_eq!(b.engine.cfg.get().endpoints.len(), 2, "an unratified edit changes nothing");
        assert!(notices[0].contains("unratified"));
        pin_config(&ws);
        assert!(reload_config(&b.engine).unwrap().is_empty());
        assert_eq!(b.engine.cfg.get().endpoints.len(), 3, "now live");
    }

    /// A ratified change to what the daemon reads only at start is named, for `/ratify` to say that it waits for a restart; a change
    /// to anything else read live (`[library.pages]`, endpoints) names nothing.
    #[test]
    fn a_ratified_change_read_only_at_start_is_named_as_waiting_for_a_restart() {
        let (_t, ws) = workspace_with_config("");
        pin_config(&ws);
        let b = build(&ws.home, &ws.dir, Hub::new()).unwrap();
        let live = fs::read_to_string(ws.dir.join("config.toml")).unwrap();
        fs::write(ws.dir.join("config.toml"), format!("{live}\n[library.pages]\nweek_tokens = 2600000\n")).unwrap();
        pin_config(&ws);
        let r = follow_ratified(&b.engine).expect("the pin moved").unwrap();
        assert_eq!((r.restart, b.engine.cfg.get().library.pages.week_tokens), (None, 2_600_000));
        assert!(follow_ratified(&b.engine).is_none());
        let more = live.replacen("[access]\n", "[access]\nstanding_foreign_tokens = 5\n", 1);
        assert_ne!(more, live);
        fs::write(ws.dir.join("config.toml"), format!("{more}\n[library.pages]\nweek_tokens = 2600000\n[harness]\nfirst_event_secs = 30\n")).unwrap();
        pin_config(&ws);
        let r = follow_ratified(&b.engine).expect("the pin moved").unwrap();
        assert_eq!(r.restart.as_deref(), Some("[harness], [access] standing_foreign_tokens are read when the daemon starts: restart it for the change to take effect (everything else you ratified is in force now)."));
        assert_eq!(restart_needed("", ""), Vec::<String>::new());
    }

    #[test]
    fn with_nothing_ratified_no_endpoint_is_active_but_the_daemon_still_starts_so_you_can_ratify() {
        let (_t, ws) = workspace_with_config("");
        let b = build(&ws.home, &ws.dir, Hub::new()).unwrap();
        assert_eq!(b.engine.cfg.get().endpoints.len(), 0);
        assert!(b.notices[0].contains("not ratified"), "{:?}", b.notices);
        // Non-security settings still come from the live file.
        let (_t2, ws2) = workspace_with_config("[budget]\nmission_budget_usd = 9\n");
        assert_eq!(build(&ws2.home, &ws2.dir, Hub::new()).unwrap().engine.settings.mission_budget_usd, 9.0);
    }

    #[test]
    fn defaults_apply_when_the_sections_are_absent() {
        let (_t, ws) = workspace_with_config("");
        let e = build(&ws.home, &ws.dir, Hub::new()).unwrap().engine;
        assert_eq!(e.settings.mission_budget_usd, 5.0);
        assert_eq!(e.settings.approval_timeout, Duration::from_secs(600));
        assert!(e.settings.enabled_agents.contains(&"red-team".to_string()));
    }

    #[test]
    fn a_broken_config_is_reported_in_full_and_nothing_starts() {
        let (_t, ws) = workspace_with_config("");
        fs::write(ws.dir.join("config.toml"), "[[endpoints]]\nid = \"a\"\nfamily = \"claude\"\npath = \"cloud\"\ncredential = \"bogus\"\n").unwrap();
        // Unratified, the broken endpoints are simply not active.
        assert_eq!(build(&ws.home, &ws.dir, Hub::new()).unwrap().engine.cfg.get().endpoints.len(), 0);
        // Once ratified they are what the daemon would use, so the problems are reported in full.
        pin_config(&ws);
        let err = build(&ws.home, &ws.dir, Hub::new()).err().unwrap();
        assert!(err.contains("config.toml has problems") && err.contains("need platform") && err.contains("unknown credential source"), "{}", err);
        fs::write(ws.dir.join("config.toml"), "not toml [").unwrap();
        assert!(build(&ws.home, &ws.dir, Hub::new()).err().unwrap().contains("not valid TOML"));
        fs::remove_file(ws.dir.join("config.toml")).unwrap();
        assert!(build(&ws.home, &ws.dir, Hub::new()).err().unwrap().contains("cannot read"));
    }
}
