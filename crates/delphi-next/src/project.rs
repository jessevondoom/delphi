//! The project file (`.delphi-project`) and the library's project registry (`.local/projects.toml`) (LIB-18, LIB-19).

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const FILE: &str = ".delphi-project";
pub const MAX_FILE_BYTES: usize = 4096;
pub const UNFILED: &str = "unfiled";
pub const NO_ORGANISATION: &str = "none";
pub const REGISTRY: &str = ".local/projects.toml";
pub const REGISTRY_LOCK: &str = ".local/projects.lock";

/// What this folder is in relation to the library's projects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    None,
    Known {
        id: String,
        name: String,
        folder: PathBuf,
        separate: bool,
    },
    Copy {
        id: String,
        name: String,
        folder: PathBuf,
        separate: bool,
        other: PathBuf,
    },
    Unknown {
        id: String,
        name: String,
        folder: PathBuf,
        separate: bool,
    },
    Unreadable {
        path: PathBuf,
        why: String,
    },
}

/// Delphi 0.7 wrote its own `.delphi-project`, in JSON. It is named, never moved or changed here.
const OLD_MARKER: &str = "it was written by Delphi 0.7, which 0.8 does not read";

impl Place {
    /// The exact status line (`S`) printed by `status`, session start, and unsettled write refusals.
    pub fn status_line(&self) -> String {
        match self {
            Place::None => "project: none; findings and sources saved here go to unfiled".into(),
            Place::Known { id, name, .. } => format!("project: {name} ({id})"),
            Place::Copy { id, name, other, .. } => {
                format!("project: {name} ({id}), a copy of {}; nothing is saved until this is settled", other.display())
            }
            Place::Unknown { id, name, .. } => {
                format!("project: {name} ({id}), not in this library: its earlier records are elsewhere; nothing is saved until it is taken in")
            }
            Place::Unreadable { path, why } => {
                format!("project: {} cannot be read: {why}; nothing is saved", path.display())
            }
        }
    }

    /// The exact `next:` line for this case.
    pub fn next(&self) -> String {
        match self {
            Place::None => "run `delphi project start` in the folder this work lives in".into(),
            Place::Known { .. } => "run `delphi library search <words>`".into(),
            Place::Copy { id, .. } => {
                format!("ask the operator: the same project, `delphi project start --as {id}`; a new one, `delphi project start --new`")
            }
            Place::Unknown { .. } => "run `delphi project start`".into(),
            Place::Unreadable { why, .. } if why == OLD_MARKER => {
                "ask the operator; then `mv -n .delphi-project .delphi-project.old` in that folder and `delphi project start` (Delphi 0.7 no longer knows the folder until it is moved back)".into()
            }
            Place::Unreadable { .. } => "fix or remove that file".into(),
        }
    }

    /// Whether writes must be refused until the operator settles this folder.
    pub fn is_unsettled(&self) -> bool {
        matches!(self, Place::Copy { .. } | Place::Unknown { .. } | Place::Unreadable { .. })
    }

    /// The section id read commands use for this folder.
    pub fn section_id(&self) -> &str {
        match self {
            Place::Known { id, .. } | Place::Copy { id, .. } => id.as_str(),
            Place::None | Place::Unknown { .. } | Place::Unreadable { .. } => UNFILED,
        }
    }

    /// The project file of Delphi 0.8 when it is there and cannot be read: what it says of the organisation is not known. Delphi 0.7's names none.
    pub fn broken(&self) -> Option<(&Path, &str)> {
        match self {
            Place::Unreadable { path, why } if why != OLD_MARKER => Some((path.as_path(), why.as_str())),
            _ => None,
        }
    }

    /// The canonicalized folder holding `.delphi-project`, when one was found.
    pub fn folder(&self) -> Option<&Path> {
        match self {
            Place::Known { folder, .. } | Place::Copy { folder, .. } | Place::Unknown { folder, .. } => Some(folder.as_path()),
            Place::Unreadable { path, .. } => path.parent(),
            Place::None => None,
        }
    }
}

/// One parsed `.delphi-project` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectFile {
    pub id: String,
    pub name: String,
    pub separate: bool,
    /// The organisation this work is for (LAYER-13): a bundle's name, or [`NO_ORGANISATION`].
    pub organisation: Option<String>,
    /// Whether index-note auto-rewrite is enabled (LIB-18, LIB-20); defaults to enabled when absent.
    pub index_note: Option<bool>,
    /// Team ids this project opts in to for `share publish` sweeps (SHARE-14).
    pub share_teams: Vec<String>,
    /// Publishing mode: `"sweep"` (default) or `"manual"` (SHARE-14).
    pub share_mode: Option<String>,
    /// Explicit relative POSIX Markdown file paths allowed in `docs/` projection (SHARE-14, SHARE-15).
    pub share_docs: Vec<String>,
}

/// One `[projects.<id>]` entry in `.local/projects.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub separate: bool,
    pub folders: Vec<PathBuf>,
}

/// The library's `.local/projects.toml` registry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registry {
    pub library: String,
    pub projects: BTreeMap<String, Entry>,
}

#[derive(Debug, Clone, Default)]
pub struct StartOptions {
    pub name: Option<String>,
    pub separate: bool,
    pub new: bool,
    pub as_id: Option<String>,
    pub organisation: Option<String>,
    pub minimal: bool,
}

#[derive(Debug, Clone)]
pub struct Started {
    pub id: String,
    pub name: String,
    pub separate: bool,
    pub folder: PathBuf,
    pub section: PathBuf,
    pub verdict: &'static str,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Refused {
    pub detail: String,
    pub next: String,
}

impl Refused {
    fn new(detail: impl Into<String>, next: impl Into<String>) -> Self {
        Self { detail: detail.into(), next: next.into() }
    }
}

struct Lock {
    file: File,
}

impl Drop for Lock {
    fn drop(&mut self) {
        unsafe extern "C" {
            fn flock(fd: i32, operation: i32) -> i32;
        }
        // SAFETY: the descriptor stays open for this lock's lifetime.
        let _ = unsafe { flock(self.file.as_raw_fd(), 8) };
    }
}

