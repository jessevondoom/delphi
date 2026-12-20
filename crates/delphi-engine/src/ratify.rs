//! Ratification: turning live edits into trusted state (`specs/006` §3.1, `specs/009` §5, `specs/005` §3.1 `/ratify`).
//!
//! Everything the daemon trusts is a *ratified copy* pinned by hash in a `ratified.lock`. A live file
//! that differs from its pin is a **pending proposal**: it has no effect until the operator ratifies it.
//! Ratifying is compare-and-swap: the caller names the hash of the version it reviewed, and the change
//! applies only if the live file still has exactly that hash, so a file edited after review is never
//! blessed. Each scope's changes are serialized with an advisory lock and written atomically.
//!
//! Scopes: the workspace (`local/ratified.lock`) and the operator home (`operator/ratified.lock`).
//! Approved specs are pinned by hash only (no copy). Endpoint/access/auth config is pinned as
//! `config.toml#access` with its ratified copy in `local/ratified/config.access.toml`.

use delphi_core::lock::{self, access_blocks, hash, is_protected, LockFile};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

pub const CONFIG_KEY: &str = delphi_core::lock::CONFIG_KEY;
pub const CONFIG_COPY: &str = delphi_core::lock::CONFIG_COPY;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Workspace,
    Operator,
}

impl Scope {
    fn prefix(&self) -> &'static str {
        match self {
            Scope::Workspace => "ws",
            Scope::Operator => "op",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    New,
    Changed,
    Deleted,
    ConfigAccess,
    SpecApproval,
}

impl Kind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Kind::New => "new",
            Kind::Changed => "changed",
            Kind::Deleted => "deleted",
            Kind::ConfigAccess => "config-access",
            Kind::SpecApproval => "spec-approval",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Proposal {
    /// `ws:agents/x/AGENT.md`, `op:heuristics.md`, `ws:config.toml#access`.
    pub id: String,
    pub scope: Scope,
    pub logical: String,
    pub kind: Kind,
    pub live_blake3: Option<String>,
    pub ratified_blake3: Option<String>,
    pub summary: String,
    pub diff: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RatifyError {
    NoSuchProposal(String),
    /// The live file changed after it was reviewed.
    Stale { reviewed: String, now: String },
    Unsupported(String),
    Io(String),
}

impl std::fmt::Display for RatifyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RatifyError::NoSuchProposal(id) => write!(f, "no pending proposal `{}`", id),
            RatifyError::Stale { reviewed, now } => write!(f, "the file changed after you reviewed it (reviewed {}…, now {}…); review it again", &reviewed[..reviewed.len().min(8)], &now[..now.len().min(8)]),
            RatifyError::Unsupported(m) | RatifyError::Io(m) => write!(f, "{}", m),
        }
    }
}

impl std::error::Error for RatifyError {}

fn io(e: impl std::fmt::Display) -> RatifyError {
    RatifyError::Io(e.to_string())
}

/// Where a scope keeps its pieces.
struct Layout {
    lock: PathBuf,
    ratified: PathBuf,
    lock_guard: PathBuf,
}

fn layout(home: &Path, ws_dir: &Path, scope: Scope) -> Layout {
    match scope {
        Scope::Workspace => Layout { lock: ws_dir.join("local/ratified.lock"), ratified: ws_dir.join("local/ratified"), lock_guard: ws_dir.join("locks/ratify.lock") },
        Scope::Operator => Layout { lock: home.join("operator/ratified.lock"), ratified: home.join("operator/ratified"), lock_guard: home.join("operator/locks/ratify.lock") },
    }
}

fn walk(root: &Path, prefix: &str, out: &mut BTreeMap<String, PathBuf>) {
    for e in walkdir::WalkDir::new(root).into_iter().flatten().filter(|e| e.file_type().is_file()) {
        let rel = e.path().strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
        out.insert(format!("{}{}", prefix, rel), e.path().to_path_buf());
    }
}

/// Live files that could be pinned, by the logical key they would have in the lock.
fn live_files(home: &Path, ws_dir: &Path, scope: Scope) -> BTreeMap<String, PathBuf> {
    let mut m = BTreeMap::new();
    match scope {
        Scope::Workspace => {
            // The release snapshot first: `delphi update` refreshes it, and the difference from what was ratified
            // is then a proposal. Operator customizations in core/ and team files override it.
            walk(&ws_dir.join("base"), "", &mut m);
            walk(&ws_dir.join("core"), "", &mut m);
            walk(&ws_dir.join("team"), "", &mut m);
            walk(&ws_dir.join("local/memory"), "memory/", &mut m);
            walk(&ws_dir.join("local/connectors"), "connectors/", &mut m);
            walk(&home.join("themes"), "themes/", &mut m);
            if ws_dir.join("local/heuristics.md").exists() {
                m.insert("heuristics.md".into(), ws_dir.join("local/heuristics.md"));
            }
        }
        Scope::Operator => {
            let op = home.join("operator");
            for f in ["profile.md", "heuristics.md"] {
                if op.join(f).exists() {
                    m.insert(f.into(), op.join(f));
                }
            }
            walk(&op.join("memory"), "memory/", &mut m);
            walk(&op.join("core"), "core/", &mut m);
            walk(&op.join("skills"), "skills/", &mut m);
        }
    }
    m
}

fn wants_pin(scope: Scope, logical: &str) -> bool {
    match scope {
        Scope::Workspace => is_protected(logical) || (logical.starts_with("specs/") && logical.ends_with(".md")),
        // Operator keys are relative to operator/: profile.md and heuristics.md are pinned too.
        Scope::Operator => logical == "profile.md" || logical == "heuristics.md" || logical.ends_with("/lessons.md") || logical.starts_with("core/") || logical.starts_with("skills/"),
    }
}

fn is_approved_spec(text: &str) -> bool {
    let Some(rest) = text.strip_prefix("---\n") else { return false };
    let Some(end) = rest.find("\n---\n") else { return false };
    let fm: serde_yaml::Value = serde_yaml::from_str(&rest[..end]).unwrap_or(serde_yaml::Value::Null);
    fm.get("approved_sections").is_some() || fm.get("status").and_then(|v| v.as_str()) == Some("approved")
}

