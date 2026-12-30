//! A daemon's environment, built from an explicit list (`specs/137` §4.1, slice S1).
//!
//! The starter clears the environment of the first process it launches and gives it only:
//! 1. the base: `PATH` (item 2), `HOME`, `USER`, `LOGNAME`, `SHELL`, `LANG`, `LC_ALL`, every `LC_*`, `TERM`, `TMPDIR`, the `XDG_*`
//!    directories, `DELPHI_RELEASE_VERSION` and the display variables;
//! 2. a `PATH` that is the ratified `[daemon] path`; else the starting process's own `PATH` plus the directories of the ratified
//!    `[harness.<cli>] path` entries; else (a start with no `PATH` at all) `/usr/bin:/bin:/usr/sbin:/sbin` plus those directories
//!    (amendment 137-A1);
//! 3. the variables a ratified credential reference names (`env:NAME`), the ones the ratified `[daemon] env_pass` and
//!    `[harness.<cli>] env_allow` list, and Delphi's own non-reserved `DELPHI_*` settings (137-A1).
//!
//! Reserved names ([`reserved`]) never pass, even when listed. This is not [`crate::spawn::granted_env`], which adds the authorized-run
//! marker and stays unique to spec 092's path. Values are only ever copied from the launcher into the child; nothing here writes one.
//! A credential named by a ratification made while the daemon runs is handed over once by the ratifying console ([`hand_over`]) and
//! held in this process's memory only.

use crate::lock;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The `PATH` of a daemon when no `[daemon] path` is ratified (what a service-started job gets, P1b).
pub const FALLBACK_PATH: [&str; 4] = ["/usr/bin", "/bin", "/usr/sbin", "/sbin"];

/// The base variables every daemon receives from its starter when the starter has them (besides `PATH`, which is never inherited).
pub const BASE: [&str; 12] = ["HOME", "USER", "LOGNAME", "SHELL", "LANG", "LC_ALL", "TERM", "TMPDIR", "DELPHI_RELEASE_VERSION", "DISPLAY", "WAYLAND_DISPLAY", "XAUTHORITY"];
/// Prefixes of base variables: the locale categories and the XDG directories.
pub const BASE_PREFIXES: [&str; 2] = ["LC_", "XDG_"];

/// Names Delphi sets itself or that change how a program loads; listing one in `[daemon] env_pass` is a config error, and none passes
/// even from a credential reference. `PATH` is set from `[daemon] path`, never passed by name.
pub const RESERVED_EXACT: [&str; 13] =
    ["PATH", "DELPHI_AUTHORIZED_RUN", "DELPHI_HOME", "DELPHI_WORKSPACE", "DELPHI_EXE", "DELPHI_CRASH_DIR", "DELPHI_EVENT", "DELPHI_HOOK", "DELPHI_TASK", "DELPHI_TOOL", "DELPHI_MISSION", "DELPHI_TIER", "DELPHI_TEST_FORCE_NO_SANDBOX"];
/// Reserved prefixes: the loader's variables on macOS and Linux, and the bridge's own.
pub const RESERVED_PREFIXES: [&str; 3] = ["DYLD_", "LD_", "DELPHI_BRIDGE_"];

/// Variables the daemon before `specs/137` read or handed to its seats, so an operator who relied on one hears about it once
/// (§4.1 item 7): the harness CLIs' settings, proxies, the agent socket and cloud CLI settings. (Delphi's own `DELPHI_*` settings
/// pass without being named, 137-A1.)
pub const USED_BEFORE: [&str; 18] = [
    "CLAUDE_CONFIG_DIR",
    "CLAUDE_CODE_MANAGED_SETTINGS_PATH",
    "SSH_AUTH_SOCK",
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "ALL_PROXY",
    "NO_PROXY",
    "https_proxy",
    "http_proxy",
    "all_proxy",
    "no_proxy",
    "AWS_PROFILE",
    "AWS_REGION",
    "AWS_DEFAULT_REGION",
    "AWS_CONFIG_FILE",
    "AWS_SHARED_CREDENTIALS_FILE",
    "GOOGLE_APPLICATION_CREDENTIALS",
    "CLOUDSDK_CONFIG",
];