fn lock_registry(library_root: &Path) -> Result<Lock, String> {
    let path = library_root.join(REGISTRY_LOCK);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    if !crate::wait::lock(&file, "waiting for another session to finish with the project list", Duration::from_secs(5)) {
        return Err("the project registry is busy".into());
    }
    Ok(Lock { file })
}

pub(crate) fn atomic_write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    atomic_write_if(path, bytes, || Ok(()))
}

/// The same, with a last check once the new file is whole and synced, just before it takes the place of the old: when that says no, nothing is replaced.
pub(crate) fn atomic_write_if(path: &Path, bytes: &[u8], last: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let dir = path.parent().ok_or_else(|| format!("cannot write {}", path.display()))?;
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into());
    let nonce = crate::messaging::random_hex(6)?;
    let tmp = dir.join(format!(".{name}.{}.{}.tmp", std::process::id(), nonce));
    let mut f = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp)
        .map_err(|e| format!("cannot create {}: {e}", tmp.display()))?;
    // A file that was there keeps its permissions.
    if let Ok(was) = std::fs::metadata(path) {
        let _ = std::fs::set_permissions(&tmp, was.permissions());
    }
    let result = f
        .write_all(bytes)
        .and_then(|_| f.sync_all())
        .map_err(|e| format!("cannot write {}: {e}", tmp.display()))
        .and_then(|_| last())
        .and_then(|_| std::fs::rename(&tmp, path).map_err(|e| format!("cannot replace {}: {e}", path.display())));
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

