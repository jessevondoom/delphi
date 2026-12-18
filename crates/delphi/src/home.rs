//! The Delphi home, `delphi init`, ratification bootstrap, and workspace resolution
//! (`specs/006` §2.2 item 3, §3.1, amendment 006-A1).

use crate::frontmatter::ROLES;
use crate::seed::{self, Zone};
use anyhow::{bail, Context, Result};
use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub use delphi_core::lock::{access_blocks, is_protected};

pub fn delphi_home(explicit: Option<&str>) -> PathBuf {
    resolve_home(explicit, std::env::var("DELPHI_HOME").ok(), std::env::var("HOME").ok())
}

/// The rule behind [`delphi_home`], on values rather than the environment so it can be tested
/// without racing other tests. An empty `DELPHI_HOME` counts as unset, as `install.sh`'s
/// `${DELPHI_HOME:-$HOME/.delphi}` does (`specs/006` §2.2 item 3, amendment 2026-11-21).
fn resolve_home(explicit: Option<&str>, delphi_home: Option<String>, user_home: Option<String>) -> PathBuf {
    if let Some(h) = explicit {
        return PathBuf::from(h);
    }
    if let Some(h) = delphi_home.filter(|h| !h.is_empty()) {
        return PathBuf::from(h);
    }
    PathBuf::from(user_home.unwrap_or_else(|| ".".into())).join(".delphi")
}

pub fn hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex().to_string()
}

/// Physical layout of one workspace.
pub struct Workspace {
    pub name: String,
    pub dir: PathBuf,
}

impl Workspace {
    pub fn zone_dir(&self, z: Zone) -> PathBuf {
        match z {
            Zone::Base => self.dir.join("base"),
            Zone::Team => self.dir.join("team"),
            Zone::Local => self.dir.join("local"),
        }
    }
}

/// Lock file format: logical path → blake3, plus metadata.
pub fn write_lock(path: &Path, entries: &BTreeMap<String, String>, meta: &[(&str, String)]) -> Result<()> {
    let mut root = serde_json::Map::new();
    for (k, v) in meta {
        root.insert((*k).into(), serde_json::Value::String(v.clone()));
    }
    let files: serde_json::Map<String, serde_json::Value> =
        entries.iter().map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone()))).collect();
    root.insert("files".into(), serde_json::Value::Object(files));
    write_new(path, serde_json::to_string_pretty(&serde_json::Value::Object(root))?.as_bytes())
}

/// Strict: a lock without a `files` object, or with a non-string hash, is an error (fail closed).
pub fn read_lock(path: &Path) -> Result<BTreeMap<String, String>> {
    let v: serde_json::Value = serde_json::from_slice(&fs::read(path).with_context(|| format!("reading {}", path.display()))?)?;
    let files = v.get("files").and_then(|f| f.as_object()).with_context(|| format!("{}: no `files` object", path.display()))?;
    files
        .iter()
        .map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())).with_context(|| format!("{}: hash for `{}` is not a string", path.display(), k)))
        .collect()
}

fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(p) = path.parent() {
        fs::create_dir_all(p)?;
    }
    fs::write(path, bytes).with_context(|| format!("writing {}", path.display()))
}

/// Walk up from `start` to the directory containing `.git` (file or directory).
pub fn git_root(start: &Path) -> Option<PathBuf> {
    let mut cur = fs::canonicalize(start).ok()?;
    loop {
        if cur.join(".git").exists() {
            return Some(cur);
        }
        if !cur.pop() {
            return None;
        }
    }
}

/// Project paths registered in a workspace's `config.toml`.
pub fn projects(ws_dir: &Path) -> Vec<PathBuf> {
    let text = fs::read_to_string(ws_dir.join("config.toml")).unwrap_or_default();
    let v: toml::Value = match toml::from_str(&text) {
        Ok(v) => v,
        Err(_) => return vec![],
    };
    v.get("workspace")
        .and_then(|w| w.get("projects"))
        .and_then(|p| p.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str()).map(expand_home).map(|p| fs::canonicalize(&p).unwrap_or(p)).collect())
        .unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProjectRecord {
    pub project_id: String,
    pub root: PathBuf,
    pub display_name: String,
    pub created_unix: u64,
    /// `specs/115` §2 item 2: a private project shares none of its research with the workspace's other projects. Written only when set.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct ProjectRegistry {
    pub(crate) schema: u32,
    pub(crate) projects: BTreeMap<String, ProjectRecord>,
}

pub(crate) fn registry_path(ws_dir: &Path) -> PathBuf {
    ws_dir.join("local/projects.json")
}

pub(crate) fn read_registry(ws_dir: &Path) -> Result<ProjectRegistry> {
    let path = registry_path(ws_dir);
    match fs::read(&path) {
        Ok(bytes) => {
            let registry: ProjectRegistry = serde_json::from_slice(&bytes).with_context(|| format!("reading project registry {}", path.display()))?;
            if registry.schema != 1 {
                bail!("unsupported project registry schema {} in {}", registry.schema, path.display());
            }
            Ok(registry)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(ProjectRegistry { schema: 1, projects: BTreeMap::new() }),
        Err(e) => Err(e).with_context(|| format!("reading project registry {}", path.display())),
    }
}

/// Replace `projects.json` by atomic rename. Callers hold [`lock_registries`].
pub(crate) fn write_registry(ws_dir: &Path, registry: &ProjectRegistry) -> Result<()> {
    let path = registry_path(ws_dir);
    let bytes = serde_json::to_vec_pretty(registry)?;
    delphi_core::lock::write_atomic(&path, &bytes).with_context(|| format!("installing {}", path.display()))
}

/// Both registry locks (`specs/058` §23.2 R6), from `delphi_core::registry_lock`: the home-level lock first, then the workspace's.
/// Every writer of `projects.json` or `config.toml` takes them; the `*_locked` functions below never lock again.
pub use delphi_core::registry_lock::RegistryLock;

/// Take the home-level lock, then the workspace's `<ws>/local/projects.lock` (`specs/058` §23.2 R6).
pub fn lock_registries(ws_dir: &Path) -> Result<RegistryLock> {
    delphi_core::registry_lock::lock_registries(ws_dir).map_err(|e| anyhow::anyhow!(e))
}

/// The largest relink journal read; a larger file is not a journal.
pub(crate) const JOURNAL_MAX: u64 = 64 * 1024;

/// A small file read without following a link or blocking on a pipe: a regular file of at most `max` bytes (red-team P3 #6).
/// `None` when there is no entry at that name.
pub(crate) fn read_small(path: &Path, max: u64) -> Result<Option<Vec<u8>>> {
    use std::io::Read as _;
    use std::os::unix::fs::OpenOptionsExt;
    let file = match fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK).open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) if e.raw_os_error() == Some(libc::ELOOP) => bail!("{} is a symbolic link", path.display()),
        Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
    };
    let meta = file.metadata().with_context(|| format!("reading {}", path.display()))?;
    if !meta.is_file() {
        bail!("{} is not a regular file", path.display());
    }
    if meta.len() > max {
        bail!("{} is larger than {max} bytes", path.display());
    }
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes).with_context(|| format!("reading {}", path.display()))?;
    if bytes.len() as u64 > max {
        bail!("{} is larger than {max} bytes", path.display());
    }
    Ok(Some(bytes))
}