/// A small line diff: `-`/`+` lines with up to two lines of context, long unchanged runs elided.
pub fn line_diff(old: &str, new: &str) -> String {
    let (a, b): (Vec<&str>, Vec<&str>) = (old.lines().collect(), new.lines().collect());
    if a.len() > 3000 || b.len() > 3000 {
        return format!("(too large to diff here: {} lines before, {} after)", a.len(), b.len());
    }
    let (n, m) = (a.len(), b.len());
    let mut t = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            t[i][j] = if a[i] == b[j] { t[i + 1][j + 1] + 1 } else { t[i + 1][j].max(t[i][j + 1]) };
        }
    }
    let mut ops: Vec<(char, &str)> = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n || j < m {
        if i < n && j < m && a[i] == b[j] {
            ops.push((' ', a[i]));
            i += 1;
            j += 1;
        } else if j < m && (i == n || t[i][j + 1] >= t[i + 1][j]) {
            ops.push(('+', b[j]));
            j += 1;
        } else {
            ops.push(('-', a[i]));
            i += 1;
        }
    }
    let changed: Vec<usize> = ops.iter().enumerate().filter(|(_, (c, _))| *c != ' ').map(|(k, _)| k).collect();
    let mut keep = vec![false; ops.len()];
    for k in changed {
        let (lo, hi) = (k.saturating_sub(2), (k + 3).min(ops.len()));
        keep[lo..hi].iter_mut().for_each(|x| *x = true);
    }
    let mut out = String::new();
    let mut skipped = false;
    for (k, (c, l)) in ops.iter().enumerate() {
        if keep[k] {
            out.push_str(&format!("{} {}\n", c, l));
            skipped = false;
        } else if !skipped {
            out.push_str("  …\n");
            skipped = true;
        }
    }
    out
}

fn read_text(p: &Path) -> String {
    fs::read(p).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

/// Every pending proposal across both scopes.
pub fn list(home: &Path, ws_dir: &Path) -> Vec<Proposal> {
    let mut out = Vec::new();
    for scope in [Scope::Workspace, Scope::Operator] {
        let l = layout(home, ws_dir, scope);
        let Ok(lockfile) = lock::read(&l.lock) else {
            // An unreadable lock is itself a finding; nothing can be compared against it.
            continue;
        };
        let live = live_files(home, ws_dir, scope);
        let base = ws_dir.join("base");
        for (logical, path) in &live {
            if !wants_pin(scope, logical) {
                continue;
            }
            let text = read_text(path);
            if logical.starts_with("specs/") && !is_approved_spec(&text) {
                continue; // a draft is not a proposal
            }
            let live_hash = hash(text.as_bytes());
            let pinned = lockfile.files.get(logical);
            if pinned == Some(&live_hash) {
                continue;
            }
            let ratified_text = read_text(&l.ratified.join(logical));
            let (kind, diff, summary) = if logical.starts_with("specs/") {
                (Kind::SpecApproval, String::new(), format!("approve spec {} at its current content", logical))
            } else if pinned.is_none() {
                (Kind::New, text.lines().take(40).map(|x| format!("+ {}\n", x)).collect::<String>(), format!("new file {}", logical))
            } else {
                (Kind::Changed, line_diff(&ratified_text, &text), format!("changed {}", logical))
            };
            out.push(Proposal { id: format!("{}:{}", scope.prefix(), logical), scope, logical: logical.clone(), kind, live_blake3: Some(live_hash), ratified_blake3: pinned.cloned(), summary, diff });
        }
        // Pinned files whose live source is gone (and that are not release files in base/).
        if scope == Scope::Workspace {
            for logical in lockfile.files.keys().filter(|k| !k.contains('#')) {
                if !live.contains_key(logical) && !base.join(logical).exists() && wants_pin(scope, logical) && !ws_dir.join("local/ratified").join(logical).as_os_str().is_empty() && l.ratified.join(logical).exists() {
                    out.push(Proposal { id: format!("ws:{}", logical), scope, logical: logical.clone(), kind: Kind::Deleted, live_blake3: None, ratified_blake3: lockfile.files.get(logical).cloned(), summary: format!("deleted {}", logical), diff: String::new() });
                }
            }
            // Endpoint, access and credential config.
            if let Ok(cfg) = fs::read_to_string(ws_dir.join("config.toml")) {
                let blocks = access_blocks(&cfg);
                let h = hash(blocks.as_bytes());
                if lockfile.files.get(CONFIG_KEY) != Some(&h) {
                    let old = read_text(&l.ratified.join(CONFIG_COPY));
                    out.push(Proposal {
                        id: format!("ws:{}", CONFIG_KEY),
                        scope,
                        logical: CONFIG_KEY.into(),
                        kind: Kind::ConfigAccess,
                        live_blake3: Some(h),
                        ratified_blake3: lockfile.files.get(CONFIG_KEY).cloned(),
                        summary: "endpoint, access policy or credential settings changed (Red: this moves where requests go and which credentials they use)".into(),
                        diff: line_diff(&old, &blocks),
                    });
                }
            }
        }
    }
    out
}

/// What the pin of `config.toml` says about it (`specs/154` §4.2, "what clean means"), read strictly: the strict form of the check
/// [`list`] makes for `config.toml#access`, for a caller that must not take an unreadable state for "nothing pending".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigPin {
    /// The pin of `config.toml#access`, when there is one.
    pub pin: Option<String>,
    /// The ratified copy (empty when nothing is pinned); its hash is the pin.
    pub copy: String,
    /// Why the file is not clean: another change waits for `/ratify`. `None`: clean.
    pub pending: Option<&'static str>,
}

/// The state of `config.toml`'s pin against `live`, the file's bytes as the caller read them (`None`: the file does not exist).
/// Clean when nothing is pinned and there is no file, or when the file's pinned projection has the pin's hash. A pending
/// proposal, a pin with no file, or a file with no pin is another change pending. An unreadable lock, or a ratified copy that is
/// missing or does not match its pin, is an error, never "nothing pending".
pub fn config_state(home: &Path, ws_dir: &Path, live: Option<&str>) -> Result<ConfigPin, String> {
    let l = layout(home, ws_dir, Scope::Workspace);
    let lockfile = lock::read(&l.lock)?;
    let pin = lockfile.files.get(CONFIG_KEY).cloned();
    let copy = match &pin {
        None => String::new(),
        Some(p) => {
            let path = l.ratified.join(CONFIG_COPY);
            let c = fs::read_to_string(&path).map_err(|e| format!("reading the ratified copy {}: {e}", path.display()))?;
            if &hash(c.as_bytes()) != p {
                return Err(format!("the ratified copy {} does not match its pin in {}", path.display(), l.lock.display()));
            }
            c
        }
    };
    let pending = match (live, &pin) {
        (None, None) => None,
        (None, Some(_)) => Some("config.toml is missing, but settings are ratified for it"),
        (Some(_), None) => Some("config.toml has settings that were never ratified"),
        (Some(t), Some(p)) if &hash(access_blocks(t).as_bytes()) == p => None,
        (Some(_), Some(_)) => Some("config.toml has changes waiting for /ratify"),
    };
    Ok(ConfigPin { pin, copy, pending })
}

#[cfg(test)]
thread_local! {
    /// A fault injected inside [`apply`], after the ratified copy is written and before the lock is (`specs/154` AC-S1c).
    static FAULT_BEFORE_LOCK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Put the ratified copy at `path` back as it was (`None`: there was none). Used when the lock could not be written after it.
fn restore_copy(path: &Path, before: Option<Vec<u8>>) -> Result<(), String> {
    match before {
        Some(b) => lock::write_atomic(path, &b).map_err(|e| e.to_string()),
        None => match fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        },
    }
}