pub(crate) fn toml_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\u{08}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{0c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `[a-z0-9][a-z0-9-]{0,59}` and not `unfiled`.
pub fn valid_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    if bytes.is_empty() || bytes.len() > 60 || id == UNFILED {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_lowercase() || first.is_ascii_digit()) {
        return false;
    }
    bytes.iter().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// One line of 1 to 80 characters, none a control character.
pub fn valid_name(name: &str) -> Result<(), String> {
    if name.chars().any(|c| c.is_control() || matches!(c, '\u{2028}' | '\u{2029}')) {
        return Err("name must be one line with no control characters".into());
    }
    let count = name.chars().count();
    if count == 0 || name.trim().is_empty() {
        return Err("name must not be empty".into());
    }
    if count > 80 {
        return Err("name must be at most 80 characters".into());
    }
    Ok(())
}

/// Read and validate one `.delphi-project` file.
pub fn read_project_file(path: &Path) -> Result<ProjectFile, String> {
    let meta = std::fs::metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("not a regular file".into());
    }
    if meta.len() > MAX_FILE_BYTES as u64 {
        return Err("file is larger than 4 KiB".into());
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|f| f.take((MAX_FILE_BYTES + 1) as u64).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    if bytes.len() > MAX_FILE_BYTES {
        return Err("file is larger than 4 KiB".into());
    }
    let text = String::from_utf8(bytes).map_err(|_| "not valid UTF-8".to_string())?;
    let table: toml::Table = text.parse().map_err(|e: toml::de::Error| e.message().to_string())?;
    let id = table
        .get("id")
        .and_then(toml::Value::as_str)
        .ok_or_else(|| "missing `id`".to_string())?;
    if !valid_id(id) {
        return Err(format!("id `{id}` is not allowed"));
    }
    let name = table
        .get("name")
        .and_then(toml::Value::as_str)
        .ok_or_else(|| "missing `name`".to_string())?;
    valid_name(name)?;
    let separate = match table.get("separate") {
        Some(v) => v.as_bool().ok_or_else(|| "`separate` must be true or false".to_string())?,
        None => false,
    };
    let organisation = match table.get("organisation") {
        None => None,
        Some(v) => Some(v.as_str().filter(|n| !n.contains('@') && delphi_layers::is_bundle_dir(n)).ok_or("`organisation` must be the name of an installed bundle, or \"none\"")?.to_string()),
    };
    let index_note = match table.get("index_note") {
        None => None,
        Some(v) => Some(v.as_bool().ok_or_else(|| "`index_note` must be true or false".to_string())?),
    };
    let share_teams = match table.get("share_teams") {
        None => Vec::new(),
        Some(v) => {
            let list = v.as_array().ok_or("`share_teams` must be a list of team slugs")?;
            let mut out = Vec::with_capacity(list.len());
            for item in list {
                let s = item.as_str().ok_or("`share_teams` must be a list of team slugs")?;
                if !delphi_xenia::is_slug(s, 32) {
                    return Err(format!("`share_teams` entry `{s}` is not a valid team slug"));
                }
                if !out.iter().any(|x| x == s) {
                    out.push(s.to_string());
                }
            }
            out
        }
    };
    let share_mode = match table.get("share_mode") {
        None => None,
        Some(v) => {
            let s = v.as_str().ok_or("`share_mode` must be \"sweep\" or \"manual\"")?;
            if s != "sweep" && s != "manual" {
                return Err("`share_mode` must be \"sweep\" or \"manual\"".into());
            }
            Some(s.to_string())
        }
    };
    let share_docs = match table.get("share_docs") {
        None => Vec::new(),
        Some(v) => {
            let list = v.as_array().ok_or("`share_docs` must be a list of relative Markdown paths")?;
            let mut out = Vec::with_capacity(list.len());
            for item in list {
                let s = item.as_str().ok_or("`share_docs` must be a list of relative Markdown paths")?;
                validate_share_doc_path(s)?;
                if !out.iter().any(|x| x == s) {
                    out.push(s.to_string());
                }
            }
            out
        }
    };
    Ok(ProjectFile { id: id.to_string(), name: name.to_string(), separate, organisation, index_note, share_teams, share_mode, share_docs })
}

/// Validate one `share_docs` entry (SHARE-14): explicit relative POSIX `.md` file path, no globs, no `..`, no hidden components.
pub fn validate_share_doc_path(rel: &str) -> Result<(), String> {
    if rel.is_empty() || rel.starts_with('/') || rel.contains('\\') || rel.contains(char::is_control) {
        return Err(format!("`share_docs` path `{rel}` must be a relative POSIX path"));
    }
    if rel.contains(['*', '?', '[', ']']) {
        return Err(format!("`share_docs` path `{rel}` cannot contain globs in v1"));
    }
    if !rel.ends_with(".md") {
        return Err(format!("`share_docs` path `{rel}` must be a .md file"));
    }
    for part in rel.split('/') {
        if part.is_empty() || part == "." || part == ".." || part.starts_with('.') {
            return Err(format!("`share_docs` path `{rel}` has a forbidden component `{part}`"));
        }
    }
    Ok(())
}

/// Whether index-note auto-rewrite is disabled for `folder` (`index_note = false` in `.delphi-project`) (LIB-18, LIB-20).
/// Defaults to `false` (enabled) when the key is absent or the file cannot be read.
pub fn index_note_disabled(folder: &Path) -> bool {
    read_project_file(&folder.join(FILE)).ok().is_some_and(|pf| pf.index_note == Some(false))
}

fn write_project_file(folder: &Path, pf: &ProjectFile) -> Result<(), String> {
    let toml_list = |items: &[String]| format!("[{}]", items.iter().map(|s| toml_string(s)).collect::<Vec<_>>().join(", "));
    let organisation = pf.organisation.as_ref().map(|o| format!("organisation = {}\n", toml_string(o))).unwrap_or_default();
    let index_note = pf.index_note.map(|v| format!("index_note = {v}\n")).unwrap_or_default();
    let share_teams = if !pf.share_teams.is_empty() {
        format!("share_teams = {}\n", toml_list(&pf.share_teams))
    } else {
        String::new()
    };
    let share_mode = pf.share_mode.as_ref().map(|m| format!("share_mode = {}\n", toml_string(m))).unwrap_or_default();
    let share_docs = if !pf.share_docs.is_empty() {
        format!("share_docs = {}\n", toml_list(&pf.share_docs))
    } else {
        String::new()
    };
    let text = format!(
        "id = {}\nname = {}\nseparate = {}\n{organisation}{index_note}{share_teams}{share_mode}{share_docs}",
        toml_string(&pf.id),
        toml_string(&pf.name),
        pf.separate,
    );
    if text.len() > MAX_FILE_BYTES {
        return Err(format!("{FILE} would exceed {MAX_FILE_BYTES} bytes"));
    }
    atomic_write(&folder.join(FILE), text.as_bytes())
}

fn read_registry(library_root: &Path) -> Result<Option<Registry>, String> {
    let path = library_root.join(REGISTRY);
    match std::fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
        Ok(_) => {}
    }
    let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let table: toml::Table = text
        .parse()
        .map_err(|e: toml::de::Error| format!("cannot read {}: {}", path.display(), e.message()))?;
    let library = table
        .get("library")
        .and_then(toml::Value::as_str)
        .filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
        .ok_or_else(|| format!("cannot read {}: missing or invalid `library`", path.display()))?
        .to_string();
    let mut projects = BTreeMap::new();
    if let Some(raw_projects) = table.get("projects") {
        let map = raw_projects
            .as_table()
            .ok_or_else(|| format!("cannot read {}: `projects` must be a table", path.display()))?;
        for (id, val) in map {
            if !valid_id(id) {
                return Err(format!("cannot read {}: invalid project id `{id}`", path.display()));
            }
            let row = val
                .as_table()
                .ok_or_else(|| format!("cannot read {}: `projects.{id}` must be a table", path.display()))?;
            let name = row
                .get("name")
                .and_then(toml::Value::as_str)
                .ok_or_else(|| format!("cannot read {}: `projects.{id}.name` is missing", path.display()))?;
            valid_name(name).map_err(|e| format!("cannot read {}: `projects.{id}.name`: {e}", path.display()))?;
            let separate = row
                .get("separate")
                .and_then(toml::Value::as_bool)
                .ok_or_else(|| format!("cannot read {}: `projects.{id}.separate` must be true or false", path.display()))?;
            let raw_folders = row
                .get("folders")
                .and_then(toml::Value::as_array)
                .ok_or_else(|| format!("cannot read {}: `projects.{id}.folders` must be a list", path.display()))?;
            let mut folders = Vec::with_capacity(raw_folders.len());
            for f in raw_folders {
                let s = f
                    .as_str()
                    .ok_or_else(|| format!("cannot read {}: `projects.{id}.folders` must hold strings", path.display()))?;
                folders.push(PathBuf::from(s));
            }
            projects.insert(id.clone(), Entry { name: name.to_string(), separate, folders });
        }
    }
    Ok(Some(Registry { library, projects }))
}

/// Load the registry if present, returning an empty one when absent and an error when unreadable.
pub fn load_registry(library_root: &Path) -> Result<Registry, String> {
    Ok(read_registry(library_root)?.unwrap_or(Registry { library: String::new(), projects: BTreeMap::new() }))
}

fn load_or_init_registry(library_root: &Path) -> Result<Registry, String> {
    match read_registry(library_root)? {
        Some(reg) => Ok(reg),
        None => Ok(Registry { library: crate::messaging::random_hex(3)?, projects: BTreeMap::new() }),
    }
}

fn write_registry(library_root: &Path, reg: &Registry) -> Result<(), String> {
    let mut out = format!("library = {}\n", toml_string(&reg.library));
    for (id, entry) in &reg.projects {
        out.push('\n');
        out.push_str(&format!("[projects.{id}]\n"));
        out.push_str(&format!("name = {}\n", toml_string(&entry.name)));
        out.push_str(&format!("separate = {}\n", entry.separate));
        let folders: Vec<String> = entry.folders.iter().map(|p| toml_string(&p.to_string_lossy())).collect();
        out.push_str(&format!("folders = [{}]\n", folders.join(", ")));
    }
    atomic_write(&library_root.join(REGISTRY), out.as_bytes())
}

// ---- git helpers ----

pub(crate) struct GitInfo {
    pub(crate) root: PathBuf,
    common_dir: PathBuf,
    /// Present when `root` is a linked worktree whose main checkout differs from `root`.
    pub(crate) main_root: Option<PathBuf>,
}

