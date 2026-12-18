//! Spec 074 C2: the execution path of `delphi connect claude-code` and `--remove`. Reached only through `connect_cmd::cmd`, in the `delphi`
//! binary crate (the engine, MCP server and daemon crates cannot call it), and every run takes a `ConsentProof` that only the `/dev/tty`
//! confirmation can issue. Fixed argv, no shell, an allowlisted environment, a digest recheck before each exec, a hardened record.

use std::io::{BufRead, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use delphi_engine::mcp_check::{self, State};
use delphi_engine::{delivery_manifest, host_payload};
use serde_json::{json, Value};

use crate::connect_cmd::{self, sanitize, DeliveryInput, HostExe, Source, Template, CHANNEL, SOURCE};

const MAX_RECORD: u64 = 64 * 1024;
const SAFE_PATH: &str = "/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin";

pub mod consent {
    //! The only place a `ConsentProof` is made: the field is private to this module.
    use super::*;

    pub struct ConsentProof(());

    /// Show `plan` on the controlling terminal and require the exact plan-bound `expect` phrase back.
    pub fn ask(plan: &str, expect: &str) -> Result<ConsentProof, String> {
        let tty = std::fs::OpenOptions::new().read(true).write(true).open("/dev/tty").map_err(|_| "there is no controlling terminal to ask on".to_string())?;
        let mut out = tty.try_clone().map_err(|e| e.to_string())?;
        write!(out, "{plan}\nTo go ahead, enter exactly: {expect}\n(pasting is fine; the phrase is bound to this plan, so a stale or different plan will not match)\n> ").map_err(|e| e.to_string())?;
        out.flush().ok();
        let mut line = String::new();
        std::io::BufReader::new(tty).read_line(&mut line).map_err(|e| e.to_string())?;
        if line.trim() == expect {
            Ok(ConsentProof(()))
        } else {
            Err("not confirmed; nothing was run".into())
        }
    }

    #[cfg(test)]
    pub fn for_test() -> ConsentProof {
        ConsentProof(())
    }
}
use consent::ConsentProof;

/// Why a connection could not be made or removed.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    NotAllowed(String),
    Failed(String),
    Partial(String),
}

impl Refusal {
    pub fn message(&self) -> &str {
        match self {
            Refusal::NotAllowed(m) | Refusal::Failed(m) | Refusal::Partial(m) => m,
        }
    }
}

/// Where the command may run: a person at a terminal, not an agent seat, entered as `delphi connect`.
pub fn may_run_here() -> Result<(), String> {
    if crate::xenia_terminal::inside_an_agent_seat() {
        return Err("connecting is a human act and is refused inside an agent seat".into());
    }
    if std::env::args().nth(1).as_deref() != Some("connect") {
        return Err("connecting is refused unless entered as `delphi connect`".into());
    }
    // SAFETY: isatty has no preconditions.
    if unsafe { libc::isatty(0) != 1 || libc::isatty(1) != 1 } {
        return Err("connecting needs a terminal on both stdin and stdout (use --dry-run to preview)".into());
    }
    Ok(())
}

/// Spec 074 §12.2: Codex's folder as its own check reads it, `CODEX_HOME` when absolute, else `~/.codex`.
fn codex_dir(home: &Path) -> PathBuf {
    mcp_check::codex_root(home, std::env::var("CODEX_HOME").ok().as_deref())
}

/// Spec 074 §12.2: what a host CLI gets beyond the allowlist so that the folder its command acts on is the folder the check read.
/// Only Codex, and only `CODEX_HOME` when it is set to an absolute path; the plan prints it, so it is part of what is consented to.
pub fn host_extra_env(host: &str, codex_home: Option<&str>) -> Vec<(String, String)> {
    match codex_home.filter(|v| host == "codex" && !v.is_empty() && Path::new(v).is_absolute()) {
        Some(v) => vec![("CODEX_HOME".to_string(), v.to_string())],
        None => Vec::new(),
    }
}

fn extra_env_now(host: &str) -> Vec<(String, String)> {
    host_extra_env(host, std::env::var("CODEX_HOME").ok().as_deref())
}

/// The environment a host CLI gets: an allowlist, never a pass-through.
pub fn host_env(home: &Path, tmp: &Path) -> Vec<(String, String)> {
    host_env_from(home, tmp, std::env::vars())
}

fn host_env_from(home: &Path, tmp: &Path, vars: impl Iterator<Item = (String, String)>) -> Vec<(String, String)> {
    let mut e = vec![("PATH".to_string(), SAFE_PATH.to_string()), ("HOME".into(), home.display().to_string()), ("TMPDIR".into(), tmp.display().to_string())];
    for (k, v) in vars {
        if k == "LANG" || k == "TERM" || k.starts_with("LC_") {
            e.push((k, v));
        }
    }
    e
}

fn private_dir(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::DirBuilderExt;
    if let Ok(m) = std::fs::symlink_metadata(path) {
        // SAFETY: geteuid has no preconditions.
        if m.file_type().is_symlink() || !m.is_dir() || m.uid() != unsafe { libc::geteuid() } {
            return Err(format!("{} is not a directory you own", sanitize(&path.display().to_string())));
        }
        std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(0o700)).map_err(|e| e.to_string())?;
        return Ok(());
    }
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(path).map_err(|e| e.to_string())
}

/// The cap on a host state file connect reads (settings, marketplace and plugin records).
const MAX_HOST_FILE: u64 = MAX_RECORD * 64;

/// A host state file below `home`: walked from the home folder with no-follow on every component, opened without blocking (a FIFO
/// never hangs the read), a regular file only, and read from that same descriptor up to [`MAX_HOST_FILE`]; anything else is `None`.
fn read_host_file(home: &Path, rel: &str) -> Option<Vec<u8>> {
    delivery_manifest::read_below(home, Path::new(rel), MAX_HOST_FILE).ok()
}

fn read_json(home: &Path, rel: &str) -> Option<Value> {
    serde_json::from_slice(&read_host_file(home, rel)?).ok()
}

/// The GitHub repository a host's own state records for its marketplace named `delphi`. `Some(None)`: present, but not a GitHub source.
pub fn marketplace_source(host: &str, home: &Path) -> Option<Option<String>> {
    match host {
        "claude-code" | "copilot" => {
            let rel = if host == "copilot" { ".copilot/settings.json" } else { ".claude/plugins/known_marketplaces.json" };
            let v = read_json(home, rel)?;
            let m = if host == "copilot" { v.get("extraKnownMarketplaces")?.get("delphi")? } else { v.get("delphi")? };
            Some(if m["source"]["source"] == "github" { m["source"]["repo"].as_str().map(str::to_string) } else { None })
        }
        "codex" => mcp_check::codex_marketplace(&codex_dir(home)).map(|(repo, _)| repo),
        _ => None,
    }
}

/// The ref a host's own state records for its marketplace named `delphi` (`source.ref`); `None` when there is no marketplace,
/// it is not a GitHub source, or it was added without a ref and so follows the default branch.
pub fn marketplace_ref(host: &str, home: &Path) -> Option<String> {
    let rel = match host {
        "claude-code" => ".claude/plugins/known_marketplaces.json",
        "copilot" => ".copilot/settings.json",
        "codex" => return mcp_check::codex_marketplace(&codex_dir(home)).and_then(|(_, r)| r),
        _ => return None,
    };
    let v = read_json(home, rel)?;
    let m = if host == "copilot" { v.get("extraKnownMarketplaces")?.get("delphi")? } else { v.get("delphi")? };
    m["source"]["ref"].as_str().map(str::to_string)
}

/// Spec 074 §10.4 item 3: which branch the host's `delphi` marketplace follows, for `--status`. `None` when there is none.
pub fn channel_line(t: &Template, home: &Path) -> Option<String> {
    Some(match marketplace_source(t.host, home)? {
        Some(repo) if repo == SOURCE => match marketplace_ref(t.host, home).as_deref() {
            Some(r) if r == CHANNEL => format!("{CHANNEL} (the branch the release workflow moves to each release)"),
            Some(other) => format!("`{other}`, not the release channel `{CHANNEL}`. To follow releases: {} && {}", t.manual_remove, t.manual_add(&Source::default())),
            None => format!(
                "the default branch, which moves between releases (this marketplace was added before the release channel `{CHANNEL}`). To follow releases only: `delphi connect {} --remove` then `delphi connect {}`, or by hand: {} && {}",
                t.host, t.host, t.manual_remove, t.manual_add(&Source::default())
            ),
        },
        _ => format!("a `delphi` marketplace that is not {SOURCE}"),
    })
}

/// The plugin's release as the host's own state records it (`unrecorded` where the host keeps none); `None` when it is not installed.
pub fn installed_release(host: &str, home: &Path) -> Option<String> {
    match host {
        "claude-code" => {
            let v = read_json(home, ".claude/plugins/installed_plugins.json")?;
            v["plugins"]["delphi@delphi"].as_array()?.iter().find(|e| e["scope"] == "user")?["version"].as_str().map(str::to_string)
        }
        "copilot" => {
            read_json(home, ".copilot/settings.json")?["enabledPlugins"].get("delphi@delphi")?.as_bool()?;
            Some(copilot_installed(home).map_or_else(|| "unrecorded".to_string(), |(v, _)| v))
        }
        "codex" => mcp_check::codex_plugin_release(&codex_dir(home)),
        _ => None,
    }
}

fn other_plugins_use_marketplace(host: &str, home: &Path) -> bool {
    let keys: Vec<String> = match host {
        "claude-code" => read_json(home, ".claude/plugins/installed_plugins.json").and_then(|v| v["plugins"].as_object().map(|p| p.keys().cloned().collect())).unwrap_or_default(),
        "copilot" => read_json(home, ".copilot/settings.json").and_then(|v| v["enabledPlugins"].as_object().map(|p| p.keys().cloned().collect())).unwrap_or_default(),
        _ => Vec::new(),
    };
    keys.iter().any(|k| k.ends_with("@delphi") && k != "delphi@delphi")
}

/// Copilot's own installed copy: the release in its `plugin.json` and a digest of the two files that define the plugin. Bound into the record so
/// a later manual reinstall is not mistaken for what connect added.
pub fn copilot_installed(home: &Path) -> Option<(String, String)> {
    // Both reads confined like every host state read: no-follow from the home folder, regular files only, bounded. A missing
    // `.mcp.json` digests as empty; one that is present but not a readable regular file within the cap leaves the copy unknown.
    const DIR: &str = ".copilot/installed-plugins/delphi/delphi";
    let manifest = read_host_file(home, &format!("{DIR}/.claude-plugin/plugin.json"))?;
    let mcp = match delivery_manifest::read_below(home, Path::new(&format!("{DIR}/.mcp.json")), MAX_HOST_FILE) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(_) => return None,
    };
    let v: Value = serde_json::from_slice(&manifest).ok()?;
    use sha2::Digest;
    let mut h = sha2::Sha256::new();
    h.update(&manifest);
    h.update([0u8]);
    h.update(&mcp);
    Some((v["version"].as_str()?.to_string(), h.finalize().iter().map(|b| format!("{b:02x}")).collect()))
}

/// Delphi artifacts the host keeps that its settings do not show: a leftover installed copy is not "absent".
fn leftover(host: &str, home: &Path) -> bool {
    host == "copilot" && std::fs::symlink_metadata(home.join(".copilot/installed-plugins/delphi")).is_ok()
}

/// Whether the host stands where connect may add the plugin: nothing of Delphi's is present.
pub fn addable(t: &Template, pre: &mcp_check::Check, home: &Path) -> bool {
    let clean = (pre.state == State::Missing && pre.detail == "the Delphi plugin is not installed") || (pre.state == State::Unknown && pre.detail.starts_with("no "));
    clean && marketplace_source(t.host, home).is_none() && installed_release(t.host, home).is_none() && !leftover(t.host, home)
}

/// Spec 074 §10.1 item 2: what a connect does about `~/.local/bin/delphi`, the path the plugin launches. Decided before the plan
/// is shown, so the plan the operator confirms says it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    /// Something is already there (the text is the `launchable` line); it is never replaced.
    Present(String),
    /// Nothing is there, and this binary sits at this stable install path: connect links it.
    Make(PathBuf),
    /// Nothing is there, and no stable install path holds this binary (a build tree, or an unusual location).
    Unavailable,
}

pub fn link_for(home: &Path, install_dir: Option<&Path>, exe: &Path) -> Link {
    if std::fs::symlink_metadata(home.join(mcp_check::STABLE_REL)).is_ok() {
        return Link::Present(mcp_check::launchable(home, install_dir, exe).line());
    }
    mcp_check::stable_target(home, install_dir, exe).map_or(Link::Unavailable, Link::Make)
}

/// [`link_for`] for the running binary and `$DELPHI_INSTALL_DIR`.
pub fn link_now(home: &Path) -> Link {
    let install = std::env::var_os("DELPHI_INSTALL_DIR").map(PathBuf::from);
    match std::env::current_exe() {
        Ok(exe) => link_for(home, install.as_deref(), &exe),
        Err(_) => Link::Unavailable,
    }
}

/// The plan's line about the launch path.
pub fn link_line(link: &Link, home: &Path) -> String {
    link_line_with(link, home, std::env::var_os("DELPHI_INSTALL_DIR").map(PathBuf::from).as_deref())
}

/// [`link_line`] with `$DELPHI_INSTALL_DIR` given. For a link that would be made it says where the target came from (an
/// environment variable can name the directory, so the operator sees that it did) and any caution about the resolved path,
/// before consent; and that the link stays.
fn link_line_with(link: &Link, home: &Path, install_dir: Option<&Path>) -> String {
    let stable = sanitize(&home.join(mcp_check::STABLE_REL).display().to_string());
    if let Link::Make(t) = link {
        let origin = match install_dir.filter(|d| t.starts_with(d)) {
            Some(d) => format!("the directory DELPHI_INSTALL_DIR names in this shell, {}", sanitize(&d.display().to_string())),
            None => "a standard install location".to_string(),
        };
        let caution = match mcp_check::path_finding(t) {
            Some(f) if f.admin => format!(" CAUTION: {}.", sanitize(&f.text)),
            Some(f) => format!(" CAUTION: {}, so someone else on this machine could change what the plugin runs.", sanitize(&f.text)),
            None => String::new(),
        };
        return format!(
            "launch path: the plugin runs {stable}, and nothing is there now; this would make it a link to {} ({origin}).{caution} The link stays if a later step fails, and `--remove` does not take it away: every host's plugin runs it\n",
            sanitize(&t.display().to_string())
        );
    }
    match link {
        Link::Present(line) => format!("launch path: the plugin runs {stable}; launchable: {}; nothing there is changed\n", sanitize(line)),
        Link::Make(_) => unreachable!("handled above"),
        Link::Unavailable => format!("launch path: the plugin runs {stable}, and nothing is there now; no link is made, because this binary is not in a stable install location. The plugin will not start Delphi until that path exists (install with install.sh, or link your installed `delphi` there)\n"),
    }
}

/// Make the link a confirmed plan named, and audit the attempt (spec 074 requirement 13). `Ok(true)` when a link was made.
/// Never replaces anything: if something appeared there since the plan, it fails.
fn planned_link(proof: &ConsentProof, link: &Link, home: &Path, delphi_home: &Path, t: &Template, exe: &HostExe) -> Result<bool, String> {
    if !matches!(link, Link::Make(_)) {
        return Ok(false);
    }
    let r = make_link(proof, link, home);
    audit(delphi_home, t, "link", exe, if r.is_ok() { "made" } else { "failed" });
    r.map(|()| true)
}