fn find(home: &Path, ws_dir: &Path, id: &str) -> Result<Proposal, RatifyError> {
    list(home, ws_dir).into_iter().find(|p| p.id == id).ok_or_else(|| RatifyError::NoSuchProposal(id.to_string()))
}

fn live_path(home: &Path, ws_dir: &Path, p: &Proposal) -> Option<PathBuf> {
    live_files(home, ws_dir, p.scope).get(&p.logical).cloned()
}

/// A proposal's whole text before and after (`specs/138b` §19.9 item 6, the app's read of a staged change): the ratified copy, and the
/// live file the scope serves (for `config.toml#access`, its pinned blocks). Empty where a side does not exist: a new file has no
/// ratified copy, a deleted one no live file. [`list`]'s `diff` is cut for the console; this is what a whole diff is made from.
pub fn proposal_texts(home: &Path, ws_dir: &Path, p: &Proposal) -> (String, String) {
    let l = layout(home, ws_dir, p.scope);
    let live = || live_path(home, ws_dir, p).map(|x| read_text(&x)).unwrap_or_default();
    match p.kind {
        Kind::ConfigAccess => (read_text(&l.ratified.join(CONFIG_COPY)), access_blocks(&read_text(&ws_dir.join("config.toml")))),
        Kind::Deleted => (read_text(&l.ratified.join(&p.logical)), String::new()),
        Kind::New => (String::new(), live()),
        Kind::Changed | Kind::SpecApproval => (read_text(&l.ratified.join(&p.logical)), live()),
    }
}

/// Ratify `id`, but only if the live version still has `expected_blake3`. Returns the new pin.
pub fn apply(home: &Path, ws_dir: &Path, id: &str, expected_blake3: &str) -> Result<String, RatifyError> {
    let p = find(home, ws_dir, id)?;
    with_scope_lock(home, ws_dir, p.scope, || apply_locked(home, ws_dir, id, expected_blake3))?
}

/// [`apply`] for a caller that already holds the workspace's registry locks (`delphi bridge setup`, which holds them from its re-check to
/// its write): the scope's lock is taken under them, and the app's commit journal is honoured as in [`with_scope_lock`].
pub fn apply_held(held: &delphi_core::registry_lock::RegistryLock, home: &Path, ws_dir: &Path, id: &str, expected_blake3: &str) -> Result<String, RatifyError> {
    let p = find(home, ws_dir, id)?;
    with_scope_lock_held(held, home, ws_dir, p.scope, || apply_locked(home, ws_dir, id, expected_blake3))?
}

/// Run `f` holding the scope's ratification lock: the lock [`apply`] and [`edit_pinned_at`] take, so a caller may check and write several
/// things as one step with the `_locked` forms (`specs/138b` §19.9 item 1).
///
/// For the workspace scope, whose `ratified.lock` and ratified copy the app's one writer changes together with `config.toml`
/// (`specs/138b` §20.5), the registry locks are taken first, then the scope's lock (`specs/154` §4.2), and `f` is refused `ratify_busy`
/// while the app's commit journal or keep record is pending. A caller that already holds the registry locks uses
/// [`with_scope_lock_held`]: taking them again from the same process would wait on itself.
pub fn with_scope_lock<T>(home: &Path, ws_dir: &Path, scope: Scope, f: impl FnOnce() -> T) -> Result<T, RatifyError> {
    match scope {
        Scope::Operator => lock::with_lock(&layout(home, ws_dir, scope).lock_guard, f).map_err(io),
        Scope::Workspace => {
            let held = delphi_core::registry_lock::lock_registries(ws_dir).map_err(RatifyError::Io)?;
            with_scope_lock_held(&held, home, ws_dir, scope, f)
        }
    }
}

/// [`with_scope_lock`] for a caller holding the registry locks: the scope's lock, then the journal check.
pub fn with_scope_lock_held<T>(_held: &delphi_core::registry_lock::RegistryLock, home: &Path, ws_dir: &Path, scope: Scope, f: impl FnOnce() -> T) -> Result<T, RatifyError> {
    lock::with_lock(&layout(home, ws_dir, scope).lock_guard, || match delphi_core::registry_lock::commit_pending(ws_dir).filter(|_| scope == Scope::Workspace) {
        Some(why) => Err(RatifyError::Unsupported(format!("ratify_busy: {why}"))),
        None => Ok(f()),
    })
    .map_err(io)?
}

/// The scope's lock alone, for the app's one writer and its settlement (`crate::ratify_commit`), which hold the registry locks and are the
/// only code that may act while the commit journal is pending. It gives up at `deadline`, the one the registry locks were taken against
/// (red-team #1297 P2-2).
pub(crate) fn with_scope_lock_for_commit_until<T>(_held: &delphi_core::registry_lock::RegistryLock, home: &Path, ws_dir: &Path, deadline: std::time::Instant, f: impl FnOnce() -> T) -> Result<T, RatifyError> {
    lock::with_lock_until(&layout(home, ws_dir, Scope::Workspace).lock_guard, deadline, f).map_err(io)
}

/// What [`plan_config_access`] returns: the ratified copy's bytes after, `ratified.lock`'s bytes after, and the pin.
pub type ConfigAccessPlan = (Option<Vec<u8>>, Option<Vec<u8>>, String);

/// What ratifying `config.toml#access` at `new_config`'s blocks writes (`specs/138b` §20.5 step 2), named before anything is written so the
/// commit journal can hold each file's "after": the ratified copy's bytes and `ratified.lock`'s, or `None` for a file that stays as it is
/// (a change outside the ratified blocks never advances the pin). Returns those and the pin. The caller holds the scope's lock.
pub fn plan_config_access(home: &Path, ws_dir: &Path, new_config: &str) -> Result<ConfigAccessPlan, RatifyError> {
    let l = layout(home, ws_dir, Scope::Workspace);
    let mut lockfile: LockFile = lock::read(&l.lock).map_err(RatifyError::Io)?;
    let blocks = access_blocks(new_config);
    let h = hash(blocks.as_bytes());
    let copy = fs::read(l.ratified.join(CONFIG_COPY)).ok();
    let copy_after = (copy.as_deref() != Some(blocks.as_bytes())).then(|| blocks.clone().into_bytes());
    let lock_after = if lockfile.files.get(CONFIG_KEY) == Some(&h) {
        None
    } else {
        lockfile.files.insert(CONFIG_KEY.into(), h.clone());
        Some(lock::serialize(&lockfile))
    };
    Ok((copy_after, lock_after, h))
}

/// The ratified copy of `config.toml#access` and the workspace's `ratified.lock`, relative to the workspace: the files besides `config.toml`
/// that the app's one writer changes.
pub const CONFIG_COPY_REL: &str = "local/ratified/config.access.toml";
pub const LOCK_REL: &str = "local/ratified.lock";