fn common_from_git_dir(git_dir: &Path) -> Result<PathBuf, String> {
    let git_dir = git_dir.canonicalize().map_err(|e| format!("cannot resolve git directory: {e}"))?;
    let common = git_dir.join("commondir");
    if !common.is_file() {
        return Ok(git_dir);
    }
    let rel = std::fs::read_to_string(&common).map_err(|e| format!("cannot read {}: {e}", common.display()))?;
    let path = PathBuf::from(rel.trim());
    (if path.is_absolute() { path } else { git_dir.join(path) })
        .canonicalize()
        .map_err(|e| format!("cannot resolve git common directory: {e}"))
}

pub(crate) fn git_info(start: &Path) -> Result<GitInfo, String> {
    let mut dir = start.canonicalize().map_err(|e| format!("cannot resolve project: {e}"))?;
    loop {
        let dot = dir.join(".git");
        if dot.is_dir() {
            let common_dir = common_from_git_dir(&dot)?;
            return Ok(GitInfo { root: dir, common_dir, main_root: None });
        }
        if dot.is_file() {
            let text = std::fs::read_to_string(&dot).map_err(|e| format!("cannot read {}: {e}", dot.display()))?;
            let rel = text
                .trim()
                .strip_prefix("gitdir: ")
                .ok_or_else(|| format!("{} is not a gitdir pointer", dot.display()))?;
            let git_dir = if Path::new(rel).is_absolute() { PathBuf::from(rel) } else { dir.join(rel) };
            let common_dir = common_from_git_dir(&git_dir)?;
            let is_worktree = git_dir.canonicalize().is_ok_and(|g| g.join("commondir").is_file());
            let main_root = if is_worktree && common_dir.file_name() == Some(OsStr::new(".git")) {
                common_dir.parent().map(Path::to_path_buf).filter(|p| p != &dir && p.is_dir())
            } else {
                None
            };
            return Ok(GitInfo { root: dir, common_dir, main_root });
        }
        if !dir.pop() {
            return Err("messaging needs a project inside a git repository".into());
        }
    }
}

/// The file a command names: from the folder it runs in, else from the project's own, from which the commands we print name it.
pub(crate) fn file_from(here: &Path, project: &Path, given: &str) -> Option<PathBuf> {
    [here, project].iter().find_map(|f| f.join(given).canonicalize().ok().filter(|p| p.is_file()))
}

pub(crate) fn git_root(start: &Path) -> Option<PathBuf> {
    git_info(start).ok().map(|g| g.root)
}

/// The repository a folder is in, and where under its checkout: equal for the same folder of two worktrees.
fn worktree_place(folder: &Path) -> Option<(PathBuf, PathBuf)> {
    let real = folder.canonicalize().ok()?;
    let git = git_info(&real).ok()?;
    let under = real.strip_prefix(&git.root).ok()?.to_path_buf();
    Some((git.common_dir, under))
}

// ---- finding and classifying ----

fn home_dir() -> Option<PathBuf> {
    let raw = std::env::var_os("HOME").filter(|v| !v.is_empty()).map(PathBuf::from)?;
    Some(raw.canonicalize().unwrap_or(raw))
}

pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    a.canonicalize().unwrap_or_else(|_| a.to_path_buf()) == b.canonicalize().unwrap_or_else(|_| b.to_path_buf())
}

/// The organisation a project's file names, from the first folder that still holds the project.
pub(crate) fn organisation_of(entry: &Entry, id: &str) -> Option<String> {
    entry.folders.iter().filter_map(|f| read_project_file(&f.join(FILE)).ok()).find(|pf| pf.id == id)?.organisation
}

fn folder_holds_id(dir: &Path, id: &str) -> bool {
    read_project_file(&dir.join(FILE)).is_ok_and(|pf| pf.id == id)
}

fn effective_separate_with(entry: &Entry, id: &str, current: Option<&ProjectFile>) -> bool {
    let mut any_readable = false;
    if let Some(pf) = current {
        any_readable = true;
        if pf.separate {
            return true;
        }
    }
    for f in &entry.folders {
        if let Ok(pf) = read_project_file(&f.join(FILE)) {
            if pf.id == id {
                any_readable = true;
                if pf.separate {
                    return true;
                }
            }
        }
    }
    if any_readable { false } else { entry.separate }
}

fn effective_separate(entry: &Entry, id: &str) -> bool {
    effective_separate_with(entry, id, None)
}

/// Walk from `folder` (resolved) up to the git root; then, in a linked worktree, the main checkout's root; then on upward.
/// Never inspects the home folder or a disk's root.
fn find_project_dir(folder: &Path) -> Option<PathBuf> {
    let real = folder.canonicalize().ok()?;
    let home = home_dir();
    let is_stop = |p: &Path| p.parent().is_none() || home.as_deref() == Some(p);
    if is_stop(&real) {
        return None;
    }
    let git = git_info(&real).ok();
    let git_root = git.as_ref().map(|g| g.root.as_path());
    let mut cur = real;
    loop {
        if is_stop(&cur) {
            return None;
        }
        if std::fs::symlink_metadata(cur.join(FILE)).is_ok() {
            return Some(cur);
        }
        if git_root == Some(cur.as_path()) {
            if let Some(main) = git.as_ref().and_then(|g| g.main_root.as_deref()) {
                if !is_stop(main) && std::fs::symlink_metadata(main.join(FILE)).is_ok() {
                    return Some(main.to_path_buf());
                }
            }
        }
        if !cur.pop() {
            return None;
        }
    }
}