/// Where the names dropped at the first cleared start are kept for the doctor (names only, never values), relative to the workspace.
pub const MIGRATION_FILE: &str = "local/daemon-env-migration.json";

/// Is `name` one that never passes to a daemon by name?
pub fn reserved(name: &str) -> bool {
    RESERVED_EXACT.contains(&name) || RESERVED_PREFIXES.iter().any(|p| name.starts_with(p))
}

/// Is `name` a base variable (other than `PATH`)?
pub fn is_base(name: &str) -> bool {
    BASE.contains(&name) || BASE_PREFIXES.iter().any(|p| name.starts_with(p))
}

/// Is `name` one of Delphi's own settings (`DELPHI_LOG`, `DELPHI_EMBED_*`, `DELPHI_REQUIRE_SANDBOX` …), which pass without being
/// named (137-A1)? The reserved `DELPHI_*` names are not settings.
pub fn is_delphi_setting(name: &str) -> bool {
    name.starts_with("DELPHI_") && !reserved(name)
}

/// The values handed over by a console at ratification (§4.1 item 3, 137-A1), in this process's memory only.
fn handed_store() -> &'static std::sync::Mutex<std::collections::BTreeMap<String, String>> {
    static STORE: std::sync::OnceLock<std::sync::Mutex<std::collections::BTreeMap<String, String>>> = std::sync::OnceLock::new();
    STORE.get_or_init(Default::default)
}

/// Hold `value` for `name` in memory, as the ratifying console handed it over. A reserved or malformed name is refused (`false`).
pub fn hand_over(name: &str, value: &str) -> bool {
    if reserved(name) || !valid_name(name) {
        return false;
    }
    handed_store().lock().unwrap_or_else(|e| e.into_inner()).insert(name.to_string(), value.to_string());
    true
}

/// Every name and value handed over so far (for the seat environment of the endpoint that names one).
pub fn handed() -> Vec<(String, String)> {
    handed_store().lock().unwrap_or_else(|e| e.into_inner()).iter().map(|(k, v)| (k.clone(), v.clone())).collect()
}

/// A variable as this daemon has it: its own environment, else what a console handed over.
pub fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().or_else(|| handed_store().lock().unwrap_or_else(|e| e.into_inner()).get(name).cloned())
}

/// A well-formed environment variable name: a letter or `_`, then letters, digits and `_`.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 128 && !name.starts_with(|c: char| c.is_ascii_digit()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// What a workspace's ratified configuration lets a daemon have.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plan {
    /// The ratified `[daemon] path`, or (not ratified) the fixed list plus the harness directories, used when the start has no `PATH`.
    pub path: Vec<String>,
    /// Whether `path` is the ratified `[daemon] path`.
    pub path_ratified: bool,
    /// The directories of the ratified `[harness.<cli>] path` entries.
    pub harness_dirs: Vec<String>,
    /// Names beyond the base that pass, each with what names it (`endpoint <id>`, `[search.brave]`, `[daemon] env_pass`,
    /// `[harness.<cli>] env_allow`).
    pub named: Vec<(String, String)>,
    /// Names listed or referenced that are reserved and so never pass (each with what names it): a config error.
    pub refused: Vec<(String, String)>,
}

impl Plan {
    /// Every name that passes besides the base.
    pub fn names(&self) -> BTreeSet<&str> {
        self.named.iter().map(|(n, _)| n.as_str()).collect()
    }
}

/// The `config.toml` blocks the daemon trusts (`specs/009` §5), from the workspace directory: the live blocks when they match the pin
/// in `local/ratified.lock`, else the ratified copy when it matches, else nothing. The same rule as the engine's `effective_config`.
pub fn trusted_blocks(ws_dir: &Path) -> toml::Value {
    let empty = || toml::Value::Table(Default::default());
    let Some(pinned) = lock::read(&ws_dir.join("local/ratified.lock")).ok().and_then(|l| l.files.get(lock::CONFIG_KEY).cloned()) else {
        return empty();
    };
    let live = std::fs::read_to_string(ws_dir.join("config.toml")).map(|t| lock::access_blocks(&t)).unwrap_or_default();
    let text = if lock::hash(live.as_bytes()) == pinned {
        live
    } else {
        match std::fs::read_to_string(ws_dir.join("local/ratified").join(lock::CONFIG_COPY)) {
            Ok(copy) if lock::hash(copy.as_bytes()) == pinned => copy,
            _ => return empty(),
        }
    };
    toml::from_str(&text).unwrap_or_else(|_| empty())
}