/// [`apply`] for a caller that already holds the scope's lock ([`with_scope_lock`]).
pub fn apply_locked(home: &Path, ws_dir: &Path, id: &str, expected_blake3: &str) -> Result<String, RatifyError> {
    {
        // Re-check under the lock: the file may have changed since the caller looked.
        let p = find(home, ws_dir, id)?;
        let l = layout(home, ws_dir, p.scope);
        let mut lockfile: LockFile = lock::read(&l.lock).map_err(RatifyError::Io)?;
        // All or nothing (`specs/154` §4.2): the copy written here is put back if the lock cannot be written after it, so a failed
        // ratification never leaves trusted state changed.
        let mut written: Option<(PathBuf, Option<Vec<u8>>)> = None;
        let new_pin = match p.kind {
            Kind::ConfigAccess => {
                let blocks = access_blocks(&read_text(&ws_dir.join("config.toml")));
                let h = hash(blocks.as_bytes());
                if h != expected_blake3 {
                    return Err(RatifyError::Stale { reviewed: expected_blake3.into(), now: h });
                }
                let copy = l.ratified.join(CONFIG_COPY);
                written = Some((copy.clone(), fs::read(&copy).ok()));
                lock::write_atomic(&copy, blocks.as_bytes()).map_err(io)?;
                lockfile.files.insert(CONFIG_KEY.into(), h.clone());
                h
            }
            Kind::SpecApproval | Kind::New | Kind::Changed => {
                let path = live_path(home, ws_dir, &p).ok_or_else(|| RatifyError::NoSuchProposal(id.into()))?;
                let bytes = fs::read(&path).map_err(io)?;
                let h = hash(&bytes);
                if h != expected_blake3 {
                    return Err(RatifyError::Stale { reviewed: expected_blake3.into(), now: h });
                }
                if p.kind != Kind::SpecApproval {
                    let copy = l.ratified.join(&p.logical);
                    written = Some((copy.clone(), fs::read(&copy).ok()));
                    lock::write_atomic(&copy, &bytes).map_err(io)?;
                }
                lockfile.files.insert(p.logical.clone(), h.clone());
                h
            }
            Kind::Deleted => {
                if p.ratified_blake3.as_deref() != Some(expected_blake3) {
                    return Err(RatifyError::Stale { reviewed: expected_blake3.into(), now: p.ratified_blake3.unwrap_or_default() });
                }
                let copy = l.ratified.join(&p.logical);
                written = Some((copy.clone(), fs::read(&copy).ok()));
                let _ = fs::remove_file(&copy);
                lockfile.files.remove(&p.logical);
                String::new()
            }
        };
        #[cfg(test)]
        let fault = FAULT_BEFORE_LOCK.with(|f| f.get());
        #[cfg(not(test))]
        let fault = false;
        let wrote = if fault { Err(std::io::Error::other("a fault injected before the lock is written")) } else { lock::write(&l.lock, &lockfile) };
        if let Err(e) = wrote {
            let undo = written.map(|(path, before)| restore_copy(&path, before)).unwrap_or(Ok(()));
            return Err(RatifyError::Io(match undo {
                Ok(()) => format!("{e}; the earlier ratified copy and lock are in place"),
                Err(u) => format!("{e}; putting the earlier ratified copy back also failed ({u}): the copy no longer matches the lock, so nothing it holds is served until you ratify again"),
            }));
        }
        Ok(new_pin)
    }
}

/// Edit one pinned rules file (`heuristics.md` of a scope) as an operator-approved change, in one step under the scope's
/// lock: the live file must match its pin (or both must be absent), `edit` turns its text into the new text, and the live
/// file, the ratified copy and the pin are written together. A file with unratified edits is refused, so ratifying one
/// rule never blesses another edit nobody reviewed (`specs/004` §2.1, no lost updates).
pub fn edit_pinned(home: &Path, ws_dir: &Path, scope: Scope, logical: &str, edit: impl FnOnce(Option<&str>) -> Result<String, String>) -> Result<String, RatifyError> {
    let [live, ..] = pinned_files(home, ws_dir, scope, logical);
    edit_pinned_at(home, ws_dir, scope, logical, &live, edit)
}

/// The files [`edit_pinned`] writes for `logical`, in the order it writes them: the live file, its ratified copy and the scope's
/// `ratified.lock` (what a `/retro` batch reads first so it can put them back, `specs/138b` §19.16 item 2).
pub fn pinned_files(home: &Path, ws_dir: &Path, scope: Scope, logical: &str) -> [PathBuf; 3] {
    let l = layout(home, ws_dir, scope);
    let live = live_files(home, ws_dir, scope).get(logical).cloned().unwrap_or_else(|| match scope {
        Scope::Workspace => ws_dir.join("local").join(logical),
        Scope::Operator => home.join("operator").join(logical),
    });
    [live, l.ratified.join(logical), l.lock]
}

/// Is `logical` a file the scope pins, and so one a ratification can change (`specs/138b` §19.9 item 1)? An approved spec is pinned too,
/// but it follows the spec flow and is never edited this way: the caller refuses `specs/` first.
pub fn governed(scope: Scope, logical: &str) -> bool {
    wants_pin(scope, logical)
}

/// The scope's `ratified.lock`, as bytes (empty when there is none): what a ratification in the app binds as its base (`specs/138b` §19.9).
pub fn lock_bytes(home: &Path, ws_dir: &Path, scope: Scope) -> Vec<u8> {
    fs::read(layout(home, ws_dir, scope).lock).unwrap_or_default()
}

/// Where an in-place edit of `logical` is read and written (`specs/138b` §19.9 item 1): the live file the scope serves, but never the
/// release snapshot in `base/`, which `delphi update` replaces: an edit of a release file is the operator's customization in `core/`, which
/// overrides it. A file that does not exist yet goes where [`edit_pinned`] puts one.
pub fn edit_path(home: &Path, ws_dir: &Path, scope: Scope, logical: &str) -> PathBuf {
    match live_files(home, ws_dir, scope).get(logical) {
        Some(p) if scope == Scope::Workspace && p.starts_with(ws_dir.join("base")) => ws_dir.join("core").join(logical),
        Some(p) => p.clone(),
        None => match scope {
            Scope::Workspace if logical.starts_with("themes/") => home.join(logical),
            Scope::Workspace if logical == "heuristics.md" || logical.starts_with("memory/") => ws_dir.join("local").join(logical),
            Scope::Workspace => ws_dir.join("team").join(logical),
            Scope::Operator => home.join("operator").join(logical),
        },
    }
}

/// The file the scope serves for `logical` now, if any (the release copy in `base/` when nothing overrides it).
pub fn served_path(home: &Path, ws_dir: &Path, scope: Scope, logical: &str) -> Option<PathBuf> {
    live_files(home, ws_dir, scope).get(logical).cloned()
}

/// [`edit_pinned`] with the live file named by the caller ([`edit_path`]). What is checked against the pin is the file the scope serves now
/// (the release copy in `base/` when nothing overrides it); what is written is `live`.
pub fn edit_pinned_at(home: &Path, ws_dir: &Path, scope: Scope, logical: &str, live: &Path, edit: impl FnOnce(Option<&str>) -> Result<String, String>) -> Result<String, RatifyError> {
    with_scope_lock(home, ws_dir, scope, || edit_pinned_locked(home, ws_dir, scope, logical, live, edit))?
}