/// Classify `folder` against `library_root`'s project registry (LIB-18, LIB-19).
/// An unreadable `.local/projects.toml` is an error, never an empty registry.
pub fn find(library_root: &Path, folder: &Path) -> Result<Place, String> {
    let reg = read_registry(library_root)?;
    let Some(proj_dir) = find_project_dir(folder) else {
        return Ok(Place::None);
    };
    let file_path = proj_dir.join(FILE);
    let pf = match read_project_file(&file_path) {
        Ok(pf) => pf,
        Err(why) => {
            let old = std::fs::read_to_string(&file_path).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).is_some_and(|v| v["project_id"].is_string());
            return Ok(Place::Unreadable { path: file_path, why: if old { OLD_MARKER.into() } else { why } });
        }
    };
    let Some(entry) = reg.as_ref().and_then(|r| r.projects.get(&pf.id)) else {
        return Ok(Place::Unknown { id: pf.id, name: pf.name, folder: proj_dir, separate: pf.separate });
    };
    let listed = entry.folders.iter().any(|f| same_path(f, &proj_dir));
    // Worktrees of one repository hold the project at the same place under their roots; a copy elsewhere in it is a copy.
    let same_git = !listed && worktree_place(&proj_dir).is_some_and(|this| entry.folders.iter().any(|f| worktree_place(f).as_ref() == Some(&this)));
    if !listed && !same_git {
        if let Some(other) = entry.folders.iter().find(|f| folder_holds_id(f, &pf.id)) {
            let other = other.canonicalize().unwrap_or_else(|_| other.clone());
            return Ok(Place::Copy { id: pf.id, name: pf.name, folder: proj_dir, separate: pf.separate, other });
        }
    }
    let separate = effective_separate_with(entry, &pf.id, Some(&pf));
    Ok(Place::Known { id: pf.id, name: pf.name, folder: proj_dir, separate })
}

/// Add `place`'s folder to a `Known` project, drop listed folders that no longer hold the id,
/// and bring the entry's `name` and `separate` up to date. Does nothing for the other four cases.
pub fn settle(library_root: &Path, place: &Place) -> Result<(), String> {
    let Place::Known { id, name, folder, .. } = place else {
        return Ok(());
    };
    let _lock = lock_registry(library_root)?;
    let Some(mut reg) = read_registry(library_root)? else {
        return Ok(());
    };
    let Some(entry) = reg.projects.get_mut(id) else {
        return Ok(());
    };
    let folder_real = folder.canonicalize().unwrap_or_else(|_| folder.clone());
    let mut new_folders = Vec::new();
    for f in &entry.folders {
        if folder_holds_id(f, id) {
            let real = f.canonicalize().unwrap_or_else(|_| f.clone());
            if !new_folders.iter().any(|x| x == &real) {
                new_folders.push(real);
            }
        }
    }
    if folder_holds_id(&folder_real, id) && !new_folders.iter().any(|x| x == &folder_real) {
        new_folders.push(folder_real.clone());
    }
    let new_name = read_project_file(&folder_real.join(FILE))
        .ok()
        .filter(|pf| pf.id == *id)
        .map(|pf| pf.name)
        .unwrap_or_else(|| name.clone());
    let probe = Entry { name: new_name.clone(), separate: entry.separate, folders: new_folders.clone() };
    let new_separate = effective_separate(&probe, id);
    if entry.folders != new_folders || entry.name != new_name || entry.separate != new_separate {
        entry.folders = new_folders;
        entry.name = new_name;
        entry.separate = new_separate;
        write_registry(library_root, &reg)?;
    }
    Ok(())
}

/// True if the project file in any listed folder says `separate = true`; if none can be read, the registry's value;
/// a section with no entry counts as separate. `unfiled` is never separate.
pub fn is_separate(library_root: &Path, id: &str) -> Result<bool, String> {
    let reg = read_registry(library_root)?;
    if id == UNFILED {
        return Ok(false);
    }
    Ok(reg.as_ref().and_then(|r| r.projects.get(id)).is_none_or(|e| effective_separate(e, id)))
}

/// The project ids that are not separate, sorted, with `unfiled`.
pub fn open_ids(library_root: &Path) -> Result<Vec<String>, String> {
    let reg = read_registry(library_root)?;
    let mut ids = BTreeSet::new();
    ids.insert(UNFILED.to_string());
    if let Some(reg) = reg {
        for (id, entry) in &reg.projects {
            if !effective_separate(entry, id) {
                ids.insert(id.clone());
            }
        }
    }
    Ok(ids.into_iter().collect())
}

// ---- `project start` ----

pub(crate) fn slug_for_name(raw: &str) -> String {
    let lower = raw.to_lowercase();
    let mut slug = String::new();
    let mut prev_dash = false;
    for c in lower.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            slug.push(c);
            prev_dash = false;
        } else if !prev_dash {
            slug.push('-');
            prev_dash = true;
        }
    }
    let trimmed = slug.trim_matches('-');
    let cut = trimmed.get(..40).unwrap_or(trimmed).trim_end_matches('-');
    if cut.is_empty() { "project".to_string() } else { cut.to_string() }
}

fn slug_for_folder(folder: &Path) -> String {
    let raw = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    slug_for_name(&raw)
}

pub(crate) fn fresh_id(name: &str, used: &BTreeSet<String>) -> Result<String, String> {
    let slug = slug_for_name(name);
    for _ in 0..16 {
        let hex = crate::messaging::random_hex(3)?;
        let candidate = format!("{slug}-{hex}");
        if !used.contains(&candidate) {
            return Ok(candidate);
        }
    }
    Err("could not pick a fresh project id".into())
}

/// Add imported project entries (`folders = []`, `separate = false`) to `.local/projects.toml` under its lock (LIB-9).
pub(crate) fn register_imported(library_root: &Path, entries: &[(String, String, bool)]) -> Result<(), String> {
    if entries.is_empty() {
        return Ok(());
    }
    let _lock = lock_registry(library_root)?;
    let mut reg = load_or_init_registry(library_root)?;
    let mut changed = false;
    for (id, name, separate) in entries {
        if !reg.projects.contains_key(id) {
            reg.projects.insert(id.clone(), Entry { name: name.clone(), separate: *separate, folders: Vec::new() });
            changed = true;
        }
    }
    if changed {
        write_registry(library_root, &reg)?;
    }
    Ok(())
}

