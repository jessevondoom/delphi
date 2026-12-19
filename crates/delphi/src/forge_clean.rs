//! `delphi forge clean` (spec 135 §24, amendment 135-A10, with its erratum E1): a report of which worktrees of one repository
//! are merged and may go, and which build caches under `[forge] cache_globs` are stale, with the exact commands for the agent's
//! host to run. **Delphi deletes nothing here.** It writes nothing in any repository except the one fetch of §24.3 item 2
//! (`refs/remotes/origin/<default>`, its reflog and new objects), and no process it starts is a delete.
//!
//! `--check <path> <tip> <branch>` and `--check-cache <path>` are read-only: they rerun every rule on one worktree or cache and
//! exit 0 only when all still hold, so each printed line deletes only if nothing changed since the report (§24.3 item 4).
//! A `remove` row is a fact, not a permission (§24.4). It starts `git` and `gh` only (`spawn_sites.toml`), signals nothing and
//! never reads stdin.

use crate::machine::UserProc;
use crate::slice_claims::{self, Out};
use delphi_adapter::config::ForgeCleanConfig;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The first line of a `CACHEDIR.TAG` (the Cache Directory Tagging specification), which cargo writes in every target directory.
pub const CACHE_SIGNATURE: &str = "Signature: 8a477f597d28d172789f06886806bc55";

/// What one program run returned.
pub struct Ran {
    pub code: i32,
    pub out: Vec<u8>,
    pub err: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prog {
    Git,
    Gh,
}

/// Runs `git` or `gh` (a recorder or a fake `gh` in tests).
pub trait Runner {
    fn run(&mut self, prog: Prog, args: &[String], env: &[(&str, &str)]) -> Result<Ran, String>;
}

/// The real runner: `git` from `PATH`, and `gh` (from `PATH` unless a path is given). The environment variables that would point
/// git at another repository are removed; stdin is closed.
pub struct SystemRunner {
    pub gh: PathBuf,
}

impl Default for SystemRunner {
    fn default() -> Self {
        SystemRunner { gh: PathBuf::from("gh") }
    }
}

impl Runner for SystemRunner {
    fn run(&mut self, prog: Prog, args: &[String], env: &[(&str, &str)]) -> Result<Ran, String> {
        let program = match prog {
            Prog::Git => PathBuf::from("git"),
            Prog::Gh => self.gh.clone(),
        };
        let mut c = std::process::Command::new(&program);
        c.args(args).envs(env.iter().copied()).stdin(std::process::Stdio::null());
        for v in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR", "GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_NAMESPACE", "GIT_CEILING_DIRECTORIES"] {
            c.env_remove(v);
        }
        let o = c.output().map_err(|e| format!("cannot run {}: {}", program.display(), e))?;
        Ok(Ran { code: o.status.code().unwrap_or(-1), out: o.stdout, err: String::from_utf8_lossy(&o.stderr).trim().to_string() })
    }
}

/// The machine as `forge clean` sees it; a fake in tests (a process table, a mount table and disk figures cannot be staged).
pub trait Sys {
    fn procs(&self, files: bool) -> Result<Vec<UserProc>, String>;
    fn mounts(&self) -> Result<Vec<PathBuf>, String>;
    fn disk(&self, path: &Path) -> Result<(PathBuf, u32), String>;
    fn alive(&self, pid: i32, start: u64) -> bool;
    fn cwd(&self) -> Option<PathBuf>;
    fn my_pid(&self) -> i32;
}

pub struct RealSys;

impl Sys for RealSys {
    fn procs(&self, files: bool) -> Result<Vec<UserProc>, String> {
        crate::machine::user_procs(files)
    }
    fn mounts(&self) -> Result<Vec<PathBuf>, String> {
        crate::machine::mount_points()
    }
    fn disk(&self, path: &Path) -> Result<(PathBuf, u32), String> {
        crate::machine::disk_use(path)
    }
    fn alive(&self, pid: i32, start: u64) -> bool {
        crate::machine::pid_alive(pid, start)
    }
    fn cwd(&self) -> Option<PathBuf> {
        std::env::current_dir().ok().and_then(|d| std::fs::canonicalize(d).ok())
    }
    fn my_pid(&self) -> i32 {
        std::process::id() as i32
    }
}

/// Where the stores and the configuration come from.
pub struct Req<'a> {
    pub project: &'a Path,
    /// The Delphi home: `forge/claims.json` (§4.3) and `forge/keys.json` (§22.4).
    pub home: &'a Path,
    /// The machine directory: `heavy.json`, which holds heavy entries and build slots (§19.4, §23.2.3).
    pub machine_dir: &'a Path,
    /// The user's home, for `~` in `cache_globs`.
    pub user_home: &'a Path,
    pub cfg: &'a ForgeCleanConfig,
    pub json: bool,
    pub now: i64,
}

// ---------------------------------------------------------------- git

fn s(v: &str) -> String {
    v.to_string()
}

/// A git read in `dir`: `GIT_OPTIONAL_LOCKS=0`, no fsmonitor, no hooks, no credential helper, no prompt, no replace refs
/// (§24.3 item 3). Returns the exit code and stdout; only a failure to start is `Err`.
fn git_code(r: &mut dyn Runner, dir: &Path, args: &[&str]) -> Result<(i32, Vec<u8>, String), String> {
    let mut a = vec![s("-C"), dir.to_string_lossy().into_owned(), s("-c"), s("core.fsmonitor=false"), s("-c"), s("core.hooksPath=/dev/null"), s("-c"), s("credential.helper=")];
    a.extend(args.iter().map(|x| x.to_string()));
    let o = r.run(Prog::Git, &a, &GIT_ENV)?;
    Ok((o.code, o.out, o.err))
}

const GIT_ENV: [(&str, &str); 3] = [("GIT_OPTIONAL_LOCKS", "0"), ("GIT_TERMINAL_PROMPT", "0"), ("GIT_NO_REPLACE_OBJECTS", "1")];