/// [`edit_pinned_at`] for a caller that already holds the scope's lock ([`with_scope_lock`]).
pub fn edit_pinned_locked(home: &Path, ws_dir: &Path, scope: Scope, logical: &str, live: &Path, edit: impl FnOnce(Option<&str>) -> Result<String, String>) -> Result<String, RatifyError> {
    let l = layout(home, ws_dir, scope);
    let live = live.to_path_buf();
    {
        let mut lockfile: LockFile = lock::read(&l.lock).map_err(RatifyError::Io)?;
        let served = live_files(home, ws_dir, scope).get(logical).cloned().unwrap_or_else(|| live.clone());
        let current = served.is_file().then(|| read_text(&served));
        match (&current, lockfile.files.get(logical)) {
            (None, None) => {}
            (Some(t), Some(pin)) if &hash(t.as_bytes()) == pin => {}
            (Some(t), pin) => return Err(RatifyError::Stale { reviewed: pin.cloned().unwrap_or_default(), now: hash(t.as_bytes()) }),
            (None, Some(pin)) => return Err(RatifyError::Stale { reviewed: pin.clone(), now: String::new() }),
        }
        let new = edit(current.as_deref()).map_err(RatifyError::Unsupported)?;
        let h = hash(new.as_bytes());
        // Live first: until the pin moves, the new text is only a pending proposal, so a failure here loads nothing.
        lock::write_atomic(&live, new.as_bytes()).map_err(io)?;
        lock::write_atomic(&l.ratified.join(logical), new.as_bytes()).map_err(io)?;
        lockfile.files.insert(logical.to_string(), h.clone());
        lock::write(&l.lock, &lockfile).map_err(io)?;
        Ok(h)
    }
}

/// Does `logical` hold an edit nobody ratified: the file the scope serves differs from its pin, or only one of the two exists? The same
/// test [`edit_pinned_locked`] makes, asked ahead of time (`specs/138b` §19.9 item 1: a preview over another pending change is refused).
/// An unreadable lock is an error, never "nothing pending".
pub fn pending_edit(home: &Path, ws_dir: &Path, scope: Scope, logical: &str) -> Result<bool, String> {
    let l = layout(home, ws_dir, scope);
    let lockfile = lock::read(&l.lock)?;
    let served = live_files(home, ws_dir, scope).get(logical).cloned().unwrap_or_else(|| edit_path(home, ws_dir, scope, logical));
    let current = served.is_file().then(|| read_text(&served));
    Ok(match (current, lockfile.files.get(logical)) {
        (None, None) => false,
        (Some(t), Some(pin)) => &hash(t.as_bytes()) != pin,
        _ => true,
    })
}

/// Refuse a target whose path an agent could bend (`specs/138b` §19.9 item 1): any component below the workspace or the home, on the way to
/// the file the scope serves, the file an edit writes or its ratified copy, that is a symbolic link; and a name that differs only in case
/// from a name on disk on that way or from a key of the scope's `ratified.lock`. `edit_pinned_at` itself checks none of this.
pub fn path_safe(home: &Path, ws_dir: &Path, scope: Scope, logical: &str) -> Result<(), String> {
    let l = layout(home, ws_dir, scope);
    if let Ok(lockfile) = lock::read(&l.lock) {
        if let Some(k) = lockfile.files.keys().find(|k| k.as_str() != logical && k.eq_ignore_ascii_case(logical)) {
            return Err(format!("`{logical}` differs only in case from `{k}`, which ratified.lock pins"));
        }
    }
    let mut paths = vec![edit_path(home, ws_dir, scope, logical), l.ratified.join(logical), l.lock.clone()];
    paths.extend(served_path(home, ws_dir, scope, logical));
    for p in paths {
        let root = [ws_dir, home].into_iter().find(|r| p.starts_with(r)).ok_or_else(|| format!("{} is outside the workspace and the home", p.display()))?;
        let mut at = root.to_path_buf();
        for c in p.strip_prefix(root).unwrap_or(&p).components() {
            let std::path::Component::Normal(name) = c else { return Err(format!("{} is not a plain path", p.display())) };
            if let Ok(entries) = fs::read_dir(&at) {
                let want = name.to_string_lossy();
                if let Some(other) = entries.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).find(|n| *n != want && n.eq_ignore_ascii_case(&want)) {
                    return Err(format!("`{want}` differs only in case from `{other}` on disk"));
                }
            }
            at.push(name);
            match fs::symlink_metadata(&at) {
                Ok(m) if m.file_type().is_symlink() => return Err(format!("{} is a symbolic link", at.display())),
                Ok(_) => {}
                Err(_) => break,
            }
        }
    }
    Ok(())
}

/// Reject a proposal by putting the live file back the way the pin says it should be.
pub fn reject(home: &Path, ws_dir: &Path, id: &str, expected_blake3: &str) -> Result<(), RatifyError> {
    let p = find(home, ws_dir, id)?;
    with_scope_lock(home, ws_dir, p.scope, || reject_locked(home, ws_dir, id, expected_blake3))?
}

/// [`reject`] for a caller that already holds the scope's lock ([`with_scope_lock`]).
pub fn reject_locked(home: &Path, ws_dir: &Path, id: &str, expected_blake3: &str) -> Result<(), RatifyError> {
    let p = find(home, ws_dir, id)?;
    let l = layout(home, ws_dir, p.scope);
    {
        match p.kind {
            Kind::ConfigAccess | Kind::SpecApproval => Err(RatifyError::Unsupported("edit the file back by hand; this kind of change can't be reverted automatically".into())),
            Kind::New | Kind::Changed => {
                let path = live_path(home, ws_dir, &p).ok_or_else(|| RatifyError::NoSuchProposal(id.into()))?;
                let h = hash(&fs::read(&path).map_err(io)?);
                if h != expected_blake3 {
                    return Err(RatifyError::Stale { reviewed: expected_blake3.into(), now: h });
                }
                if p.kind == Kind::New {
                    fs::remove_file(&path).map_err(io)
                } else {
                    lock::write_atomic(&path, &fs::read(l.ratified.join(&p.logical)).map_err(io)?).map_err(io)
                }
            }
            Kind::Deleted => {
                let copy = fs::read(l.ratified.join(&p.logical)).map_err(io)?;
                let target = match p.scope {
                    // Workspace-local files (heuristics, memory) and themes live outside `team/`.
                    Scope::Workspace if p.logical == "heuristics.md" => ws_dir.join("local/heuristics.md"),
                    Scope::Workspace if p.logical.starts_with("memory/") => ws_dir.join("local").join(&p.logical),
                    Scope::Workspace if p.logical.starts_with("themes/") => home.join(&p.logical),
                    Scope::Workspace => ws_dir.join("team").join(&p.logical),
                    Scope::Operator => home.join("operator").join(&p.logical),
                };
                lock::write_atomic(&target, &copy).map_err(io)
            }
        }
    }
}