fn unique_id(folder: &Path, reg: &Registry) -> Result<String, String> {
    let slug = slug_for_folder(folder);
    for _ in 0..16 {
        let hex = crate::messaging::random_hex(3)?;
        let candidate = format!("{slug}-{hex}");
        if !reg.projects.contains_key(&candidate) {
            return Ok(candidate);
        }
    }
    Err("could not pick a fresh project id".into())
}

fn default_name(folder: &Path) -> String {
    fit_name(&folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}

/// `raw` as a valid project name: one line, at most 80 characters.
pub(crate) fn fit_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') { ' ' } else { c })
        .collect();
    let trimmed = cleaned.trim();
    let cut: String = trimmed.chars().take(80).collect();
    let cut = cut.trim();
    if cut.is_empty() { "project".to_string() } else { cut.to_string() }
}

fn prepare_library(library_root: &Path) -> Result<(), String> {
    crate::library_ignore::ensure(library_root)
        .map_err(|e| format!("cannot prepare library {}: {e}", library_root.display()))
}

fn ensure_section(library_root: &Path, id: &str) -> Result<PathBuf, String> {
    let section = library_root.join("projects").join(id);
    std::fs::create_dir_all(&section).map_err(|e| format!("cannot create section {}: {e}", section.display()))?;
    Ok(section)
}

fn update_folders_for(entry: &mut Entry, id: &str, folder: &Path) {
    let real = folder.canonicalize().unwrap_or_else(|_| folder.to_path_buf());
    let mut kept = Vec::new();
    for f in &entry.folders {
        if folder_holds_id(f, id) {
            let r = f.canonicalize().unwrap_or_else(|_| f.clone());
            if !kept.iter().any(|x| x == &r) {
                kept.push(r);
            }
        }
    }
    if !kept.iter().any(|x| x == &real) {
        kept.push(real);
    }
    entry.folders = kept;
}

