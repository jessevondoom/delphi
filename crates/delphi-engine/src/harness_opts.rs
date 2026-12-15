//! The CLI features a `[harness.claude]` or `[harness.agy]` block switches on (`specs/021`).
//!
//! These keys sit in the ratified `[harness.*]` block, so a local edit cannot widen what a span reaches
//! (subagents, extra directories, hooks, a spend limit) without the operator ratifying it. Nothing here is
//! read from a role manifest or a model's output. A key that is absent leaves the plain launch unchanged.
//!
//! A bad value is skipped and reported by [`problems`] (shown on attach); keys this module does not know are
//! left alone, because other features share the block.

use crate::harness::{Cli, Opts, SessionMode};
use std::path::PathBuf;

const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
/// Hook kinds whose command output can allow a tool call; only Delphi's own deny hooks (`specs/018` §4) may guard one.
const ALLOW_CAPABLE_HOOKS: [&str; 2] = ["pretooluse", "permissionrequest"];
const AGY_MODES: [&str; 3] = ["plan", "accept-edits", "auto"];
/// The range of `[harness.<cli>] idle_secs` (`specs/089` §19 item 1): a value outside it is clamped, keeping the operator's direction.
pub const IDLE_MIN_SECS: u64 = 60;
pub const IDLE_MAX_SECS: u64 = 1800;
/// agy's idle clock when its ratified block sets none (`specs/089` §19 item 2): after its first event agy sends nothing until it answers.
pub const AGY_IDLE_DEFAULT_SECS: u64 = 900;
/// `[harness] first_event_secs` when unset (`specs/089` §17).
pub const FIRST_EVENT_DEFAULT_SECS: u64 = 90;

/// One `idle_secs` value: the seconds to use, and a notice when the value was clamped or not used. `None` seconds: the default applies
/// (0 does not turn the clock off). Never an error: a wrong type is a notice, and the config still loads.
pub fn idle_secs_value(v: &toml::Value) -> (Option<u64>, Option<String>) {
    match v.as_integer() {
        Some(n) if n <= 0 => (None, Some(format!("{n} is not a number of seconds from {IDLE_MIN_SECS} to {IDLE_MAX_SECS}; the default is used (0 does not turn the clock off)"))),
        Some(n) if (n as u64) < IDLE_MIN_SECS => (Some(IDLE_MIN_SECS), Some(format!("{n} is below {IDLE_MIN_SECS}; {IDLE_MIN_SECS} is used"))),
        Some(n) if (n as u64) > IDLE_MAX_SECS => (Some(IDLE_MAX_SECS), Some(format!("{n} is above {IDLE_MAX_SECS}; {IDLE_MAX_SECS} is used"))),
        Some(n) => (Some(n as u64), None),
        None => (None, Some(format!("expected a whole number of seconds from {IDLE_MIN_SECS} to {IDLE_MAX_SECS}, not `{v}`; the default is used"))),
    }
}