/// A git read that must exit 0: any other status is a failed read, never empty output.
fn git(r: &mut dyn Runner, dir: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    let (code, out, err) = git_code(r, dir, args)?;
    if code != 0 {
        return Err(format!("git {} exited {}{}", args.first().copied().unwrap_or(""), code, if err.is_empty() { String::new() } else { format!(": {}", first_line(&err)) }));
    }
    Ok(out)
}

fn git_text(r: &mut dyn Runner, dir: &Path, args: &[&str]) -> Result<String, String> {
    git(r, dir, args).map(|o| String::from_utf8_lossy(&o).trim().to_string())
}

fn first_line(s: &str) -> String {
    tame(s.lines().next().unwrap_or("")).chars().take(200).collect()
}

/// `git merge-base --is-ancestor a b`: 0 yes, 1 no, anything else a failed read.
fn is_ancestor(r: &mut dyn Runner, dir: &Path, a: &str, b: &str) -> Result<bool, String> {
    match git_code(r, dir, &["merge-base", "--is-ancestor", a, b])? {
        (0, ..) => Ok(true),
        (1, ..) => Ok(false),
        (c, _, e) => Err(format!("merge-base exited {}: {}", c, first_line(&e))),
    }
}

/// The fetch of §24.3 item 2: only `refs/remotes/origin/<default>` (and its reflog and new objects), no maintenance, no gc, no
/// commit graph, no tags, no prune, no `FETCH_HEAD`, no submodules, and no configured refspec (`--refmap=`).
fn fetch(r: &mut dyn Runner, dir: &Path, default: &str) -> Result<(), String> {
    let spec = format!("+refs/heads/{0}:refs/remotes/origin/{0}", default);
    let args = [
        "-c", "maintenance.auto=false", "-c", "gc.auto=0", "-c", "fetch.writeCommitGraph=false", "fetch", "--no-auto-maintenance", "--no-auto-gc", "--no-write-commit-graph", "--no-tags", "--no-prune", "--no-write-fetch-head", "--no-recurse-submodules", "--refmap=", "origin", spec.as_str(),
    ];
    git(r, dir, &args).map(|_| ())
}

/// `git ls-remote --symref origin HEAD`: the branch the remote names now, and its OID.
fn remote_head(r: &mut dyn Runner, dir: &Path) -> Result<(String, String), String> {
    let t = git_text(r, dir, &["ls-remote", "--symref", "origin", "HEAD"])?;
    let mut branch = None;
    let mut oid = None;
    for l in t.lines() {
        if let Some(rest) = l.strip_prefix("ref: refs/heads/") {
            branch = rest.split('\t').next().map(str::to_string);
        } else if let Some((o, name)) = l.split_once('\t') {
            if name == "HEAD" {
                oid = Some(o.to_string());
            }
        }
    }
    match (branch, oid) {
        (Some(b), Some(o)) if !b.is_empty() => Ok((b, o)),
        _ => Err("the remote names no default branch".into()),
    }
}

/// True only when the local `refs/remotes/origin/HEAD` names `default` (§24.2); absent or another branch is `default branch
/// uncertain`.
fn local_head_agrees(r: &mut dyn Runner, dir: &Path, default: &str) -> Result<bool, String> {
    match git_code(r, dir, &["symbolic-ref", "-q", "refs/remotes/origin/HEAD"])? {
        (0, out, _) => Ok(String::from_utf8_lossy(&out).trim() == format!("refs/remotes/origin/{}", default)),
        // Absent: nothing to compare the remote's answer with, so it is not taken as agreement (red-team P2-1).
        (1, ..) => Ok(false),
        (c, _, e) => Err(format!("symbolic-ref exited {}: {}", c, first_line(&e))),
    }
}

/// `host/owner/name` of a GitHub remote URL (`https://`, `ssh://` or `git@host:`), else `None`.
pub fn github_of(url: &str) -> Option<String> {
    let url = url.trim();
    let rest = if let Some(r) = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")).or_else(|| url.strip_prefix("ssh://")) {
        let (host, path) = r.split_once('/')?;
        let host = host.rsplit('@').next()?;
        let host = host.split(':').next()?;
        (host.to_string(), path.to_string())
    } else {
        let (left, path) = url.split_once(':')?;
        if left.contains('/') {
            return None;
        }
        (left.rsplit('@').next()?.to_string(), path.to_string())
    };
    let (host, path) = rest;
    if !host.eq_ignore_ascii_case("github.com") {
        return None;
    }
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, name) = path.split_once('/')?;
    let ok = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
    (ok(owner) && ok(name)).then(|| format!("github.com/{}/{}", owner, name))
}

// ---------------------------------------------------------------- worktrees

#[derive(Debug, Clone, Default)]
struct Wt {
    path: PathBuf,
    head: Option<String>,
    branch: Option<String>,
    bare: bool,
    detached: bool,
    locked: bool,
    prunable: bool,
}

fn worktrees(r: &mut dyn Runner, dir: &Path) -> Result<Vec<Wt>, String> {
    use std::os::unix::ffi::OsStrExt;
    let out = git(r, dir, &["worktree", "list", "--porcelain", "-z"])?;
    let mut all = Vec::new();
    let mut cur: Option<Wt> = None;
    for field in out.split(|b| *b == 0) {
        if field.is_empty() {
            if let Some(w) = cur.take() {
                all.push(w);
            }
            continue;
        }
        if let Some(p) = field.strip_prefix(b"worktree ") {
            if let Some(w) = cur.take() {
                all.push(w);
            }
            cur = Some(Wt { path: PathBuf::from(std::ffi::OsStr::from_bytes(p)), ..Wt::default() });
            continue;
        }
        let Some(w) = cur.as_mut() else { continue };
        let f = String::from_utf8_lossy(field);
        if let Some(h) = f.strip_prefix("HEAD ") {
            w.head = Some(h.to_string());
        } else if let Some(b) = f.strip_prefix("branch ") {
            w.branch = Some(b.strip_prefix("refs/heads/").unwrap_or(b).to_string());
        } else if f == "bare" {
            w.bare = true;
        } else if f == "detached" {
            w.detached = true;
        } else if f == "locked" || f.starts_with("locked ") {
            w.locked = true;
        } else if f == "prunable" || f.starts_with("prunable ") {
            w.prunable = true;
        }
    }
    if let Some(w) = cur.take() {
        all.push(w);
    }
    if all.is_empty() {
        return Err("git worktree list printed no worktree".into());
    }
    Ok(all)
}