/// Execute `project start` (LIB-18, LIB-19).
pub fn start(library_root: &Path, folder: &Path, opts: &StartOptions) -> Result<Started, Refused> {
    if opts.new && opts.as_id.is_some() {
        return Err(Refused::new("--new and --as cannot be used together", "pass only one of `--new` or `--as <id>`"));
    }
    if let Some(name) = &opts.name {
        if let Err(e) = valid_name(name) {
            return Err(Refused::new(e, "pass a one-line name of 1 to 80 characters"));
        }
    }
    if !folder.is_dir() {
        return Err(Refused::new(format!("no directory at {}", folder.display()), "pass an existing folder with --repo <dir>"));
    }
    let real = folder
        .canonicalize()
        .map_err(|e| Refused::new(format!("cannot resolve {}: {e}", folder.display()), "pass an existing folder with --repo <dir>"))?;
    if real.parent().is_none() {
        return Err(Refused::new("cannot start a project in the root of a disk", "run `delphi project start` in a project folder"));
    }
    if home_dir().as_deref() == Some(real.as_path()) {
        return Err(Refused::new("cannot start a project in the home folder", "run `delphi project start` in a subfolder for this work"));
    }
    // What is asked for, or what the file here already says: rewriting a file never drops it.
    let organisation = |dir: &Path| opts.organisation.clone().or_else(|| read_project_file(&dir.join(FILE)).ok()?.organisation);
    let index_note = |dir: &Path| {
        if opts.minimal {
            Some(false)
        } else {
            read_project_file(&dir.join(FILE)).ok().and_then(|pf| pf.index_note)
        }
    };
    let place = find(library_root, &real)
        .map_err(|e| Refused::new(e, "fix or restore `.local/projects.toml` in the library"))?;
    match (place, opts.new, opts.as_id.as_deref()) {
        (p @ Place::Unreadable { .. }, _, _) => Err(Refused::new(p.status_line(), p.next())),

        (Place::None, true, _) => Err(Refused::new("no project file here; --new is only for a copied project", "run `delphi project start`")),

        (Place::None, false, None) => {
            prepare_library(library_root).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
            let _lock = lock_registry(library_root).map_err(|e| Refused::new(e, "retry `delphi project start`"))?;
            let mut reg = load_or_init_registry(library_root).map_err(|e| Refused::new(e, "fix or restore `.local/projects.toml` in the library"))?;
            let id = unique_id(&real, &reg).map_err(|e| Refused::new(e, "retry `delphi project start`"))?;
            let name = opts.name.clone().unwrap_or_else(|| default_name(&real));
            let separate = opts.separate;
            let pf = ProjectFile {
                id: id.clone(),
                name: name.clone(),
                separate,
                organisation: opts.organisation.clone(),
                index_note: opts.minimal.then_some(false),
                share_teams: Vec::new(),
                share_mode: None,
                share_docs: Vec::new(),
            };
            write_project_file(&real, &pf).map_err(|e| Refused::new(e, "check the folder's permissions"))?;
            reg.projects.insert(id.clone(), Entry { name: name.clone(), separate, folders: vec![real.clone()] });
            write_registry(library_root, &reg).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
            let section = ensure_section(library_root, &id).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
            Ok(Started { id, name, separate, folder: real, section, verdict: "project started", notes: Vec::new() })
        }

        (Place::None, false, Some(as_id)) => {
            let pre = read_registry(library_root).map_err(|e| Refused::new(e, "fix or restore `.local/projects.toml` in the library"))?;
            if pre.as_ref().and_then(|r| r.projects.get(as_id)).is_none() {
                return Err(Refused::new(format!("no project `{as_id}` in this library"), "run `delphi project start` to start a new project"));
            }
            prepare_library(library_root).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
            let _lock = lock_registry(library_root).map_err(|e| Refused::new(e, "retry `delphi project start`"))?;
            let mut reg = load_or_init_registry(library_root).map_err(|e| Refused::new(e, "fix or restore `.local/projects.toml` in the library"))?;
            let Some(entry) = reg.projects.get_mut(as_id) else {
                return Err(Refused::new(format!("no project `{as_id}` in this library"), "run `delphi project start` to start a new project"));
            };
            let name = opts.name.clone().unwrap_or_else(|| entry.name.clone());
            let separate = opts.separate || effective_separate(entry, as_id);
            let pf = ProjectFile {
                id: as_id.to_string(),
                name: name.clone(),
                separate,
                organisation: opts.organisation.clone().or_else(|| organisation_of(entry, as_id)),
                index_note: opts.minimal.then_some(false),
                share_teams: Vec::new(),
                share_mode: None,
                share_docs: Vec::new(),
            };
            write_project_file(&real, &pf).map_err(|e| Refused::new(e, "check the folder's permissions"))?;
            if !entry.folders.iter().any(|f| same_path(f, &real)) {
                entry.folders.push(real.clone());
            }
            if opts.name.is_some() {
                entry.name = name.clone();
            }
            entry.separate = effective_separate(entry, as_id);
            let final_separate = entry.separate;
            write_registry(library_root, &reg).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
            let section = ensure_section(library_root, as_id).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
            Ok(Started { id: as_id.to_string(), name, separate: final_separate, folder: real, section, verdict: "project joined", notes: Vec::new() })
        }

        (Place::Known { id, .. }, true, _) => {
            Err(Refused::new(format!("this folder is already project `{id}`; --new is only for a copied project"), "run `delphi project start` without `--new`"))
        }

        (Place::Known { id, name, folder: proj_dir, separate }, false, as_id) => {
            if let Some(given) = as_id {
                if given != id.as_str() {
                    return Err(Refused::new(format!("this folder is already project `{id}`, not `{given}`"), "run `delphi project start` without `--as`"));
                }
            }
            let section = library_root.join("projects").join(&id);
            let needs_minimal = opts.minimal && !index_note_disabled(&proj_dir);
            if opts.name.is_none() && !opts.separate && opts.organisation.is_none() && !needs_minimal {
                // Note where the project lives now: until then, a copy of a renamed folder looks like the folder itself.
                let here = Place::Known { id: id.clone(), name: name.clone(), folder: proj_dir.clone(), separate };
                settle(library_root, &here).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
                return Ok(Started { id, name, separate, folder: proj_dir, section, verdict: "already a project", notes: Vec::new() });
            }
            let file_path = proj_dir.join(FILE);
            let pf = read_project_file(&file_path).map_err(|e| Refused::new(format!("cannot read {}: {e}", file_path.display()), "fix or remove that file"))?;
            let new_name = opts.name.clone().unwrap_or_else(|| pf.name.clone());
            let new_separate = if opts.separate { true } else { pf.separate };
            let new_index_note = if opts.minimal { Some(false) } else { pf.index_note };
            prepare_library(library_root).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
            let _lock = lock_registry(library_root).map_err(|e| Refused::new(e, "retry `delphi project start`"))?;
            let mut reg = load_or_init_registry(library_root).map_err(|e| Refused::new(e, "fix or restore `.local/projects.toml` in the library"))?;
            let updated = ProjectFile {
                id: id.clone(),
                name: new_name.clone(),
                separate: new_separate,
                organisation: organisation(&proj_dir),
                index_note: new_index_note,
                share_teams: pf.share_teams.clone(),
                share_mode: pf.share_mode.clone(),
                share_docs: pf.share_docs.clone(),
            };
            write_project_file(&proj_dir, &updated).map_err(|e| Refused::new(e, "check the folder's permissions"))?;
            let final_separate = if let Some(entry) = reg.projects.get_mut(&id) {
                update_folders_for(entry, &id, &proj_dir);
                entry.name = new_name.clone();
                entry.separate = effective_separate(entry, &id);
                entry.separate
            } else {
                reg.projects.insert(id.clone(), Entry { name: new_name.clone(), separate: new_separate, folders: vec![proj_dir.clone()] });
                new_separate
            };
            write_registry(library_root, &reg).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
            let section = ensure_section(library_root, &id).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
            let mut notes = Vec::new();
            if opts.name.is_some() {
                notes.push(format!("Set name = \"{new_name}\" in {}.", file_path.display()));
            }
            if opts.separate {
                notes.push(format!("Set separate = true in {}; to undo it, edit that line.", file_path.display()));
            }
            if let Some(name) = &opts.organisation {
                notes.push(format!("Set organisation = \"{name}\" in {}; to undo it, edit that line.", file_path.display()));
            }
            if needs_minimal {
                notes.push(format!("Set index_note = false in {}; to re-enable auto-rewrite, set index_note = true or remove that line.", file_path.display()));
            }
            Ok(Started { id, name: new_name, separate: final_separate, folder: proj_dir, section, verdict: "project updated", notes })
        }

        (p @ Place::Copy { .. }, false, None) => Err(Refused::new(p.status_line(), p.next())),

        (Place::Copy { folder: proj_dir, separate, .. }, true, _) => {
            prepare_library(library_root).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
            let _lock = lock_registry(library_root).map_err(|e| Refused::new(e, "retry `delphi project start`"))?;
            let mut reg = load_or_init_registry(library_root).map_err(|e| Refused::new(e, "fix or restore `.local/projects.toml` in the library"))?;
            let new_id = unique_id(&proj_dir, &reg).map_err(|e| Refused::new(e, "retry `delphi project start --new`"))?;
            let new_name = opts.name.clone().unwrap_or_else(|| default_name(&proj_dir));
            let new_separate = separate || opts.separate;
            let existing_share = read_project_file(&proj_dir.join(FILE)).ok();
            let pf = ProjectFile {
                id: new_id.clone(),
                name: new_name.clone(),
                separate: new_separate,
                organisation: organisation(&proj_dir),
                index_note: index_note(&proj_dir),
                share_teams: existing_share.as_ref().map(|p| p.share_teams.clone()).unwrap_or_default(),
                share_mode: existing_share.as_ref().and_then(|p| p.share_mode.clone()),
                share_docs: existing_share.map(|p| p.share_docs).unwrap_or_default(),
            };
            write_project_file(&proj_dir, &pf).map_err(|e| Refused::new(e, "check the folder's permissions"))?;
            reg.projects.insert(new_id.clone(), Entry { name: new_name.clone(), separate: new_separate, folders: vec![proj_dir.clone()] });
            write_registry(library_root, &reg).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
            let section = ensure_section(library_root, &new_id).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
            Ok(Started { id: new_id, name: new_name, separate: new_separate, folder: proj_dir, section, verdict: "project started", notes: Vec::new() })
        }

        (p @ Place::Copy { .. }, false, Some(as_id)) => {
            let next = p.next();
            let Place::Copy { id, name, folder: proj_dir, separate, .. } = p else {
                unreachable!()
            };
            if as_id != id.as_str() {
                return Err(Refused::new(format!("this folder is a copy of `{id}`, not `{as_id}`"), next));
            }
            prepare_library(library_root).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
            let _lock = lock_registry(library_root).map_err(|e| Refused::new(e, "retry `delphi project start`"))?;
            let mut reg = load_or_init_registry(library_root).map_err(|e| Refused::new(e, "fix or restore `.local/projects.toml` in the library"))?;
            let Some(entry) = reg.projects.get_mut(&id) else {
                return Err(Refused::new(format!("no project `{id}` in this library"), "run `delphi project start`"));
            };
            let new_name = opts.name.clone().unwrap_or(name);
            let new_separate = separate || opts.separate;
            if opts.name.is_some() || opts.separate || opts.organisation.is_some() || opts.minimal {
                let existing_share = read_project_file(&proj_dir.join(FILE)).ok();
                let pf = ProjectFile {
                    id: id.clone(),
                    name: new_name.clone(),
                    separate: new_separate,
                    organisation: organisation(&proj_dir),
                    index_note: index_note(&proj_dir),
                    share_teams: existing_share.as_ref().map(|p| p.share_teams.clone()).unwrap_or_default(),
                    share_mode: existing_share.as_ref().and_then(|p| p.share_mode.clone()),
                    share_docs: existing_share.map(|p| p.share_docs).unwrap_or_default(),
                };
                write_project_file(&proj_dir, &pf).map_err(|e| Refused::new(e, "check the folder's permissions"))?;
            }
            update_folders_for(entry, &id, &proj_dir);
            if opts.name.is_some() {
                entry.name = new_name.clone();
            }
            entry.separate = effective_separate(entry, &id);
            let final_separate = entry.separate;
            write_registry(library_root, &reg).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
            let section = ensure_section(library_root, &id).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
            Ok(Started { id, name: new_name, separate: final_separate, folder: proj_dir, section, verdict: "project joined", notes: Vec::new() })
        }

        (Place::Unknown { id, .. }, true, _) => {
            Err(Refused::new(format!("project `{id}` is not in this library; --new is only for a copied project"), "run `delphi project start`"))
        }

        (Place::Unknown { id, .. }, false, Some(_)) => {
            Err(Refused::new(format!("project `{id}` is not in this library; --as cannot be used on an unknown project file"), "run `delphi project start`"))
        }

        (Place::Unknown { id, name, folder: proj_dir, separate }, false, None) => {
            prepare_library(library_root).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
            let _lock = lock_registry(library_root).map_err(|e| Refused::new(e, "retry `delphi project start`"))?;
            let mut reg = load_or_init_registry(library_root).map_err(|e| Refused::new(e, "fix or restore `.local/projects.toml` in the library"))?;
            let new_name = opts.name.clone().unwrap_or(name);
            let new_separate = separate || opts.separate;
            if opts.name.is_some() || opts.separate || opts.organisation.is_some() || opts.minimal {
                let existing_share = read_project_file(&proj_dir.join(FILE)).ok();
                let pf = ProjectFile {
                    id: id.clone(),
                    name: new_name.clone(),
                    separate: new_separate,
                    organisation: organisation(&proj_dir),
                    index_note: index_note(&proj_dir),
                    share_teams: existing_share.as_ref().map(|p| p.share_teams.clone()).unwrap_or_default(),
                    share_mode: existing_share.as_ref().and_then(|p| p.share_mode.clone()),
                    share_docs: existing_share.map(|p| p.share_docs).unwrap_or_default(),
                };
                write_project_file(&proj_dir, &pf).map_err(|e| Refused::new(e, "check the folder's permissions"))?;
            }
            reg.projects.insert(id.clone(), Entry { name: new_name.clone(), separate: new_separate, folders: vec![proj_dir.clone()] });
            write_registry(library_root, &reg).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
            let section = ensure_section(library_root, &id).map_err(|e| Refused::new(e, "check the library folder's permissions"))?;
            Ok(Started { id, name: new_name, separate: new_separate, folder: proj_dir, section, verdict: "project started", notes: Vec::new() })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lib_18_id_and_name_validation_rules() {
        assert!(valid_id("brand-refresh-7f3a9c"));
        assert!(valid_id("a"));
        assert!(valid_id("0-a-9"));
        assert!(valid_id(&"a".repeat(60)));
        assert!(!valid_id(""));
        assert!(!valid_id(&"a".repeat(61)));
        assert!(!valid_id("-leading-dash"));
        assert!(!valid_id("Upper-123456"));
        assert!(!valid_id("has_underscore"));
        assert!(!valid_id("unfiled"));

        assert!(valid_name("Brand refresh").is_ok());
        assert!(valid_name(&"x".repeat(80)).is_ok());
        assert!(valid_name("").is_err());
        assert!(valid_name("   ").is_err());
        assert!(valid_name(&"x".repeat(81)).is_err());
        assert!(valid_name("two\nlines").is_err());
        assert!(valid_name("tab\there").is_err());
    }

    #[test]
    fn lib_18_slug_rules_trim_collapse_cut_and_fallback() {
        assert_eq!(slug_for_folder(Path::new("/work/Brand refresh")), "brand-refresh");
        assert_eq!(slug_for_folder(Path::new("/work/---My   Project!!!")), "my-project");
        assert_eq!(slug_for_folder(Path::new("/work/...")), "project");
        let long = format!("/work/{}", "a".repeat(50));
        assert_eq!(slug_for_folder(Path::new(&long)).len(), 40);
        let dash_at_40 = format!("/work/{}-more", "a".repeat(39));
        assert_eq!(slug_for_folder(Path::new(&dash_at_40)), "a".repeat(39));
    }
}
