//! `delphi doctor` check 25 and `delphi init`'s proposal: the daemon's environment (`specs/137` §4.1, slice S1).
//!
//! What a daemon started from here would get: its `PATH` (the ratified `[daemon] path`, else the fixed list plus the recorded harness
//! directories), the credentials named by `env:` and `[daemon] env_pass`, and which of them this terminal lacks. Names only, never values.

use crate::report::{Level, Report};
use delphi_core::daemon_env;
use std::path::Path;

const CHECK: &str = "25 daemon-env";

/// The tools seats use besides the harness CLIs (§4.1 item 2).
const SEAT_TOOLS: [&str; 4] = ["git", "node", "cargo", "python3"];

/// The programs whose directories `[daemon] path` should hold, from the live configuration: the configured harness CLIs, the seats'
/// tools and the credential helpers.
pub fn programs(cfg_text: &str) -> Vec<String> {
    let v: toml::Value = toml::from_str(cfg_text).unwrap_or(toml::Value::Table(Default::default()));
    let mut out: Vec<String> = harness_clis(&v);
    out.extend(SEAT_TOOLS.iter().map(|s| s.to_string()));
    for ep in v.get("endpoints").and_then(|e| e.as_array()).into_iter().flatten() {
        let cred = ep.get("credential").and_then(|c| c.as_str()).unwrap_or("");
        match delphi_adapter::credential::CredentialRef::parse(cred) {
            Ok(delphi_adapter::credential::CredentialRef::Command(argv)) => out.extend(argv.first().filter(|p| !p.starts_with('/')).cloned()),
            Ok(delphi_adapter::credential::CredentialRef::Aws(_)) => out.push("aws".into()),
            Ok(delphi_adapter::credential::CredentialRef::GcloudAdc | delphi_adapter::credential::CredentialRef::GcloudSa(_)) => out.push("gcloud".into()),
            _ => {}
        }
    }
    if v.get("harness").and_then(|h| h.get("copilot")).and_then(|c| c.get("quota_source")).and_then(|q| q.as_str()) == Some("gh") {
        out.push("gh".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    out.retain(|p| seen.insert(p.clone()));
    out
}

/// The harness CLIs the configuration's endpoints use (`claude` when an endpoint names none).
fn harness_clis(v: &toml::Value) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for ep in v.get("endpoints").and_then(|e| e.as_array()).into_iter().flatten().filter(|e| e.get("path").and_then(|p| p.as_str()) == Some("harness")) {
        let cli = ep.get("harness").and_then(|h| h.as_str()).unwrap_or("claude").to_string();
        if !out.contains(&cli) {
            out.push(cli);
        }
    }
    out
}

/// The lines to add to `config.toml` and ratify, from this terminal's `PATH`: `[daemon] path` and each harness CLI's `path`.
pub fn proposal(cfg_text: &str, terminal_path: &str) -> Vec<String> {
    let progs = programs(cfg_text);
    let refs: Vec<&str> = progs.iter().map(String::as_str).collect();
    let (dirs, found) = daemon_env::propose_path(terminal_path, &refs);
    let v: toml::Value = toml::from_str(cfg_text).unwrap_or(toml::Value::Table(Default::default()));
    let mut lines = vec!["[daemon]".to_string(), format!("path = [{}]", dirs.iter().map(|d| format!("{:?}", d)).collect::<Vec<_>>().join(", "))];
    for cli in harness_clis(&v) {
        if let Some((_, exe)) = found.iter().find(|(p, _)| *p == cli) {
            lines.push(format!("[harness.{cli}]"));
            lines.push(format!("path = {:?}", exe.display().to_string()));
        }
    }
    lines
}

/// Check 25: the daemon's `PATH`, the recorded harness paths, the named credentials this terminal lacks, and the variables the daemon
/// before `specs/137` used that nothing names (once recorded, until named).
pub fn check(ws_dir: &Path, cfg_text: &str, terminal: &[(String, String)], r: &mut Report) {
    let blocks = daemon_env::trusted_blocks(ws_dir);
    let plan = daemon_env::plan(&blocks);
    let terminal_path = terminal.iter().find(|(k, _)| k == "PATH").map(|(_, v)| v.as_str()).unwrap_or("");
    for (name, at) in &plan.refused {
        r.fail(CHECK, at.clone(), format!("`{name}` is a name Delphi reserves; it never reaches a daemon: remove it"));
    }
    if plan.path_ratified {
        let mut bad = false;
        for d in &plan.path {
            if !Path::new(d).is_dir() {
                bad = true;
                r.fail(CHECK, "[daemon] path", format!("`{d}` is not a directory: fix `[daemon] path` and ratify it"));
            }
        }
        if !bad {
            r.push(Level::Ok, CHECK, "[daemon] path", format!("a daemon's PATH is the ratified [daemon] path ({} directories)", plan.path.len()));
        }
    } else {
        let lines = proposal(cfg_text, terminal_path);
        r.warn(CHECK, "[daemon] path", format!("no [daemon] path is ratified, so a daemon's PATH is the PATH of whatever starts it (with the recorded harness directories), and {} when that has none (a start from the app); add these lines to config.toml and ratify them (/ratify) so every start finds the same tools:\n  {}", plan.path.join(":"), lines.join("\n  ")));
    }
    for (cli, exe) in daemon_env::harness_paths(&blocks) {
        if !daemon_env::is_executable(Path::new(&exe)) {
            r.fail(CHECK, format!("[harness.{cli}] path"), format!("`{exe}` is missing or not executable: record where `{cli}` is installed and ratify it"));
        }
    }
    let have: std::collections::BTreeSet<&str> = terminal.iter().map(|(k, _)| k.as_str()).collect();
    for (name, at) in &plan.named {
        if !have.contains(name.as_str()) {
            r.warn(CHECK, at.clone(), format!("`{name}` is not set here: a daemon started from this terminal does not have it, so what {at} serves is unusable until it is set (or use a `keychain:` reference)"));
        }
    }
    let pending = daemon_env::migration_pending(ws_dir);
    if !pending.is_empty() {
        r.warn(CHECK, "[daemon] env_pass", format!("the daemon no longer receives {} (named by no endpoint and no env_pass); if it needs them, add and ratify:\n  [daemon]\n  env_pass = [{}]", pending.join(", "), pending.iter().map(|n| format!("{:?}", n)).collect::<Vec<_>>().join(", ")));
    }
    if !plan.named.is_empty() {
        r.push(Level::Ok, CHECK, "", format!("a daemon receives by name: {}", plan.named.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", ")));
    }
}

#[cfg(test)]
#[path = "doctor_daemon_env_tests.rs"]
mod tests;