fn canon(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

fn inside(p: &Path, root: &Path) -> bool {
    p.starts_with(root)
}

/// One line, control characters shown escaped (`\u{1b}`): text from paths and names is data.
pub fn tame(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { c.escape_unicode().to_string() } else { c.to_string() }).collect()
}

/// The exact single-quoted shell word for `s`.
pub fn sq(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn printable(p: &Path) -> Option<&str> {
    p.to_str().filter(|t| !t.chars().any(char::is_control))
}

// ---------------------------------------------------------------- stores

struct Stores {
    claims: Result<Vec<slice_claims::Claim>, String>,
    keys: Result<Vec<Value>, String>,
    /// Live heavy entries and slots: (owner pid, `what`).
    heavy: Result<Vec<(i32, String)>, String>,
}

fn read_opt(p: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(p) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

fn load_stores(req_home: &Path, machine_dir: &Path, sys: &dyn Sys, now: i64) -> Stores {
    let forge = slice_claims::dir(req_home);
    let claims = match read_opt(&forge.join("claims.json")) {
        Ok(None) => Ok(Vec::new()),
        Ok(Some(b)) => serde_json::from_slice::<slice_claims::File>(&b).map(|f| f.claims.into_iter().filter(|c| c.live(now)).collect()).map_err(|_| "claims".to_string()),
        Err(_) => Err("claims".into()),
    };
    let live = |v: &Value| v.get("expires").and_then(Value::as_str).and_then(delphi_core::time::parse_rfc3339).is_some_and(|e| e > now);
    let keys = match read_opt(&forge.join("keys.json")) {
        Ok(None) => Ok(Vec::new()),
        Ok(Some(b)) => match serde_json::from_slice::<Value>(&b) {
            Ok(v) if v.get("version").and_then(Value::as_u64) == Some(1) => match v.get("keys").map(|k| k.as_array()) {
                None => Ok(Vec::new()),
                Some(Some(a)) => Ok(a.iter().filter(|k| live(k)).cloned().collect()),
                Some(None) => Err("keys".into()),
            },
            _ => Err("keys".into()),
        },
        Err(_) => Err("keys".into()),
    };
    let heavy = match read_opt(&machine_dir.join("heavy.json")) {
        Ok(None) => Ok(Vec::new()),
        Ok(Some(b)) => match serde_json::from_slice::<Value>(&b) {
            Ok(v) => {
                let mut out = Vec::new();
                for e in v.get("entries").and_then(Value::as_array).into_iter().flatten() {
                    let what = e.get("what").and_then(Value::as_str).unwrap_or("").to_string();
                    let pid_of = |p: Option<&Value>, st: Option<&Value>| Some((p?.as_i64()? as i32, st?.as_u64()?));
                    let owners = [pid_of(e.get("pid"), e.get("pid_start")), e.get("owner").and_then(|o| pid_of(o.get("pid"), o.get("started")))];
                    for (pid, start) in owners.into_iter().flatten() {
                        if sys.alive(pid, start) {
                            out.push((pid, what.clone()));
                        }
                    }
                }
                Ok(out)
            }
            Err(_) => Err("heavy work register".into()),
        },
        Err(_) => Err("heavy work register".into()),
    };
    Stores { claims, keys, heavy }
}

// ---------------------------------------------------------------- the context of one run

struct Ctx {
    common: PathBuf,
    main: PathBuf,
    default: String,
    /// A reason that keeps every worktree (fetch failed, default branch uncertain, shallow repository, grafted history).
    global: Option<String>,
    fetch_error: Option<String>,
    origin_oid: String,
    heads: Result<HashSet<String>, String>,
    github: Option<String>,
    stores: Stores,
    procs: Result<Vec<UserProc>, String>,
    mounts: Result<Vec<PathBuf>, String>,
    cwd: Option<PathBuf>,
    my_pid: i32,
    gh: HashMap<String, Result<Vec<Value>, String>>,
}

enum Mode {
    Report,
    /// `--check`: no fetch; the remote's `HEAD` must name the same branch at the OID of the local `origin/<default>`.
    Check,
}

/// Lists the worktrees and reads everything the rules need. `Err` is exit 4 (the repository or its worktree list unreadable).
fn context(r: &mut dyn Runner, sys: &dyn Sys, req: &Req, mode: Mode, files: bool) -> Result<(Ctx, Vec<Wt>), String> {
    let dir = req.project;
    let wts = worktrees(r, dir)?;
    let common = canon(Path::new(&git_text(r, dir, &["rev-parse", "--path-format=absolute", "--git-common-dir"])?));
    let main = wts[0].path.clone();
    let mut c = Ctx {
        common,
        main,
        default: String::new(),
        global: None,
        fetch_error: None,
        origin_oid: String::new(),
        heads: Ok(HashSet::new()),
        github: None,
        stores: load_stores(req.home, req.machine_dir, sys, req.now),
        procs: Ok(Vec::new()),
        mounts: Ok(Vec::new()),
        cwd: sys.cwd(),
        my_pid: sys.my_pid(),
        gh: HashMap::new(),
    };
    match remote_head(r, dir) {
        Err(e) => {
            c.fetch_error = Some(e);
            c.global = Some("fetch failed".into());
        }
        Ok((default, remote_oid)) => {
            c.default = default.clone();
            if !local_head_agrees(r, dir, &default).unwrap_or(false) {
                c.global = Some("default branch uncertain".into());
            }
            if let Mode::Report = mode {
                if let Err(e) = fetch(r, dir, &default) {
                    c.fetch_error = Some(e);
                    c.global = Some("fetch failed".into());
                }
            }
            if c.global.is_none() {
                match git_text(r, dir, &["rev-parse", "--is-shallow-repository"]) {
                    Ok(t) if t == "false" => {}
                    Ok(_) => c.global = Some("shallow repository".into()),
                    Err(e) => c.global = Some(format!("unreadable ({})", e)),
                }
            }
            if c.global.is_none() && c.common.join("info").join("grafts").exists() {
                c.global = Some("grafted history".into());
            }
            if c.global.is_none() {
                match git_text(r, dir, &["rev-parse", "--verify", "-q", &format!("refs/remotes/origin/{}^{{commit}}", default)]) {
                    Ok(o) => c.origin_oid = o,
                    Err(_) => c.global = Some(format!("unreadable (origin/{})", default)),
                }
            }
            if let Mode::Check = mode {
                if c.global.is_none() && c.origin_oid != remote_oid {
                    c.global = Some(format!("the remote's {} moved since the report", default));
                }
            }
            if c.global.is_none() {
                c.heads = git_text(r, dir, &["ls-remote", "--heads", "origin"]).map(|t| t.lines().filter_map(|l| l.split_once('\t').map(|(_, n)| n.to_string())).collect());
                c.github = git_text(r, dir, &["remote", "get-url", "origin"]).ok().and_then(|u| github_of(&u));
            }
        }
    }
    c.procs = sys.procs(files);
    c.mounts = sys.mounts();
    Ok((c, wts))
}

// ---------------------------------------------------------------- the rules of §24.2

/// `Ok` when the work of `branch` at `tip` is on `origin/<default>` by one of the two proofs of §24.2; else why not.
fn on_default(c: &mut Ctx, r: &mut dyn Runner, dir: &Path, branch: &str, tip: &str) -> Result<(), String> {
    let gh = c.github.clone().ok_or_else(|| "not a GitHub remote".to_string())?;
    let rows = match c.gh.get(branch) {
        Some(x) => x.clone(),
        None => {
            let args: Vec<String> = ["pr", "list", "--repo", gh.as_str(), "--head", branch, "--state", "all", "--json", "number,state,headRefOid,baseRefName,mergeCommit,isCrossRepository", "--limit", "100"].iter().map(|x| x.to_string()).collect();
            let got = match r.run(Prog::Gh, &args, &[("GH_PROMPT_DISABLED", "1"), ("GH_NO_UPDATE_NOTIFIER", "1"), ("NO_COLOR", "1")]) {
                Ok(o) if o.code == 0 => serde_json::from_slice::<Value>(&o.out).ok().and_then(|v| v.as_array().cloned()).ok_or_else(|| "gh printed no list".to_string()),
                Ok(o) => Err(format!("gh exited {}", o.code)),
                Err(e) => Err(e),
            };
            c.gh.insert(branch.to_string(), got.clone());
            got
        }
    };
    let rows = rows.map_err(|e| format!("gh failed: {}", e))?;
    let origin = c.origin_oid.clone();
    let mut merged_any = false;
    for row in rows.iter().filter(|x| x.get("state").and_then(Value::as_str) == Some("MERGED")) {
        merged_any = true;
        let cross = row.get("isCrossRepository").and_then(Value::as_bool);
        let base = row.get("baseRefName").and_then(Value::as_str);
        let head = row.get("headRefOid").and_then(Value::as_str);
        let mc = row.get("mergeCommit").and_then(|m| m.get("oid")).and_then(Value::as_str);
        let (Some(false), Some(base), Some(head), Some(mc)) = (cross, base, head, mc) else { continue };
        if base != c.default || !is_hex_oid(mc) || !is_hex_oid(head) {
            continue;
        }
        if !is_ancestor(r, dir, mc, &origin).unwrap_or(false) {
            continue;
        }
        if tip == head || is_ancestor(r, dir, tip, &origin)? {
            return Ok(());
        }
    }
    if merged_any {
        return Err("commits after the merged pull request".into());
    }
    if !rows.is_empty() {
        return Err("pull request not merged".into());
    }
    if !is_ancestor(r, dir, tip, &origin)? {
        return Err("no pull request, commits not on it".into());
    }
    let cfg = |r: &mut dyn Runner, k: &str| -> Result<Option<String>, String> {
        match git_code(r, dir, &["config", "--get", k])? {
            (0, o, _) => Ok(Some(String::from_utf8_lossy(&o).trim().to_string())),
            (1, ..) => Ok(None),
            (code, _, e) => Err(format!("git config exited {}: {}", code, first_line(&e))),
        }
    };
    let remote = cfg(r, &format!("branch.{}.remote", branch))?;
    let merge = cfg(r, &format!("branch.{}.merge", branch))?;
    let (Some(remote), Some(merge)) = (remote, merge) else { return Err("no upstream".into()) };
    if remote != "origin" {
        return Err("upstream not on origin".into());
    }
    let heads = c.heads.as_ref().map_err(|e| format!("unreadable heads: {}", e))?;
    if heads.contains(&merge) {
        return Err("upstream still on origin".into());
    }
    Ok(())
}

fn is_hex_oid(s: &str) -> bool {
    (40..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// A `.git` file or directory anywhere below `root` (its own `.git` excepted), ignored or not, without following a symlink.
fn nested_repo(root: &Path) -> Result<bool, String> {
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let rd = std::fs::read_dir(&d).map_err(|e| format!("{}: {}", d.display(), e))?;
        for e in rd {
            let e = e.map_err(|e| format!("{}: {}", d.display(), e))?;
            let name = e.file_name();
            if name == ".git" {
                if d == root {
                    continue;
                }
                return Ok(true);
            }
            if e.file_type().map_err(|e| e.to_string())?.is_dir() {
                stack.push(e.path());
            }
        }
    }
    Ok(false)
}

/// A mount point at `root` or below it, or `root` on another filesystem than its parent.
fn mount_at_or_below(root: &Path, mounts: &[PathBuf]) -> Result<bool, String> {
    use std::os::unix::fs::MetadataExt;
    if mounts.iter().any(|m| inside(m, root)) {
        return Ok(true);
    }
    let parent = root.parent().unwrap_or(root);
    let a = std::fs::symlink_metadata(root).map_err(|e| e.to_string())?;
    let b = std::fs::metadata(parent).map_err(|e| e.to_string())?;
    Ok(a.dev() != b.dev())
}

/// The keep reason of §24.2 for one worktree, or `None` for `remove`. `first` is the first entry of the list (the main
/// checkout). The structural checks come first, since the others cannot be read without them.
fn judge(c: &mut Ctx, r: &mut dyn Runner, w: &Wt, first: bool) -> Option<String> {
    if printable(&w.path).is_none() || printable(&c.main).is_none() || w.branch.as_deref().is_some_and(|b| b.chars().any(char::is_control)) {
        return Some("unprintable path".into());
    }
    if first || w.bare {
        return Some("main checkout".into());
    }
    if w.prunable || !w.path.is_dir() {
        return Some("directory missing".into());
    }
    let root = canon(&w.path);
    if c.cwd.as_ref().is_some_and(|d| inside(d, &root)) {
        return Some("current directory".into());
    }
    let (Some(branch), Some(tip)) = (w.branch.clone().filter(|_| !w.detached), w.head.clone()) else { return Some("detached".into()) };
    if w.locked {
        return Some("locked".into());
    }
    if let Some(g) = &c.global {
        return Some(g.clone());
    }
    match git_text(r, &w.path, &["rev-parse", "--absolute-git-dir"]) {
        Ok(gd) => {
            let gd = PathBuf::from(gd);
            if ["rebase-merge", "rebase-apply", "MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "BISECT_LOG"].iter().any(|f| gd.join(f).exists()) {
                return Some("operation in progress".into());
            }
        }
        Err(e) => return Some(format!("unreadable (git dir: {})", e)),
    }
    // Ownership: the stores and the process and mount tables must all be readable.
    for (what, bad) in [("claims", c.stores.claims.is_err()), ("keys", c.stores.keys.is_err()), ("heavy work register", c.stores.heavy.is_err())] {
        if bad {
            return Some(format!("ownership unknown ({})", what));
        }
    }
    let procs = match &c.procs {
        Ok(p) => p,
        Err(e) => return Some(format!("ownership unknown ({})", tame(e))),
    };
    let mounts = match &c.mounts {
        Ok(m) => m.clone(),
        Err(e) => return Some(format!("ownership unknown ({})", tame(e))),
    };
    let repo_id = c.common.display().to_string();
    let wt_of = |p: &str| canon(Path::new(p));
    if c.stores.claims.as_ref().ok().into_iter().flatten().any(|cl| canon(Path::new(&cl.repo)).display().to_string() == repo_id && (cl.branch.as_deref() == Some(branch.as_str()) || cl.worktree.as_deref().is_some_and(|p| inside(&wt_of(p), &root)))) {
        return Some("live claim".into());
    }
    let key_bound = |k: &Value| {
        let repo = k.get("repo").and_then(Value::as_str).map(|p| canon(Path::new(p)).display().to_string());
        let by_branch = k.get("branch").and_then(Value::as_str) == Some(branch.as_str());
        let by_tree = k.get("owner").and_then(|o| o.get("worktree")).and_then(Value::as_str).is_some_and(|p| inside(&wt_of(p), &root));
        repo.as_deref() == Some(repo_id.as_str()) && (by_branch || by_tree)
    };
    if c.stores.keys.as_ref().ok().into_iter().flatten().any(key_bound) {
        return Some("live key".into());
    }
    let cwd_of = |pid: i32| procs.iter().find(|p| p.pid == pid).map(|p| p.cwd.clone());
    if c.stores.heavy.as_ref().ok().into_iter().flatten().any(|(pid, _)| cwd_of(*pid).is_some_and(|d| inside(&d, &root))) {
        return Some("live slot".into());
    }
    if let Some(p) = procs.iter().find(|p| p.pid != c.my_pid && inside(&p.cwd, &root)) {
        return Some(format!("process inside ({} {})", p.pid, tame(&p.name)));
    }
    match mount_at_or_below(&root, &mounts) {
        Ok(true) => return Some("mount at or below root".into()),
        Ok(false) => {}
        Err(e) => return Some(format!("unreadable (mount: {})", tame(&e))),
    }
    let dir = w.path.clone();
    if let Err(why) = on_default(c, r, &dir, &branch, &tip) {
        return Some(format!("not on origin/{} ({})", c.default, why));
    }
    match git(r, &dir, &["status", "--porcelain=v1", "-z", "--untracked-files=no"]) {
        Ok(out) => {
            if out.split(|b| *b == 0).any(|e| e.len() > 3 && !e.starts_with(b"??") && !e.starts_with(b"!!")) {
                return Some("uncommitted tracked change".into());
            }
        }
        Err(e) => return Some(format!("unreadable (status: {})", e)),
    }
    match git(r, &dir, &["ls-files", "-v", "-z"]) {
        Ok(out) => {
            for e in out.split(|b| *b == 0).filter(|e| e.len() > 2) {
                let tag = e[0];
                if tag.is_ascii_lowercase() || tag == b'S' {
                    return Some(format!("hidden tracked change ({})", tame(&String::from_utf8_lossy(&e[2..]))));
                }
            }
        }
        Err(e) => return Some(format!("unreadable (ls-files: {})", e)),
    }
    // A populated submodule's own `.git` would also read as a nested repository: the submodule rule speaks first.
    match git(r, &dir, &["submodule", "status", "--recursive"]) {
        Ok(out) => {
            if String::from_utf8_lossy(&out).lines().any(|l| !l.is_empty() && !l.starts_with('-')) {
                return Some("populated submodule".into());
            }
        }
        Err(_) => return Some("populated submodule".into()),
    }
    match nested_repo(&root) {
        Ok(true) => return Some("nested repository".into()),
        Ok(false) => {}
        Err(e) => return Some(format!("unreadable (walk: {})", tame(&e))),
    }
    None
}

// ---------------------------------------------------------------- caches (erratum E1)

/// `~` at the start of a glob is the user's home; nothing else is expanded. A glob that is not absolute after that is ignored.
fn expand(glob: &str, home: &Path) -> Option<PathBuf> {
    let p = if glob == "~" {
        home.to_path_buf()
    } else if let Some(rest) = glob.strip_prefix("~/") {
        home.join(rest)
    } else {
        PathBuf::from(glob)
    };
    (p.is_absolute() && !p.components().any(|c| matches!(c, std::path::Component::ParentDir))).then_some(p)
}

/// `*` and `?` within one name; a leading `.` is matched only by a pattern that starts with one, as in a shell.
fn name_matches(pat: &[u8], name: &[u8]) -> bool {
    if name.first() == Some(&b'.') && pat.first() != Some(&b'.') {
        return false;
    }
    fn m(p: &[u8], n: &[u8]) -> bool {
        match (p.first(), n.first()) {
            (None, None) => true,
            (Some(b'*'), _) => m(&p[1..], n) || (!n.is_empty() && m(p, &n[1..])),
            (Some(b'?'), Some(_)) => m(&p[1..], &n[1..]),
            (Some(a), Some(b)) if a == b => m(&p[1..], &n[1..]),
            _ => false,
        }
    }
    m(pat, name)
}

fn has_wild(b: &[u8]) -> bool {
    b.iter().any(|c| *c == b'*' || *c == b'?')
}

/// Every path matching one glob (a directory or a symlink; plain files are not caches).
fn glob_paths(glob: &Path) -> Vec<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    let mut cur = vec![PathBuf::from("/")];
    for comp in glob.components().skip(1) {
        let pat = comp.as_os_str().as_bytes();
        let mut next = Vec::new();
        for base in &cur {
            if has_wild(pat) {
                let Ok(rd) = std::fs::read_dir(base) else { continue };
                let mut names: Vec<PathBuf> = rd.flatten().filter(|e| name_matches(pat, e.file_name().as_bytes())).map(|e| e.path()).collect();
                names.sort();
                next.extend(names);
            } else {
                let p = base.join(comp);
                if std::fs::symlink_metadata(&p).is_ok() {
                    next.push(p);
                }
            }
        }
        cur = next;
    }
    cur.into_iter().filter(|p| std::fs::symlink_metadata(p).map(|m| m.is_dir() || m.file_type().is_symlink()).unwrap_or(false)).collect()
}

fn path_matches(path: &Path, glob: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let a: Vec<_> = path.components().collect();
    let b: Vec<_> = glob.components().collect();
    a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| name_matches(y.as_os_str().as_bytes(), x.as_os_str().as_bytes()) || x == y)
}

/// The listed caches, in glob order, without duplicates.
fn list_caches(cfg: &ForgeCleanConfig, home: &Path) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for g in cfg.cache_globs.iter().filter_map(|g| expand(g, home)) {
        for p in glob_paths(&g) {
            if seen.insert(p.clone()) {
                out.push(p);
            }
        }
    }
    out
}