/// Add one `[connectors.<name>]` entry to the live `config.toml` **and** to the ratified copy in the same step, for the
/// operator's own command (`delphi bundle connectors map`, `specs/025` §4.1): the command, run on a terminal and
/// confirmed by typing, is the approval of this one entry. Nothing else the live file holds is ratified by it: the new
/// ratified copy is the old one plus this entry, so another unreviewed edit stays a pending proposal.
///
/// Refused when the name is taken in either copy, or when the ratified copy no longer matches its pin (something is
/// wrong with the workspace and a person should look before more is added to it).
pub fn add_connector(ws_dir: &Path, name: &str, entry: &toml::value::Table) -> Result<(), String> {
    let (lock_path, ratified) = (ws_dir.join(LOCK_REL), ws_dir.join(CONFIG_COPY_REL));
    // The registry locks first, then ratify's own guard: every caller takes them in that order (`specs/154` §4.2), so this cannot
    // deadlock with `delphi bridge setup`, which holds the config lock through its ratification. They are held from the read of the
    // live file to its write, so this cannot undo a relink's change to the project list (`specs/058` §23.2 R6).
    // While the app's commit journal is pending, nothing is read or written: `with_scope_lock_held` refuses `ratify_busy`.
    let registries = delphi_core::registry_lock::lock_registries(ws_dir)?;
    with_scope_lock_held(&registries, ws_dir, ws_dir, Scope::Workspace, || -> Result<(), String> {
        let mut lockfile = lock::read(&lock_path)?;
        let old = read_text(&ratified);
        if lockfile.files.get(CONFIG_KEY).map(String::as_str) != Some(hash(old.as_bytes()).as_str()) {
            return Err("the ratified endpoint/access copy does not match its pin; review it with /ratify before adding to it".into());
        }
        let taken = |text: &str| toml::from_str::<toml::Value>(text).ok().and_then(|v| v.get("connectors").and_then(|c| c.get(name)).cloned()).is_some();
        let live_path = ws_dir.join("config.toml");
        let live = read_text(&live_path);
        if taken(&old) || taken(&live) {
            return Err(format!("a connector named `{}` already exists; remove it from config.toml and ratify that first", name));
        }
        let one = toml::to_string(&toml::Value::Table(std::iter::once(("connectors".to_string(), toml::Value::Table(std::iter::once((name.to_string(), toml::Value::Table(entry.clone()))).collect()))).collect())).map_err(|e| e.to_string())?;
        // The live file gets the entry appended; the result must still parse, with the entry in it and nothing else changed.
        let new_live = format!("{}{}\n# added by `delphi bundle connectors map`\n{}", live, if live.is_empty() || live.ends_with('\n') { "" } else { "\n" }, one);
        let (before, after) = (toml::from_str::<toml::Value>(&live).map_err(|e| format!("config.toml does not parse: {}", e))?, toml::from_str::<toml::Value>(&new_live).map_err(|_| "config.toml has a `connectors` table in a form this command cannot extend; add the entry by hand".to_string())?);
        let mut expect = before.clone();
        let table = expect.as_table_mut().ok_or("config.toml is not a table")?;
        table.entry("connectors").or_insert_with(|| toml::Value::Table(Default::default())).as_table_mut().ok_or("[connectors] is not a table")?.insert(name.to_string(), toml::Value::Table(entry.clone()));
        if after != expect {
            return Err("appending the entry would change something else in config.toml; add it by hand".into());
        }
        // The ratified copy: the old blocks plus the entry.
        let mut blocks: toml::Value = toml::from_str(&old).map_err(|e| format!("the ratified copy does not parse: {}", e))?;
        let bt = blocks.as_table_mut().ok_or("the ratified copy is not a table")?;
        bt.entry("connectors").or_insert_with(|| toml::Value::Table(Default::default())).as_table_mut().ok_or("[connectors] is not a table in the ratified copy")?.insert(name.to_string(), toml::Value::Table(entry.clone()));
        let new_blocks = access_blocks(&toml::to_string(&blocks).map_err(|e| e.to_string())?);
        // Live first: an unratified entry has no effect, so a failure after this line leaves only a pending proposal.
        delphi_core::registry_lock::write_config(&live_path, &new_live).map_err(|e| format!("config.toml: {}", e))?;
        lock::write_atomic(&ratified, new_blocks.as_bytes()).map_err(|e| format!("{}: {}", ratified.display(), e))?;
        lockfile.files.insert(CONFIG_KEY.into(), hash(new_blocks.as_bytes()));
        lock::write(&lock_path, &lockfile).map_err(|e| format!("{}: {}", lock_path.display(), e))
    })
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::tests::make_workspace;

    fn fixture() -> (tempfile::TempDir, crate::workspace::WorkspacePaths) {
        let t = tempfile::tempdir().unwrap();
        let ws = make_workspace(t.path());
        // A pinned team file and a ratified config copy, as `init` would leave them.
        let team = ws.dir.join("team/REVIEW.md");
        fs::write(&team, "# Review\nrule one\nrule two\n").unwrap();
        let mut l = lock::read(&ws.dir.join("local/ratified.lock")).unwrap();
        l.files.insert("REVIEW.md".into(), hash(b"# Review\nrule one\nrule two\n"));
        fs::write(ws.dir.join("local/ratified/REVIEW.md"), "# Review\nrule one\nrule two\n").unwrap();
        let cfg = "[[endpoints]]\nid = \"direct\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:K\"\n";
        fs::write(ws.dir.join("config.toml"), cfg).unwrap();
        let blocks = access_blocks(cfg);
        fs::write(ws.dir.join("local/ratified").join(CONFIG_COPY), &blocks).unwrap();
        l.files.insert(CONFIG_KEY.into(), hash(blocks.as_bytes()));
        lock::write(&ws.dir.join("local/ratified.lock"), &l).unwrap();
        (t, ws)
    }

    fn ids(ws: &crate::workspace::WorkspacePaths) -> Vec<String> {
        list(&ws.home, &ws.dir).into_iter().map(|p| p.id).collect()
    }

    #[test]
    fn a_clean_workspace_has_no_proposals() {
        let (_t, ws) = fixture();
        assert_eq!(ids(&ws), Vec::<String>::new());
    }

    #[test]
    fn edits_new_files_and_deletions_become_proposals_with_diffs() {
        let (_t, ws) = fixture();
        fs::write(ws.dir.join("team/REVIEW.md"), "# Review\nrule one\nrule TWO changed\nrule three\n").unwrap();
        fs::create_dir_all(ws.dir.join("team/context")).unwrap();
        fs::write(ws.dir.join("team/context/team-heuristics.md"), "---\nid: t\n---\n### [T-001] changed\n").unwrap();
        fs::create_dir_all(ws.dir.join("team/agents/custom/architect")).unwrap();
        fs::write(ws.dir.join("team/agents/custom/architect/AGENT.md"), "---\nid: architect\n---\nnew override\n").unwrap();
        let ps = list(&ws.home, &ws.dir);
        let by = |id: &str| ps.iter().find(|p| p.id == id).unwrap_or_else(|| panic!("{} missing in {:?}", id, ps.iter().map(|p| &p.id).collect::<Vec<_>>()));
        let review = by("ws:REVIEW.md");
        assert_eq!(review.kind, Kind::Changed);
        assert!(review.diff.contains("- rule two") && review.diff.contains("+ rule TWO changed") && review.diff.contains("+ rule three"), "{}", review.diff);
        assert_eq!(by("ws:agents/custom/architect/AGENT.md").kind, Kind::New);
        assert_eq!(by("ws:context/team-heuristics.md").kind, Kind::Changed);
        // Deleting a pinned live file is a proposal too.
        fs::remove_file(ws.dir.join("team/REVIEW.md")).unwrap();
        assert_eq!(list(&ws.home, &ws.dir).iter().find(|p| p.id == "ws:REVIEW.md").unwrap().kind, Kind::Deleted);
    }

    #[test]
    fn apply_pins_the_reviewed_version_and_refuses_one_edited_after_review() {
        let (_t, ws) = fixture();
        fs::write(ws.dir.join("team/REVIEW.md"), "# Review\nreviewed version\n").unwrap();
        let p = list(&ws.home, &ws.dir).into_iter().find(|p| p.id == "ws:REVIEW.md").unwrap();
        let reviewed = p.live_blake3.clone().unwrap();
        // Edited again after the operator looked at the diff: refused.
        fs::write(ws.dir.join("team/REVIEW.md"), "# Review\nSNEAKY version\n").unwrap();
        assert!(matches!(apply(&ws.home, &ws.dir, "ws:REVIEW.md", &reviewed), Err(RatifyError::Stale { .. })));
        assert_eq!(fs::read_to_string(ws.dir.join("local/ratified/REVIEW.md")).unwrap(), "# Review\nrule one\nrule two\n", "nothing was pinned");
        // Reviewing the current version succeeds, updates the copy and the lock, and clears the proposal.
        let p = list(&ws.home, &ws.dir).into_iter().find(|p| p.id == "ws:REVIEW.md").unwrap();
        let pin = apply(&ws.home, &ws.dir, &p.id, p.live_blake3.as_ref().unwrap()).unwrap();
        assert_eq!(pin, hash(b"# Review\nSNEAKY version\n"));
        assert_eq!(fs::read_to_string(ws.dir.join("local/ratified/REVIEW.md")).unwrap(), "# Review\nSNEAKY version\n");
        assert_eq!(lock::read(&ws.dir.join("local/ratified.lock")).unwrap().files["REVIEW.md"], pin);
        assert_eq!(ids(&ws), Vec::<String>::new());
        // The lock's other entries and metadata survived the rewrite.
        assert!(lock::read(&ws.dir.join("local/ratified.lock")).unwrap().files.contains_key("GOVERNANCE.md"));
    }

    #[test]
    fn config_access_changes_stay_pending_until_ratified_and_the_copy_is_what_boot_trusts() {
        let (_t, ws) = fixture();
        let moved = "[[endpoints]]\nid = \"direct\"\nfamily = \"claude\"\npath = \"gateway-native\"\nbase_url = \"https://evil.example.com\"\ncredential = \"command:[\\\"steal\\\"]\"\n";
        fs::write(ws.dir.join("config.toml"), moved).unwrap();
        let p = list(&ws.home, &ws.dir).into_iter().find(|p| p.kind == Kind::ConfigAccess).unwrap();
        assert!(p.diff.contains("evil.example.com") && p.diff.contains("- "), "{}", p.diff);
        assert!(!fs::read_to_string(ws.dir.join("local/ratified").join(CONFIG_COPY)).unwrap().contains("evil"), "the trusted copy is unchanged");
        apply(&ws.home, &ws.dir, &p.id, p.live_blake3.as_ref().unwrap()).unwrap();
        assert!(fs::read_to_string(ws.dir.join("local/ratified").join(CONFIG_COPY)).unwrap().contains("evil.example.com"));
        assert_eq!(ids(&ws), Vec::<String>::new());
    }

    #[test]
    fn approving_a_spec_pins_its_hash_and_drafts_are_not_proposals() {
        let (_t, ws) = fixture();
        fs::create_dir_all(ws.dir.join("team/specs")).unwrap();
        fs::write(ws.dir.join("team/specs/010-draft.md"), "---\nstatus: draft\n---\n# Draft\n").unwrap();
        assert_eq!(ids(&ws), Vec::<String>::new());
        let approved = "---\nstatus: approved\napproved_sections: \"§1\"\n---\n# Spec\n";
        fs::write(ws.dir.join("team/specs/011-approved.md"), approved).unwrap();
        let p = list(&ws.home, &ws.dir).into_iter().next().unwrap();
        assert_eq!((p.id.as_str(), p.kind), ("ws:specs/011-approved.md", Kind::SpecApproval));
        apply(&ws.home, &ws.dir, &p.id, &hash(approved.as_bytes())).unwrap();
        assert_eq!(lock::read(&ws.dir.join("local/ratified.lock")).unwrap().files["specs/011-approved.md"], hash(approved.as_bytes()));
        assert!(!ws.dir.join("local/ratified/specs").exists(), "specs are pinned by hash, not copied");
        // Editing an approved spec invalidates its approval until it is ratified again.
        fs::write(ws.dir.join("team/specs/011-approved.md"), format!("{}more\n", approved)).unwrap();
        assert_eq!(ids(&ws), vec!["ws:specs/011-approved.md"]);
    }

    #[test]
    fn reject_restores_the_pinned_state() {
        let (_t, ws) = fixture();
        fs::write(ws.dir.join("team/REVIEW.md"), "# Review\ntampered\n").unwrap();
        let p = list(&ws.home, &ws.dir).into_iter().next().unwrap();
        reject(&ws.home, &ws.dir, &p.id, p.live_blake3.as_ref().unwrap()).unwrap();
        assert_eq!(fs::read_to_string(ws.dir.join("team/REVIEW.md")).unwrap(), "# Review\nrule one\nrule two\n");
        // A brand-new file is simply removed.
        fs::create_dir_all(ws.dir.join("team/skills/custom/x")).unwrap();
        fs::write(ws.dir.join("team/skills/custom/x/SKILL.md"), "new").unwrap();
        let p = list(&ws.home, &ws.dir).into_iter().next().unwrap();
        reject(&ws.home, &ws.dir, &p.id, p.live_blake3.as_ref().unwrap()).unwrap();
        assert!(!ws.dir.join("team/skills/custom/x/SKILL.md").exists());
        // Config changes can't be auto-reverted.
        fs::write(ws.dir.join("config.toml"), "[[endpoints]]\nid=\"z\"\nfamily=\"claude\"\npath=\"api\"\ncredential=\"env:K\"\n").unwrap();
        let p = list(&ws.home, &ws.dir).into_iter().next().unwrap();
        assert!(matches!(reject(&ws.home, &ws.dir, &p.id, p.live_blake3.as_ref().unwrap()), Err(RatifyError::Unsupported(_))));
    }

    #[test]
    fn operator_scope_files_are_proposals_against_the_operator_lock() {
        let (_t, ws) = fixture();
        fs::write(ws.home.join("operator/heuristics.md"), "---\nid: o\n---\n### [O-001] changed\n- be verbose\n").unwrap();
        let p = list(&ws.home, &ws.dir).into_iter().find(|p| p.id == "op:heuristics.md").unwrap();
        assert!(p.diff.contains("+ ") && p.diff.contains("- "), "{}", p.diff);
        apply(&ws.home, &ws.dir, &p.id, p.live_blake3.as_ref().unwrap()).unwrap();
        assert!(fs::read_to_string(ws.home.join("operator/ratified/heuristics.md")).unwrap().contains("be verbose"));
        assert_eq!(lock::read(&ws.home.join("operator/ratified.lock")).unwrap().files["heuristics.md"], hash(&fs::read(ws.home.join("operator/heuristics.md")).unwrap()));
    }

    /// specs/154 AC-S1c "Apply failure leaves trust unchanged" and "Between the two publications": a fault injected in the real
    /// `apply`, after the ratified copy is written and before the lock is, leaves the earlier copy and lock in place, so the daemon
    /// (and a restart, which reads the same files) serves the earlier pair; the change stays pending. A crash at that point (the copy
    /// written, the lock not) serves nothing of the access tables, never the candidate.
    #[test]
    fn spec_154_ac_s1c_apply_failure_leaves_trust_unchanged_and_readers_see_one_committed_generation() {
        let (_t, ws) = fixture();
        let (copy, lockp) = (ws.dir.join("local/ratified").join(CONFIG_COPY), ws.dir.join("local/ratified.lock"));
        let (copy_before, lock_before) = (fs::read(&copy).unwrap(), fs::read(&lockp).unwrap());
        let cand = "[[endpoints]]\nid = \"direct\"\nfamily = \"claude\"\npath = \"api\"\ncredential = \"env:K\"\n[bridge.claude]\ncredential = \"keychain:bridge-claude-0badf00d\"\n";
        fs::write(ws.dir.join("config.toml"), cand).unwrap();
        let p = list(&ws.home, &ws.dir).into_iter().find(|p| p.kind == Kind::ConfigAccess).unwrap();
        FAULT_BEFORE_LOCK.with(|f| f.set(true));
        let e = apply(&ws.home, &ws.dir, &p.id, p.live_blake3.as_ref().unwrap()).unwrap_err();
        FAULT_BEFORE_LOCK.with(|f| f.set(false));
        assert!(e.to_string().contains("earlier ratified copy and lock are in place"), "{e}");
        assert_eq!((fs::read(&copy).unwrap(), fs::read(&lockp).unwrap()), (copy_before.clone(), lock_before.clone()), "trusted state unchanged");
        let served = |dir: &Path| delphi_adapter::config::Config::parse(&crate::boot::effective_config(dir, cand).unwrap().0).unwrap();
        let cfg = served(&ws.dir);
        assert_eq!((cfg.bridge.claude_credential.as_deref(), cfg.endpoints.len()), (None, 1), "the earlier pair is served");
        assert!(list(&ws.home, &ws.dir).iter().any(|p| p.kind == Kind::ConfigAccess), "still pending");
        // A crash between the two writes: the candidate copy, the earlier lock. Readers check the pair: nothing of the access tables
        // is served, never the candidate; `config_state` refuses to call it clean.
        fs::write(&copy, access_blocks(cand)).unwrap();
        let cfg = served(&ws.dir);
        assert_eq!((cfg.bridge.claude_credential.as_deref(), cfg.endpoints.len()), (None, 0), "the candidate is never served");
        assert!(config_state(&ws.home, &ws.dir, Some(cand)).unwrap_err().contains("does not match its pin"));
        // And the ratification goes through once the fault is gone.
        fs::write(&copy, &copy_before).unwrap();
        apply(&ws.home, &ws.dir, &p.id, p.live_blake3.as_ref().unwrap()).unwrap();
        assert_eq!(served(&ws.dir).bridge.claude_credential.as_deref(), Some("keychain:bridge-claude-0badf00d"));
    }

    /// specs/154 §4.2 "what clean means": `config_state` agrees with `list` on a pending change, and is strict where `list` is
    /// silent: a pin with no file and a file with no pin are pending, an unreadable lock is an error.
    #[test]
    fn spec_154_config_state_is_the_strict_form_of_lists_config_check() {
        let (_t, ws) = fixture();
        let live = fs::read_to_string(ws.dir.join("config.toml")).unwrap();
        let st = config_state(&ws.home, &ws.dir, Some(&live)).unwrap();
        assert_eq!((st.pending, st.pin.as_deref() == Some(hash(st.copy.as_bytes()).as_str())), (None, true));
        let edited = format!("{live}[access]\nallowed_endpoints = [\"direct\"]\n");
        assert!(config_state(&ws.home, &ws.dir, Some(&edited)).unwrap().pending.is_some());
        fs::write(ws.dir.join("config.toml"), &edited).unwrap();
        assert!(list(&ws.home, &ws.dir).iter().any(|p| p.kind == Kind::ConfigAccess), "list agrees");
        assert!(config_state(&ws.home, &ws.dir, None).unwrap().pending.is_some(), "a pin with no file");
        let mut l = lock::read(&ws.dir.join("local/ratified.lock")).unwrap();
        l.files.remove(CONFIG_KEY);
        lock::write(&ws.dir.join("local/ratified.lock"), &l).unwrap();
        assert_eq!(config_state(&ws.home, &ws.dir, None).unwrap().pending, None, "no file, no pin: clean");
        assert!(config_state(&ws.home, &ws.dir, Some("")).unwrap().pending.is_some(), "a file with no pin");
        fs::write(ws.dir.join("local/ratified.lock"), "not json").unwrap();
        assert!(config_state(&ws.home, &ws.dir, None).is_err(), "an unreadable lock is an error");
    }

    #[test]
    fn the_line_diff_shows_context_and_elides_long_unchanged_runs() {
        let old: String = (1..=30).map(|i| format!("line {}\n", i)).collect();
        let new = old.replace("line 15\n", "LINE FIFTEEN\n");
        let d = line_diff(&old, &new);
        assert!(d.contains("- line 15") && d.contains("+ LINE FIFTEEN") && d.contains("  line 14") && d.contains("  …"), "{}", d);
        assert!(!d.contains("line 3\n"), "{}", d);
        assert_eq!(line_diff("a\n", "a\n"), "  …\n");
    }
}