fn make_link(_proof: &ConsentProof, link: &Link, home: &Path) -> Result<(), String> {
    use std::os::unix::fs::DirBuilderExt;
    let Link::Make(target) = link else { return Ok(()) };
    let stable = home.join(mcp_check::STABLE_REL);
    let dir = stable.parent().ok_or_else(|| "the launch path has no parent".to_string())?;
    std::fs::DirBuilder::new().recursive(true).mode(0o755).create(dir).map_err(|e| format!("{} could not be made: {e}", sanitize(&dir.display().to_string())))?;
    std::os::unix::fs::symlink(target, &stable).map_err(|e| format!("the link at {} could not be made ({e}); nothing was run", sanitize(&stable.display().to_string())))
}

/// Test seam: an action run at a named point of an update step (`after_journal`, `after_hash`), to stage a race there.
#[cfg(test)]
type Seam = Option<(&'static str, Box<dyn FnMut()>)>;

#[cfg(test)]
thread_local! {
    static AT: std::cell::RefCell<Seam> = const { std::cell::RefCell::new(None) };
}

/// Runs the test seam's action when it is set for `point`; nothing outside tests.
fn at(_point: &'static str) {
    #[cfg(test)]
    AT.with(|a| {
        if let Some((p, f)) = a.borrow_mut().as_mut() {
            if *p == _point {
                f();
            }
        }
    });
}

struct Run<'a> {
    exe: &'a HostExe,
    home: &'a Path,
    tmp: &'a Path,
    /// Spec 074 §12.2: `CODEX_HOME` for Codex, as the plan printed it; empty for every other host.
    extra: Vec<(String, String)>,
}

impl Run<'_> {
    /// One step: recheck the digest, then exec with the fixed argv and the allowlisted environment.
    fn step(&self, proof: &ConsentProof, argv: &[String]) -> Result<(), String> {
        self.step_if(proof, argv, &|| Ok(()))
    }

    /// [`Run::step`], with `ready` checked last, after the digest is rechecked and immediately before the host is started: an
    /// error there starts nothing.
    fn step_if(&self, _proof: &ConsentProof, argv: &[String], ready: &dyn Fn() -> Result<(), String>) -> Result<(), String> {
        let now = connect_cmd::sha256_file(&self.exe.canonical)?;
        if now != self.exe.sha256 {
            return Err("the host CLI changed after the plan was shown; nothing more was run".into());
        }
        at("after_hash");
        ready()?;
        let status = Command::new(&argv[0])
            .args(&argv[1..])
            .env_clear()
            .envs(host_env(self.home, self.tmp))
            .envs(self.extra.iter().cloned())
            .current_dir(self.tmp)
            .stdin(Stdio::null())
            .status()
            .map_err(|e| format!("the host CLI could not be started: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("the host CLI exited with {}", status.code().map_or("a signal".to_string(), |c| c.to_string())))
        }
    }
}

fn run_dir(delphi_home: &Path) -> Result<PathBuf, String> {
    let op = delphi_home.join("operator");
    private_dir(&op)?;
    // A fresh folder, never named by the clock (spec 125, R7), created exclusively and private: never one already there.
    delphi_core::tempname::create_dir(&op, "connect-tmp").map_err(|e| e.to_string())
}

fn audit(delphi_home: &Path, t: &Template, action: &str, exe: &HostExe, result: &str) {
    let rec = json!({"type": "connect.attempt", "at": now(), "host": t.host, "template": t.id, "action": action, "exe_sha256": exe.sha256, "result": result});
    let op = delphi_home.join("operator");
    if private_dir(&op).is_ok() {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(op.join("connect-audit.jsonl")) {
            let _ = writeln!(f, "{rec}");
        }
    }
}

/// Spec 074 §12.3 item 4: each refresh of a file host's Delphi files by `delphi update` is an audit event, beside connect's own.
/// `event` is `update.refresh.start` (written before any file, so a refresh that cannot be audited does not happen) or
/// `update.refresh` (what happened, partial writes included).
pub fn audit_refresh(delphi_home: &Path, event: &str, host: &str, release: &str, files: &[PathBuf], held: Option<&str>) -> Result<(), String> {
    let names: Vec<String> = files.iter().map(|p| p.display().to_string()).collect();
    let rec = json!({"type": event, "at": now(), "host": host, "release": release, "files": names, "held": held});
    let op = delphi_home.join("operator");
    private_dir(&op).map_err(|e| format!("{}: {e}", op.display()))?;
    let path = op.join("connect-audit.jsonl");
    let mut f = std::fs::OpenOptions::new().create(true).append(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    writeln!(f, "{rec}").and_then(|_| f.sync_all()).map_err(|e| format!("{}: {e}", path.display()))?;
    // The log may be new: make its folder entry durable too.
    std::fs::File::open(&op).and_then(|d| d.sync_all()).map_err(|e| format!("{}: {e}", op.display()))
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs() as i64)
}

/// `connections.json`: no symlink, a directory you own at 0700, 0600, regular, at most 64 KiB, locked, replaced atomically; fails closed.
#[cfg(test)]
fn update_record(delphi_home: &Path, f: impl FnOnce(&mut serde_json::Map<String, Value>) -> Result<(), String>) -> Result<(), String> {
    let lock = RecordLock::acquire(delphi_home)?;
    update_record_held(&lock, delphi_home, f)
}

/// How long a writer waits for the `connections` lock before it refuses (spec 074-A1 (a): never an unbounded block).
#[cfg(not(test))]
const LOCK_WAIT: std::time::Duration = std::time::Duration::from_secs(10);
#[cfg(test)]
const LOCK_WAIT: std::time::Duration = std::time::Duration::from_millis(300);

/// The `connections` lock, held for as long as this value lives. `update_from` holds it across the host's update and its final record
/// decision, so two updates of one host cannot erase each other's marker; the writes in between use [`update_record_held`].
struct RecordLock {
    _file: std::fs::File,
}