/// The journal of a relink that has not finished (`specs/058` §23.2 R6).
pub(crate) fn journal_path(ws_dir: &Path) -> PathBuf {
    ws_dir.join(delphi_core::registry_lock::RELINK_JOURNAL)
}

/// The id a pending relink journal names, or `None` when there is none. An entry that is not a readable journal still counts.
pub(crate) fn pending_journal_id(ws_dir: &Path) -> Result<Option<String>> {
    let path = journal_path(ws_dir);
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| format!("checking {}", path.display())),
        Ok(_) => {
            // Any entry at the name counts as pending; its id is read only from a small regular file.
            let id = read_small(&path, JOURNAL_MAX)
                .ok()
                .flatten()
                .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                .and_then(|v| v.pointer("/binding/id").and_then(|i| i.as_str()).filter(|i| i.len() == 32 && i.bytes().all(|c| c.is_ascii_hexdigit())).map(String::from));
            Ok(Some(id.unwrap_or_else(|| "(unreadable journal)".into())))
        }
    }
}

/// `specs/058` §23.2 R6: while a relink journal is pending, every other registry writer refuses, naming it.
fn refuse_while_journal_pending(ws_dir: &Path) -> Result<()> {
    if let Some(id) = pending_journal_id(ws_dir)? {
        bail!(
            "a relink of project {id} in this workspace did not finish ({}); run `delphi relink` in that project's folder, or `delphi project relink {id} <path>`, to finish or undo it first",
            journal_path(ws_dir).display()
        );
    }
    Ok(())
}

/// Lock the registries and refuse while a relink journal is pending: what every registry writer but `relink_commit` starts with.
fn writer_lock(ws_dir: &Path) -> Result<RegistryLock> {
    let lock = lock_registries(ws_dir)?;
    refuse_while_journal_pending(ws_dir)?;
    Ok(lock)
}