/// The `env:` names of every credential reference in `blocks` (a `credential` key anywhere, and `[auth.*] client_secret`), each with
/// where it is named.
pub fn credential_names(blocks: &toml::Value) -> Vec<(String, String)> {
    // `at` is the dotted table path, or `endpoint <id>` inside an endpoint.
    fn walk(v: &toml::Value, at: &str, out: &mut Vec<(String, String)>) {
        match v {
            toml::Value::Table(t) => {
                for (k, x) in t {
                    if matches!(k.as_str(), "credential" | "client_secret") {
                        if let Some(name) = x.as_str().and_then(|s| s.strip_prefix("env:")) {
                            let label = if at.starts_with("endpoint ") { at.to_string() } else { format!("[{at}]") };
                            out.push((name.trim().to_string(), label));
                        }
                        continue;
                    }
                    walk(x, &if at.is_empty() { k.clone() } else { format!("{at}.{k}") }, out);
                }
            }
            toml::Value::Array(a) => {
                for x in a {
                    let label = match x.get("id").and_then(|i| i.as_str()) {
                        Some(id) if at == "endpoints" => format!("endpoint {id}"),
                        _ => at.to_string(),
                    };
                    walk(x, &label, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    walk(blocks, "", &mut out);
    out
}

/// The `[daemon] env_pass` names of `blocks`.
pub fn env_pass(blocks: &toml::Value) -> Vec<String> {
    blocks.get("daemon").and_then(|d| d.get("env_pass")).and_then(|l| l.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.trim().to_string())).collect()).unwrap_or_default()
}

/// The ratified `[harness.<cli>] path` entries of `blocks`: `(cli, path)`.
pub fn harness_paths(blocks: &toml::Value) -> Vec<(String, String)> {
    blocks.get("harness").and_then(|h| h.as_table()).map(|t| t.iter().filter_map(|(cli, v)| Some((cli.clone(), v.get("path")?.as_str()?.to_string()))).collect()).unwrap_or_default()
}

/// The ratified `[daemon] path`, if any.
pub fn daemon_path(blocks: &toml::Value) -> Option<Vec<String>> {
    blocks.get("daemon").and_then(|d| d.get("path")).and_then(|l| l.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).filter(|s| !s.is_empty()).collect())
}

/// The ratified `[harness.<cli>] env_allow` names of `blocks`: `(name, "[harness.<cli>] env_allow")`.
pub fn env_allow(blocks: &toml::Value) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for (cli, v) in blocks.get("harness").and_then(|h| h.as_table()).into_iter().flatten() {
        for n in v.get("env_allow").and_then(|l| l.as_array()).into_iter().flatten().filter_map(|x| x.as_str()) {
            out.push((n.trim().to_string(), format!("[harness.{cli}] env_allow")));
        }
    }
    out
}

/// What `blocks` (the trusted ones) let a daemon have. `path` here is the fallback for a start with no `PATH`; [`build`] uses the
/// starting process's `PATH` when it has one and no `[daemon] path` is ratified.
pub fn plan(blocks: &toml::Value) -> Plan {
    let mut p = Plan::default();
    for (_, exe) in harness_paths(blocks) {
        if let Some(dir) = Path::new(&exe).parent().map(|d| d.display().to_string()).filter(|d| !d.is_empty()) {
            if !p.harness_dirs.contains(&dir) {
                p.harness_dirs.push(dir);
            }
        }
    }
    match daemon_path(blocks) {
        Some(list) => (p.path, p.path_ratified) = (list, true),
        None => p.path = with_dirs(FALLBACK_PATH.iter().map(|s| s.to_string()).collect(), &p.harness_dirs),
    }
    let from_pass = env_pass(blocks).into_iter().map(|n| (n, "[daemon] env_pass".to_string()));
    for (name, at) in credential_names(blocks).into_iter().chain(from_pass).chain(env_allow(blocks)) {
        if reserved(&name) {
            if !p.refused.iter().any(|(n, a)| *n == name && *a == at) {
                p.refused.push((name, at));
            }
        } else if valid_name(&name) && !is_base(&name) && !p.named.iter().any(|(n, _)| *n == name) {
            p.named.push((name, at));
        }
    }
    p
}

/// `dirs` followed by each of `extra` it does not hold yet.
fn with_dirs(mut dirs: Vec<String>, extra: &[String]) -> Vec<String> {
    for d in extra {
        if !dirs.contains(d) {
            dirs.push(d.clone());
        }
    }
    dirs
}

/// The `PATH` a daemon gets: the ratified `[daemon] path`; else `launcher_path` (the starting process's) plus the harness directories;
/// else, with no `PATH` at all, the fixed list plus those directories (137-A1).
pub fn effective_path(p: &Plan, launcher_path: Option<&str>) -> Vec<String> {
    match launcher_path.filter(|s| !s.trim().is_empty()) {
        Some(lp) if !p.path_ratified => with_dirs(lp.split(':').filter(|d| !d.is_empty()).map(String::from).collect(), &p.harness_dirs),
        _ => p.path.clone(),
    }
}

/// The environment a daemon starts with: its `PATH` ([`effective_path`]), the base, the named variables and Delphi's own settings, each
/// taken from `launcher` only when it has them. Nothing else from `launcher` passes.
pub fn build(p: &Plan, launcher: &[(String, String)]) -> Vec<(String, String)> {
    let names = p.names();
    let lp = launcher.iter().find(|(k, _)| k == "PATH").map(|(_, v)| v.as_str());
    let mut out = vec![("PATH".to_string(), effective_path(p, lp).join(":"))];
    out.extend(launcher.iter().filter(|(k, _)| !reserved(k) && (is_base(k) || names.contains(k.as_str()) || is_delphi_setting(k))).cloned());
    out
}

/// The launcher's own environment, without the variables whose name or value is not UTF-8 (they could not be named anyway).
pub fn launcher_env() -> Vec<(String, String)> {
    std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?))).collect()
}