/// True when the root holds a regular `CACHEDIR.TAG` (opened without following a link and without blocking, at most 64 bytes
/// read) whose first line is the standard signature.
fn has_cache_tag(root: &Path) -> bool {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let Ok(f) = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(root.join("CACHEDIR.TAG")) else { return false };
    if !f.metadata().map(|m| m.file_type().is_file()).unwrap_or(false) {
        return false;
    }
    let mut buf = Vec::with_capacity(64);
    if f.take(64).read_to_end(&mut buf).is_err() {
        return false;
    }
    String::from_utf8_lossy(&buf).lines().next() == Some(CACHE_SIGNATURE)
}

/// Bytes on disk and the newest modification time (seconds) of every file and directory under `root`, its root included.
fn walk_cache(root: &Path) -> Result<(u64, i64), String> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::symlink_metadata(root).map_err(|e| e.to_string())?;
    let mut bytes = m.blocks() * 512;
    let mut newest = m.mtime();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).map_err(|e| e.to_string())? {
            let e = e.map_err(|e| e.to_string())?;
            let m = std::fs::symlink_metadata(e.path()).map_err(|e| e.to_string())?;
            bytes += m.blocks() * 512;
            newest = newest.max(m.mtime());
            if m.is_dir() {
                stack.push(e.path());
            }
        }
    }
    Ok((bytes, newest))
}