fn new_project_id() -> Result<String> {
    let mut bytes = [0u8; 16];
    fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn unix_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// The id in `root`'s `.delphi-project`, read by the one reader (`specs/058` §23.2 R5): `None` when there is none, an error naming
/// what is wrong when the entry is not a usable marker.
pub fn marker_id(root: &Path) -> Result<Option<String>> {
    use delphi_core::project_marker::{read, Marker, NAME};
    match read(root) {
        Marker::Absent => Ok(None),
        Marker::Id(id) => Ok(Some(id)),
        Marker::Bad(why) => bail!("the project marker {} cannot be used: {why}", root.join(NAME).display()),
    }
}

/// Register a directory identity in a workspace and write its non-secret marker, under the registry locks (`specs/058` §23.2 R6).
/// It does not touch `config.toml`; [`register_and_list`], which the commands use, does both under one lock.
#[cfg(test)]
pub fn register_project(ws_dir: &Path, root: &Path) -> Result<ProjectRecord> {
    let _lock = writer_lock(ws_dir)?;
    register_project_locked(ws_dir, root).map(|(record, _)| record)
}

/// `specs/058` §23.3.2: register `root` and add it to `config.toml`'s project list under one lock. When the second step fails, the
/// first is undone: a record (and marker) this call made is removed again.
pub fn register_and_list(ws_dir: &Path, root: &Path) -> Result<ProjectRecord> {
    let _lock = writer_lock(ws_dir)?;
    let (record, created) = register_project_locked(ws_dir, root)?;
    if let Err(e) = add_project_path_locked(ws_dir, &record.root) {
        if created {
            let undo = read_registry(ws_dir).and_then(|mut registry| {
                registry.projects.remove(&record.project_id);
                write_registry(ws_dir, &registry)
            });
            if delphi_core::project_marker::read(&record.root) == delphi_core::project_marker::Marker::Id(record.project_id.clone()) {
                let _ = fs::remove_file(record.root.join(delphi_core::project_marker::NAME));
            }
            if let Err(u) = undo {
                return Err(e.context(format!("and undoing the registration failed too: {u:#}")));
            }
        }
        return Err(e);
    }
    Ok(record)
}

/// The registration itself; the caller holds the locks. Returns the record and whether this call created it.
fn register_project_locked(ws_dir: &Path, root: &Path) -> Result<(ProjectRecord, bool)> {
    let root = fs::canonicalize(root).with_context(|| format!("resolving project directory {}", root.display()))?;
    if !root.is_dir() {
        bail!("project root is not a directory: {}", root.display());
    }
    let marker = root.join(delphi_core::project_marker::NAME);
    let mut registry = read_registry(ws_dir)?;
    // `specs/058` §23.2 R5: the one reader; a link, a hardlink or a malformed marker is refused, never written through.
    if let Some(id) = marker_id(&root)?.as_deref() {
        if let Some(record) = registry.projects.get(id) {
            if record.root != root {
                bail!("project id {} is already registered at {}; use `delphi project clone` for a copy or `delphi relink` after a move", id, record.root.display());
            }
            return Ok((record.clone(), false));
        }
        bail!("project marker {} is not present in this workspace registry; use `delphi relink` or `delphi project clone`", marker.display());
    }
    if let Some(record) = registry.projects.values().find(|record| record.root == root) {
        return Ok((record.clone(), false));
    }

    let project_id = new_project_id()?;
    let display_name = root.file_name().map(|s| s.to_string_lossy().into_owned()).filter(|s| !s.is_empty()).unwrap_or_else(|| "project".into());
    let record = ProjectRecord { project_id: project_id.clone(), root: root.clone(), display_name, created_unix: unix_now(), private: false };
    delphi_core::project_marker::write(&root, &project_id).with_context(|| format!("writing project marker {}", marker.display()))?;
    registry.projects.insert(record.project_id.clone(), record.clone());
    if let Err(e) = write_registry(ws_dir, &registry) {
        let _ = fs::remove_file(&marker);
        return Err(e);
    }
    Ok((record, true))
}

pub fn project_records(ws_dir: &Path) -> Result<Vec<ProjectRecord>> {
    Ok(read_registry(ws_dir)?.projects.into_values().collect())
}

/// Set or clear a project's private flag (`specs/115` §2 item 2). `name` is the project's display name (any case) or its id; a
/// name two projects share is refused, so the flag is never set on the wrong one. Returns the record and whether it changed.
/// Nothing else is written, copied or deleted: the flag takes effect at the next search.
pub fn set_project_private(ws_dir: &Path, name: &str, private: bool) -> Result<(ProjectRecord, bool)> {
    let _lock = writer_lock(ws_dir)?;
    let mut registry = read_registry(ws_dir)?;
    let ids: Vec<String> = registry.projects.values().filter(|r| r.project_id == name || r.display_name.eq_ignore_ascii_case(name)).map(|r| r.project_id.clone()).collect();
    let id = match ids.as_slice() {
        [one] => one.clone(),
        [] => bail!("no project named `{name}` is registered in this workspace; `delphi project list` shows them"),
        many => bail!("{} projects are named `{name}`; name one by its id: {}", many.len(), many.join(", ")),
    };
    let record = registry.projects.get_mut(&id).expect("the id was just found");
    let changed = record.private != private;
    record.private = private;
    let record = record.clone();
    if changed {
        write_registry(ws_dir, &registry)?;
    }
    Ok((record, changed))
}

/// The id in a copied folder's marker, for `delphi project clone`: the one reader, accepting only a marker hardlinked to another
/// (a clone replaces it by rename and never writes through it, `specs/058` §23.2 R5, AC-20). A link, a FIFO, a device, a large or a
/// malformed marker is refused as everywhere else.
pub fn clone_marker_id(root: &Path) -> Result<String> {
    use delphi_core::project_marker::{read_for_replacing, Marker, NAME};
    match read_for_replacing(root) {
        Marker::Id(id) => Ok(id),
        Marker::Absent => bail!("no project marker in {}: a clone starts from a copied project folder", root.display()),
        Marker::Bad(why) => bail!("the project marker {} cannot be used: {why}", root.join(NAME).display()),
    }
}

pub fn clone_project(ws_dir: &Path, root: &Path) -> Result<ProjectRecord> {
    let root = fs::canonicalize(root).with_context(|| format!("resolving project directory {}", root.display()))?;
    let _lock = writer_lock(ws_dir)?;
    let marker = root.join(delphi_core::project_marker::NAME);
    let old_id = clone_marker_id(&root)?;
    let old_id = old_id.as_str();
    let mut registry = read_registry(ws_dir)?;
    let source = registry.projects.get(old_id).ok_or_else(|| anyhow::anyhow!("project id {old_id} is not registered in this workspace"))?;
    if source.root == root {
        bail!("{} is already the registered project; clone requires a copied directory", root.display());
    }
    if registry.projects.values().any(|r| r.root == root) {
        bail!("a project is already registered at {}", root.display());
    }
    let new_id = new_project_id()?;
    let new_name = root.file_name().map(|s| s.to_string_lossy().into_owned()).filter(|s| !s.is_empty()).unwrap_or_else(|| "project".into());
    // A copy of a private project is private too (`specs/115` §2 item 2): its research is the same research (red-team P2-3).
    let new_record = ProjectRecord { project_id: new_id.clone(), root: root.clone(), display_name: new_name, created_unix: unix_now(), private: source.private };
    // `specs/058` §23.2 R5: replaced by rename, so a marker hardlinked to the original project's is never written through.
    delphi_core::project_marker::write(&root, &new_id).with_context(|| format!("writing project marker {}", marker.display()))?;
    registry.projects.insert(new_record.project_id.clone(), new_record.clone());
    let mut listed = false;
    let done = add_project_path_locked(ws_dir, &root).and_then(|added| {
        listed = added;
        #[cfg(test)]
        if CLONE_REGISTRY_FAULT.with(|f| f.get()) {
            bail!("injected fault before the registry write");
        }
        write_registry(ws_dir, &registry)
    });
    if let Err(e) = done {
        // Undo both: the marker goes back to the original id, and an entry this call added to `config.toml` is removed (P3 #10).
        let _ = delphi_core::project_marker::write(&root, old_id);
        if listed {
            let _ = remove_project_path_locked(ws_dir, &root);
        }
        return Err(e);
    }
    Ok(new_record)
}

/// Add a project root to the workspace's existing path-based project list, under the registry locks (`specs/058` §23.2 R6). The
/// commands use [`register_and_list`]; this alone is for tests that set up a path-only registration.
#[cfg(test)]
pub fn add_project_path(ws_dir: &Path, root: &Path) -> Result<()> {
    let _lock = writer_lock(ws_dir)?;
    add_project_path_locked(ws_dir, root).map(|_| ())
}

#[cfg(test)]
thread_local! {
    /// Test hook: fail `clone_project` after it listed the path and before it wrote the registry.
    pub(crate) static CLONE_REGISTRY_FAULT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Remove the entries naming `root` exactly from `config.toml`'s project list; the caller holds the locks.
fn remove_project_path_locked(ws_dir: &Path, root: &Path) -> Result<()> {
    let config = ws_dir.join("config.toml");
    let text = delphi_core::registry_lock::read_config(&config).map_err(|e| anyhow::anyhow!(e))?;
    let mut doc: toml_edit::DocumentMut = text.parse().with_context(|| format!("parsing {}", config.display()))?;
    let wanted = root.to_string_lossy().into_owned();
    if let Some(array) = doc.get_mut("workspace").and_then(|w| w.get_mut("projects")).and_then(|p| p.as_array_mut()) {
        array.retain(|v| v.as_str() != Some(wanted.as_str()));
    }
    let new = doc.to_string();
    if new != text {
        delphi_core::registry_lock::write_config(&config, &new).map_err(|e| anyhow::anyhow!(e))?;
    }
    Ok(())
}

/// [`add_project_path`] for a caller that holds the locks; whether it added an entry. `config.toml` is replaced by atomic rename.
fn add_project_path_locked(ws_dir: &Path, root: &Path) -> Result<bool> {
    let path = root.to_string_lossy().into_owned();
    let config = ws_dir.join("config.toml");
    let text = delphi_core::registry_lock::read_config(&config).map_err(|e| anyhow::anyhow!(e))?;
    let mut doc: toml_edit::DocumentMut = text.parse().with_context(|| format!("parsing {}", config.display()))?;
    if doc["workspace"].is_none() {
        doc["workspace"] = toml_edit::table();
    }
    if doc["workspace"]["projects"].is_none() {
        doc["workspace"]["projects"] = toml_edit::value(toml_edit::Array::new());
    }
    let array = doc["workspace"]["projects"].as_array_mut().ok_or_else(|| anyhow::anyhow!("workspace.projects in {} is not an array", config.display()))?;
    let already_present = array.iter().filter_map(|v| v.as_str()).any(|v| fs::canonicalize(v).unwrap_or_else(|_| PathBuf::from(v)) == root);
    if !already_present {
        array.push(path);
        delphi_core::registry_lock::write_config(&config, &doc.to_string()).map_err(|e| anyhow::anyhow!(e))?;
    }
    Ok(!already_present)
}

/// A `config.toml` project entry as a path to compare by text (`specs/058` §23.2 R6): `~/` expanded, the deepest existing ancestor
/// canonicalized and the remaining components appended. A path that is gone cannot be compared by identity, so this is the match.
pub(crate) fn normalize_entry(entry: &str) -> PathBuf {
    let p = expand_home(entry);
    let mut base = p.clone();
    let mut tail = Vec::new();
    loop {
        if let Ok(c) = fs::canonicalize(&base) {
            let mut out = c;
            for t in tail.iter().rev() {
                out.push(t);
            }
            return out;
        }
        match (base.file_name().map(|n| n.to_os_string()), base.parent().map(Path::to_path_buf)) {
            (Some(name), Some(parent)) if !parent.as_os_str().is_empty() => {
                tail.push(name);
                base = parent;
            }
            _ => return p,
        }
    }
}

/// Write a command's own change to `config.toml` without undoing anyone else's (`specs/058` §23.2 R6, red-team P2-1). A command
/// that asked questions first (`bridge setup`, `research setup`) edits `working`, a copy it read minutes ago; this takes the
/// registry locks only now, re-reads the file, copies just `items` from `working` into the fresh document (a whole top-level table
/// for `(table, None)`, one key for `(table, Some(key))`, removed when `working` has none), runs `check` on the result and writes it.
/// Nothing else of the fresh file changes, so a relink in between keeps its project list.
pub fn merge_config(ws_dir: &Path, working: &toml_edit::DocumentMut, items: &[(&str, Option<&str>)], check: impl FnOnce(&str) -> std::result::Result<(), String>) -> Result<()> {
    delphi_core::registry_lock::update_config(ws_dir, |fresh| {
        let mut doc: toml_edit::DocumentMut = fresh.parse().map_err(|e| format!("config.toml is not valid TOML: {e}"))?;
        for (table, key) in items {
            match key {
                None => match working.get(table) {
                    Some(item) => doc[*table] = item.clone(),
                    None => {
                        doc.remove(table);
                    }
                },
                Some(key) => match working.get(table).and_then(|t| t.get(key)) {
                    Some(item) => {
                        if !doc.get(table).is_some_and(|t| t.is_table_like()) {
                            let mut t = toml_edit::Table::new();
                            t.set_implicit(true);
                            doc[*table] = toml_edit::Item::Table(t);
                        }
                        doc[*table][*key] = item.clone();
                    }
                    None => {
                        if let Some(t) = doc.get_mut(table).and_then(|t| t.as_table_like_mut()) {
                            t.remove(key);
                        }
                    }
                },
            }
        }
        let text = doc.to_string();
        check(&text)?;
        Ok(text)
    })
    .map_err(|e| anyhow::anyhow!(e))
}

/// The items of `config.toml` that a command changed in `working` against `base`, the text it read before asking its questions, as
/// [`merge_config`] takes them: one key of a top-level table that both sides hold as a table, else the whole top-level item. A key
/// removed in `working` is listed too (the merge removes it). Unchanged items are not listed, so the merge leaves them as they are now.
pub fn changed_items(base: &toml_edit::DocumentMut, working: &toml_edit::DocumentMut) -> Vec<(String, Option<String>)> {
    let shown = |i: Option<&toml_edit::Item>| i.map(|i| i.to_string());
    let mut tops: Vec<&str> = base.iter().map(|(k, _)| k).chain(working.iter().map(|(k, _)| k)).collect();
    tops.sort_unstable();
    tops.dedup();
    let mut out = Vec::new();
    for top in tops {
        let (b, w) = (base.get(top), working.get(top));
        match (b.and_then(|i| i.as_table()), w.and_then(|i| i.as_table())) {
            (bt, Some(wt)) if b.is_none() || bt.is_some() => {
                let mut keys: Vec<&str> = bt.into_iter().flat_map(|t| t.iter().map(|(k, _)| k)).chain(wt.iter().map(|(k, _)| k)).collect();
                keys.sort_unstable();
                keys.dedup();
                for key in keys {
                    if shown(bt.and_then(|t| t.get(key))) != shown(wt.get(key)) {
                        out.push((top.to_string(), Some(key.to_string())));
                    }
                }
            }
            _ if shown(b) != shown(w) => out.push((top.to_string(), None)),
            _ => {}
        }
    }
    out
}

/// [`merge_config`] with what `working` changed against `base` ([`changed_items`]): a command that read `config.toml`, asked its
/// questions and ran its logins writes only its own changes, under the locks taken now, into the file as it is now.
pub fn merge_changes(ws_dir: &Path, base: &toml_edit::DocumentMut, working: &toml_edit::DocumentMut) -> Result<()> {
    let items = changed_items(base, working);
    if items.is_empty() {
        return Ok(());
    }
    let items: Vec<(&str, Option<&str>)> = items.iter().map(|(t, k)| (t.as_str(), k.as_deref())).collect();
    merge_config(ws_dir, working, &items, |text| text.parse::<toml_edit::DocumentMut>().map(|_| ()).map_err(|e| format!("the merged config.toml is not valid TOML: {e}")))
}

pub(crate) fn expand_home(p: &str) -> PathBuf {
    match p.strip_prefix("~/") {
        Some(rest) => PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(rest),
        None => PathBuf::from(p),
    }
}

/// Why a workspace cannot be resolved when this process's working folder is gone (`specs/006` §3.1, erratum E1).
pub const CWD_GONE: &str = "this process's working folder no longer exists (it was deleted); start the host session again from the project folder";

/// The folder workspace resolution starts from (`specs/006` §3.1, erratum E1): the working folder, or, when it cannot be read (it
/// was deleted, as when a worktree is removed and recreated under a running host), `$PWD` and then `$CLAUDE_PROJECT_DIR`, the first
/// that is an absolute path to an existing folder. With none of them it is an error, never "outside any git repo": that would pick
/// the `default` workspace, one the operator did not mean.
pub fn current_dir_with(getcwd: impl FnOnce() -> std::io::Result<PathBuf>, var: impl Fn(&str) -> Option<String>) -> Result<PathBuf, String> {
    if let Ok(d) = getcwd() {
        return Ok(d);
    }
    ["PWD", "CLAUDE_PROJECT_DIR"].iter().filter_map(|k| var(k)).map(PathBuf::from).find(|p| p.is_absolute() && p.is_dir()).ok_or_else(|| CWD_GONE.to_string())
}

/// [`current_dir_with`] for this process.
pub fn current_dir() -> Result<PathBuf, String> {
    current_dir_with(std::env::current_dir, |k| std::env::var(k).ok())
}

#[derive(Debug, PartialEq, Eq)]
pub enum Resolve {
    Found(String),
    Ambiguous(Vec<String>),
    NoneRegistered(PathBuf),
    NotInGitRepo,
    NoSuchWorkspace(String),
}

/// `specs/006` §3.1 workspace resolution.
pub fn resolve_workspace(home: &Path, cwd: &Path, explicit: Option<String>) -> Resolve {
    let explicit = explicit.or_else(|| std::env::var("DELPHI_WORKSPACE").ok());
    if let Some(name) = explicit {
        return if home.join("workspaces").join(&name).join("config.toml").exists() {
            Resolve::Found(name)
        } else {
            Resolve::NoSuchWorkspace(name)
        };
    }
    let cwd = match fs::canonicalize(cwd) {
        Ok(p) => p,
        Err(_) => return git_root(cwd).map(Resolve::NoneRegistered).unwrap_or(Resolve::NotInGitRepo),
    };
    let mut matches = Vec::<(String, usize)>::new();
    if let Ok(entries) = fs::read_dir(home.join("workspaces")) {
        for e in entries.flatten() {
            let roots = projects(&e.path());
            if let Some(specificity) = roots.iter().filter(|root| cwd.starts_with(root)).map(|root| root.components().count()).max() {
                matches.push((e.file_name().to_string_lossy().to_string(), specificity));
            }
        }
    }
    if let Some(max_specificity) = matches.iter().map(|(_, n)| *n).max() {
        let mut best: Vec<String> = matches.into_iter().filter(|(_, n)| *n == max_specificity).map(|(name, _)| name).collect();
        best.sort();
        return match best.len() {
            1 => Resolve::Found(best.remove(0)),
            _ => Resolve::Ambiguous(best),
        };
    }
    git_root(&cwd).map(Resolve::NoneRegistered).unwrap_or(Resolve::NotInGitRepo)
}

pub struct InitOptions {
    pub home: PathBuf,
    pub workspace: String,
    pub projects: Vec<PathBuf>,
    pub theme: String,
}

/// `delphi init`: offline; writes only under the Delphi home, never into a project.
pub fn init(o: &InitOptions) -> Result<Workspace> {
    if o.workspace.is_empty() || o.workspace.contains('/') || o.workspace.starts_with('.') {
        bail!("invalid workspace name `{}`", o.workspace);
    }
    let ws = Workspace { name: o.workspace.clone(), dir: o.home.join("workspaces").join(&o.workspace) };
    if ws.dir.join("config.toml").exists() {
        bail!("workspace `{}` already exists at {}", ws.name, ws.dir.display());
    }
    let user_theme = o.home.join("themes").join(&o.theme).join("theme.md");
    if !seed::builtin_themes().contains(&o.theme) {
        let text = fs::read_to_string(&user_theme).with_context(|| format!("unknown theme `{}` (built-in: {})", o.theme, seed::builtin_themes().join(", ")))?;
        if let Err(errs) = crate::theme::parse(&text) {
            bail!("theme `{}` is invalid: {}", o.theme, errs.join("; "));
        }
    }
    for d in ["core", "base", "team", "local/sessions", "local/proposals", "local/ratified", "locks", "worktrees"] {
        fs::create_dir_all(ws.dir.join(d))?;
    }
    for r in ROLES.iter() {
        fs::create_dir_all(ws.dir.join("local/memory/agents").join(r))?;
    }
    fs::create_dir_all(o.home.join("run"))?;
    set_mode(&o.home.join("run"), 0o700);

    // Seed every zone and record the release snapshot.
    let mut manifest = BTreeMap::new();
    let mut ratified = BTreeMap::new();
    for f in seed::files() {
        let rel = match f.zone {
            Zone::Local => f.logical.clone(), // memory/agents/<role>/lessons.md → local/memory/…
            _ => f.logical.clone(),
        };
        let dest = ws.zone_dir(f.zone).join(&rel);
        write_new(&dest, f.bytes)?;
        let h = hash(f.bytes);
        if f.zone == Zone::Base {
            manifest.insert(f.logical.clone(), h.clone());
        }
        if is_protected(&f.logical) {
            ratified.insert(f.logical.clone(), h);
            write_new(&ws.dir.join("local/ratified").join(&f.logical), f.bytes)?;
        }
    }
    // 006-A2: empty team and workspace heuristics, each its own ratified scope file.
    for (logical, zone_dir, id, title, prefix) in [
        ("context/team-heuristics.md", "team", "team-heuristics", "Team Heuristics", "T"),
        ("heuristics.md", "local", "workspace-heuristics", "Workspace Heuristics", "W"),
    ] {
        let body = heuristics_stub(id, title, prefix);
        write_new(&ws.dir.join(zone_dir).join(logical), body.as_bytes())?;
        write_new(&ws.dir.join("local/ratified").join(logical), body.as_bytes())?;
        ratified.insert(logical.into(), hash(body.as_bytes()));
    }
    if !seed::builtin_themes().contains(&o.theme) {
        let bytes = fs::read(&user_theme)?;
        let logical = format!("themes/{}/theme.md", o.theme);
        write_new(&ws.dir.join("local/ratified").join(&logical), &bytes)?;
        ratified.insert(logical, hash(&bytes));
    }
    let version = env!("CARGO_PKG_VERSION").to_string();
    // Release signing lands with packaging (roadmap Step 5); a dev build records that it is unsigned.
    write_lock(&ws.dir.join("base/manifest.lock"), &manifest, &[("release", version.clone()), ("signature", crate::release::lock_signature())])?;

    // config.toml from the template, with this workspace's name, projects and theme.
    let config = render_config(&o.workspace, &o.projects, &o.theme);
    write_new(&ws.dir.join("config.toml"), config.as_bytes())?;
    // The endpoint/access/auth blocks are pinned by hash, and their ratified copy is what the daemon
    // trusts (`specs/009` §5): a live edit has no effect until the operator ratifies it.
    let blocks = access_blocks(&config);
    ratified.insert("config.toml#access".into(), hash(blocks.as_bytes()));
    write_new(&ws.dir.join("local/ratified/config.access.toml"), blocks.as_bytes())?;
    write_lock(&ws.dir.join("local/ratified.lock"), &ratified, &[("release", version), ("ratified_by", "release".into())])?;

    init_operator_home(&o.home)?;
    Ok(ws)
}

fn heuristics_stub(id: &str, title: &str, prefix: &str) -> String {
    format!("---\nid: {id}\ntitle: \"{title}\"\nauthor: operator\ntimestamp: 1970-01-01T00:00:00Z\nsource_type: user_ratified\nconfidence: high\nstatus: active\nmax_rules: 25\nactive_rules: 0\nsource_mission: init\ntags: [heuristics]\n---\n\n# {title} (`[{prefix}-…]`)\n")
}

fn render_config(name: &str, projects: &[PathBuf], theme: &str) -> String {
    let list = projects.iter().map(|p| format!("{:?}", p.to_string_lossy())).collect::<Vec<_>>().join(", ");
    let mut out = String::new();
    for line in seed::CONFIG_TEMPLATE.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("name = ") && !out.contains("[theme]") {
            out.push_str(&format!("name = {:?}\n", name));
        } else if trimmed.starts_with("projects = ") {
            out.push_str(&format!("projects = [{}]\n", list));
        } else if trimmed.starts_with("name = ") {
            out.push_str(&format!("name = {:?}                 # display names, labels and persona voice only (specs/001 §6)\n", theme));
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// Amendment 006-A1: the per-operator, cross-workspace home. Created once; never overwritten.
pub fn init_operator_home(home: &Path) -> Result<()> {
    let op = home.join("operator");
    if op.join("ratified.lock").exists() {
        return Ok(());
    }
    for d in ["core/agents", "skills", "base", "ratified", "proposals", "locks"] {
        fs::create_dir_all(op.join(d))?;
    }
    for r in ROLES.iter() {
        fs::create_dir_all(op.join("memory/agents").join(r))?;
    }
    let profile = "---\nid: operator-profile\ntitle: \"Operator Profile\"\nauthor: operator\ntimestamp: 1970-01-01T00:00:00Z\nsource_type: user_ratified\nconfidence: high\nstatus: active\nsource_mission: init\ntags: [operator, profile]\n---\n\n# Operator Profile\n\n> Your preferences (languages, tools, style, review strictness). Edit with `delphi customize profile`.\n";
    let heur = "---\nid: operator-heuristics\ntitle: \"Operator Heuristics\"\nauthor: operator\ntimestamp: 1970-01-01T00:00:00Z\nsource_type: user_ratified\nconfidence: high\nstatus: active\nmax_rules: 25\nactive_rules: 0\nsource_mission: init\ntags: [operator, heuristics]\n---\n\n# Operator Heuristics (`[O-…]`)\n";
    let mut lock = BTreeMap::new();
    let mut files: Vec<(String, String)> = vec![("profile.md".into(), profile.into()), ("heuristics.md".into(), heur.into())];
    for r in ROLES.iter().filter(|r| **r != "operator") {
        let lessons = format!("---\nid: operator-lessons-{r}\ntitle: \"Operator Lessons: {r}\"\nauthor: operator\ntimestamp: 1970-01-01T00:00:00Z\nsource_type: user_ratified\nconfidence: high\nstatus: active\nmax_rules: 25\nactive_rules: 0\nsource_mission: init\ntags: [operator, lessons, {r}]\n---\n\n# Operator Lessons: `{r}`\n");
        files.push((format!("memory/agents/{}/lessons.md", r), lessons));
    }
    for (name, body) in &files {
        write_new(&op.join(name), body.as_bytes())?;
        write_new(&op.join("ratified").join(name), body.as_bytes())?;
        lock.insert(name.clone(), hash(body.as_bytes()));
    }
    let mut manifest = BTreeMap::new();
    for f in seed::files().iter().filter(|f| f.zone == Zone::Base) {
        write_new(&op.join("base").join(&f.logical), f.bytes)?;
        manifest.insert(f.logical.clone(), hash(f.bytes));
    }
    write_lock(&op.join("base/manifest.lock"), &manifest, &[("release", env!("CARGO_PKG_VERSION").into()), ("signature", crate::release::lock_signature())])?;
    write_lock(&op.join("ratified.lock"), &lock, &[("ratified_by", "init".into())])
}

/// Entries `init_operator_home` ratifies; `doctor` fails if any goes missing.
pub fn operator_required_entries() -> Vec<String> {
    let mut v = vec!["profile.md".to_string(), "heuristics.md".to_string()];
    v.extend(ROLES.iter().filter(|r| **r != "operator").map(|r| format!("memory/agents/{}/lessons.md", r)));
    v
}

fn set_mode(p: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    let _ = fs::set_permissions(p, fs::Permissions::from_mode(mode));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn git_repo(dir: &Path) {
        fs::create_dir_all(dir).unwrap();
        assert!(Command::new("git").args(["init", "-q"]).current_dir(dir).status().unwrap().success());
        fs::write(dir.join("README.md"), "x").unwrap();
    }

    fn snapshot(dir: &Path) -> BTreeMap<String, String> {
        walkdir::WalkDir::new(dir)
            .into_iter()
            .flatten()
            .filter(|e| e.file_type().is_file())
            .map(|e| (e.path().strip_prefix(dir).unwrap().to_string_lossy().to_string(), hash(&fs::read(e.path()).unwrap())))
            .collect()
    }

    // specs/006 §3.1, erratum E1: a working folder that cannot be read falls back to $PWD, then $CLAUDE_PROJECT_DIR, and with
    // neither usable it is an error, never the `default` workspace.
    #[test]
    fn a_deleted_working_folder_resolves_from_pwd_then_the_host_project_dir_or_fails() {
        let t = tempfile::tempdir().unwrap();
        let (pwd, proj) = (t.path().join("pwd"), t.path().join("proj"));
        fs::create_dir_all(&pwd).unwrap();
        fs::create_dir_all(&proj).unwrap();
        let gone = || Err(std::io::Error::new(std::io::ErrorKind::NotFound, "No such file or directory"));
        let env = |pairs: Vec<(&'static str, PathBuf)>| move |k: &str| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| v.to_string_lossy().to_string());
        // A readable working folder wins over both variables.
        assert_eq!(current_dir_with(|| Ok(t.path().to_path_buf()), env(vec![("PWD", pwd.clone())])), Ok(t.path().to_path_buf()));
        // getcwd fails: $PWD first, then $CLAUDE_PROJECT_DIR.
        assert_eq!(current_dir_with(gone, env(vec![("PWD", pwd.clone()), ("CLAUDE_PROJECT_DIR", proj.clone())])), Ok(pwd.clone()));
        assert_eq!(current_dir_with(gone, env(vec![("CLAUDE_PROJECT_DIR", proj.clone())])), Ok(proj.clone()));
        // A $PWD that is gone too, relative or a file is skipped.
        assert_eq!(current_dir_with(gone, env(vec![("PWD", t.path().join("deleted")), ("CLAUDE_PROJECT_DIR", proj.clone())])), Ok(proj.clone()));
        assert_eq!(current_dir_with(gone, env(vec![("PWD", PathBuf::from("rel")), ("CLAUDE_PROJECT_DIR", proj.clone())])), Ok(proj.clone()));
        fs::write(t.path().join("file"), "x").unwrap();
        assert_eq!(current_dir_with(gone, env(vec![("PWD", t.path().join("file"))])), Err(CWD_GONE.to_string()));
        // Neither set: an error that says what happened and what to do, not a silent `default`.
        let e = current_dir_with(gone, env(vec![])).unwrap_err();
        assert!(e.contains("no longer exists") && e.contains("start the host session again"), "{e}");
    }

    // specs/006 §2.2 item 3 (amendment 2026-11-21): an empty DELPHI_HOME is unset, as in install.sh.
    #[test]
    fn empty_delphi_home_falls_back_to_the_default() {
        let user = Some("/u".to_string());
        assert_eq!(resolve_home(None, Some(String::new()), user.clone()), PathBuf::from("/u/.delphi"));
        assert_eq!(resolve_home(None, None, user.clone()), PathBuf::from("/u/.delphi"));
        assert_eq!(resolve_home(None, Some("/d".into()), user.clone()), PathBuf::from("/d"));
        assert_eq!(resolve_home(Some("/flag"), Some("/d".into()), user), PathBuf::from("/flag"));
    }

    // specs/006 §6 test 6 (layout and clean project part; doctor part in doctor.rs)
    #[test]
    fn init_seeds_home_and_never_touches_project() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let proj = t.path().join("proj");
        git_repo(&proj);
        let before = snapshot(&proj);
        let ws = init(&InitOptions { home: home.clone(), workspace: "w".into(), projects: vec![proj.clone()], theme: "greek".into() }).unwrap();
        for p in ["base/GOVERNANCE.md", "base/manifest.lock", "team/REVIEW.md", "base/context/heuristics.md", "team/context/team-heuristics.md", "local/heuristics.md", "local/ratified/heuristics.md", "local/ratified.lock", "local/ratified/GOVERNANCE.md", "local/memory/agents/builder/lessons.md", "config.toml"] {
            assert!(ws.dir.join(p).exists(), "missing {}", p);
        }
        for p in ["operator/profile.md", "operator/heuristics.md", "operator/ratified.lock", "operator/base/agents/builder/AGENT.md", "operator/memory/agents/builder/lessons.md", "operator/ratified/memory/agents/builder/lessons.md"] {
            assert!(home.join(p).exists(), "missing {}", p);
        }
        assert_eq!(before, snapshot(&proj), "init must not modify the project repo");
        let lock = read_lock(&ws.dir.join("local/ratified.lock")).unwrap();
        assert!(lock.contains_key("agents/red-team/AGENT.md") && lock.contains_key("themes/greek/theme.md") && lock.contains_key("config.toml#access"));
        assert_eq!(hash(&fs::read(ws.dir.join("local/ratified/config.access.toml")).unwrap()), lock["config.toml#access"], "the trusted copy matches its pin");
        assert!(lock.contains_key("context/team-heuristics.md") && lock.contains_key("heuristics.md"));
        assert!(!ws.dir.join("team/context/heuristics.md").exists(), "release heuristics belong in base/ (006-A2)");
        assert!(init(&InitOptions { home: home.clone(), workspace: "w".into(), projects: vec![], theme: "greek".into() }).is_err());
        assert!(init(&InitOptions { home, workspace: "x".into(), projects: vec![], theme: "nope".into() }).is_err());
    }

    // specs/006 §6 test 9
    #[test]
    fn workspace_resolution() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let proj = t.path().join("proj");
        git_repo(&proj);
        fs::create_dir_all(proj.join("src/deep")).unwrap();
        assert_eq!(resolve_workspace(&home, &proj.join("src/deep"), None), Resolve::NoneRegistered(fs::canonicalize(&proj).unwrap()));
        init(&InitOptions { home: home.clone(), workspace: "a".into(), projects: vec![proj.clone()], theme: "greek".into() }).unwrap();
        assert_eq!(resolve_workspace(&home, &proj.join("src/deep"), None), Resolve::Found("a".into()));
        init(&InitOptions { home: home.clone(), workspace: "b".into(), projects: vec![proj.clone()], theme: "greek".into() }).unwrap();
        assert_eq!(resolve_workspace(&home, &proj, None), Resolve::Ambiguous(vec!["a".into(), "b".into()]));
        assert_eq!(resolve_workspace(&home, &proj, Some("b".into())), Resolve::Found("b".into()));
        assert_eq!(resolve_workspace(&home, t.path(), None), Resolve::NotInGitRepo);
    }

    /// specs/058 A11 AC-20 (R5), the parts S1's reader and writer close: a dangling `.delphi-project` link makes `register` refuse and
    /// create nothing through it, and `clone` replaces a marker hardlinked to the original project's by rename, leaving that one intact.
    #[test]
    fn register_refuses_a_linked_marker_and_clone_never_writes_through_a_hardlink() {
        let t = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(t.path()).unwrap();
        let home = base.join("home");
        let (p, linked) = (base.join("p"), base.join("linked"));
        fs::create_dir_all(&p).unwrap();
        fs::create_dir_all(&linked).unwrap();
        let ws = init(&InitOptions { home, workspace: "a".into(), projects: vec![], theme: "greek".into() }).unwrap();
        std::os::unix::fs::symlink(base.join("target-of-link"), linked.join(".delphi-project")).unwrap();
        let before = fs::read(registry_path(&ws.dir)).ok();
        let e = register_project(&ws.dir, &linked).unwrap_err().to_string();
        assert!(e.contains("symbolic link"), "{e}");
        assert!(!base.join("target-of-link").exists(), "nothing was written through the link");
        assert_eq!(fs::read(registry_path(&ws.dir)).ok(), before, "nor registered");
        let rec = register_project(&ws.dir, &p).unwrap();
        let original = fs::read(p.join(".delphi-project")).unwrap();
        let copy = base.join("copy");
        fs::create_dir_all(&copy).unwrap();
        fs::hard_link(p.join(".delphi-project"), copy.join(".delphi-project")).unwrap();
        assert!(marker_id(&copy).unwrap_err().to_string().contains("hardlinked"), "the reader reports a hardlinked marker");
        let cloned = clone_project(&ws.dir, &copy).unwrap();
        assert_ne!(cloned.project_id, rec.project_id);
        assert_eq!(fs::read(p.join(".delphi-project")).unwrap(), original, "the original project's marker is byte-identical");
        assert_eq!(marker_id(&copy).unwrap().as_deref(), Some(cloned.project_id.as_str()));
    }

    /// specs/058 A11 AC-1 (R1): a marker never selects a workspace. From a moved, copied, planted or malformed-marker folder,
    /// `resolve_workspace` returns exactly what it returns with the marker removed, with and without an explicit workspace.
    #[test]
    fn a_project_marker_never_changes_which_workspace_is_selected() {
        let t = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(t.path()).unwrap();
        let home = base.join("home");
        let (p, q) = (base.join("p"), base.join("q"));
        fs::create_dir_all(&p).unwrap();
        fs::create_dir_all(&q).unwrap();
        init(&InitOptions { home: home.clone(), workspace: "a".into(), projects: vec![p.clone()], theme: "greek".into() }).unwrap();
        init(&InitOptions { home: home.clone(), workspace: "b".into(), projects: vec![q.clone()], theme: "greek".into() }).unwrap();
        let qa = register_project(&home.join("workspaces/b"), &q).unwrap();
        let gone_id = "dddddddddddddddddddddddddddddddd";
        let folders = [base.join("moved"), base.join("copy"), p.join("vendor/planted"), base.join("malformed")];
        for f in &folders {
            fs::create_dir_all(f.join("src")).unwrap();
        }
        delphi_core::project_marker::write(&folders[0], gone_id).unwrap();
        delphi_core::project_marker::write(&folders[1], &qa.project_id).unwrap();
        delphi_core::project_marker::write(&folders[2], &qa.project_id).unwrap();
        fs::write(folders[3].join(".delphi-project"), "{oops").unwrap();
        for f in &folders {
            for cwd in [f.clone(), f.join("src")] {
                let with: Vec<Resolve> = [None, Some("b".to_string()), Some("a".to_string())].into_iter().map(|e| resolve_workspace(&home, &cwd, e)).collect();
                let marker = f.join(".delphi-project");
                let saved = fs::read(&marker).unwrap();
                fs::remove_file(&marker).unwrap();
                let without: Vec<Resolve> = [None, Some("b".to_string()), Some("a".to_string())].into_iter().map(|e| resolve_workspace(&home, &cwd, e)).collect();
                fs::write(&marker, saved).unwrap();
                assert_eq!(with, without, "{}", cwd.display());
            }
        }
        assert_eq!(resolve_workspace(&home, &folders[2], None), Resolve::Found("a".into()), "the planted marker inside a's project names b's: a is still selected");
    }

    #[test]
    fn directory_projects_resolve_without_git_and_nested_projects_take_precedence() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let parent = t.path().join("parent");
        let child = parent.join("child");
        fs::create_dir_all(child.join("src")).unwrap();
        fs::create_dir_all(parent.join("docs")).unwrap();
        let parent_ws = init(&InitOptions { home: home.clone(), workspace: "parent-ws".into(), projects: vec![parent.clone()], theme: "greek".into() }).unwrap();
        let child_ws = init(&InitOptions { home: home.clone(), workspace: "child-ws".into(), projects: vec![child.clone()], theme: "greek".into() }).unwrap();
        register_project(&parent_ws.dir, &parent).unwrap();
        register_project(&child_ws.dir, &child).unwrap();
        assert_eq!(resolve_workspace(&home, &child.join("src"), None), Resolve::Found("child-ws".into()));
        assert_eq!(resolve_workspace(&home, &parent.join("docs"), None), Resolve::Found("parent-ws".into()));
        assert_eq!(resolve_workspace(&home, t.path(), None), Resolve::NotInGitRepo);
    }

    #[test]
    fn project_registration_marker_and_registry_agree() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let root = t.path().join("plain-folder");
        fs::create_dir_all(root.join("nested")).unwrap();
        let ws = init(&InitOptions { home: home.clone(), workspace: "default".into(), projects: vec![], theme: "greek".into() }).unwrap();
        add_project_path(&ws.dir, &root).unwrap();
        let record = register_project(&ws.dir, &root).unwrap();
        let marker: serde_json::Value = serde_json::from_slice(&fs::read(root.join(".delphi-project")).unwrap()).unwrap();
        assert_eq!(marker["project_id"].as_str(), Some(record.project_id.as_str()));
        assert_eq!(project_records(&ws.dir).unwrap(), vec![record.clone()]);
        assert_eq!(resolve_workspace(&home, &root.join("nested"), None), Resolve::Found("default".into()));
    }

    /// `specs/115` §2 item 2: the flag is set by name or id, survives every later write of the list, is refused for an unknown or a
    /// shared name, and an entry that never had it stays as it was written.
    #[test]
    fn the_private_flag_is_set_by_name_kept_by_later_writes_and_refused_when_the_name_is_not_one_project() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let (alpha, beta, twin) = (t.path().join("alpha"), t.path().join("beta"), t.path().join("x/alpha"));
        for d in [&alpha, &beta, &twin] {
            fs::create_dir_all(d).unwrap();
        }
        let ws = init(&InitOptions { home, workspace: "default".into(), projects: vec![], theme: "greek".into() }).unwrap();
        let a = register_project(&ws.dir, &alpha).unwrap();
        let b = register_project(&ws.dir, &beta).unwrap();
        assert!(!a.private && !fs::read_to_string(registry_path(&ws.dir)).unwrap().contains("\"private\""), "no project is private from the start, and the key is not written");
        let (rec, changed) = set_project_private(&ws.dir, "ALPHA", true).unwrap();
        assert!(rec.private && changed && rec.project_id == a.project_id);
        assert!(!set_project_private(&ws.dir, "alpha", true).unwrap().1, "setting it again changes nothing");
        // Another write of the list (a new registration) keeps the flag.
        let c = register_project(&ws.dir, &twin).unwrap();
        let by_id = |id: &str| project_records(&ws.dir).unwrap().into_iter().find(|r| r.project_id == id).unwrap();
        assert!(by_id(&a.project_id).private && !by_id(&b.project_id).private && !by_id(&c.project_id).private);
        // Two projects now share the name `alpha`: the name is refused and the id decides.
        let err = set_project_private(&ws.dir, "alpha", false).unwrap_err().to_string();
        assert!(err.contains("2 projects are named") && by_id(&a.project_id).private, "{err}");
        assert!(set_project_private(&ws.dir, &a.project_id, false).unwrap().1 && !by_id(&a.project_id).private);
        assert!(set_project_private(&ws.dir, "gamma", true).unwrap_err().to_string().contains("no project named"));
        // The engine reads the same flag (`scope::project_entries`).
        set_project_private(&ws.dir, "beta", true).unwrap();
        let seen: Vec<(String, bool)> = delphi_engine::scope::project_entries(&ws.dir).into_iter().map(|e| (e.id.as_str().to_string(), e.private)).collect();
        assert!(seen.contains(&(b.project_id.clone(), true)) && seen.contains(&(a.project_id.clone(), false)), "{seen:?}");
    }

    #[test]
    fn relink_updates_registry_and_path_resolution_after_move() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let root = t.path().join("old-root");
        fs::create_dir_all(&root).unwrap();
        let ws = init(&InitOptions { home: home.clone(), workspace: "default".into(), projects: vec![root.clone()], theme: "greek".into() }).unwrap();
        let record = register_project(&ws.dir, &root).unwrap();
        let moved = t.path().join("new-root");
        fs::rename(&root, &moved).unwrap();
        fs::create_dir_all(moved.join("src")).unwrap();
        let moved_c = fs::canonicalize(&moved).unwrap();
        let b = crate::relink::bind(&home, "default", &record.project_id, &moved_c, false).unwrap();
        crate::relink::relink_commit(&home, &b).unwrap();
        assert_eq!(project_records(&ws.dir).unwrap()[0].root, fs::canonicalize(&moved).unwrap());
        assert_eq!(resolve_workspace(&home, &moved.join("src"), None), Resolve::Found("default".into()));
    }

    #[test]
    fn clone_project_gets_a_distinct_identity() {
        let t = tempfile::tempdir().unwrap();
        let home = t.path().join("home");
        let root = t.path().join("original");
        fs::create_dir_all(&root).unwrap();
        let ws = init(&InitOptions { home, workspace: "default".into(), projects: vec![root.clone()], theme: "greek".into() }).unwrap();
        let original = register_project(&ws.dir, &root).unwrap();
        let clone = t.path().join("copy");
        fs::create_dir_all(&clone).unwrap();
        fs::copy(root.join(".delphi-project"), clone.join(".delphi-project")).unwrap();
        let independent = clone_project(&ws.dir, &clone).unwrap();
        assert_ne!(original.project_id, independent.project_id);
        assert_eq!(project_records(&ws.dir).unwrap().len(), 2);
    }

    #[test]
    fn protection_is_case_insensitive() {
        assert!(is_protected("skills/custom/s/SCRIPTS/evil.sh") && is_protected("Agents/scout/agent.MD") && is_protected("governance.md"));
        assert!(!is_protected("context/domains/a.md"));
    }

    #[test]
    fn config_render_keeps_theme_and_sets_projects() {
        let c = render_config("w", &[PathBuf::from("/tmp/p")], "greek");
        let v: toml::Value = toml::from_str(&c).unwrap();
        assert_eq!(v["workspace"]["name"].as_str(), Some("w"));
        assert_eq!(v["workspace"]["projects"][0].as_str(), Some("/tmp/p"));
        assert_eq!(v["theme"]["name"].as_str(), Some("greek"));
    }
}

#[cfg(test)]
#[path = "pack_size_tests.rs"]
mod pack_size_tests;