/// The environment for a daemon of the workspace at `ws_dir` started from `launcher`.
pub fn for_workspace(ws_dir: &Path, launcher: &[(String, String)]) -> Vec<(String, String)> {
    build(&plan(&trusted_blocks(ws_dir)), launcher)
}

/// How long a launcher with no [`LaunchGate`] waits for the writer's registry locks: well inside the launcher's 15 s ready wait
/// (`spawn::START_TIMEOUT`).
pub const SELECT_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

/// The start gate a launcher runs before it selects a daemon's environment (`specs/138b` §20.17.5 items 3 and 4): under one writer-lock
/// acquisition, start-up recovery, the eligibility check, and `select` (the environment and the migration record), within one start
/// deadline short of the launcher's ready wait. `Err` with the recovery diagnostic when the files are not a committed snapshot by then;
/// `select` has not run. The engine registers it ([`set_launch_gate`]); this crate cannot run recovery itself.
pub type LaunchGate = fn(home: &Path, ws_dir: &Path, select: &mut dyn FnMut()) -> Result<(), String>;

static LAUNCH_GATE: std::sync::OnceLock<LaunchGate> = std::sync::OnceLock::new();

/// Register the [`LaunchGate`] (once, at the binary's start).
pub fn set_launch_gate(gate: LaunchGate) {
    let _ = LAUNCH_GATE.set(gate);
}