/// The options for one CLI's block, with each rejected key's reason.
pub fn parse(root: &toml::Value, cli: Cli) -> (Opts, Vec<String>) {
    let mut o = Opts::default();
    let mut bad = Vec::new();
    let name = cli.program();
    let Some(t) = root.get("harness").and_then(|h| h.get(name)).and_then(|v| v.as_table()) else { return (o, bad) };
    let mut reject = |key: &str, why: &str| bad.push(format!("[harness.{}] {}: {}", name, key, why));

    if let Some(v) = t.get("effort") {
        match v.as_str().filter(|e| EFFORTS.contains(e)) {
            Some(e) => o.effort = Some(e.into()),
            None => reject("effort", "expected low, medium, high, xhigh or max"),
        }
    }
    if let Some(v) = t.get("json_schema") {
        match v.as_str().and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok()).filter(|j| j.is_object()) {
            Some(j) => o.json_schema = Some(j.to_string()),
            None => reject("json_schema", "expected a JSON Schema object as a string"),
        }
    }
    if let Some(v) = t.get("session") {
        match v.as_str() {
            Some("ephemeral") => {}
            Some("persist") => o.session = SessionMode::Persist,
            _ => reject("session", "expected \"ephemeral\" or \"persist\""),
        }
    }
    if let Some(v) = t.get("add_dirs") {
        let dirs: Option<Vec<PathBuf>> = v.as_array().and_then(|a| a.iter().map(|d| d.as_str().map(PathBuf::from).filter(|p| p.is_absolute())).collect());
        match dirs {
            Some(d) => o.add_dirs = d,
            None => reject("add_dirs", "expected a list of absolute paths"),
        }
    }
    if let Some(v) = t.get("sandbox") {
        match v.as_bool() {
            Some(b) => o.sandbox = b,
            None => reject("sandbox", "expected true or false"),
        }
    }
    if let Some(v) = t.get("print_timeout_secs") {
        match v.as_integer().filter(|n| *n > 0) {
            Some(n) => o.print_timeout_secs = Some(n as u64),
            None => reject("print_timeout_secs", "expected a positive number of seconds"),
        }
    }
    if let Some(v) = t.get("idle_secs") {
        let (secs, notice) = idle_secs_value(v);
        o.idle_secs = secs;
        if let Some(n) = notice {
            reject("idle_secs", &n);
        }
    }
    match cli {
        Cli::Claude => {
            if let Some(v) = t.get("max_turns") {
                match v.as_integer().filter(|n| *n > 0) {
                    Some(n) => o.max_turns = Some(n as u32),
                    None => reject("max_turns", "expected a positive whole number"),
                }
            }
            if let Some(v) = t.get("max_budget_usd") {
                match v.as_float().or_else(|| v.as_integer().map(|n| n as f64)).filter(|x| *x > 0.0) {
                    Some(x) => o.max_budget_usd = Some(x),
                    None => reject("max_budget_usd", "expected a positive amount"),
                }
            }
            if let Some(v) = t.get("fallback_models") {
                match v.as_array().and_then(|a| a.iter().map(|m| m.as_str().map(String::from).filter(|m| !m.is_empty() && !m.contains(','))).collect::<Option<Vec<_>>>()) {
                    Some(m) => o.fallback_models = m,
                    None => reject("fallback_models", "expected a list of model names"),
                }
            }
            if let Some(v) = t.get("partial_messages") {
                match v.as_bool() {
                    Some(b) => o.partial_messages = b,
                    None => reject("partial_messages", "expected true or false"),
                }
            }
            // Tables become the JSON the CLI takes: `[harness.claude.agents.<name>]` and `[harness.claude.settings]`.
            for (key, slot) in [("agents", &mut o.agents_json), ("settings", &mut o.settings_json)] {
                if let Some(v) = t.get(key) {
                    if let Some(kind) = allow_capable_hook(key, v) {
                        reject(key, &format!("a `{}` hook can allow a tool call and is runtime-only enforceable, so it cannot be configured; guard with a `[[hooks.deny]]` hook (specs/018 018-A1)", kind));
                        continue;
                    }
                    match v.as_table().filter(|t| !t.is_empty()).and_then(|_| serde_json::to_string(v).ok()) {
                        Some(j) => *slot = Some(j),
                        None => reject(key, "expected a table"),
                    }
                }
            }
        }
        Cli::Codex => {
            // Only the levels the CLI documents for `model_reasoning_effort`; the rest stay out until probed.
            if o.effort.as_deref().is_some_and(|e| !matches!(e, "low" | "medium" | "high")) {
                o.effort = None;
                reject("effort", "expected low, medium or high for codex");
            }
        }
        Cli::Copilot => {
            // Each span runs in a scratch `COPILOT_HOME` that is not kept, and the CLI has no structured-output flag: a notice
            // for each, not a silent drop (`specs/046` §1.4).
            if o.json_schema.take().is_some() {
                reject("json_schema", "copilot has no structured-output flag; use another seat for a span that needs one");
            }
            if o.session == SessionMode::Persist {
                o.session = SessionMode::Ephemeral;
                reject("session", "a copilot span's home is a scratch directory, so it cannot be resumed; use \"ephemeral\"");
            }
        }
        Cli::Agy => {
            if let Some(v) = t.get("mode") {
                match v.as_str().filter(|m| AGY_MODES.contains(m)) {
                    Some(m) => o.mode = Some(m.into()),
                    None => reject("mode", "expected plan, accept-edits or auto"),
                }
            }
            // `specs/089` §19 item 6: a turn limit shorter than the idle and first-event clocks together ends the turn before they can.
            // The value is kept: it is the operator's own limit.
            if let Some(p) = o.print_timeout_secs {
                let first = root.get("harness").and_then(|h| h.get("first_event_secs")).and_then(|v| v.as_integer()).filter(|v| *v >= 0).map_or(FIRST_EVENT_DEFAULT_SECS, |v| v as u64);
                let idle = o.idle_secs.unwrap_or(AGY_IDLE_DEFAULT_SECS);
                if p < idle + first {
                    reject("print_timeout_secs", &format!("{p} s is below idle_secs + first_event_secs ({idle} + {first} s): agy will end the turn itself before Delphi's idle clock would; the value is kept"));
                }
            }
        }
    }
    (o, bad)
}

/// The first allow-capable hook kind in a `settings` table's `hooks`, or in an agent's own `hooks`.
fn allow_capable_hook(key: &str, v: &toml::Value) -> Option<String> {
    let hook_tables: Vec<&toml::Value> = match key {
        "settings" => v.get("hooks").into_iter().collect(),
        _ => v.as_table().into_iter().flat_map(|a| a.values().filter_map(|d| d.get("hooks"))).collect(),
    };
    hook_tables.iter().filter_map(|h| h.as_table()).flat_map(|h| h.keys()).find(|k| ALLOW_CAPABLE_HOOKS.contains(&k.to_lowercase().as_str())).cloned()
}