impl RecordLock {
    fn acquire(delphi_home: &Path) -> Result<RecordLock, String> {
        let op = delphi_home.join("operator");
        private_dir(&op)?;
        let file = std::fs::OpenOptions::new().create(true).truncate(false).write(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(op.join("connections.lock")).map_err(|e| e.to_string())?;
        let start = std::time::Instant::now();
        loop {
            // SAFETY: the descriptor is open for the call.
            if unsafe { libc::flock(std::os::unix::io::AsRawFd::as_raw_fd(&file), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
                return Ok(RecordLock { _file: file });
            }
            if start.elapsed() >= LOCK_WAIT {
                return Err("another update is running (the connections record is locked); wait for it to finish, then run this again".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}

/// [`update_record`] for a caller that already holds the lock (`_held` proves it).
fn update_record_held(_held: &RecordLock, delphi_home: &Path, f: impl FnOnce(&mut serde_json::Map<String, Value>) -> Result<(), String>) -> Result<(), String> {
    let op = delphi_home.join("operator");
    private_dir(&op)?;
    let path = op.join("connections.json");
    let mut doc = match std::fs::symlink_metadata(&path) {
        Err(_) => serde_json::Map::new(),
        Ok(m) => {
            if !m.is_file() || m.len() > MAX_RECORD || m.mode() & 0o077 != 0 {
                return Err("connections.json is not a private regular file of a sane size; it was left alone".into());
            }
            let mut s = String::new();
            std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW).open(&path).and_then(|mut f| f.read_to_string(&mut s)).map_err(|e| e.to_string())?;
            match serde_json::from_str::<Value>(&s) {
                Ok(Value::Object(o)) => o,
                _ => return Err("connections.json is malformed; it was left alone".into()),
            }
        }
    };
    f(&mut doc)?;
    // A file over the read limit would make every later read, update and remove refuse: never publish one. The old file stays.
    let body = Value::Object(doc).to_string();
    if body.len() as u64 > MAX_RECORD {
        return Err("connections.json would grow past its size limit; it was left as it was".into());
    }
    let tmp = op.join(format!("connections.json.tmp-{}", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let mut t = std::fs::OpenOptions::new().create_new(true).write(true).mode(0o600).custom_flags(libc::O_NOFOLLOW).open(&tmp).map_err(|e| e.to_string())?;
    t.write_all(body.as_bytes()).and_then(|_| t.sync_all()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

/// Spec 074-A1 (a): set or clear the host's `pending_update` progress marker, under the record's lock. It names only which step was
/// done; nothing reads it as authority to remove a file. A host with no record entry gets none.
fn set_pending_update(held: &RecordLock, delphi_home: &Path, host: &str, marker: Option<Value>) -> Result<(), String> {
    update_record_held(held, delphi_home, |d| {
        if let Some(Value::Object(rec)) = d.get_mut(host) {
            match marker {
                Some(m) => rec.insert("pending_update".into(), m),
                None => rec.remove("pending_update"),
            };
        }
        Ok(())
    })
}

pub fn read_record(delphi_home: &Path, host: &str) -> Result<Option<Value>, String> {
    let path = delphi_home.join("operator/connections.json");
    let Ok(m) = std::fs::symlink_metadata(&path) else { return Ok(None) };
    if !m.is_file() || m.len() > MAX_RECORD || m.mode() & 0o077 != 0 {
        return Err("connections.json is not a private regular file of a sane size".into());
    }
    let mut s = String::new();
    std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW).open(&path).and_then(|mut f| f.read_to_string(&mut s)).map_err(|e| e.to_string())?;
    match serde_json::from_str::<Value>(&s) {
        Ok(v @ Value::Object(_)) => Ok(v.get(host).cloned()),
        _ => Err("connections.json is malformed".into()),
    }
}

/// The source an earlier connect recorded for this host (spec 074 §11 item 3): the operator consented to it then, so
/// `--update`, `--remove` and `--status` take it without `--source` being typed again. `None` when there is no readable record.
pub fn recorded_source(delphi_home: &Path, host: &str) -> Option<Source> {
    let rec = read_record(delphi_home, host).ok()??;
    let repo = rec["marketplace"]["source"].as_str()?;
    let arg = match rec["marketplace"]["ref"].as_str() {
        Some(r) => format!("{repo}#{r}"),
        None => repo.to_string(),
    };
    Source::parse(&arg).ok()
}

/// `--status`: the repository the host's `delphi` marketplace names, against the one expected.
pub fn source_line(t: &Template, home: &Path, expected: &Source) -> String {
    match marketplace_source(t.host, home) {
        None => format!("no `delphi` marketplace in {}; a connect would add {}", t.host, expected.arg()),
        Some(Some(repo)) if repo == expected.repo && expected.is_builtin() => repo,
        Some(Some(repo)) if repo == expected.repo => format!("{repo} (not this build's own repository, {})", connect_cmd::SOURCE),
        Some(Some(repo)) => format!("{repo}, where {} was expected; name it with `--source {repo}` if it is the one you mean", expected.repo),
        Some(None) => "a `delphi` marketplace that is not a GitHub repository".to_string(),
    }
}

/// [`connect_from`] for this build's own repository.
#[cfg(test)]
pub fn connect(t: &Template, proof: &ConsentProof, exe: &HostExe, home: &Path, delphi_home: &Path, release: &str, link: &Link) -> Result<String, Refusal> {
    connect_from(t, proof, exe, home, delphi_home, release, link, &Source::default())
}

/// Add the marketplace and the plugin. The caller has already shown the plan and obtained `proof`.
#[allow(clippy::too_many_arguments)]
pub fn connect_from(t: &Template, proof: &ConsentProof, exe: &HostExe, home: &Path, delphi_home: &Path, release: &str, link: &Link, source: &Source) -> Result<String, Refusal> {
    // The record lock comes before the final preflight and any change to the host, and is reused for the record write: a busy lock
    // refuses here, with nothing changed, never after the host was.
    let lock = RecordLock::acquire(delphi_home).map_err(Refusal::NotAllowed)?;
    let pre = mcp_check::check_host(t.host, home, release).map_err(Refusal::Failed)?;
    if !addable(t, &pre, home) {
        return Err(Refusal::NotAllowed("something of Delphi's is already present, and connect only adds what is absent; see `delphi connect claude-code --status`".into()));
    }
    // The link first: the plugin about to be installed launches it, and a failure here leaves the host untouched.
    let linked = planned_link(proof, link, home, delphi_home, t, exe).map_err(Refusal::Failed)?;
    let kept = if linked { " The link at ~/.local/bin/delphi was made and stays." } else { "" };
    let tmp = run_dir(delphi_home).map_err(Refusal::Failed)?;
    let r = Run { exe, home, tmp: &tmp, extra: extra_env_now(t.host) };
    let steps = connect_cmd::add_argv(&exe.canonical, t, source);
    let mut done = 0;
    let mut err = None;
    for s in &steps {
        match r.step(proof, s) {
            Ok(()) => done += 1,
            Err(e) => {
                err = Some(e);
                break;
            }
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    if let Some(e) = err {
        let (kind, msg) = if done == 0 {
            ("failed", format!("{e}. No marketplace or plugin was added.{kept} Manual commands: {}", t.manual_add(source)))
        } else {
            ("partial", format!("partial: the marketplace was added but the plugin was not installed ({e}).{kept} Cure: claude plugin install delphi@delphi (or undo with: claude plugin marketplace remove delphi)"))
        };
        audit(delphi_home, t, "add", exe, kind);
        return Err(if done == 0 { Refusal::Failed(msg) } else { Refusal::Partial(msg) });
    }
    let post = mcp_check::check_host(t.host, home, release).map_err(Refusal::Failed)?;
    audit(delphi_home, t, "add", exe, post.state.name());
    if post.state != State::Configured {
        return Err(Refusal::Partial(format!("the commands ran, but the check reads {}: {}. {}", post.state.name(), sanitize(&post.detail), post.fix.as_deref().unwrap_or("see `delphi connect claude-code --status`"))));
    }
    let plugin_release = installed_release(t.host, home).unwrap_or_default();
    // What the host recorded must be what the operator consented to; otherwise nothing is recorded and removal stays manual.
    let recorded = marketplace_source(t.host, home).flatten().unwrap_or_default();
    if recorded != source.repo {
        return Err(Refusal::Partial(format!("the commands ran, but the host's `delphi` marketplace names another repository than the plan did; no record was written. Manual commands to undo: {}", t.manual_remove)));
    }
    let source = recorded;
    let channel = marketplace_ref(t.host, home);
    let content = copilot_installed(home).filter(|_| t.host == "copilot").map(|(_, d)| d);
    update_record_held(&lock, delphi_home, |d| {
        d.insert(t.host.into(), json!({"template": t.id, "at": now(), "plugin": "delphi@delphi", "plugin_release": plugin_release, "content_sha256": content, "binary_release": release, "marketplace": {"name": "delphi", "source": source, "ref": channel}}));
        Ok(())
    })
    .map_err(|e| Refusal::Partial(format!("connected, but the record could not be written ({e}); `--remove` will not be available")))?;
    Ok(format!("connected: plugin {} installed from {} ({}); this binary is {release}", sanitize(&plugin_release), sanitize(&source), channel.as_deref().map_or_else(|| "the default branch".to_string(), |c| format!("branch {}", sanitize(c)))))
}

/// Whether removal may proceed: the record, the plugin and the marketplace identity all still match.
pub fn removable(t: &Template, home: &Path, delphi_home: &Path) -> Result<(), String> {
    let rec = read_record(delphi_home, t.host)?.ok_or_else(|| format!("delphi has no record of connecting {}, so it will not remove anything. Manual commands: {}", t.host, t.manual_remove))?;
    let recorded = rec["marketplace"]["source"].as_str().unwrap_or_default();
    match marketplace_source(t.host, home) {
        // The record was written after the operator confirmed a plan naming this source, so the record is the identity.
        Some(Some(s)) if !recorded.is_empty() && s == recorded => {}
        _ => return Err(format!("the host's `delphi` marketplace no longer matches the record. Manual commands: {}", t.manual_remove)),
    }
    // Spec 074 §10.4: the channel is part of what connect added. A record from before the channel has no ref and matches none.
    if rec["marketplace"]["ref"].as_str() != marketplace_ref(t.host, home).as_deref() {
        return Err(format!("the host's `delphi` marketplace follows another branch than the one connect recorded. Manual commands: {}", t.manual_remove));
    }
    if t.host == "copilot" {
        let recorded = rec["content_sha256"].as_str().unwrap_or_default();
        if copilot_installed(home).is_none_or(|(_, d)| d != recorded) {
            return Err(format!("the installed plugin is not the copy connect recorded (it was updated or reinstalled). Manual commands: {}", t.manual_remove));
        }
    }
    if installed_release(t.host, home).is_none() {
        return Err(format!("the plugin is not installed as the record says. Manual commands: {}", t.manual_remove));
    }
    if other_plugins_use_marketplace(t.host, home) {
        return Err(format!("other plugins use the `delphi` marketplace, so it is not removed. Manual commands: {}", t.manual_remove));
    }
    Ok(())
}

/// Spec 074 §10.2 item 3: whether an update may run. The plugin must be installed and the host's `delphi` marketplace must be
/// ours. No connection record is asked for: an update removes nothing, and a plugin installed by hand is the common case.
#[cfg(test)]
pub fn updatable(t: &Template, home: &Path) -> Result<(), String> {
    updatable_from(t, home, &Source::default())
}

/// [`updatable`] against the source the operator named, an earlier connect recorded, or this build's own.
pub fn updatable_from(t: &Template, home: &Path, source: &Source) -> Result<(), String> {
    if t.update.is_empty() {
        return Err(format!("no update commands are recorded for {}", t.host));
    }
    if installed_release(t.host, home).is_none() {
        if t.host == "codex" {
            return Err("Codex has no enabled Delphi marketplace plugin to update. An install made by `delphi connect codex` is updated by running `delphi connect codex` again; a marketplace plugin is added by hand with `codex plugin marketplace add jessevondoom/delphi --ref stable && codex plugin add delphi@delphi`".into());
        }
        return Err(format!("the Delphi plugin is not installed in {}, so there is nothing to update; `delphi connect {}` adds it", t.host, t.host));
    }
    match marketplace_source(t.host, home) {
        Some(Some(s)) if s == source.repo => Ok(()),
        Some(Some(s)) => Err(format!(
            "the host's `delphi` marketplace is {}, not {}, so connect will not update from it. If that is the repository you mean to follow, say so: `delphi connect {} --update --source {}`. Manual commands: {}",
            sanitize(&s),
            sanitize(&source.repo),
            t.host,
            sanitize(&s),
            t.manual_update
        )),
        _ => Err(format!("the host's `delphi` marketplace is not a GitHub repository, so connect will not update from it. Manual commands: {}", t.manual_update)),
    }
}

/// Whether connect's record still describes the copy the host has installed: the release it recorded, and for Copilot the
/// content digest. Only such a record may be rewritten by an update, or a hand-reinstalled copy would become removable.
fn record_describes_installed(t: &Template, rec: &Value, home: &Path) -> bool {
    let release_matches = installed_release(t.host, home).is_some_and(|r| rec["plugin_release"].as_str() == Some(r.as_str()));
    if t.host == "copilot" {
        return copilot_installed(home).is_some_and(|(_, d)| rec["content_sha256"].as_str() == Some(d.as_str()));
    }
    release_matches
}

/// The plan of an update: everything the operator would consent to.
#[cfg(test)]
pub fn update_plan(t: &Template, exe: &HostExe, pre: &mcp_check::Check, link: &Link, home: &Path) -> String {
    update_plan_from(t, exe, pre, link, home, &Source::default())
}

pub fn update_plan_from(t: &Template, exe: &HostExe, pre: &mcp_check::Check, link: &Link, home: &Path, source: &Source) -> String {
    let mut o = format!("delphi connect {} --update: plan (nothing has been run or written)\n", t.host);
    o.push_str(&format!("host CLI: {} (resolves to {})\n", sanitize(&exe.listed.display().to_string()), sanitize(&exe.canonical.display().to_string())));
    o.push_str(&format!("  owner uid {}, mode {:o}, sha256 {}\n", exe.uid, exe.mode, exe.sha256));
    o.push_str(&connect_cmd::caution_lines(exe));
    o.push_str(&format!("  the host version is not probed (that would run a program you have not consented to); the argv below was proven on {}\n", t.proven_update));
    for (i, a) in connect_cmd::argv(&exe.canonical, t.update).iter().enumerate() {
        o.push_str(&format!("step {}: {}\n", i + 1, a.iter().map(|x| sanitize(x)).collect::<Vec<_>>().join(" ")));
    }
    o.push_str("working directory: a private temporary directory made at run time\n");
    o.push_str("environment: only a fixed safe PATH, HOME, LANG and LC_*, TERM and a private TMPDIR; proxy, token, loader, Git, npm, Python, Ruby and XDG variables are dropped\n");
    for (k, v) in extra_env_now(t.host) {
        o.push_str(&format!("  and {k}={}, so the command acts on the folder the state below was read from\n", sanitize(&v)));
    }
    let follows = match marketplace_ref(t.host, home) {
        Some(r) => format!("its branch `{}`", sanitize(&r)),
        None => "its default branch, which moves between releases".to_string(),
    };
    o.push_str(&format!("source: the host's own `delphi` marketplace ({}, a GitHub repository, following {follows}), fetched by {} now; what that branch publishes is what gets installed (no commit or version is pinned: spec 071 D-5(B))\n", sanitize(&source.repo), t.exe));
    if !source.is_builtin() {
        o.push_str(&format!("WARNING: {} is not the repository this build of Delphi installs from ({}). The skill text, hooks and server declaration that steer {} come from it. Go on only if you trust everyone who can push there\n", sanitize(&source.repo), connect_cmd::SOURCE, t.exe));
    }
    // Panel t_0001: an update on this build's own repository off the release channel is allowed, and the plan warns. A
    // repository the operator named follows whatever branch they chose.
    if source.is_builtin() && marketplace_ref(t.host, home).as_deref() != Some(CHANNEL) {
        o.push_str(&format!("WARNING: this marketplace does not follow the release channel `{CHANNEL}`, so this update installs whatever that other branch holds now, which may be newer than any release. To follow releases: {} && {}\n", t.manual_remove, t.manual_add(&Source::default())));
    }
    o.push_str(&format!("expected writes: {}\n", t.writes));
    o.push_str(&link_line(link, home));
    o.push_str("network: github.com, as the host decides\n");
    o.push_str(&format!("state found now: {}: {}\n", pre.state.name(), sanitize(&pre.detail)));
    if t.host == "codex" {
        o.push_str("this would update: Codex's `delphi` marketplace snapshot and, with it, the installed `delphi@delphi` plugin, to the release the marketplace publishes; Codex's other marketplaces are not upgraded (spec 074 §12.6)\n");
    } else {
        o.push_str("this would update: the installed `delphi@delphi` plugin, to the release the marketplace publishes\n");
    }
    o.push_str("nothing is removed; if connect made a record of this host and it still describes the installed copy, it is rewritten to the updated copy (otherwise it is left, and `--remove` keeps refusing)\n");
    o.push_str("failure: there is no automatic rollback; the host's own message is not shown, only its exit status, with the manual cure\n");
    o
}

pub fn update_confirmation(host: &str, plan: &str) -> String {
    connect_cmd::confirmation(host, plan).replacen("CONNECT", "UPDATE", 1)
}

/// Run the host's own update of the installed plugin (spec 074 §10.2). The caller has shown the plan and obtained `proof`.
#[cfg(test)]
pub fn update(t: &Template, proof: &ConsentProof, exe: &HostExe, home: &Path, delphi_home: &Path, release: &str, link: &Link) -> Result<String, Refusal> {
    update_from(t, proof, exe, home, delphi_home, release, link, &Source::default())
}

/// [`update`] against a named source (spec 074 §11). The list of saved changes is cleared once the result exists; the command
/// itself uses [`update_from_acked`] and clears it only after the result has been printed.
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
pub fn update_from(t: &Template, proof: &ConsentProof, exe: &HostExe, home: &Path, delphi_home: &Path, release: &str, link: &Link, source: &Source) -> Result<String, Refusal> {
    let (result, ack) = update_from_acked(t, proof, exe, home, delphi_home, release, link, source);
    if let Some(a) = ack {
        let _ = clear_saved(delphi_home, a);
    }
    result
}

/// Spec 074-A1 (b): clears the list of saved changes once the report naming them has been shown, under the `connections` lock that
/// every update holds while it writes the list, and only when the list is still the generation that report named: an older report
/// never clears a newer run's list. A lock that cannot be had leaves the list, and the next update reports the copies again.
pub fn clear_saved(delphi_home: &Path, ack: host_payload::Ack) -> Result<(), String> {
    let _lock = RecordLock::acquire(delphi_home).map_err(|e| format!("the list of your saved changes was left for the next update to report again ({e})"))?;
    ack.clear()
}

/// [`update_from`], with the step that clears the list of saved changes (spec 074-A1 (b)) left to the caller: it is taken only
/// once the report naming the saved copies has been shown, so an interruption before then reports them again on the rerun.
#[allow(clippy::too_many_arguments)]
pub fn update_from_acked(t: &Template, proof: &ConsentProof, exe: &HostExe, home: &Path, delphi_home: &Path, release: &str, link: &Link, source: &Source) -> (Result<String, Refusal>, Option<host_payload::Ack>) {
    let mut ack = None;
    let result = update_inner(t, proof, exe, home, delphi_home, release, link, source, &mut ack);
    (result, ack)
}

/// The saved copies of a prepared delivery, as lines for any result after the snapshot.
fn saved_lines(prepared: &Option<host_payload::Prepared>) -> String {
    prepared.as_ref().map(|p| p.conflicts.iter().map(|c| format!("\nchanged before this update: {}; your version is saved at {}", sanitize(&c.path.escape_debug().to_string()), sanitize(&c.copy.to_string_lossy().escape_debug().to_string()))).collect::<String>()).unwrap_or_default()
}

#[allow(clippy::too_many_arguments)]
fn update_inner(t: &Template, proof: &ConsentProof, exe: &HostExe, home: &Path, delphi_home: &Path, release: &str, link: &Link, source: &Source, ack: &mut Option<host_payload::Ack>) -> Result<String, Refusal> {
    // An early check for fast feedback; the authoritative one is below, under the lock, because the host's state may change while
    // another run holds it.
    updatable_from(t, home, source).map_err(Refusal::NotAllowed)?;
    // Spec 074-A1 (a): one hold of the `connections` lock across the host's update and the final record decision. A second update
    // of the same record waits a bounded time and is then refused, with nothing run.
    let lock = RecordLock::acquire(delphi_home).map_err(Refusal::NotAllowed)?;
    updatable_from(t, home, source).map_err(Refusal::NotAllowed)?;
    // Read before anything runs: the record may follow the update only if it described the copy that was installed (the
    // removal binding of §9). A record that is unreadable stops here, with the host untouched.
    let record = read_record(delphi_home, t.host).map_err(|e| Refusal::NotAllowed(format!("the connection record is unreadable ({e}); nothing was run")))?;
    let record_was_true = record.as_ref().is_some_and(|rec| record_describes_installed(t, rec, home));
    // Spec 074-A1 (b): for a host whose row says `delivery_input: release-payload`, the verified plugin tree is snapshotted and every
    // operator edit copied durably, under this lock and before anything changes; a tree above the cap stops here, with nothing run.
    // A host whose row says `none` (every host today) skips this entirely: nothing changes for it. A row that opts in without the
    // folder or the payload it needs refuses here, before anything runs; it is never read as an opt-out.
    let payload = delivery_payload(t, home).map_err(Refusal::NotAllowed)?;
    let mut prepared = match &payload {
        Some((root, _)) => Some(host_payload::prepare(&delphi_home.join("operator"), t.host, root, PAYLOAD_LIMITS).map_err(|s| Refusal::NotAllowed(sanitize(&s.message(t.host))))?),
        None => None,
    };
    let linked = planned_link(proof, link, home, delphi_home, t, exe).map_err(|e| Refusal::Failed(format!("{e}{}", saved_lines(&prepared))))?;
    let kept = if linked { " The link at ~/.local/bin/delphi was made and stays." } else { "" };
    let tmp = run_dir(delphi_home).map_err(|e| Refusal::Failed(format!("{e}{}", saved_lines(&prepared))))?;
    let r = Run { exe, home, tmp: &tmp, extra: extra_env_now(t.host) };
    let steps = connect_cmd::argv(&exe.canonical, t.update);
    // Spec 074-A1 (a): the journal records progress only. It confers no removal authority, and it is written only where a record
    // of this host exists (a hand-installed plugin still gets no record). A write that fails does not stop the update (no new friction).
    let journaled = record.as_ref().is_some_and(|v| v.is_object());
    let mut failed = None;
    for (i, s) in steps.iter().enumerate() {
        // Spec 074-A1 (b): right before each host step (every step may write the payload), the plugin folder still binds to the one
        // snapshotted and its record is unchanged; a change since the last snapshot (an edit during an earlier step) is copied
        // durably first. Before the first step a refusal runs nothing; later it stops the update there, with the copies reported.
        if let Some(p) = prepared.as_mut() {
            if let Err(stop) = p.refresh(PAYLOAD_LIMITS) {
                let m = sanitize(&stop.message(t.host));
                if i == 0 {
                    let _ = std::fs::remove_dir_all(&tmp);
                    return Err(Refusal::NotAllowed(format!("{m}{kept}{}", saved_lines(&prepared))));
                }
                failed = Some((i, m));
                break;
            }
        }
        if i == 0 && journaled {
            let _ = set_pending_update(&lock, delphi_home, t.host, Some(json!({"steps": steps.len(), "done": 0, "at": now()})));
        }
        at("after_journal");
        // The last check of the folder and its record, after the journal write and the host CLI's digest, immediately before the
        // host is started. The host then resolves the folder's path itself, so a replacement after this instant is not excluded
        // here; `finish` publishes for no folder but the one snapshotted.
        let ready = || match prepared.as_ref() {
            Some(p) => p.check().map_err(|stop| sanitize(&stop.message(t.host))),
            None => Ok(()),
        };
        if let Err(m) = r.step_if(proof, s, &ready) {
            failed = Some((i, m));
            break;
        }
        if journaled {
            let _ = set_pending_update(&lock, delphi_home, t.host, Some(json!({"steps": steps.len(), "done": i + 1, "at": now()})));
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    if let Some((i, m)) = failed {
        audit(delphi_home, t, "update", exe, "failed");
        // The post-check is read-only, so it runs even after a failure; it only informs the state line.
        let state = match mcp_check::check_host(t.host, home, release) {
            Ok(c) => format!("{} of {} steps done; the check reads {}: {}", i, steps.len(), c.state.name(), sanitize(&c.detail)),
            Err(_) => format!("{} of {} steps done; the check could not be read", i, steps.len()),
        };
        let label = t.update.get(i).map(|a| a.join(" ")).unwrap_or_default();
        // A named source the retry could not recover from the record (a hand-installed plugin, or another repository than the
        // recorded one) is part of the repair: without it the retry would be refused or aim at the default.
        // Whenever the selected source differs from what a flagless retry would resolve, the repair names it.
        let flagless = recorded_source(delphi_home, t.host).unwrap_or_default();
        let source_arg = if *source != flagless { format!(" --source {}", source.arg()) } else { String::new() };
        return Err(Refusal::Failed(format!(
            "step {} of {} ({} {label}) failed: {m}\nstate: {state}\nrepair: delphi connect {} --update{source_arg} (safe to repeat){kept}\nManual commands: {}{}",
            i + 1,
            steps.len(),
            t.host,
            t.host,
            t.manual_update,
            saved_lines(&prepared)
        )));
    }
    // Spec 074-A1 (b) steps 3 to 5: verify the host's tree against the release's payload, report the snapshot's conflicts, and
    // publish the new verified manifest (after the conflicts copies, which are already durable, and before the journal is cleared).
    // The journal is cleared only once the delivery is settled (a manifest published and synced, or deliberately none); otherwise it
    // stays, the list of saved changes stays, and the result names the repair and the copies. The list itself is cleared by the
    // caller once this result, which names every copy, has been shown.
    let delivery = match (prepared, &payload) {
        (Some(prep), Some((_, expected))) => {
            let src = delivery_manifest::Source { path: source.repo.clone(), git_ref: marketplace_ref(t.host, home).unwrap_or_default(), tree_sha256: host_payload::table_sha256(expected) };
            Some(host_payload::finish(prep, expected, src, PAYLOAD_LIMITS))
        }
        _ => None,
    };
    let delivered = delivery.as_ref().map(|r| r.lines().iter().map(|l| format!("\n{}", sanitize(l))).collect::<String>()).unwrap_or_default();
    let delivery_settled = delivery.as_ref().is_none_or(|r| r.settled());
    *ack = delivery.as_ref().and_then(|r| r.ack());
    if journaled && delivery_settled {
        let _ = set_pending_update(&lock, delphi_home, t.host, None);
    }
    let post = mcp_check::check_host(t.host, home, release).map_err(|e| Refusal::Failed(format!("{e}{delivered}")))?;
    audit(delphi_home, t, "update", exe, post.state.name());
    let plugin_release = installed_release(t.host, home).unwrap_or_default();
    // The record follows the update only when it was true before it and the host is in a state an update can end in.
    let settled = matches!(post.state, State::Configured | State::Stale);
    let record_note = match (&record, record_was_true && settled) {
        (None, _) | (Some(_), true) => "",
        (Some(_), false) => " Connect's record was left as it was, because the copy installed before this update was not the one it recorded (or the update did not settle), so `--remove` still refuses.",
    };
    if record_was_true && settled {
        let content = copilot_installed(home).filter(|_| t.host == "copilot").map(|(_, d)| d);
        update_record_held(&lock, delphi_home, |d| {
            if let Some(Value::Object(rec)) = d.get_mut(t.host) {
                rec.insert("plugin_release".into(), json!(plugin_release));
                rec.insert("content_sha256".into(), json!(content));
                rec.insert("binary_release".into(), json!(release));
                rec.insert("updated_at".into(), json!(now()));
            }
            Ok(())
        })
        .map_err(|e| Refusal::Partial(format!("updated, but the record could not be rewritten ({e}); `--remove` may refuse{delivered}")))?;
    }
    let result = match post.state {
        State::Configured => Ok(format!("updated: {}; this binary is {release}.{record_note}{delivered}", sanitize(&post.detail))),
        // The host ran cleanly and the plugin is still older: the marketplace has not published this binary's release.
        State::Stale => Ok(format!("the host's update ran, and the plugin is still behind this binary ({}): the `delphi` marketplace has not published release {release} yet.{record_note}{delivered}", sanitize(&post.detail))),
        _ => Err(Refusal::Partial(format!("the commands ran, but the check reads {}: {}. {}{delivered}", post.state.name(), sanitize(&post.detail), post.fix.as_deref().map(sanitize).unwrap_or_else(|| format!("see `delphi connect {} --status`", t.host))))),
    };
    // An unsettled delivery is never reported as a clean update: the result is partial, with the repair line `delivered` carries.
    match result {
        Ok(text) if !delivery_settled => Err(Refusal::Partial(format!("the host's update ran, but its delivery record is not settled. {text}"))),
        r => r,
    }
}

/// The snapshot bound of a host-produced payload (spec 074-A1 (b)); tests use a small one.
#[cfg(not(test))]
const PAYLOAD_LIMITS: host_payload::Limits = host_payload::Limits::RELEASE;
#[cfg(test)]
const PAYLOAD_LIMITS: host_payload::Limits = host_payload::Limits { entries: 64, bytes: 64 * 1024 };

type Expected = &'static [(&'static str, &'static str)];

/// The plugin folder (anchored at the home folder) and the release's expected payload of a host whose row says
/// `delivery_input: release-payload`; `None` only for a `none` row. A row that opts in for a host with no fixed folder or no shipped
/// tree is an incomplete configuration: it refuses, with the manual commands, rather than silently skipping the snapshot.
fn delivery_payload(t: &Template, home: &Path) -> Result<Option<(host_payload::Root, Expected)>, String> {
    if t.delivery_input != DeliveryInput::ReleasePayload {
        return Ok(None);
    }
    match (connect_cmd::plugin_root(t.host), connect_cmd::release_payload(t.host)) {
        (Some(rel), Some(expected)) => Ok(Some((host_payload::Root { base: home.to_path_buf(), rel: PathBuf::from(rel) }, expected))),
        (rel, _) => Err(format!(
            "{}'s row says its plugin files become a delivery input, but this release knows no {} for it; nothing was run. Manual commands: {}",
            t.host,
            if rel.is_none() { "fixed plugin folder" } else { "shipped payload" },
            t.manual_update
        )),
    }
}

pub fn remove_plan(t: &Template, exe: &HostExe) -> String {
    let mut o = format!("delphi connect {} --remove: plan (nothing has been run or written)\n", t.host);
    o.push_str(&format!("host CLI: {} (resolves to {})\n  sha256 {}\n", sanitize(&exe.listed.display().to_string()), sanitize(&exe.canonical.display().to_string()), exe.sha256));
    o.push_str(&connect_cmd::caution_lines(exe));
    for (i, a) in connect_cmd::argv(&exe.canonical, &t.remove).iter().enumerate() {
        o.push_str(&format!("step {}: {}\n", i + 1, a.iter().map(|x| sanitize(x)).collect::<Vec<_>>().join(" ")));
    }
    o.push_str("environment: only a fixed safe PATH, HOME, LANG and LC_*, TERM and a private TMPDIR\n");
    o.push_str(&format!("expected writes: {}\n", t.writes));
    o.push_str("only the plugin and the marketplace connect added are removed, and only while the host's state still matches its record; its record is then deleted\n");
    o.push_str("a link at ~/.local/bin/delphi is left where it is, whoever made it: every host's plugin runs it\n");
    o
}

pub fn remove_confirmation(host: &str, plan: &str) -> String {
    connect_cmd::confirmation(host, plan).replacen("CONNECT", "REMOVE", 1)
}

pub fn remove(t: &Template, proof: &ConsentProof, exe: &HostExe, home: &Path, delphi_home: &Path) -> Result<String, Refusal> {
    // Before the final check and any host change; reused for the record write below.
    let lock = RecordLock::acquire(delphi_home).map_err(Refusal::NotAllowed)?;
    removable(t, home, delphi_home).map_err(Refusal::NotAllowed)?;
    let tmp = run_dir(delphi_home).map_err(Refusal::Failed)?;
    let r = Run { exe, home, tmp: &tmp, extra: extra_env_now(t.host) };
    let steps = connect_cmd::argv(&exe.canonical, &t.remove);
    let mut failed = None;
    for s in &steps {
        if let Err(m) = r.step(proof, s) {
            failed = Some(m);
            break;
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    if let Some(m) = failed {
        audit(delphi_home, t, "remove", exe, "failed");
        return Err(Refusal::Partial(format!("{m}. Nothing is rolled back. Manual commands: {}", t.manual_remove)));
    }
    audit(delphi_home, t, "remove", exe, "removed");
    if installed_release(t.host, home).is_some() || marketplace_source(t.host, home).is_some() || leftover(t.host, home) {
        return Err(Refusal::Partial(format!("the commands ran but Delphi's entries are still present. Manual commands: {}", t.manual_remove)));
    }
    update_record_held(&lock, delphi_home, |d| {
        d.remove(t.host);
        Ok(())
    })
    .map_err(|e| Refusal::Partial(format!("removed, but the record could not be cleared ({e})")))?;
    Ok("removed: the Delphi plugin and marketplace are gone from Claude Code".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// Spec 125 R7: run folders made back to back, and from many threads at once, are all distinct, new and private. They used
    /// to be named by the process id and the clock (whole microseconds on macOS), so two connect runs started in one
    /// microsecond shared one folder.
    #[test]
    fn run_folders_made_back_to_back_or_at_once_are_distinct() {
        let home = tempfile::tempdir().unwrap();
        let back: Vec<PathBuf> = (0..50).map(|_| run_dir(home.path()).unwrap()).collect();
        let gate = std::sync::Arc::new(std::sync::Barrier::new(16));
        let at_once: Vec<PathBuf> = (0..16)
            .map(|_| {
                let (gate, home) = (gate.clone(), home.path().to_path_buf());
                std::thread::spawn(move || {
                    gate.wait();
                    run_dir(&home).unwrap()
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|h| h.join().unwrap())
            .collect();
        let all: std::collections::HashSet<&PathBuf> = back.iter().chain(&at_once).collect();
        assert_eq!(all.len(), back.len() + at_once.len(), "a run folder was shared");
        for p in all {
            assert_eq!(p.parent(), Some(home.path().join("operator").as_path()));
            assert_eq!(std::fs::metadata(p).unwrap().permissions().mode() & 0o777, 0o700, "{}", p.display());
        }
    }

    fn root(t: &tempfile::TempDir) -> PathBuf {
        std::fs::canonicalize(t.path()).unwrap().parent().unwrap().to_path_buf()
    }

    /// A fake host CLI that records argv and environment and writes the host state the real one writes.
    fn fake_host(t: &tempfile::TempDir, tm: &Template, fail_on: &str) -> HostExe {
        fake_host_with(t, tm, fail_on, None)
    }

    /// [`fake_host`] with the update's shell action given.
    fn fake_host_with(t: &tempfile::TempDir, tm: &Template, fail_on: &str, update_action: Option<&str>) -> HostExe {
        fake_host_full(t, tm, fail_on, update_action, ":")
    }

    /// [`fake_host_with`], with the shell action of the marketplace refresh (Copilot's first update step) given too.
    fn fake_host_full(t: &tempfile::TempDir, tm: &Template, fail_on: &str, update_action: Option<&str>, refresh_action: &str) -> HostExe {
        let dir = t.path().join("bin");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        let rel = env!("CARGO_PKG_VERSION");
        let (on_add, on_install, on_uninstall, on_remove) = if tm.host == "copilot" {
            (
                r#"mkdir -p "$HOME/.copilot"; echo '{"theme":"keep","extraKnownMarketplaces":{"delphi":{"source":{"source":"github","repo":"jessevondoom/delphi","ref":"stable"}}}}' > "$HOME/.copilot/settings.json""#.to_string(),
                format!(r#"d="$HOME/.copilot/installed-plugins/delphi/delphi"; mkdir -p "$d/.claude-plugin"; echo '{{"version":"{rel}"}}' > "$d/.claude-plugin/plugin.json"; echo '{{}}' > "$d/.mcp.json"; echo '{{"theme":"keep","extraKnownMarketplaces":{{"delphi":{{"source":{{"source":"github","repo":"jessevondoom/delphi","ref":"stable"}}}}}},"enabledPlugins":{{"delphi@delphi":true}}}}' > "$HOME/.copilot/settings.json""#),
                r#"rm -rf "$HOME/.copilot/installed-plugins/delphi"; echo '{"theme":"keep","extraKnownMarketplaces":{"delphi":{"source":{"source":"github","repo":"jessevondoom/delphi","ref":"stable"}}},"enabledPlugins":{}}' > "$HOME/.copilot/settings.json""#.to_string(),
                r#"echo '{"theme":"keep","extraKnownMarketplaces":{},"enabledPlugins":{}}' > "$HOME/.copilot/settings.json""#.to_string(),
            )
        } else {
            (
                r#"mkdir -p "$HOME/.claude/plugins"; echo '{"delphi":{"source":{"source":"github","repo":"jessevondoom/delphi","ref":"stable"}}}' > "$HOME/.claude/plugins/known_marketplaces.json""#.to_string(),
                format!(r#"echo '{{"version":2,"plugins":{{"delphi@delphi":[{{"scope":"user","version":"{rel}"}}]}}}}' > "$HOME/.claude/plugins/installed_plugins.json"; echo '{{"enabledPlugins":{{"delphi@delphi":true}}}}' > "$HOME/.claude/settings.json""#),
                r#"echo '{"version":2,"plugins":{}}' > "$HOME/.claude/plugins/installed_plugins.json""#.to_string(),
                r#"echo '{}' > "$HOME/.claude/plugins/known_marketplaces.json""#.to_string(),
            )
        };
        // An update installs this release again; Copilot's copy also changes, so its content digest moves.
        let on_update = if tm.host == "copilot" {
            format!(r#"{on_install}; echo '{{"updated":true}}' > "$HOME/.copilot/installed-plugins/delphi/delphi/.mcp.json""#)
        } else if tm.host == "codex" {
            // Codex's upgrade replaces the cached copy with the release the marketplace publishes, in the folder it was given.
            format!(r#"c="${{CODEX_HOME:-$HOME/.codex}}/plugins/cache/delphi/delphi"; rm -rf "$c"; mkdir -p "$c/{rel}""#)
        } else {
            on_install.clone()
        };
        let on_update = update_action.map_or(on_update, str::to_string);
        let script = format!(
            "#!/bin/sh\necho \"$@\" >> \"$HOME/argv.log\"\nenv | sort > \"$HOME/env.log\"\ncase \"$*\" in *\"{fail_on}\"*) exit 3;; esac\ncase \"$*\" in\n  \"plugin marketplace add jessevondoom/delphi#stable\") {on_add};;\n  \"plugin install delphi@delphi\") {on_install};;\n  \"plugin update delphi@delphi\") {on_update};;\n  \"plugin marketplace update delphi\") {refresh_action};;\n  \"plugin marketplace upgrade delphi\") {on_update};;\n  \"plugin uninstall delphi@delphi\") {on_uninstall};;\n  \"plugin marketplace remove delphi\") {on_remove};;\nesac\n"
        );
        let p = dir.join(tm.exe);
        std::fs::write(&p, script).unwrap();
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
        connect_cmd::find_host_above(&[dir], tm.exe, Some(&root(t))).unwrap()
    }

    fn homes(t: &tempfile::TempDir) -> (PathBuf, PathBuf) {
        let h = t.path().join("home");
        let d = t.path().join("dh");
        std::fs::create_dir_all(&h).unwrap();
        std::fs::create_dir_all(&d).unwrap();
        (h, d)
    }

    fn claude() -> &'static Template {
        connect_cmd::template("claude-code").unwrap()
    }

    fn copilot() -> &'static Template {
        connect_cmd::template("copilot").unwrap()
    }

    #[test]
    fn a_connection_runs_the_fixed_argv_with_a_scrubbed_environment_and_records_it_then_removal_is_symmetric() {
        for tm in [claude(), copilot()] {
            let t = tempfile::tempdir().unwrap();
            let (home, dh) = homes(&t);
            let exe = fake_host(&t, tm, "never-matches");
            let out = connect(tm, &consent::for_test(), &exe, &home, &dh, env!("CARGO_PKG_VERSION"), &Link::Present(String::new())).unwrap();
            assert!(out.starts_with("connected"), "{out}");
            assert_eq!(std::fs::read_to_string(home.join("argv.log")).unwrap(), "plugin marketplace add jessevondoom/delphi#stable\nplugin install delphi@delphi\n");
            let env = std::fs::read_to_string(home.join("env.log")).unwrap();
            assert!(!env.contains("GITHUB_TOKEN"), "an unlisted variable is dropped");
            assert!(env.contains(&format!("PATH={SAFE_PATH}")) && env.contains("TMPDIR="));
            let rec = read_record(&dh, tm.host).unwrap().unwrap();
            assert_eq!(rec["marketplace"]["source"], "jessevondoom/delphi");
            assert_eq!(rec["marketplace"]["ref"], "stable", "the channel is recorded");
            assert!(out.contains("(branch stable)"), "{out}");
            assert!(channel_line(tm, &home).unwrap().starts_with("stable "));
            assert_eq!(std::fs::metadata(dh.join("operator/connections.json")).unwrap().mode() & 0o777, 0o600);
            assert_eq!(std::fs::metadata(dh.join("operator")).unwrap().mode() & 0o777, 0o700);
            assert!(std::fs::read_to_string(dh.join("operator/connect-audit.jsonl")).unwrap().contains("\"result\":\"configured\""));
            assert!(connect(tm, &consent::for_test(), &exe, &home, &dh, env!("CARGO_PKG_VERSION"), &Link::Present(String::new())).unwrap_err().message().contains("already present"));

            let out = remove(tm, &consent::for_test(), &exe, &home, &dh).unwrap();
            assert!(out.starts_with("removed"), "{out}");
            assert!(read_record(&dh, tm.host).unwrap().is_none());
            assert!(removable(tm, &home, &dh).unwrap_err().contains("no record"));
            if tm.host == "copilot" {
                let s = std::fs::read_to_string(home.join(".copilot/settings.json")).unwrap();
                assert!(s.contains("\"theme\":\"keep\""), "the host's other settings survive: {s}");
            }
        }
    }

    #[test]
    fn a_failed_second_step_is_partial_and_writes_no_record_and_authorises_no_removal() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh) = homes(&t);
        let exe = fake_host(&t, claude(), "plugin install");
        let e = connect(claude(), &consent::for_test(), &exe, &home, &dh, env!("CARGO_PKG_VERSION"), &Link::Present(String::new())).unwrap_err();
        assert!(matches!(e, Refusal::Partial(_)) && e.message().contains("marketplace remove delphi"));
        assert!(read_record(&dh, "claude-code").unwrap().is_none());
        assert!(removable(claude(), &home, &dh).is_err());
        assert!(std::fs::read_to_string(dh.join("operator/connect-audit.jsonl")).unwrap().contains("\"result\":\"partial\""));
    }

    #[test]
    fn a_changed_host_binary_aborts_before_anything_runs() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh) = homes(&t);
        let exe = fake_host(&t, claude(), "never-matches");
        std::fs::write(&exe.canonical, "#!/bin/sh\necho swapped > \"$HOME/swapped\"\n").unwrap();
        let e = connect(claude(), &consent::for_test(), &exe, &home, &dh, env!("CARGO_PKG_VERSION"), &Link::Present(String::new())).unwrap_err();
        assert!(e.message().contains("changed after the plan"));
        assert!(!home.join("swapped").exists() && read_record(&dh, "claude-code").unwrap().is_none());
    }

    #[test]
    fn removal_refuses_when_the_marketplace_is_not_ours_or_the_record_is_unsafe() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh) = homes(&t);
        let exe = fake_host(&t, claude(), "never-matches");
        connect(claude(), &consent::for_test(), &exe, &home, &dh, env!("CARGO_PKG_VERSION"), &Link::Present(String::new())).unwrap();
        std::fs::write(home.join(".claude/plugins/known_marketplaces.json"), r#"{"delphi":{"source":{"source":"github","repo":"someone/else"}}}"#).unwrap();
        assert!(removable(claude(), &home, &dh).unwrap_err().contains("no longer matches"));
        std::fs::write(home.join(".claude/plugins/known_marketplaces.json"), r#"{"delphi":{"source":{"source":"github","repo":"jessevondoom/delphi"}}}"#).unwrap();
        assert!(removable(claude(), &home, &dh).unwrap_err().contains("another branch"), "our repository on a branch connect did not add is not what connect added");
        std::fs::write(home.join(".claude/plugins/known_marketplaces.json"), r#"{"delphi":{"source":{"source":"github","repo":"jessevondoom/delphi","ref":"stable"}}}"#).unwrap();
        assert!(removable(claude(), &home, &dh).is_ok());
        std::fs::set_permissions(dh.join("operator/connections.json"), std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(removable(claude(), &home, &dh).is_err(), "a group-readable record fails closed");
    }

    #[test]
    fn copilot_removal_is_bound_to_the_copy_connect_installed_and_any_leftover_blocks_a_connect() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh) = homes(&t);
        let exe = fake_host(&t, copilot(), "never-matches");
        connect(copilot(), &consent::for_test(), &exe, &home, &dh, env!("CARGO_PKG_VERSION"), &Link::Present(String::new())).unwrap();
        assert!(removable(copilot(), &home, &dh).is_ok());
        std::fs::write(home.join(".copilot/installed-plugins/delphi/delphi/.mcp.json"), r#"{"edited":true}"#).unwrap();
        assert!(removable(copilot(), &home, &dh).unwrap_err().contains("not the copy connect recorded"));

        let t2 = tempfile::tempdir().unwrap();
        let (home2, dh2) = homes(&t2);
        let exe2 = fake_host(&t2, copilot(), "never-matches");
        std::fs::create_dir_all(home2.join(".copilot/installed-plugins/delphi")).unwrap();
        std::fs::write(home2.join(".copilot/settings.json"), r#"{"enabledPlugins":{"delphi@delphi":false}}"#).unwrap();
        let e = connect(copilot(), &consent::for_test(), &exe2, &home2, &dh2, env!("CARGO_PKG_VERSION"), &Link::Present(String::new())).unwrap_err();
        assert!(e.message().contains("already present") && !home2.join("argv.log").exists(), "a disabled or leftover install is not absent");
    }

    /// Spec 074 §10.1 item 2: the link is made before the host runs, only where nothing is, and a failure runs nothing.
    #[test]
    fn a_connect_makes_the_planned_link_first_and_never_replaces_what_is_there() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh) = homes(&t);
        let exe = fake_host(&t, claude(), "never-matches");
        let target = t.path().join("brew/bin/delphi");
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(&target, "x").unwrap();
        let stable = home.join(mcp_check::STABLE_REL);
        connect(claude(), &consent::for_test(), &exe, &home, &dh, env!("CARGO_PKG_VERSION"), &Link::Make(target.clone())).unwrap();
        assert_eq!(std::fs::read_link(&stable).unwrap(), target, "the link the plan named");
        let line = link_line_with(&Link::Make(target.clone()), &home, None);
        assert!(line.contains("this would make it a link to") && line.contains("a standard install location") && line.contains("`--remove` does not take it away"), "{line}");
        let named = link_line_with(&Link::Make(target.clone()), &home, target.parent());
        assert!(named.contains("the directory DELPHI_INSTALL_DIR names in this shell"), "an environment variable chose the directory, and the plan says so: {named}");
        std::fs::set_permissions(target.parent().unwrap(), std::fs::Permissions::from_mode(0o775)).unwrap();
        let warned = link_line_with(&Link::Make(target.clone()), &home, None);
        assert!(warned.contains("CAUTION:") && warned.contains("writable by group or others"), "the caution is shown before consent: {warned}");
        std::fs::set_permissions(target.parent().unwrap(), std::fs::Permissions::from_mode(0o755)).unwrap();
        let audit = std::fs::read_to_string(dh.join("operator/connect-audit.jsonl")).unwrap();
        assert!(audit.lines().any(|l| l.contains("\"action\":\"link\"") && l.contains("\"result\":\"made\"")), "the link is audited: {audit}");
        assert!(remove_plan(claude(), &exe).contains("a link at ~/.local/bin/delphi is left"));
        assert!(matches!(link_for(&home, None, &target), Link::Present(_)), "once something is there, a later plan changes nothing");

        // Something appeared there after the plan was shown: the link fails and the host is never run.
        let t2 = tempfile::tempdir().unwrap();
        let (home2, dh2) = homes(&t2);
        let exe2 = fake_host(&t2, claude(), "never-matches");
        std::fs::create_dir_all(home2.join(".local/bin")).unwrap();
        std::fs::write(home2.join(mcp_check::STABLE_REL), "mine").unwrap();
        let e = connect(claude(), &consent::for_test(), &exe2, &home2, &dh2, env!("CARGO_PKG_VERSION"), &Link::Make(target)).unwrap_err();
        assert!(matches!(e, Refusal::Failed(_)) && e.message().contains("could not be made"), "{}", e.message());
        assert_eq!(std::fs::read_to_string(home2.join(mcp_check::STABLE_REL)).unwrap(), "mine", "never replaced");
        assert!(!home2.join("argv.log").exists(), "the host CLI was not run");
        let audit2 = std::fs::read_to_string(dh2.join("operator/connect-audit.jsonl")).unwrap();
        assert!(audit2.lines().any(|l| l.contains("\"action\":\"link\"") && l.contains("\"result\":\"failed\"")), "a failed link is audited too: {audit2}");

        // A link that was made stays when the host then fails, and the message says so.
        let t3 = tempfile::tempdir().unwrap();
        let (home3, dh3) = homes(&t3);
        let failing = fake_host(&t3, claude(), "plugin marketplace add");
        let target3 = t3.path().join("brew/bin/delphi");
        std::fs::create_dir_all(target3.parent().unwrap()).unwrap();
        std::fs::write(&target3, "x").unwrap();
        let e = connect(claude(), &consent::for_test(), &failing, &home3, &dh3, env!("CARGO_PKG_VERSION"), &Link::Make(target3)).unwrap_err();
        assert!(e.message().contains("No marketplace or plugin was added") && e.message().contains("was made and stays"), "{}", e.message());
        assert!(std::fs::symlink_metadata(home3.join(mcp_check::STABLE_REL)).is_ok());
        // With no stable install path there is nothing to link, and the plan says the plugin will not start.
        assert!(link_line(&Link::Unavailable, &home2).contains("no link is made"));
    }

    /// Spec 074 §10.2: an update runs the host's own fixed argv for a plugin installed by hand, needs no record and writes none.
    #[test]
    fn an_update_runs_the_fixed_argv_for_a_hand_installed_plugin_and_writes_no_record() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh) = homes(&t);
        let exe = fake_host(&t, claude(), "never-matches");
        std::fs::create_dir_all(home.join(".claude/plugins")).unwrap();
        std::fs::write(home.join(".claude/plugins/known_marketplaces.json"), r#"{"delphi":{"source":{"source":"github","repo":"jessevondoom/delphi"}}}"#).unwrap();
        std::fs::write(home.join(".claude/plugins/installed_plugins.json"), r#"{"version":2,"plugins":{"delphi@delphi":[{"scope":"user","version":"0.0.1"}]}}"#).unwrap();
        std::fs::write(home.join(".claude/settings.json"), r#"{"enabledPlugins":{"delphi@delphi":true}}"#).unwrap();
        let release = env!("CARGO_PKG_VERSION");
        let pre = mcp_check::check_host("claude-code", &home, release).unwrap();
        assert_eq!(pre.state, State::Stale);
        let plan = update_plan(claude(), &exe, &pre, &Link::Present("yes (x)".into()), &home);
        assert!(plan.contains("--update: plan") && plan.contains("plugin update delphi@delphi") && plan.contains("nothing is removed") && plan.contains("launch path:"), "{plan}");
        assert!(plan.contains("proven on Claude Code 2.1.325") && !plan.contains("2.1.314"), "the plan names the proof that was made for this row: {plan}");
        assert!(plan.contains("its default branch") && plan.contains("WARNING: this marketplace does not follow the release channel `stable`") && plan.contains("jessevondoom/delphi#stable"), "a marketplace from before the channel: {plan}");
        std::fs::write(home.join(".claude/plugins/known_marketplaces.json"), r#"{"delphi":{"source":{"source":"github","repo":"jessevondoom/delphi","ref":"stable"}}}"#).unwrap();
        let on_channel = update_plan(claude(), &exe, &pre, &Link::Present("yes (x)".into()), &home);
        assert!(on_channel.contains("its branch `stable`") && !on_channel.contains("WARNING"), "{on_channel}");
        std::fs::write(home.join(".claude/plugins/known_marketplaces.json"), r#"{"delphi":{"source":{"source":"github","repo":"jessevondoom/delphi"}}}"#).unwrap();
        assert!(update_confirmation("claude-code", &plan).starts_with("UPDATE claude-code "));

        let out = update(claude(), &consent::for_test(), &exe, &home, &dh, release, &Link::Present(String::new())).unwrap();
        assert!(out.starts_with("updated: ") && out.contains(release), "{out}");
        assert_eq!(std::fs::read_to_string(home.join("argv.log")).unwrap(), "plugin update delphi@delphi\n", "one fixed command, nothing else");
        let env = std::fs::read_to_string(home.join("env.log")).unwrap();
        assert!(env.contains(&format!("PATH={SAFE_PATH}")) && !env.contains("GITHUB_TOKEN"));
        assert!(read_record(&dh, "claude-code").unwrap().is_none(), "an update of a hand-installed plugin makes no record, so it authorises no removal");
        assert!(std::fs::read_to_string(dh.join("operator/connect-audit.jsonl")).unwrap().contains("\"action\":\"update\""));
    }

    /// Spec 074-A1 (a), review of #1281, P1 1: the printed repair names a `--source` the retry could not recover from the record.
    #[test]
    fn a_failed_update_repair_keeps_an_explicit_source_the_record_cannot_supply() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh) = homes(&t);
        let exe = fake_host(&t, claude(), "plugin update");
        std::fs::create_dir_all(home.join(".claude/plugins")).unwrap();
        std::fs::write(home.join(".claude/plugins/known_marketplaces.json"), r#"{"delphi":{"source":{"source":"github","repo":"someone/else","ref":"main"}}}"#).unwrap();
        std::fs::write(home.join(".claude/plugins/installed_plugins.json"), r#"{"version":2,"plugins":{"delphi@delphi":[{"scope":"user","version":"0.0.1"}]}}"#).unwrap();
        std::fs::write(home.join(".claude/settings.json"), r#"{"enabledPlugins":{"delphi@delphi":true}}"#).unwrap();
        let release = env!("CARGO_PKG_VERSION");
        let fork = Source::parse("someone/else#main").unwrap();
        let e = update_from(claude(), &consent::for_test(), &exe, &home, &dh, release, &Link::Present(String::new()), &fork).unwrap_err();
        assert!(e.message().contains("repair: delphi connect claude-code --update --source someone/else#main (safe to repeat)"), "{}", e.message());
        // Without a named source the repair is the plain command.
        std::fs::write(home.join(".claude/plugins/known_marketplaces.json"), r#"{"delphi":{"source":{"source":"github","repo":"jessevondoom/delphi"}}}"#).unwrap();
        let e = update(claude(), &consent::for_test(), &exe, &home, &dh, release, &Link::Present(String::new())).unwrap_err();
        assert!(e.message().contains("repair: delphi connect claude-code --update (safe to repeat)"), "{}", e.message());
    }

    /// Spec 074-A1 (a), review of #1281, P1 2: a marker that would push the record past its read limit is skipped and the file is
    /// left as it was; the update goes on and its failure contract is still printed.
    #[test]
    fn a_marker_that_would_overflow_the_record_is_skipped_and_the_record_stays_readable() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh) = homes(&t);
        let release = env!("CARGO_PKG_VERSION");
        let ok = fake_host(&t, copilot(), "never-matches");
        connect(copilot(), &consent::for_test(), &ok, &home, &dh, release, &Link::Present(String::new())).unwrap();
        let path = dh.join("operator/connections.json");
        let mut doc: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let base = doc.to_string().len();
        doc["pad"] = json!("x".repeat(MAX_RECORD as usize - base - 40));
        std::fs::write(&path, doc.to_string()).unwrap();
        let before = std::fs::read(&path).unwrap();
        assert!(before.len() as u64 <= MAX_RECORD && before.len() as u64 + 40 > MAX_RECORD - 20, "the record is just under the limit");
        let failing = fake_host(&t, copilot(), "plugin update");
        let e = update(copilot(), &consent::for_test(), &failing, &home, &dh, release, &Link::Present(String::new())).unwrap_err();
        assert!(e.message().contains("step 2 of 2") && e.message().contains("repair: delphi connect copilot --update"), "{}", e.message());
        assert_eq!(std::fs::read(&path).unwrap(), before, "the file was not replaced");
        assert!(read_record(&dh, "copilot").unwrap().is_some(), "the record is still readable");
        assert!(removable(copilot(), &home, &dh).is_ok());
    }

    /// Spec 074-A1 (a), review of #1281, P1 3: an update holds the `connections` lock across the host update and the record
    /// decision, so a second one is refused (after a bounded wait) with nothing run, and the first one's marker is not erased.
    #[test]
    fn a_second_update_is_refused_while_one_holds_the_connections_lock() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh) = homes(&t);
        let release = env!("CARGO_PKG_VERSION");
        let ok = fake_host(&t, copilot(), "never-matches");
        connect(copilot(), &consent::for_test(), &ok, &home, &dh, release, &Link::Present(String::new())).unwrap();
        let log = home.join("argv.log");
        let ran = std::fs::read_to_string(&log).unwrap().lines().count();
        {
            let _held = RecordLock::acquire(&dh).unwrap();
            let e = update(copilot(), &consent::for_test(), &ok, &home, &dh, release, &Link::Present(String::new())).unwrap_err();
            assert!(matches!(e, Refusal::NotAllowed(_)) && e.message().contains("another update is running"), "{}", e.message());
            assert_eq!(std::fs::read_to_string(&log).unwrap().lines().count(), ran, "nothing was run");
            // Another writer is bounded too: it refuses rather than blocks.
            assert!(update_record(&dh, |_| Ok(())).unwrap_err().contains("another update is running"));
        }
        // The update's own writes reuse its one hold: a failed update leaves its marker, and the next one clears it.
        let failing = fake_host(&t, copilot(), "plugin update");
        update(copilot(), &consent::for_test(), &failing, &home, &dh, release, &Link::Present(String::new())).unwrap_err();
        assert!(read_record(&dh, "copilot").unwrap().unwrap().get("pending_update").is_some());
        let healed = fake_host(&t, copilot(), "never-matches");
        update(copilot(), &consent::for_test(), &healed, &home, &dh, release, &Link::Present(String::new())).unwrap();
        assert!(read_record(&dh, "copilot").unwrap().unwrap().get("pending_update").is_none());
    }

    /// Review of #1281 round 2, P1 2: an explicit source equal to the default is still named when the record would send a flagless
    /// retry to a fork.
    #[test]
    fn the_repair_names_the_default_source_when_the_record_names_a_fork() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh) = homes(&t);
        let release = env!("CARGO_PKG_VERSION");
        let ok = fake_host(&t, copilot(), "never-matches");
        connect(copilot(), &consent::for_test(), &ok, &home, &dh, release, &Link::Present(String::new())).unwrap();
        update_record(&dh, |d| {
            d["copilot"]["marketplace"] = json!({"name": "delphi", "source": "someone/else", "ref": "main"});
            Ok(())
        })
        .unwrap();
        let failing = fake_host(&t, copilot(), "plugin update");
        let e = update_from(copilot(), &consent::for_test(), &failing, &home, &dh, release, &Link::Present(String::new()), &Source::default()).unwrap_err();
        assert!(e.message().contains(&format!("--update --source {}", Source::default().arg())), "{}", e.message());
    }

    /// Review of #1281 round 2, P1 1: add and remove take the `connections` lock before the host is touched, so a busy lock refuses
    /// with nothing changed, and neither double-locks (both succeed when the lock is free).
    #[test]
    fn add_and_remove_refuse_on_a_busy_lock_before_the_host_changes() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh) = homes(&t);
        let release = env!("CARGO_PKG_VERSION");
        let exe = fake_host(&t, copilot(), "never-matches");
        {
            let _held = RecordLock::acquire(&dh).unwrap();
            let e = connect(copilot(), &consent::for_test(), &exe, &home, &dh, release, &Link::Present(String::new())).unwrap_err();
            assert!(matches!(e, Refusal::NotAllowed(_)) && e.message().contains("another update is running"), "{}", e.message());
            assert!(!home.join("argv.log").exists(), "the host was not run");
        }
        connect(copilot(), &consent::for_test(), &exe, &home, &dh, release, &Link::Present(String::new())).unwrap();
        let ran = std::fs::read_to_string(home.join("argv.log")).unwrap().lines().count();
        {
            let _held = RecordLock::acquire(&dh).unwrap();
            let e = remove(copilot(), &consent::for_test(), &exe, &home, &dh).unwrap_err();
            assert!(matches!(e, Refusal::NotAllowed(_)) && e.message().contains("another update is running"), "{}", e.message());
            assert_eq!(std::fs::read_to_string(home.join("argv.log")).unwrap().lines().count(), ran, "the host was not run");
            assert!(read_record(&dh, "copilot").unwrap().is_some(), "the record is intact");
        }
        remove(copilot(), &consent::for_test(), &exe, &home, &dh).unwrap();
        assert!(read_record(&dh, "copilot").unwrap().is_none());
    }

    /// Review of #1281 round 3: the authoritative `updatable_from` check runs under the lock. The host's marketplace changes while
    /// another run holds the lock; the waiting update is then refused with nothing run and no marker written.
    #[test]
    fn the_update_check_is_made_again_under_the_lock() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh) = homes(&t);
        let release = env!("CARGO_PKG_VERSION");
        let ok = fake_host(&t, copilot(), "never-matches");
        connect(copilot(), &consent::for_test(), &ok, &home, &dh, release, &Link::Present(String::new())).unwrap();
        let ran = std::fs::read_to_string(home.join("argv.log")).unwrap().lines().count();
        let held = RecordLock::acquire(&dh).unwrap();
        let out = std::thread::scope(|s| {
            let waiter = s.spawn(|| update(copilot(), &consent::for_test(), &ok, &home, &dh, release, &Link::Present(String::new())));
            std::thread::sleep(std::time::Duration::from_millis(100));
            // The early check has passed by now; the marketplace becomes someone else's before the lock is free.
            std::fs::write(home.join(".copilot/settings.json"), r#"{"extraKnownMarketplaces":{"delphi":{"source":{"source":"github","repo":"someone/else"}}},"enabledPlugins":{"delphi@delphi":true}}"#).unwrap();
            drop(held);
            waiter.join().unwrap()
        });
        let e = out.unwrap_err();
        assert!(matches!(e, Refusal::NotAllowed(_)) && e.message().contains("someone/else"), "{}", e.message());
        assert_eq!(std::fs::read_to_string(home.join("argv.log")).unwrap().lines().count(), ran, "the host was not run");
        assert!(read_record(&dh, "copilot").unwrap().unwrap().get("pending_update").is_none(), "no marker was written");
    }

    /// specs/074 §12.2 (U3b): `delphi connect codex --update` runs exactly `codex plugin marketplace upgrade delphi` with the
    /// allowlisted environment, its plan names the proof and that other marketplaces are left alone, and it is refused before anything
    /// runs for a plugin that is absent, disabled or from another repository.
    #[test]
    fn spec_074_u3b_codex_update_runs_the_one_proven_command_and_refuses_what_is_not_ours() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh) = homes(&t);
        let tm = &connect_cmd::CODEX_UPDATE_TEMPLATE;
        assert!(connect_cmd::template("codex").is_none(), "plain `delphi connect codex` keeps writing Delphi's own files");
        assert_eq!(connect_cmd::update_template("codex").map(|u| u.id), Some("codex-v1"));
        let exe = fake_host(&t, tm, "never-matches");
        let release = env!("CARGO_PKG_VERSION");
        // Nothing installed: refused, with the cure for an install made by connect.
        let e = update(tm, &consent::for_test(), &exe, &home, &dh, release, &Link::Unavailable).unwrap_err();
        assert!(matches!(e, Refusal::NotAllowed(_)) && e.message().contains("`delphi connect codex` again"), "{}", e.message());
        // A marketplace from another repository: refused.
        let codex = home.join(".codex");
        std::fs::create_dir_all(codex.join("plugins/cache/delphi/delphi/0.0.1")).unwrap();
        std::fs::write(codex.join("config.toml"), "[marketplaces.delphi]\nsource_type = \"git\"\nsource = \"https://github.com/someone/else.git\"\nref = \"stable\"\n\n[plugins.\"delphi@delphi\"]\nenabled = true\n").unwrap();
        let e = update(tm, &consent::for_test(), &exe, &home, &dh, release, &Link::Unavailable).unwrap_err();
        assert!(e.message().contains("is someone/else, not jessevondoom/delphi"), "{}", e.message());
        // Disabled: not something to update.
        std::fs::write(codex.join("config.toml"), "[marketplaces.delphi]\nsource_type = \"git\"\nsource = \"https://github.com/jessevondoom/delphi.git\"\nref = \"stable\"\n\n[plugins.\"delphi@delphi\"]\nenabled = false\n").unwrap();
        assert!(update(tm, &consent::for_test(), &exe, &home, &dh, release, &Link::Unavailable).is_err());
        assert!(!home.join("argv.log").exists(), "the host CLI was never run");
        // Ours, enabled, stale: the plan, then the one command.
        std::fs::write(codex.join("config.toml"), "[marketplaces.delphi]\nsource_type = \"git\"\nsource = \"https://github.com/jessevondoom/delphi.git\"\nref = \"stable\"\n\n[plugins.\"delphi@delphi\"]\nenabled = true\n").unwrap();
        let pre = mcp_check::check_host("codex", &home, release).unwrap();
        assert_eq!(pre.state, State::Stale);
        let plan = update_plan(tm, &exe, &pre, &Link::Present("yes (x)".into()), &home);
        assert!(plan.contains("plugin marketplace upgrade delphi") && plan.contains("proven on Codex CLI 0.166.0") && plan.contains("its branch `stable`") && !plan.contains("WARNING"), "{plan}");
        assert!(plan.contains("Codex's other marketplaces are not upgraded"), "{plan}");
        assert!(update_confirmation("codex", &plan).starts_with("UPDATE codex "));
        let out = update(tm, &consent::for_test(), &exe, &home, &dh, release, &Link::Present(String::new())).unwrap();
        assert!(out.starts_with("updated: ") && out.contains(release), "{out}");
        assert_eq!(std::fs::read_to_string(home.join("argv.log")).unwrap(), "plugin marketplace upgrade delphi\n", "one fixed command, nothing else");
        let env = std::fs::read_to_string(home.join("env.log")).unwrap();
        assert!(env.contains(&format!("PATH={SAFE_PATH}")) && !env.contains("CODEX_HOME"), "no CODEX_HOME unless the operator's shell set one: {env}");
        assert!(read_record(&dh, "codex").unwrap().is_none(), "an update makes no record");
        assert!(std::fs::read_to_string(dh.join("operator/connect-audit.jsonl")).unwrap().contains("\"template\":\"codex-v1\""));
    }

    /// specs/074 §12.2 (U3b): `CODEX_HOME` reaches the command only for Codex and only as an absolute path, so check and command
    /// look at one folder.
    #[test]
    fn spec_074_u3b_codex_home_is_passed_only_to_codex_and_only_when_absolute() {
        assert_eq!(host_extra_env("codex", Some("/c")), vec![("CODEX_HOME".to_string(), "/c".to_string())]);
        assert!(host_extra_env("codex", Some("rel")).is_empty() && host_extra_env("codex", Some("")).is_empty() && host_extra_env("codex", None).is_empty());
        assert!(host_extra_env("claude-code", Some("/c")).is_empty() && host_extra_env("copilot", Some("/c")).is_empty());
    }

    #[test]
    fn an_update_is_refused_for_an_absent_plugin_or_a_foreign_marketplace_before_anything_runs() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh) = homes(&t);
        let exe = fake_host(&t, claude(), "never-matches");
        let release = env!("CARGO_PKG_VERSION");
        let e = update(claude(), &consent::for_test(), &exe, &home, &dh, release, &Link::Unavailable).unwrap_err();
        assert!(matches!(e, Refusal::NotAllowed(_)) && e.message().contains("not installed") && e.message().contains("`delphi connect claude-code` adds it"), "{}", e.message());
        std::fs::create_dir_all(home.join(".claude/plugins")).unwrap();
        std::fs::write(home.join(".claude/plugins/installed_plugins.json"), r#"{"version":2,"plugins":{"delphi@delphi":[{"scope":"user","version":"0.0.1"}]}}"#).unwrap();
        std::fs::write(home.join(".claude/plugins/known_marketplaces.json"), r#"{"delphi":{"source":{"source":"github","repo":"someone/else"}}}"#).unwrap();
        let e = update(claude(), &consent::for_test(), &exe, &home, &dh, release, &Link::Unavailable).unwrap_err();
        assert!(matches!(e, Refusal::NotAllowed(_)) && e.message().contains("is someone/else, not") && e.message().contains("--update --source someone/else"), "{}", e.message());
        // Spec 074 §11: the same marketplace is updatable once the operator names it.
        assert!(updatable_from(claude(), &home, &Source::parse("someone/else").unwrap()).is_ok());
        let pre = mcp_check::check_host("claude-code", &home, release).unwrap();
        let plan = update_plan_from(claude(), &exe, &pre, &Link::Unavailable, &home, &Source::parse("someone/else").unwrap());
        assert!(plan.contains("WARNING: someone/else is not the repository this build"), "{plan}");
        std::fs::write(home.join(".claude/plugins/known_marketplaces.json"), r#"{"delphi":{"source":{"source":"directory","path":"/somewhere"}}}"#).unwrap();
        assert!(updatable(claude(), &home).is_err(), "a marketplace that is not a GitHub source is not ours either");
        assert!(!home.join("argv.log").exists(), "the host CLI was never run");
    }

    #[test]
    fn an_update_rewrites_the_record_so_removal_still_recognises_the_copy_and_a_failed_step_is_reported() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh) = homes(&t);
        let exe = fake_host(&t, copilot(), "never-matches");
        let release = env!("CARGO_PKG_VERSION");
        connect(copilot(), &consent::for_test(), &exe, &home, &dh, release, &Link::Present(String::new())).unwrap();
        let before = read_record(&dh, "copilot").unwrap().unwrap()["content_sha256"].clone();
        let out = update(copilot(), &consent::for_test(), &exe, &home, &dh, release, &Link::Present(String::new())).unwrap();
        assert!(out.starts_with("updated: "), "{out}");
        assert!(std::fs::read_to_string(home.join("argv.log")).unwrap().ends_with("plugin marketplace update delphi\nplugin update delphi@delphi\n"));
        let rec = read_record(&dh, "copilot").unwrap().unwrap();
        assert_ne!(rec["content_sha256"], before, "the record follows the updated copy");
        assert!(rec["updated_at"].is_i64() && rec["marketplace"]["source"] == "jessevondoom/delphi");
        assert!(removable(copilot(), &home, &dh).is_ok(), "removal still recognises what is installed");

        // The removal binding holds through an update: a copy reinstalled by hand is not the one connect recorded, so the
        // record is left alone and `--remove` keeps refusing (Panel t_0001, P0).
        std::fs::write(home.join(".copilot/installed-plugins/delphi/delphi/.mcp.json"), r#"{"reinstalled":"by hand"}"#).unwrap();
        assert!(removable(copilot(), &home, &dh).is_err());
        let rec_then = read_record(&dh, "copilot").unwrap();
        let out = update(copilot(), &consent::for_test(), &exe, &home, &dh, release, &Link::Present(String::new())).unwrap();
        assert!(out.contains("Connect's record was left as it was"), "{out}");
        assert_eq!(read_record(&dh, "copilot").unwrap(), rec_then.clone(), "the record was not rewritten");
        // Removal now depends only on whether what the host installed is byte-identical to what connect recorded earlier; the
        // record was never bent to fit the hand-installed copy.
        assert_eq!(read_record(&dh, "copilot").unwrap().unwrap()["content_sha256"], rec_then.unwrap()["content_sha256"]);

        // A host that fails: nothing is rewritten, and the manual cure is named.
        let t2 = tempfile::tempdir().unwrap();
        let (home2, dh2) = homes(&t2);
        let ok = fake_host(&t2, copilot(), "never-matches");
        connect(copilot(), &consent::for_test(), &ok, &home2, &dh2, release, &Link::Present(String::new())).unwrap();
        let rec_before = read_record(&dh2, "copilot").unwrap();
        let failing = fake_host(&t2, copilot(), "plugin update");
        let e = update(copilot(), &consent::for_test(), &failing, &home2, &dh2, release, &Link::Present(String::new())).unwrap_err();
        assert!(matches!(e, Refusal::Failed(_)) && e.message().contains("copilot plugin update delphi@delphi"), "{}", e.message());
        // Spec 074-A1 (a): the A7.4 contract, and a progress-only marker that the record otherwise ignores.
        let msg = e.message();
        assert!(msg.contains("step 2 of 2 (copilot plugin update delphi@delphi) failed:"), "{msg}");
        assert!(msg.contains("\nstate: 1 of 2 steps done;") && msg.contains("\nrepair: delphi connect copilot --update (safe to repeat)"), "{msg}");
        assert!(!msg.contains("Nothing is rolled back"), "{msg}");
        let mut rec_after = read_record(&dh2, "copilot").unwrap().unwrap();
        let marker = rec_after.as_object_mut().unwrap().remove("pending_update").expect("the marker stays after a failure");
        assert_eq!((marker["steps"].as_u64(), marker["done"].as_u64()), (Some(2), Some(1)));
        assert_eq!(Some(rec_after), rec_before, "nothing but the marker changed");
        assert!(removable(copilot(), &home2, &dh2).is_ok(), "the marker confers and removes no authority");
        // The rerun is the resume: it completes and clears the marker.
        let healed = fake_host(&t2, copilot(), "never-matches");
        let out = update(copilot(), &consent::for_test(), &healed, &home2, &dh2, release, &Link::Present(String::new())).unwrap();
        assert!(out.starts_with("updated: "), "{out}");
        assert!(read_record(&dh2, "copilot").unwrap().unwrap().get("pending_update").is_none());
        let audit = std::fs::read_to_string(dh2.join("operator/connect-audit.jsonl")).unwrap();
        assert!(audit.lines().any(|l| l.contains("\"action\":\"update\"") && l.contains("\"result\":\"failed\"")), "{audit}");
    }

    /// Spec 074 §10.4 item 3: a marketplace added before the channel follows the default branch; status says so and how to switch,
    /// and a record from that time (no ref) still authorises its removal.
    #[test]
    fn a_marketplace_from_before_the_channel_is_named_and_its_old_record_still_removes_it() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh) = homes(&t);
        assert_eq!(channel_line(claude(), &home), None, "no marketplace, no line");
        std::fs::create_dir_all(home.join(".claude/plugins")).unwrap();
        std::fs::write(home.join(".claude/plugins/known_marketplaces.json"), r#"{"delphi":{"source":{"source":"github","repo":"jessevondoom/delphi"}}}"#).unwrap();
        let line = channel_line(claude(), &home).unwrap();
        assert!(line.starts_with("the default branch") && line.contains("delphi connect claude-code --remove") && line.contains("jessevondoom/delphi#stable"), "{line}");
        assert_eq!(marketplace_ref("claude-code", &home), None);
        std::fs::write(home.join(".claude/plugins/known_marketplaces.json"), r#"{"delphi":{"source":{"source":"github","repo":"jessevondoom/delphi","ref":"main"}}}"#).unwrap();
        assert!(channel_line(claude(), &home).unwrap().starts_with("`main`, not the release channel"));
        std::fs::write(home.join(".claude/plugins/known_marketplaces.json"), r#"{"delphi":{"source":{"source":"github","repo":"someone/else","ref":"stable"}}}"#).unwrap();
        assert!(channel_line(claude(), &home).unwrap().contains("is not jessevondoom/delphi"));

        // A record written before this amendment: a source and no ref.
        std::fs::write(home.join(".claude/plugins/known_marketplaces.json"), r#"{"delphi":{"source":{"source":"github","repo":"jessevondoom/delphi"}}}"#).unwrap();
        std::fs::write(home.join(".claude/plugins/installed_plugins.json"), r#"{"version":2,"plugins":{"delphi@delphi":[{"scope":"user","version":"0.5.4"}]}}"#).unwrap();
        update_record(&dh, |d| {
            d.insert("claude-code".into(), json!({"template": "claude-v1", "plugin": "delphi@delphi", "plugin_release": "0.5.4", "marketplace": {"name": "delphi", "source": "jessevondoom/delphi"}}));
            Ok(())
        })
        .unwrap();
        assert!(removable(claude(), &home, &dh).is_ok(), "no ref recorded and none on the marketplace: they match");
        assert_eq!(marketplace_ref("vim", &home), None);
    }

    /// Spec 074 §11: a connect from a source the operator named runs that one source, records it, and the record then
    /// stands for it in an update and a removal without the flag.
    #[test]
    fn a_named_source_is_what_runs_is_recorded_and_is_what_update_and_remove_then_expect() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh) = homes(&t);
        let release = env!("CARGO_PKG_VERSION");
        // A fake host that records whatever source it was given, as the real ones do.
        let dir = t.path().join("bin");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        let script = r##"#!/bin/sh
echo "$@" >> "$HOME/argv.log"
mkdir -p "$HOME/.claude/plugins"
case "$*" in
  "plugin marketplace add "*)
    repo="${4%%#*}"
    printf '{"delphi":{"source":{"source":"github","repo":"%s"}}}\n' "$repo" > "$HOME/.claude/plugins/known_marketplaces.json";;
  "plugin install delphi@delphi"|"plugin update delphi@delphi")
    echo '{"version":2,"plugins":{"delphi@delphi":[{"scope":"user","version":"@REL@"}]}}' > "$HOME/.claude/plugins/installed_plugins.json"
    echo '{"enabledPlugins":{"delphi@delphi":true}}' > "$HOME/.claude/settings.json";;
  "plugin uninstall delphi@delphi")
    echo '{"version":2,"plugins":{}}' > "$HOME/.claude/plugins/installed_plugins.json";;
  "plugin marketplace remove delphi")
    echo '{}' > "$HOME/.claude/plugins/known_marketplaces.json";;
esac
exit 0
"##
        .replace("@REL@", release);
        std::fs::write(dir.join("claude"), &script).unwrap();
        std::fs::set_permissions(dir.join("claude"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let exe = connect_cmd::find_host_above(&[dir], "claude", Some(&root(&t))).unwrap();

        let fork = Source::parse("fastly/delphi#stable").unwrap();
        let out = connect_from(claude(), &consent::for_test(), &exe, &home, &dh, release, &Link::Present(String::new()), &fork).unwrap();
        assert!(out.contains("installed from fastly/delphi"), "{out}");
        assert_eq!(std::fs::read_to_string(home.join("argv.log")).unwrap(), "plugin marketplace add fastly/delphi#stable\nplugin install delphi@delphi\n");
        assert_eq!(read_record(&dh, "claude-code").unwrap().unwrap()["marketplace"]["source"], "fastly/delphi");
        assert_eq!(recorded_source(&dh, "claude-code").map(|s| s.repo).as_deref(), Some("fastly/delphi"), "the record stands for the source from now on");
        assert!(source_line(claude(), &home, &recorded_source(&dh, "claude-code").unwrap()).starts_with("fastly/delphi (not this build's own repository"));

        // Without the record's source, this build's own repository is expected, and the fork is refused by name.
        assert!(updatable(claude(), &home).unwrap_err().contains("--update --source fastly/delphi"));
        let rec = recorded_source(&dh, "claude-code").unwrap();
        assert!(update_from(claude(), &consent::for_test(), &exe, &home, &dh, release, &Link::Present(String::new()), &rec).is_ok());
        assert!(removable(claude(), &home, &dh).is_ok(), "removal goes by the record, whatever repository it names");
        assert!(remove(claude(), &consent::for_test(), &exe, &home, &dh).unwrap().starts_with("removed"));
        assert_eq!(recorded_source(&dh, "claude-code"), None);

        // A host that records another repository than the one consented to gets no record.
        let t2 = tempfile::tempdir().unwrap();
        let (home2, dh2) = homes(&t2);
        let dir2 = t2.path().join("bin");
        std::fs::create_dir_all(&dir2).unwrap();
        std::fs::set_permissions(&dir2, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(dir2.join("claude"), script.replace(r#"repo="${4%%#*}""#, r#"repo="other/place""#)).unwrap();
        std::fs::set_permissions(dir2.join("claude"), std::fs::Permissions::from_mode(0o755)).unwrap();
        let exe2 = connect_cmd::find_host_above(&[dir2], "claude", Some(&root(&t2))).unwrap();
        let e = connect_from(claude(), &consent::for_test(), &exe2, &home2, &dh2, release, &Link::Present(String::new()), &fork).unwrap_err();
        assert!(matches!(e, Refusal::Partial(_)) && e.message().contains("names another repository than the plan did"), "{}", e.message());
        assert!(read_record(&dh2, "claude-code").unwrap().is_none());
    }

    #[test]
    fn the_environment_is_an_allowlist() {
        let vars = ["GITHUB_TOKEN", "DYLD_INSERT_LIBRARIES", "HTTPS_PROXY", "LANG", "LC_ALL", "TERM", "PATH"].map(|k| (k.to_string(), "x".to_string()));
        let e = host_env_from(Path::new("/h"), Path::new("/t"), vars.into_iter());
        assert_eq!(e.iter().filter(|(k, _)| k == "PATH").count(), 1, "the operator's PATH is replaced, not passed on");
        let keys: Vec<&str> = e.iter().map(|(k, _)| k.as_str()).collect();
        assert!(keys.contains(&"PATH") && keys.contains(&"HOME") && keys.contains(&"TMPDIR"));
        assert!(keys.iter().all(|k| matches!(*k, "PATH" | "HOME" | "TMPDIR" | "LANG" | "TERM") || k.starts_with("LC_")));
    }

    #[test]
    fn connect_is_refused_without_a_terminal_or_inside_an_agent_seat() {
        assert!(may_run_here().is_err(), "tests run with neither `delphi connect` as argv nor a terminal");
    }

    /// Copilot's row with `delivery_input: release-payload`, as a later spec may set it; every row in the table says `none` today.
    static COPILOT_RELEASE_PAYLOAD: Template = Template { delivery_input: DeliveryInput::ReleasePayload, ..connect_cmd::TEMPLATES[1] };

    /// The checked-in plugin tree the release ships (the build-time table is hashed from it).
    fn shipped(rel: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ecosystem/claude-code/delphi").join(rel)
    }

    /// A connected Copilot whose plugin folder has a verified delivery manifest of an older payload, and a fake host whose update
    /// writes this release's exact `.mcp.json` (copied from the shipped tree).
    fn release_payload_setup(t: &tempfile::TempDir) -> (PathBuf, PathBuf, HostExe, PathBuf) {
        release_payload_setup_with(t, "")
    }

    /// [`release_payload_setup`], with `then` appended to the fake host's update.
    fn release_payload_setup_with(t: &tempfile::TempDir, then: &str) -> (PathBuf, PathBuf, HostExe, PathBuf) {
        release_payload_setup_full(t, then, ":")
    }

    /// [`release_payload_setup_with`], with the marketplace refresh's action given too.
    fn release_payload_setup_full(t: &tempfile::TempDir, then: &str, refresh: &str) -> (PathBuf, PathBuf, HostExe, PathBuf) {
        let (home, dh) = homes(t);
        let exe = fake_host(t, copilot(), "never-matches");
        let release = env!("CARGO_PKG_VERSION");
        connect(copilot(), &consent::for_test(), &exe, &home, &dh, release, &Link::Present(String::new())).unwrap();
        let root = home.join(connect_cmd::plugin_root("copilot").unwrap());
        let old: Vec<(String, Vec<u8>)> = vec![(".mcp.json".into(), b"old mcp".to_vec()), (".claude-plugin/plugin.json".into(), std::fs::read(root.join(".claude-plugin/plugin.json")).unwrap())];
        let items: Vec<delivery_manifest::Item<'_>> = old.iter().map(|(p, b)| delivery_manifest::Item { path: p, bytes: b, mode: 0o644 }).collect();
        delivery_manifest::deliver(&dh.join("operator"), "copilot", &root, delivery_manifest::Source { path: SOURCE.into(), git_ref: CHANNEL.into(), tree_sha256: "old".into() }, &items).unwrap();
        let mcp = shipped(".mcp.json");
        let rel = env!("CARGO_PKG_VERSION");
        let action = format!(
            r#"d="$HOME/.copilot/installed-plugins/delphi/delphi"; mkdir -p "$d/.claude-plugin"; echo '{{"version":"{rel}"}}' > "$d/.claude-plugin/plugin.json"; cp '{}' "$d/.mcp.json"{then}"#,
            mcp.display()
        );
        let host = fake_host_full(t, copilot(), "never-matches", Some(&action), refresh);
        (home, dh, host, root)
    }

    /// Spec 074-A1 (b): a host replaces an operator's edit with the exact release bytes; the edit is reported with its saved copy,
    /// and the release's file enters the new verified manifest.
    #[test]
    fn a_release_payload_host_that_replaces_an_edit_with_the_release_bytes_reports_the_edit_with_its_copy() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh, host, root) = release_payload_setup(&t);
        std::fs::write(root.join(".mcp.json"), b"my own edit").unwrap();
        let release = env!("CARGO_PKG_VERSION");
        let out = match update(&COPILOT_RELEASE_PAYLOAD, &consent::for_test(), &host, &home, &dh, release, &Link::Present(String::new())) {
            Ok(o) => o,
            Err(Refusal::Partial(o)) => o,
            Err(e) => panic!("{}", e.message()),
        };
        assert_eq!(std::fs::read(root.join(".mcp.json")).unwrap(), std::fs::read(shipped(".mcp.json")).unwrap(), "the host wrote the release's bytes");
        let line = out.lines().find(|l| l.starts_with("changed before this update: .mcp.json")).unwrap_or_else(|| panic!("{out}"));
        assert!(line.contains("the host replaced it with this release's file"), "{line}");
        let copy = PathBuf::from(line.rsplit("saved at ").next().unwrap());
        assert_eq!(std::fs::read(&copy).unwrap(), b"my own edit", "the saved copy holds the edit");
        assert!(copy.starts_with(dh.join("operator/delivery")), "{}", copy.display());
        let m = delivery_manifest::authority(&dh.join("operator"), "copilot", &root).expect("a new verified manifest");
        let want = connect_cmd::release_payload("copilot").unwrap().iter().find(|(p, _)| *p == ".mcp.json").unwrap().1;
        assert!(m.files.iter().any(|p| p.path == ".mcp.json" && p.sha256 == want), "{m:?}");
        assert_eq!(m.source.tree_sha256, host_payload::table_sha256(connect_cmd::release_payload("copilot").unwrap()));
        assert!(read_record(&dh, "copilot").unwrap().unwrap().get("pending_update").is_none());
    }

    /// Spec 074-A1 (b): a plugin tree above the cap stops the update before the host command runs, with the named repair.
    #[test]
    fn a_release_payload_tree_above_the_cap_stops_before_the_host_command() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh, host, root) = release_payload_setup(&t);
        for i in 0..PAYLOAD_LIMITS.entries {
            std::fs::write(root.join(format!("extra-{i}")), b"x").unwrap();
        }
        let before = std::fs::read_to_string(home.join("argv.log")).unwrap();
        let release = env!("CARGO_PKG_VERSION");
        let e = update(&COPILOT_RELEASE_PAYLOAD, &consent::for_test(), &host, &home, &dh, release, &Link::Present(String::new())).unwrap_err();
        assert!(matches!(e, Refusal::NotAllowed(_)), "{e:?}");
        assert!(e.message().contains("nothing was run") && e.message().contains("delphi connect copilot --update"), "{}", e.message());
        assert_eq!(std::fs::read_to_string(home.join("argv.log")).unwrap(), before, "the host command never ran");
        assert!(read_record(&dh, "copilot").unwrap().unwrap().get("pending_update").is_none(), "no marker was written");
    }

    /// Every row says `delivery_input: none` today, and for such a row an update neither snapshots, copies nor publishes:
    /// the old manifest stays the only removal authority, exactly as on main.
    #[test]
    fn a_none_host_update_leaves_the_delivery_record_untouched() {
        for tm in connect_cmd::TEMPLATES.iter().chain([&connect_cmd::CODEX_UPDATE_TEMPLATE]) {
            assert_eq!(tm.delivery_input, DeliveryInput::None, "{}", tm.host);
        }
        let t = tempfile::tempdir().unwrap();
        let (home, dh, host, root) = release_payload_setup(&t);
        std::fs::write(root.join(".mcp.json"), b"my own edit").unwrap();
        let manifest = delivery_manifest::manifest_path(&dh.join("operator"), "copilot", &std::fs::canonicalize(&root).unwrap());
        let before = std::fs::read(&manifest).unwrap();
        let release = env!("CARGO_PKG_VERSION");
        let out = match update(copilot(), &consent::for_test(), &host, &home, &dh, release, &Link::Present(String::new())) {
            Ok(o) | Err(Refusal::Partial(o)) => o,
            Err(e) => panic!("{}", e.message()),
        };
        assert!(!out.contains("changed before this update"), "{out}");
        assert_eq!(std::fs::read(&manifest).unwrap(), before, "the manifest is untouched");
        assert!(!manifest.parent().unwrap().join("conflicts").exists(), "nothing was copied");
    }

    /// The build-time table is the checked-in tree's listed files, byte for byte (the list is checked against `git ls-files` in
    /// `connect_cmd`); a host with no shipped tree has no expected payload.
    #[test]
    fn the_release_payload_table_is_the_shipped_tree() {
        let table = connect_cmd::release_payload("claude-code").unwrap();
        assert!(table.iter().any(|(p, _)| *p == ".claude-plugin/plugin.json") && table.iter().any(|(p, _)| *p == "skills/delphi/SKILL.md"));
        for (p, sha) in table {
            assert_eq!(delivery_manifest::sha256(&std::fs::read(shipped(p)).unwrap()), *sha, "{p}");
        }
        assert!(table.iter().all(|(p, _)| !p.ends_with(".DS_Store")));
        assert_eq!(connect_cmd::release_payload("copilot"), Some(table));
        assert!(connect_cmd::release_payload("gemini").is_none() && connect_cmd::release_payload("agy").is_none());
    }

    /// Review of #1290, P2 3: a row that opts in without a fixed plugin folder (or a shipped payload) is an incomplete
    /// configuration, not an opt-out: it refuses before the host command, with the manual commands.
    #[test]
    fn an_incomplete_release_payload_row_refuses_before_the_host_command() {
        static CLAUDE_RELEASE_PAYLOAD: Template = Template { delivery_input: DeliveryInput::ReleasePayload, ..connect_cmd::TEMPLATES[0] };
        let t = tempfile::tempdir().unwrap();
        let (home, dh) = homes(&t);
        let exe = fake_host(&t, claude(), "never-matches");
        let release = env!("CARGO_PKG_VERSION");
        connect(claude(), &consent::for_test(), &exe, &home, &dh, release, &Link::Present(String::new())).unwrap();
        let before = std::fs::read_to_string(home.join("argv.log")).unwrap();
        let e = update(&CLAUDE_RELEASE_PAYLOAD, &consent::for_test(), &exe, &home, &dh, release, &Link::Present(String::new())).unwrap_err();
        assert!(matches!(e, Refusal::NotAllowed(_)) && e.message().contains("no fixed plugin folder") && e.message().contains("nothing was run"), "{}", e.message());
        assert_eq!(std::fs::read_to_string(home.join("argv.log")).unwrap(), before, "the host command never ran");
        assert!(read_record(&dh, "claude-code").unwrap().unwrap().get("pending_update").is_none());
    }

    /// Review of #1290, P2 4: when the delivery is not settled (here the host turned the plugin folder into a link, so no manifest
    /// is published), the progress marker stays, the result is partial, and it names the repair and the saved copy.
    #[test]
    fn an_unsettled_delivery_keeps_the_marker_and_names_the_repair_and_the_copy() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh, host, root) = release_payload_setup_with(&t, r#"; mv "$d" "$d.moved"; ln -s "$d.moved" "$d""#);
        std::fs::write(root.join(".mcp.json"), b"my own edit").unwrap();
        let manifest = delivery_manifest::manifest_path(&dh.join("operator"), "copilot", &std::fs::canonicalize(&root).unwrap());
        let before = std::fs::read(&manifest).unwrap();
        let release = env!("CARGO_PKG_VERSION");
        let e = update(&COPILOT_RELEASE_PAYLOAD, &consent::for_test(), &host, &home, &dh, release, &Link::Present(String::new())).unwrap_err();
        let Refusal::Partial(out) = &e else { panic!("{e:?}") };
        assert!(out.contains("repair: delphi connect copilot --update"), "{out}");
        let line = out.lines().find(|l| l.starts_with("changed before this update: .mcp.json")).unwrap_or_else(|| panic!("{out}"));
        let copy = PathBuf::from(line.rsplit("saved at ").next().unwrap());
        assert_eq!(std::fs::read(&copy).unwrap(), b"my own edit");
        assert!(read_record(&dh, "copilot").unwrap().unwrap().get("pending_update").is_some(), "the marker stays until the delivery settles");
        assert_eq!(std::fs::read(&manifest).unwrap(), before, "the old manifest stays");
    }

    /// Review round 2, P2 4: an edit made while the host refreshes its marketplace (the step before the one that writes the plugin)
    /// is copied by the refresh right before that step, and reported with its copy, though the host then writes the release's bytes.
    #[test]
    fn an_edit_during_the_marketplace_refresh_is_saved_before_the_next_step() {
        let t = tempfile::tempdir().unwrap();
        let (home, dh, host, root) = release_payload_setup_full(&t, "", r#"printf 'mid edit' > "$HOME/.copilot/installed-plugins/delphi/delphi/.mcp.json""#);
        std::fs::write(root.join(".mcp.json"), b"old mcp").unwrap(); // the verified old bytes: no edit at the first snapshot
        let release = env!("CARGO_PKG_VERSION");
        let out = match update(&COPILOT_RELEASE_PAYLOAD, &consent::for_test(), &host, &home, &dh, release, &Link::Present(String::new())) {
            Ok(o) | Err(Refusal::Partial(o)) => o,
            Err(e) => panic!("{}", e.message()),
        };
        let lines: Vec<&str> = out.lines().filter(|l| l.starts_with("changed before this update: .mcp.json")).collect();
        assert_eq!(lines.len(), 1, "{out}");
        assert!(lines[0].contains("the host replaced it with this release's file"), "{out}");
        let copy = PathBuf::from(lines[0].rsplit("saved at ").next().unwrap());
        assert_eq!(std::fs::read(&copy).unwrap(), b"mid edit");
    }

    /// Every delivery manifest under the operator folder, by path, with its bytes.
    fn manifests(dh: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        fn walk(d: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let p = e.path();
                if e.file_type().unwrap().is_dir() {
                    walk(&p, out);
                } else if p.file_name().is_some_and(|n| n == "delivery-manifest.json") {
                    out.push((p.clone(), std::fs::read(&p).unwrap()));
                }
            }
        }
        let mut out = Vec::new();
        walk(&dh.join("operator"), &mut out);
        out.sort();
        out
    }

    /// Review of #1290 round 4: the last check of the plugin folder runs in the step runner, after the journal write and the host
    /// CLI's digest, immediately before the host is started. A folder replaced during the journal write or the hashing stops the
    /// step there: the host is not started and nothing is published.
    #[test]
    fn a_folder_replaced_during_the_journal_write_or_the_hashing_starts_no_host() {
        for point in ["after_journal", "after_hash"] {
            let t = tempfile::tempdir().unwrap();
            let (home, dh, host, root) = release_payload_setup_full(&t, "", "");
            let release = env!("CARGO_PKG_VERSION");
            let before = std::fs::read_to_string(home.join("argv.log")).unwrap();
            assert!(delivery_manifest::authority(&dh.join("operator"), "copilot", &root).is_some(), "a verified baseline");
            let old_manifests = manifests(&dh);
            assert!(!old_manifests.is_empty());
            let r2 = root.clone();
            AT.with(|a| {
                *a.borrow_mut() = Some((
                    point,
                    Box::new(move || {
                        let aside = r2.with_file_name("delphi.aside");
                        if !aside.exists() {
                            std::fs::rename(&r2, &aside).unwrap();
                            std::fs::create_dir_all(r2.join(".claude-plugin")).unwrap();
                            std::fs::write(r2.join(".mcp.json"), b"old mcp").unwrap();
                        }
                    }),
                ))
            });
            let r = update(&COPILOT_RELEASE_PAYLOAD, &consent::for_test(), &host, &home, &dh, release, &Link::Present(String::new()));
            AT.with(|a| *a.borrow_mut() = None);
            let out = match &r {
                Ok(o) => panic!("{point}: the update went on: {o}"),
                Err(e) => e.message().to_string(),
            };
            assert!(out.contains("was replaced"), "{point}: {out}");
            assert_eq!(std::fs::read_to_string(home.join("argv.log")).unwrap(), before, "{point}: the host was not started");
            assert_eq!(manifests(&dh), old_manifests, "{point}: nothing published");
        }
    }

    /// Review round 2, P2 5: the precheck's reads of the host's state are confined: a FIFO is not waited on and a file above the
    /// cap is not read, so the update is refused promptly through its entry point, with nothing run.
    #[test]
    fn a_fifo_or_an_oversized_host_state_file_is_refused_promptly_before_the_host_command() {
        for kind in ["fifo", "oversized"] {
            let t = tempfile::tempdir().unwrap();
            let (home, dh) = homes(&t);
            let exe = fake_host(&t, copilot(), "never-matches");
            let release = env!("CARGO_PKG_VERSION");
            connect(copilot(), &consent::for_test(), &exe, &home, &dh, release, &Link::Present(String::new())).unwrap();
            let settings = home.join(".copilot/settings.json");
            let valid = std::fs::read(&settings).unwrap();
            std::fs::remove_file(&settings).unwrap();
            if kind == "fifo" {
                let c = std::ffi::CString::new(settings.as_os_str().as_encoded_bytes()).unwrap();
                // SAFETY: a valid NUL-terminated path.
                assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
            } else {
                // valid JSON, padded past the cap: only the cap refuses it
                let mut big = valid.clone();
                big.resize(MAX_HOST_FILE as usize + 1, b' ');
                std::fs::write(&settings, big).unwrap();
            }
            let before = std::fs::read_to_string(home.join("argv.log")).unwrap();
            let started = std::time::Instant::now();
            let e = update(copilot(), &consent::for_test(), &exe, &home, &dh, release, &Link::Present(String::new())).unwrap_err();
            assert!(started.elapsed() < std::time::Duration::from_secs(10), "{kind}: refused promptly");
            assert!(matches!(e, Refusal::NotAllowed(_)), "{kind}: {e:?}");
            assert_eq!(std::fs::read_to_string(home.join("argv.log")).unwrap(), before, "{kind}: the host command never ran");
        }
        // Copilot's installed copy is read the same way
        let t = tempfile::tempdir().unwrap();
        let home = t.path();
        let d = home.join(".copilot/installed-plugins/delphi/delphi");
        std::fs::create_dir_all(d.join(".claude-plugin")).unwrap();
        std::fs::write(d.join(".claude-plugin/plugin.json"), br#"{"version":"1"}"#).unwrap();
        assert!(copilot_installed(home).is_some());
        let c = std::ffi::CString::new(d.join(".mcp.json").as_os_str().as_encoded_bytes()).unwrap();
        // SAFETY: a valid NUL-terminated path.
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        assert!(copilot_installed(home).is_none(), "a FIFO .mcp.json leaves the copy unknown");
        std::fs::remove_file(d.join(".mcp.json")).unwrap();
        std::os::unix::fs::symlink(d.join(".claude-plugin/plugin.json"), d.join(".mcp.json")).unwrap();
        assert!(copilot_installed(home).is_none(), "a link is not followed");
    }

    /// Review round 2, P2 8: a failure after the host ran (here the connection record cannot be rewritten) still names every saved
    /// copy, and the list of saved changes stays until a report naming them is shown.
    #[test]
    fn a_record_write_failure_after_the_host_ran_still_names_the_saved_copies() {
        let t = tempfile::tempdir().unwrap();
        // the host's update makes the record unusable for the final write (no longer private)
        let (home, dh, host, root) = release_payload_setup_with(&t, &format!("; chmod 644 '{}'", t.path().join("dh/operator/connections.json").display()));
        // an operator edit, and a record that describes the copy as it now stands (so the update rewrites it)
        std::fs::write(root.join(".mcp.json"), b"my own edit").unwrap();
        let digest = copilot_installed(&home).unwrap().1;
        update_record(&dh, |d| {
            d.get_mut("copilot").and_then(Value::as_object_mut).unwrap().insert("content_sha256".into(), json!(digest));
            Ok(())
        })
        .unwrap();
        let release = env!("CARGO_PKG_VERSION");
        let (r, ack) = update_from_acked(&COPILOT_RELEASE_PAYLOAD, &consent::for_test(), &host, &home, &dh, release, &Link::Present(String::new()), &Source::default());
        let e = r.unwrap_err();
        let Refusal::Partial(out) = &e else { panic!("{e:?}") };
        assert!(out.contains("the record could not be rewritten"), "{out}");
        let line = out.lines().find(|l| l.starts_with("changed before this update: .mcp.json")).unwrap_or_else(|| panic!("{out}"));
        let copy = PathBuf::from(line.rsplit("saved at ").next().unwrap());
        assert!(copy.exists(), "{}", copy.display());
        let list = copy.ancestors().find(|a| a.ends_with("conflicts")).unwrap().with_file_name(host_payload::LIST);
        assert!(list.exists(), "the list stays until the report was shown");
        ack.expect("a settled delivery with a list").clear().unwrap();
        assert!(!list.exists());
    }
}