struct CacheCtx<'a> {
    globs: Vec<PathBuf>,
    idle_secs: i64,
    now: i64,
    procs: &'a Result<Vec<UserProc>, String>,
    mounts: &'a Result<Vec<PathBuf>, String>,
    heavy: &'a Result<Vec<(i32, String)>, String>,
}

/// The keep reason of erratum E1 item 2 for one cache, or `None` for `remove-cache`; and its size when it was measured.
fn judge_cache(cc: &CacheCtx, path: &Path) -> (Option<u64>, Option<String>) {
    use std::os::unix::fs::MetadataExt;
    if printable(path).is_none() {
        return (None, Some("unprintable path".into()));
    }
    if !cc.globs.iter().any(|g| path_matches(path, g)) {
        return (None, Some("outside globs".into()));
    }
    let me = unsafe { libc::geteuid() };
    let plain = std::fs::symlink_metadata(path).map(|m| m.is_dir() && m.uid() == me).unwrap_or(false) && path.ancestors().skip(1).all(|a| std::fs::symlink_metadata(a).map(|m| !m.file_type().is_symlink()).unwrap_or(false));
    if !plain {
        return (None, Some("not a plain directory".into()));
    }
    let mounts = match cc.mounts {
        Ok(m) => m,
        Err(_) => return (None, Some("unreadable".into())),
    };
    match mount_at_or_below(path, mounts) {
        Ok(true) => return (None, Some("mount at or below root".into())),
        Ok(false) => {}
        Err(_) => return (None, Some("unreadable".into())),
    }
    if !has_cache_tag(path) {
        return (None, Some("no cache tag".into()));
    }
    let (bytes, newest) = match walk_cache(path) {
        Ok(x) => x,
        Err(_) => return (None, Some("unreadable".into())),
    };
    if cc.now - newest < cc.idle_secs {
        return (Some(bytes), Some(format!("modified {} min ago", ((cc.now - newest).max(0)) / 60)));
    }
    let procs = match cc.procs {
        Ok(p) => p,
        Err(_) => return (Some(bytes), Some("unreadable".into())),
    };
    if let Some(p) = procs.iter().find(|p| inside(&p.cwd, path) || p.open.iter().any(|f| inside(f, path))) {
        return (Some(bytes), Some(format!("in use ({} {})", p.pid, tame(&p.name))));
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let full = path.display().to_string();
    match cc.heavy {
        Ok(h) if h.iter().any(|(_, what)| what.contains(&full) || (!name.is_empty() && what.contains(&name))) => return (Some(bytes), Some("live slot".into())),
        Ok(_) => {}
        Err(_) => return (Some(bytes), Some("unreadable".into())),
    }
    (Some(bytes), None)
}

// ---------------------------------------------------------------- the report

struct Row {
    path: String,
    branch: Option<String>,
    mount: Option<String>,
    reason: Option<String>,
    commands: Vec<String>,
}

struct CacheRow {
    path: String,
    bytes: Option<u64>,
    mount: Option<String>,
    reason: Option<String>,
    commands: Vec<String>,
}

fn check_line(path: &str, tip: &str, branch: &str, main: &str) -> String {
    format!("delphi forge clean --check {} {} {} && git -C {} worktree remove --force {}", sq(path), sq(tip), sq(branch), sq(main), sq(path))
}

fn cache_line(path: &str) -> String {
    format!("delphi forge clean --check-cache {} && rm -rf -- {}", sq(path), sq(path))
}

fn gb(b: u64) -> String {
    format!("{:.1} GB", b as f64 / 1e9)
}

/// `delphi forge clean [--project <path>] [--json]`.
pub fn report(req: &Req, r: &mut dyn Runner, sys: &dyn Sys) -> Out {
    let caches = list_caches(req.cfg, req.user_home);
    let (mut c, wts) = match context(r, sys, req, Mode::Report, !caches.is_empty()) {
        Ok(x) => x,
        Err(e) => return Out { code: 4, out: String::new(), err: format!("delphi forge clean: {}", tame(&e)) },
    };
    let main = c.main.to_string_lossy().into_owned();
    // Disk, per filesystem holding a worktree, the common git directory or a listed cache.
    // A filesystem whose use cannot be read keeps a line of its own, named by the path that failed (red-team P2-3).
    let mut disks: Vec<(String, Result<u32, String>)> = Vec::new();
    let mut mount_of = |p: &Path| -> Option<String> {
        match sys.disk(p) {
            Ok((m, pct)) => {
                let m = m.to_string_lossy().into_owned();
                if !disks.iter().any(|(x, _)| *x == m) {
                    disks.push((m.clone(), Ok(pct)));
                }
                Some(m)
            }
            Err(e) => {
                let at = p.to_string_lossy().into_owned();
                if !disks.iter().any(|(x, _)| *x == at) {
                    disks.push((at, Err(e)));
                }
                None
            }
        }
    };
    mount_of(&c.common);
    let mut rows = Vec::new();
    for (i, w) in wts.iter().enumerate() {
        let reason = judge(&mut c, r, w, i == 0);
        let commands = match (&reason, printable(&w.path), &w.branch, &w.head) {
            (None, Some(p), Some(b), Some(t)) => vec![check_line(p, t, b, &main)],
            _ => Vec::new(),
        };
        let reason = if reason.is_none() && commands.is_empty() { Some("unprintable path".into()) } else { reason };
        rows.push(Row { path: w.path.to_string_lossy().into_owned(), branch: w.branch.clone(), mount: if w.path.is_dir() { mount_of(&w.path) } else { None }, reason, commands });
    }
    let cc = CacheCtx { globs: req.cfg.cache_globs.iter().filter_map(|g| expand(g, req.user_home)).collect(), idle_secs: req.cfg.cache_idle_hours as i64 * 3600, now: req.now, procs: &c.procs, mounts: &c.mounts, heavy: &c.stores.heavy };
    let mut cache_rows = Vec::new();
    for p in &caches {
        let (bytes, reason) = judge_cache(&cc, p);
        let commands = if reason.is_none() { printable(p).map(|t| vec![cache_line(t)]).unwrap_or_default() } else { Vec::new() };
        cache_rows.push(CacheRow { path: p.to_string_lossy().into_owned(), bytes, mount: mount_of(p), reason, commands });
    }
    let limit = req.cfg.disk_clean_percent;
    if req.json {
        let doc = json!({
            "disk": disks.iter().map(|(m, p)| json!({"mount": m, "percent": p.as_ref().ok(), "limit": limit, "above_limit": p.as_ref().is_ok_and(|p| *p > limit)})).collect::<Vec<_>>(),
            "fetch": {"ok": c.fetch_error.is_none(), "error": c.fetch_error},
            "rows": rows.iter().map(|w| json!({"path": w.path, "branch": w.branch, "mount": w.mount, "verdict": if w.reason.is_none() { "remove" } else { "keep" }, "reason": w.reason, "commands": w.commands})).collect::<Vec<_>>(),
            "caches": cache_rows.iter().map(|k| json!({"path": k.path, "bytes": k.bytes, "mount": k.mount, "verdict": if k.reason.is_none() { "remove-cache" } else { "keep-cache" }, "reason": k.reason, "commands": k.commands})).collect::<Vec<_>>(),
        });
        return Out { code: 0, out: format!("{}\n", serde_json::to_string_pretty(&doc).unwrap_or_default()), err: String::new() };
    }
    let mut out = String::new();
    for (m, p) in &disks {
        match p {
            Ok(p) => out.push_str(&format!("disk: {}% used on {} (limit {}%){}\n", p, tame(m), limit, if *p > limit { " above the limit" } else { "" })),
            Err(e) => out.push_str(&format!("disk: use unreadable for {} ({}) (limit {}%)\n", tame(m), tame(e), limit)),
        }
    }
    if let Some(e) = &c.fetch_error {
        out.push_str(&format!("fetch failed: {}\n", tame(e)));
    }
    for w in &rows {
        let b = w.branch.as_deref().map(|b| format!(" [{}]", tame(b))).unwrap_or_default();
        match &w.reason {
            None => out.push_str(&format!("remove  {}{}\n", tame(&w.path), b)),
            Some(r) => out.push_str(&format!("keep    {}{}: {}\n", tame(&w.path), b, r)),
        }
    }
    for k in &cache_rows {
        let size = k.bytes.map(|b| format!(" ({})", gb(b))).unwrap_or_default();
        match &k.reason {
            None => out.push_str(&format!("remove-cache  {}{}\n", tame(&k.path), size)),
            Some(r) => out.push_str(&format!("keep-cache    {}{}: {}\n", tame(&k.path), size, r)),
        }
    }
    let lines: Vec<&String> = rows.iter().flat_map(|w| &w.commands).chain(cache_rows.iter().flat_map(|k| &k.commands)).collect();
    if !lines.is_empty() {
        out.push_str("A remove row is a fact, not a permission. Run these from your own shell, straight after this report; each checks again before it deletes:\n");
        for l in lines {
            out.push_str(&format!("{}\n", l));
        }
    }
    Out { code: 0, out, err: String::new() }
}

/// `delphi forge clean --check <path> <tip> <branch>`: read-only; exit 0 only when every rule of §24.2 still holds for that
/// worktree at that tip on that branch, and the remote's `HEAD` still names the default branch at the OID the proof used.
pub fn check(req: &Req, path: &Path, tip: &str, branch: &str, r: &mut dyn Runner, sys: &dyn Sys) -> Out {
    let fail = |why: &str| Out { code: 1, out: String::new(), err: format!("delphi forge clean --check: {}", tame(why)) };
    if !path.is_dir() {
        return fail("directory missing");
    }
    let sub = Req { project: path, ..*req };
    let (mut c, wts) = match context(r, sys, &sub, Mode::Check, false) {
        Ok(x) => x,
        Err(e) => return fail(&e),
    };
    let want = canon(path);
    let Some(i) = wts.iter().position(|w| canon(&w.path) == want) else { return fail("not a worktree of its repository") };
    let w = &wts[i];
    if w.branch.as_deref() != Some(branch) || w.detached {
        return fail("the branch changed");
    }
    if w.head.as_deref() != Some(tip) {
        return fail("the tip moved");
    }
    match judge(&mut c, r, w, i == 0) {
        None => Out { code: 0, out: String::new(), err: String::new() },
        Some(why) => fail(&why),
    }
}

/// `delphi forge clean --check-cache <path>`: read-only; exit 0 only when every rule of erratum E1 item 2 still holds, glob
/// membership against the configuration read now included.
pub fn check_cache(req: &Req, path: &Path, sys: &dyn Sys) -> Out {
    let stores = load_stores(req.home, req.machine_dir, sys, req.now);
    let procs = sys.procs(true);
    let mounts = sys.mounts();
    let cc = CacheCtx { globs: req.cfg.cache_globs.iter().filter_map(|g| expand(g, req.user_home)).collect(), idle_secs: req.cfg.cache_idle_hours as i64 * 3600, now: req.now, procs: &procs, mounts: &mounts, heavy: &stores.heavy };
    match judge_cache(&cc, path) {
        (_, None) => Out { code: 0, out: String::new(), err: String::new() },
        (_, Some(why)) => Out { code: 1, out: String::new(), err: format!("delphi forge clean --check-cache: {}", tame(&why)) },
    }
}

/// The `[forge]` keys of the workspace that serves `repo` (else the default workspace), from the operator's `config.toml` under
/// the Delphi home; the defaults when there is none. Never read from a project's files.
pub fn config(home: &Path, repo: &Path) -> Result<ForgeCleanConfig, String> {
    use crate::home::Resolve;
    let default = || home.join("workspaces").join(crate::start::DEFAULT_WORKSPACE).join("config.toml").exists().then(|| crate::start::DEFAULT_WORKSPACE.to_string());
    let name = match crate::home::resolve_workspace(home, repo, None) {
        Resolve::Found(n) => Some(n),
        Resolve::NoneRegistered(_) | Resolve::NotInGitRepo => default(),
        Resolve::Ambiguous(_) | Resolve::NoSuchWorkspace(_) => None,
    };
    let Some(text) = name.and_then(|n| std::fs::read_to_string(home.join("workspaces").join(n).join("config.toml")).ok()) else { return Ok(ForgeCleanConfig::default()) };
    ForgeCleanConfig::of_config_text(&text).map_err(|e| e.join("; "))
}

#[cfg(test)]
#[path = "forge_clean_tests.rs"]
mod tests;