/// Every rejected key across both blocks, for the attach notices.
pub fn problems(root: &toml::Value) -> Vec<String> {
    [Cli::Claude, Cli::Agy, Cli::Codex, Cli::Copilot].into_iter().flat_map(|c| parse(root, c).1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(s: &str) -> toml::Value {
        toml::from_str(s).unwrap()
    }

    #[test]
    fn an_absent_block_changes_nothing() {
        let (o, bad) = parse(&root("[harness]\nsubscription_budget_tokens = 5\n"), Cli::Claude);
        assert!(bad.is_empty() && o.effort.is_none() && o.session == SessionMode::Ephemeral && !o.partial_messages && o.agents_json.is_none());
    }

    #[test]
    fn claude_keys_become_options() {
        let r = root(
            r#"
[harness.claude]
effort = "high"
max_turns = 12
max_budget_usd = 2
fallback_models = ["sonnet", "haiku"]
partial_messages = true
session = "persist"
add_dirs = ["/srv/shared"]
bridge = true
[harness.claude.agents.reviewer]
description = "Reviews a diff"
prompt = "Be strict."
tools = ["Read", "Grep"]
[harness.claude.settings.hooks]
PostToolUse = [{ matcher = "Bash", hooks = [{ type = "command", command = "/usr/local/bin/log" }] }]
"#,
        );
        let (o, bad) = parse(&r, Cli::Claude);
        assert!(bad.is_empty(), "{:?}", bad);
        assert_eq!((o.effort.as_deref(), o.max_turns, o.max_budget_usd, o.fallback_models.as_slice()), (Some("high"), Some(12), Some(2.0), ["sonnet".to_string(), "haiku".to_string()].as_slice()));
        assert!(o.partial_messages && o.session == SessionMode::Persist && o.add_dirs == [PathBuf::from("/srv/shared")]);
        let agents: serde_json::Value = serde_json::from_str(o.agents_json.as_deref().unwrap()).unwrap();
        assert_eq!(agents["reviewer"]["tools"][1], "Grep");
        let settings: serde_json::Value = serde_json::from_str(o.settings_json.as_deref().unwrap()).unwrap();
        assert_eq!(settings["hooks"]["PostToolUse"][0]["matcher"], "Bash");
    }

    #[test]
    fn allow_capable_hooks_are_refused_and_named() {
        for kind in ["PreToolUse", "PermissionRequest", "pretooluse"] {
            let r = root(&format!("[harness.claude.settings.hooks]\n{} = [{{ matcher = \"Bash\", hooks = [{{ type = \"command\", command = \"/bin/gate\" }}] }}]\nStop = []\n", kind));
            let (o, bad) = parse(&r, Cli::Claude);
            assert!(o.settings_json.is_none(), "{} was forwarded", kind);
            assert!(bad.len() == 1 && bad[0].contains("settings") && bad[0].contains(kind), "{:?}", bad);
        }
        let r = root("[harness.claude.agents.r]\ndescription = \"d\"\n[harness.claude.agents.r.hooks]\nPreToolUse = []\n");
        let (o, bad) = parse(&r, Cli::Claude);
        assert!(o.agents_json.is_none() && bad.iter().any(|b| b.contains("agents")), "{:?}", bad);
    }

    #[test]
    fn empty_settings_are_unchanged() {
        let (o, bad) = parse(&root("[harness.claude.settings]\n"), Cli::Claude);
        assert!(o.settings_json.is_none() && bad.len() == 1 && bad[0].contains("expected a table"));
    }

    #[test]
    fn agy_keys_are_its_own_and_claude_only_keys_are_ignored_there() {
        let r = root("[harness.agy]\nmode = \"plan\"\nsandbox = true\nprint_timeout_secs = 90\neffort = \"low\"\nmax_turns = 3\n");
        let (o, bad) = parse(&r, Cli::Agy);
        assert!(bad.len() == 1 && bad[0].contains("print_timeout_secs") && bad[0].contains("the value is kept"), "only the §19 item 6 notice: {bad:?}");
        assert_eq!((o.mode.as_deref(), o.sandbox, o.print_timeout_secs, o.effort.as_deref(), o.max_turns), (Some("plan"), true, Some(90), Some("low"), None));
    }

    #[test]
    fn a_config_with_these_keys_still_parses_because_the_ratified_profile_declares_them() {
        let text = format!("{}\n[harness.claude]\neffort = \"low\"\nbridge = true\n[harness.claude.agents.r]\ndescription = \"d\"\n[harness.agy]\nmode = \"plan\"\nsandbox = true\n", crate::testkit::CONFIG);
        let cfg = delphi_adapter::config::Config::parse(&text).unwrap_or_else(|e| panic!("{:?}", e));
        assert_eq!(cfg.harness["claude"].effort.as_ref().and_then(|v| v.as_str()), Some("low"));
        assert!(cfg.harness["claude"].bridge, "the bridge profile keys still work beside them");
    }

    /// specs/089 AC-2: 30 → 60 and 5000 → 1800, each with a notice; 0, -10, 90.5, "x" and `true` each give a notice and the default, and
    /// the config still loads. A value in range is used as given, with no notice.
    #[test]
    fn spec_089_ac2_idle_secs_is_clamped_or_defaulted_with_a_notice_and_the_config_still_loads() {
        for cli in ["claude", "agy", "codex", "copilot"] {
            let c = Cli::from_harness(cli).unwrap();
            for (value, want) in [("30", Some(60)), ("5000", Some(1800)), ("0", None), ("-10", None), ("90.5", None), ("\"x\"", None), ("true", None), ("600", Some(600))] {
                let text = format!("[harness.{cli}]\nidle_secs = {value}\n");
                let (o, bad) = parse(&root(&text), c);
                assert_eq!(o.idle_secs, want, "{cli} {value}");
                let notices: Vec<&String> = bad.iter().filter(|b| b.contains("idle_secs")).collect();
                assert_eq!(notices.len(), usize::from(value != "600"), "{cli} {value}: {bad:?}");
                assert!(notices.iter().all(|n| n.starts_with(&format!("[harness.{cli}] idle_secs: "))), "{notices:?}");
                // The ratified profile declares the key as a raw value, so no value of it fails the config load.
                let cfg = delphi_adapter::config::Config::parse(&format!("{}\n{text}", crate::testkit::CONFIG)).unwrap_or_else(|e| panic!("{cli} {value}: {e:?}"));
                assert!(cfg.harness[cli].idle_secs.is_some());
                // The default applies where the value was not used: agy 900, the others the engine's 300.
                let s = crate::boot::settings_from(&root(&text));
                let default = if cli == "agy" { 900 } else { 300 };
                assert_eq!(s.idle_for(c).as_secs(), want.unwrap_or(default), "{cli} {value}");
            }
        }
        assert!(idle_secs_value(&toml::Value::Integer(30)).1.unwrap().contains("60 is used"));
        assert!(idle_secs_value(&toml::Value::Integer(5000)).1.unwrap().contains("1800 is used"));
        assert!(idle_secs_value(&toml::Value::Integer(0)).1.unwrap().contains("0 does not turn the clock off"));
    }

    /// `specs/089` §19 item 6: a `print_timeout_secs` below agy's idle and first-event clocks together is kept, with a notice.
    #[test]
    fn spec_089_a_print_timeout_below_the_idle_clocks_is_kept_with_a_notice() {
        let notice = |text: &str| parse(&root(text), Cli::Agy);
        let (o, bad) = notice("[harness.agy]\nprint_timeout_secs = 989\n");
        assert_eq!(o.print_timeout_secs, Some(989), "kept: it is the operator's own limit");
        assert!(bad.len() == 1 && bad[0].contains("(900 + 90 s)"), "{bad:?}");
        assert!(notice("[harness.agy]\nprint_timeout_secs = 990\n").1.is_empty(), "equal to the sum is enough");
        assert!(notice("[harness]\nfirst_event_secs = 30\n[harness.agy]\nidle_secs = 120\nprint_timeout_secs = 150\n").1.is_empty(), "the block's own clocks");
        assert!(notice("[harness]\nfirst_event_secs = 30\n[harness.agy]\nidle_secs = 120\nprint_timeout_secs = 149\n").1[0].contains("(120 + 30 s)"));
        assert!(parse(&root("[harness.claude]\nprint_timeout_secs = 5\n"), Cli::Claude).1.is_empty(), "agy only");
    }

    #[test]
    fn bad_values_are_skipped_and_named() {
        let r = root("[harness.claude]\neffort = \"extreme\"\nmax_turns = 0\nadd_dirs = [\"relative\"]\nsession = \"forever\"\nagents = \"x\"\njson_schema = \"{nope\"\n[harness.agy]\nmode = \"yolo\"\n");
        let bad = problems(&r);
        for key in ["effort", "max_turns", "add_dirs", "session", "agents", "json_schema", "mode"] {
            assert!(bad.iter().any(|b| b.contains(&format!(" {}:", key))), "{} missing from {:?}", key, bad);
        }
        let (o, _) = parse(&r, Cli::Claude);
        assert!(o.effort.is_none() && o.max_turns.is_none() && o.add_dirs.is_empty() && o.session == SessionMode::Ephemeral);
    }
}