/// The environment for a daemon of `ws_dir` and its migration record, selected from a committed snapshot only (`specs/138b` §20.17.5,
/// one rule for start, reload, the credential handover and the next writer): through the registered [`LaunchGate`], which recovers and
/// checks under the writer locks and selects inside the same acquisition. With no gate registered, under the registry locks every app
/// commit holds and only while no app change is pending ([`crate::registry_lock::commit_pending`]). Never a daemon started without the
/// credentials its configuration names: when the files are not a committed snapshot, `Err` with the recovery diagnostic, and no daemon is
/// started.
pub fn for_workspace_committed(home: &Path, ws_dir: &Path, launcher: &[(String, String)]) -> Result<Vec<(String, String)>, String> {
    if !ws_dir.join("local").is_dir() {
        let env = for_workspace(ws_dir, launcher);
        record_migration(ws_dir, launcher);
        return Ok(env);
    }
    if let Some(gate) = LAUNCH_GATE.get() {
        let mut env = None;
        gate(home, ws_dir, &mut || {
            env = Some(for_workspace(ws_dir, launcher));
            record_migration(ws_dir, launcher);
        })?;
        return env.ok_or_else(|| "the daemon's environment was not selected".to_string());
    }
    let held = crate::registry_lock::lock_registries_within(ws_dir, SELECT_WAIT).map_err(|e| format!("the writer's locks were not free ({e}); the daemon was not started: try again"))?;
    if let Some(why) = crate::registry_lock::commit_pending(ws_dir) {
        return Err(format!("{why}; the daemon was not started: run `delphi doctor --fix`"));
    }
    let env = for_workspace(ws_dir, launcher);
    record_migration(ws_dir, launcher);
    drop(held);
    Ok(env)
}

/// The names in `launcher` that the daemon before `specs/137` used ([`USED_BEFORE`]) and that nothing now names: they no longer reach
/// the daemon.
pub fn dropped(blocks: &toml::Value, launcher: &[(String, String)]) -> Vec<String> {
    let p = plan(blocks);
    let names = p.names();
    let mut out: Vec<String> = launcher.iter().map(|(k, _)| k.clone()).filter(|k| USED_BEFORE.contains(&k.as_str()) && !names.contains(k.as_str()) && !is_base(k)).collect();
    out.sort();
    out.dedup();
    out
}

/// Record, once per workspace, the names the first cleared start dropped (§4.1 item 7). Names only; a failure is ignored.
pub fn record_migration(ws_dir: &Path, launcher: &[(String, String)]) {
    let file = ws_dir.join(MIGRATION_FILE);
    if file.exists() || !ws_dir.join("local").is_dir() {
        return;
    }
    let names = dropped(&trusted_blocks(ws_dir), launcher);
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let _ = lock::write_atomic(&file, serde_json::json!({"names": names, "recorded_at": at}).to_string().as_bytes());
}

/// The names recorded by [`record_migration`] that the trusted configuration still does not name.
pub fn migration_pending(ws_dir: &Path) -> Vec<String> {
    let Some(v) = std::fs::read_to_string(ws_dir.join(MIGRATION_FILE)).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()) else {
        return vec![];
    };
    let p = plan(&trusted_blocks(ws_dir));
    let names = p.names();
    v["names"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).filter(|n| !names.contains(n) && !reserved(n) && !is_delphi_setting(n)).map(String::from).collect()).unwrap_or_default()
}

/// The directories of `path` (a `PATH` string) that hold each of `programs`, in `path` order, then the fixed list: the proposal for
/// `[daemon] path` (§4.1 item 2). Also returns where each program was found.
pub fn propose_path(path: &str, programs: &[&str]) -> (Vec<String>, Vec<(String, PathBuf)>) {
    let mut dirs: Vec<String> = Vec::new();
    let mut found: Vec<(String, PathBuf)> = Vec::new();
    for prog in programs {
        if let Some(exe) = find_in(path, prog) {
            let dir = exe.parent().map(|d| d.display().to_string()).unwrap_or_default();
            if !dir.is_empty() && !dirs.contains(&dir) {
                dirs.push(dir);
            }
            found.push((prog.to_string(), exe));
        }
    }
    let order: Vec<&str> = path.split(':').collect();
    dirs.sort_by_key(|d| order.iter().position(|o| o == d).unwrap_or(usize::MAX));
    for f in FALLBACK_PATH {
        if !dirs.iter().any(|d| d == f) {
            dirs.push(f.to_string());
        }
    }
    (dirs, found)
}

/// The first executable file named `prog` in the directories of `path`.
pub fn find_in(path: &str, prog: &str) -> Option<PathBuf> {
    path.split(':').filter(|d| !d.is_empty()).map(|d| Path::new(d).join(prog)).find(|p| is_executable(p))
}

/// A regular file (after links) that someone may execute.
pub fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(test)]
#[path = "daemon_env_tests.rs"]
mod tests;
