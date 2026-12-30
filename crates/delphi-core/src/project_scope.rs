//! Which projects a workspace has, and whether one may be used now (`specs/058` §3.2 and §23, `specs/062` §3.3.1, `specs/138b` §21.2):
//! the list of projects, the path rule, the marker walk that puts a folder on hold, and the one check work passes before it starts.
//!
//! Pure reads: nothing here writes. The engine uses it as `scope`. The desktop app's own process compiles this same file (`app/src-tauri`,
//! `specs/151` §14.6 item 1), so what its list calls "on hold" is judged by the code the daemon judges with. It therefore uses the
//! standard library, `serde`, `serde_json`, `libc` and [`crate::project_marker`], and nothing else of this crate.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The reserved id of the fallback project (`specs/058` §3.1).
pub const DEFAULT_PROJECT: &str = "default";

/// A validated project id: `default` or the 32 lowercase hex characters registration assigns.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProjectId(String);

impl ProjectId {
    pub fn parse(s: &str) -> Result<ProjectId, String> {
        let hex = s.len() == 32 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if s == DEFAULT_PROJECT || hex {
            Ok(ProjectId(s.to_string()))
        } else {
            Err(format!("`{}` is not a project id", s.chars().take(40).collect::<String>()))
        }
    }

    pub fn default_project() -> ProjectId {
        ProjectId(DEFAULT_PROJECT.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The provenance label of this layer's items.
    pub fn label(&self) -> String {
        format!("project:{}", self.0)
    }
}

/// The scope a directory resolves to. `project` is `None` when project-specific access failed closed; the home layer
/// is available either way.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Active {
    pub project: Option<ProjectId>,
    /// Why project access failed closed because of the registry, or `None` (`specs/058` §23.2 R10: held is not a diagnostic).
    pub diagnostic: Option<String>,
    /// `specs/058` §23.2 R4: the folder is held (a moved project, a copy, or a marker that cannot be judged). `project` is then
    /// `None` and the folder is read-only by allowlist.
    pub held: Option<Held>,
    /// `specs/058` §23.2 R10: a malformed marker on the walk, as host-safe text (no path). It also holds the folder.
    pub marker_problem: Option<String>,
}

/// `specs/058` §23.3.1: how a marker on the walk holds a folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeldKind {
    /// The marker names a registered project whose recorded root is gone.
    Moved,
    /// The marker names a project that is live at another folder holding the same marker.
    Copy,
    /// The marker cannot be judged: malformed, a root that cannot be seen, an absent mount, a changed marker, a different spelling.
    Ambiguous,
}

impl HeldKind {
    pub fn as_str(self) -> &'static str {
        match self {
            HeldKind::Moved => "moved",
            HeldKind::Copy => "copy",
            HeldKind::Ambiguous => "ambiguous",
        }
    }
}

/// A held folder (`specs/058` §23.2 R4). The fields after `workspace` are for the operator only: a host is shown the engine's `held_line`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub kind: HeldKind,
    /// The project id the marker names; `None` for a malformed marker.
    pub id: Option<String>,
    /// The workspace whose registry holds the id, when one does.
    pub workspace: Option<String>,
    /// The folder holding the marker that decided (operator text only).
    pub marker_dir: PathBuf,
    /// What was seen, for the operator (it may carry paths).
    pub why: String,
    /// The root the registry records for the id (operator text only, `specs/058` §23.3.3); `None` for a malformed marker.
    pub recorded: Option<PathBuf>,
    /// Row 4 of §23.3.1: the recorded root is this folder under another spelling, which `delphi relink` here rewrites.
    pub spelling: bool,
}

/// `specs/058` §23.2 R10: the host line for a malformed marker.
pub const MALFORMED_LINE: &str = "a .delphi-project file here is malformed; Delphi uses home scope: ask the operator";

/// The walk's level cap (`specs/058` §23.2 R5).
pub const WALK_LEVELS: usize = 32;

/// The folders the walk reads a marker in, nearest first (`specs/058` §23.2 R5): from the canonical `cwd` up, at most
/// [`WALK_LEVELS`], stopping before `/` and before the user's home and anything above it. Inside the Delphi home there is no walk.
pub fn walk_dirs(cwd: &Path, user_home: Option<&Path>, delphi_home: Option<&Path>) -> Vec<PathBuf> {
    if delphi_home.is_some_and(|h| cwd.starts_with(h)) {
        return Vec::new();
    }
    let mut out = Vec::new();
    for dir in cwd.ancestors().take(WALK_LEVELS) {
        if dir.parent().is_none() || user_home.is_some_and(|h| h.starts_with(dir)) {
            break;
        }
        out.push(dir.to_path_buf());
    }
    out
}

/// The Delphi home a workspace directory lives in (`<home>/workspaces/<name>`), when it has that shape.
fn home_of(ws_dir: &Path) -> Option<PathBuf> {
    let parent = ws_dir.parent()?;
    (parent.file_name()? == "workspaces").then(|| parent.parent().map(Path::to_path_buf)).flatten()
}

/// Every workspace's registered roots, by id: `(workspace name, root)`. A workspace whose registry cannot be read adds nothing.
fn every_registry(home: Option<&Path>, ws_dir: &Path) -> BTreeMap<String, Vec<(String, PathBuf)>> {
    let mut dirs: Vec<PathBuf> = home.and_then(|h| std::fs::read_dir(h.join("workspaces")).ok()).map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect()).unwrap_or_default();
    if !dirs.iter().any(|d| d == ws_dir) {
        dirs.push(ws_dir.to_path_buf());
    }
    let mut out: BTreeMap<String, Vec<(String, PathBuf)>> = BTreeMap::new();
    for d in dirs {
        let name = d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        for (id, root) in registry(&d).unwrap_or_default() {
            out.entry(id.0).or_default().push((name.clone(), root));
        }
    }
    out
}

/// A directory's identity (device, inode), following links: a link left at the old path to the same folder is the same folder.
pub fn identity(p: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata(p).ok().filter(|m| m.is_dir()).map(|m| (m.dev(), m.ino()))
}

/// A root that is itself a mount location (`/Volumes/<x>`, `/mnt/<x>`, `/media/<x>`, `/media/<user>/<x>`, `/run/media/<user>/<x>`).
pub fn mount_location(root: &Path) -> bool {
    let parent = root.parent();
    let grand = parent.and_then(Path::parent);
    ["/Volumes", "/mnt", "/media"].iter().any(|m| parent == Some(Path::new(m))) || [Path::new("/media"), Path::new("/run/media")].iter().any(|m| grand == Some(m))
}

/// How one marker on the walk is classified (`specs/058` §23.3.1, rows in order). `None` is "leaves the path rule" (rows 2 and 3).
fn classify(dir: &Path, cwd: &Path, this_ws: &str, every: &BTreeMap<String, Vec<(String, PathBuf)>>) -> Option<Held> {
    use crate::project_marker::{read, Marker};
    let held = |kind, id: Option<&str>, workspace: Option<&str>, recorded: Option<&Path>, why: String| {
        Some(Held { kind, id: id.map(String::from), workspace: workspace.map(String::from), marker_dir: dir.to_path_buf(), why, recorded: recorded.map(Path::to_path_buf), spelling: false })
    };
    let id = match read(dir) {
        Marker::Absent => return None,
        // Row 1: malformed holds the folder.
        Marker::Bad(p) => {
            return held(HeldKind::Ambiguous, None, None, None, format!("the .delphi-project file in {} cannot be used: {p}", dir.display()));
        }
        Marker::Id(id) => id,
    };
    // Row 2: an id registered nowhere in this home.
    let records = every.get(&id)?;
    let workspace = records.iter().find(|(w, _)| w == this_ws).or(records.first()).map(|(w, _)| w.as_str());
    let here = identity(dir);
    // Rows 3 and 4: the recorded root is this folder.
    if let Some((w, root)) = records.iter().find(|(_, root)| here.is_some() && identity(root) == here) {
        if w == this_ws && !cwd.starts_with(root) {
            return held(HeldKind::Ambiguous, Some(&id), Some(w), Some(root), format!("the registered spelling of {} differs from {}", root.display(), dir.display())).map(|h| Held { spelling: true, ..h });
        }
        return None;
    }
    // Row 5: a live root of another identity holding the same marker, in any workspace.
    if let Some((w, root)) = records.iter().find(|(_, root)| identity(root).is_some() && read(root) == Marker::Id(id.clone())) {
        return held(HeldKind::Copy, Some(&id), Some(w), Some(root), format!("{} is a copy of the project registered at {} (workspace {w})", dir.display(), root.display()));
    }
    // Row 6: every recorded root is gone, its parent is a readable directory and it is not an absent mount location.
    let gone = |root: &Path| matches!(std::fs::symlink_metadata(root), Err(e) if e.kind() == std::io::ErrorKind::NotFound) && root.parent().is_some_and(|p| std::fs::read_dir(p).is_ok()) && !mount_location(root);
    if records.iter().all(|(_, root)| gone(root)) {
        let (w, root) = &records[0];
        return held(HeldKind::Moved, Some(&id), Some(w), Some(root), format!("project {id} is registered at {} (workspace {w}), which is gone", root.display()));
    }
    // Row 7: anything else.
    let seen: Vec<String> = records.iter().map(|(w, root)| format!("{} (workspace {w})", root.display())).collect();
    let recorded = records.iter().find(|(w, _)| Some(w.as_str()) == workspace).map(|(_, r)| r.as_path());
    held(HeldKind::Ambiguous, Some(&id), workspace, recorded, format!("the registered root {} cannot be judged: unreadable, a missing parent, an absent mount, or a marker that is missing or names another id", seen.join(", ")))
}

/// `specs/058` §23.3.1: whether the canonical `cwd` is held. Every marker on the walk is classified; the folder is held if any is,
/// and the held kind is the nearest such marker's. A marker never selects a workspace or a project (R1): this only narrows.
pub fn placement(home: Option<&Path>, ws_dir: &Path, cwd: &Path) -> Option<Held> {
    placement_full(home, ws_dir, cwd).map(|(h, _)| h)
}

/// [`placement`], and whether any marker on the walk is malformed, nearest or not (`specs/058` §23.2 R10).
fn placement_full(home: Option<&Path>, ws_dir: &Path, cwd: &Path) -> Option<(Held, bool)> {
    let user_home = std::env::var_os("HOME").map(PathBuf::from).and_then(|h| std::fs::canonicalize(h).ok());
    placement_walk(home, ws_dir, cwd, user_home.as_deref())
}

/// [`placement_full`] with the user's home named, for tests.
pub fn placement_walk(home: Option<&Path>, ws_dir: &Path, cwd: &Path, user_home: Option<&Path>) -> Option<(Held, bool)> {
    let canonical_home = home.and_then(|h| std::fs::canonicalize(h).ok());
    let bound = canonical_home.clone().or_else(|| std::fs::canonicalize(ws_dir).ok());
    let dirs = walk_dirs(cwd, user_home, bound.as_deref());
    if !dirs.iter().any(|d| std::fs::symlink_metadata(d.join(crate::project_marker::NAME)).is_ok()) {
        return None;
    }
    let every = every_registry(home, ws_dir);
    let this_ws = ws_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (at, held) = dirs.iter().enumerate().find_map(|(i, d)| classify(d, cwd, &this_ws, &every).map(|h| (i, h)))?;
    let malformed = held.id.is_none() || dirs[at + 1..].iter().any(|d| matches!(crate::project_marker::read(d), crate::project_marker::Marker::Bad(_)));
    Some((held, malformed))
}

#[derive(serde::Deserialize)]
struct Registry {
    schema: u32,
    projects: BTreeMap<String, Record>,
}

#[derive(serde::Deserialize)]
struct Record {
    project_id: String,
    root: PathBuf,
    #[serde(default)]
    display_name: String,
    /// `specs/115` §2 item 2: a private project shares none of its research with the workspace's other projects.
    #[serde(default)]
    private: bool,
}

/// The most a workspace's list of projects may hold, in bytes: thousands of projects.
const LIST_MAX: u64 = 16 << 20;

/// The bytes of a list of projects. Only a regular file (a link to one counts) of at most [`LIST_MAX`]: a pipe or a device put in its
/// place is refused, never waited for.
fn read_list(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    use std::os::unix::fs::OpenOptionsExt;
    let refused = |why: &str| std::io::Error::other(why.to_string());
    let f = std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC).open(path)?;
    if !f.metadata()?.is_file() {
        return Err(refused("it is not a regular file"));
    }
    let mut out = Vec::new();
    f.take(LIST_MAX + 1).read_to_end(&mut out)?;
    if out.len() as u64 > LIST_MAX {
        Err(refused("it is too large"))
    } else {
        Ok(out)
    }
}

/// A list of projects that can be trusted, from its bytes: of a schema this build knows, each entry under its own id.
fn trusted(bytes: &[u8]) -> Result<Registry, String> {
    let reg: Registry = serde_json::from_slice(bytes).map_err(|e| format!("the project registry is corrupt: {}", e))?;
    if reg.schema != 1 {
        return Err(format!("the project registry has unsupported schema {}", reg.schema));
    }
    for (key, rec) in &reg.projects {
        let id = ProjectId::parse(key).map_err(|e| format!("the project registry is corrupt: {}", e))?;
        if &rec.project_id != key || id.as_str() == DEFAULT_PROJECT {
            return Err("the project registry is corrupt: an entry's id does not match its key or is reserved".into());
        }
    }
    Ok(reg)
}

fn registry(ws_dir: &Path) -> Result<Vec<(ProjectId, PathBuf)>, String> {
    let path = ws_dir.join("local/projects.json");
    let bytes = match read_list(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("the project registry cannot be read: {}", e)),
    };
    trusted(&bytes)?.projects.into_iter().map(|(key, rec)| Ok((ProjectId::parse(&key)?, rec.root))).collect()
}

/// The registered project ids, or `Err` when the registry cannot be trusted.
pub fn registered_ids(ws_dir: &Path) -> Result<std::collections::BTreeSet<String>, String> {
    registry(ws_dir).map(|r| r.into_iter().map(|(i, _)| i.0).collect())
}

/// The root a registered project lives at, or `None` for the default project, an unknown id or an untrusted registry.
pub fn project_root(ws_dir: &Path, id: &ProjectId) -> Option<PathBuf> {
    registry(ws_dir).ok()?.into_iter().find(|(i, _)| i == id).map(|(_, root)| root)
}

/// One registered project as the workspace's list has it (`local/projects.json`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectEntry {
    pub id: ProjectId,
    /// The display name, else the directory's.
    pub name: String,
    pub root: PathBuf,
    /// `specs/115` §2 item 2: the operator marked it private (`delphi project private <name> on`).
    pub private: bool,
}

/// `(name, root)` of every registered project, by name; the name is the display name, else the directory's. Empty when the registry cannot be trusted.
pub fn project_list(ws_dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(text) = read_list(&ws_dir.join("local/projects.json")) else {
        return Vec::new();
    };
    if registry(ws_dir).is_err() {
        return Vec::new();
    }
    let Ok(reg) = serde_json::from_slice::<Registry>(&text) else {
        return Vec::new();
    };
    let mut out: Vec<(String, PathBuf)> = reg
        .projects
        .into_values()
        .map(|r| {
            let name = if r.display_name.is_empty() { r.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "project".into()) } else { r.display_name };
            (name, r.root)
        })
        .collect();
    out.sort_by_key(|(n, _)| n.to_lowercase());
    out
}

/// Every registered project with its flag, by name. Empty when the registry cannot be trusted, so nothing is shared from a list
/// that cannot be read.
pub fn project_entries(ws_dir: &Path) -> Vec<ProjectEntry> {
    read_list(&ws_dir.join("local/projects.json")).ok().and_then(|b| entries_of(&b).ok()).unwrap_or_default()
}

/// [`project_entries`] of a list whose bytes the caller read itself; `Err` when it cannot be trusted.
pub fn entries_of(bytes: &[u8]) -> Result<Vec<ProjectEntry>, String> {
    let reg = trusted(bytes)?;
    let mut out: Vec<ProjectEntry> = reg
        .projects
        .into_values()
        .filter_map(|r| {
            let id = ProjectId::parse(&r.project_id).ok()?;
            let name = if r.display_name.is_empty() { r.root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "project".into()) } else { r.display_name };
            Some(ProjectEntry { id, name, root: r.root, private: r.private })
        })
        .collect();
    out.sort_by_key(|e| (e.name.to_lowercase(), e.id.clone()));
    Ok(out)
}

/// What tells each registered project of one name from the others (`specs/151` §14.6 item 1), by its id: its parent folder's name, with the
/// folders above it as far as they are needed to differ (`work/clients`). Projects in one parent folder show their own folder's name too.
/// `None` for a name no other project has.
pub fn told_apart(entries: &[ProjectEntry]) -> std::collections::BTreeMap<String, Option<String>> {
    let folders = |p: &Path| {
        p.components()
            .filter_map(|c| match c {
                std::path::Component::Normal(n) => Some(n.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let distinct = |v: &[String]| v.iter().collect::<std::collections::BTreeSet<_>>().len() == v.len();
    entries
        .iter()
        .map(|e| {
            let same: Vec<&ProjectEntry> = entries.iter().filter(|o| o.name == e.name).collect();
            if same.len() == 1 {
                return (e.id.as_str().to_string(), None);
            }
            let mut paths: Vec<Vec<String>> = same.iter().map(|o| folders(o.root.parent().unwrap_or(&o.root))).collect();
            if !distinct(&paths.iter().map(|p| p.join("/")).collect::<Vec<_>>()) {
                paths = same.iter().map(|o| folders(&o.root)).collect();
            }
            let last = |n: usize| paths.iter().map(|p| p[p.len().saturating_sub(n)..].join("/")).collect::<Vec<_>>();
            let most = paths.iter().map(Vec::len).max().unwrap_or(0).max(1);
            let shown = (1..=most).map(last).find(|v| distinct(v)).unwrap_or_else(|| last(most));
            let at = same.iter().position(|o| o.id == e.id).expect("it is one of its own name");
            (e.id.as_str().to_string(), Some(shown[at].clone()))
        })
        .collect()
}

/// Is `id` the default project or registered in this workspace?
pub fn is_registered(ws_dir: &Path, id: &ProjectId) -> bool {
    id.as_str() == DEFAULT_PROJECT || registry(ws_dir).is_ok_and(|r| r.iter().any(|(i, _)| i == id))
}

/// `specs/058` §3.2: the active scope for `cwd`.
///
/// The path rule chooses; then `specs/058` §23.3.1's [`placement`] may only narrow: a held folder drops the chosen layer (the
/// `default` project included) to home-only and sets `held`. It never substitutes another project (R1).
pub fn resolve(ws_dir: &Path, cwd: &Path) -> Active {
    let mut active = path_rule(ws_dir, cwd);
    if let Ok(canonical) = std::fs::canonicalize(cwd) {
        if let Some((held, malformed)) = placement_full(home_of(ws_dir).as_deref(), ws_dir, &canonical) {
            active.project = None;
            if malformed {
                active.marker_problem = Some(MALFORMED_LINE.into());
            }
            active.held = Some(held);
        }
    }
    active
}

/// `specs/058` §3.2's path rule alone: the most specific registered root containing `cwd`, else the `default` project.
fn path_rule(ws_dir: &Path, cwd: &Path) -> Active {
    let closed = |why: String| Active { diagnostic: Some(why), ..Active::default() };
    let chosen = |id: ProjectId| Active { project: Some(id), ..Active::default() };
    let records = match registry(ws_dir) {
        Ok(r) => r,
        Err(why) => return closed(why),
    };
    if records.is_empty() {
        return chosen(ProjectId::default_project());
    }
    let Ok(cwd) = std::fs::canonicalize(cwd) else {
        return closed(format!("the directory {} cannot be resolved", cwd.display()));
    };
    let depth = |p: &Path| p.components().count();
    let Some(best) = records.iter().filter(|(_, root)| cwd.starts_with(root)).map(|(_, root)| depth(root)).max() else {
        return chosen(ProjectId::default_project());
    };
    let mut hits = records.into_iter().filter(|(_, root)| cwd.starts_with(root) && depth(root) == best);
    match (hits.next(), hits.next()) {
        (Some((id, _)), None) => chosen(id),
        _ => closed("several project ids are registered at the same root; repair the duplicate registration".into()),
    }
}

/// What `admit` is asked about (`specs/062` §3.3.1 Rule 2): a folder (flag, environment, root, launch) or a project id (a pointer).
#[derive(Debug, Clone, Copy)]
pub enum Candidate<'a> {
    Folder(&'a Path),
    Project(&'a ProjectId),
}

/// Why a candidate gave the home layer (`specs/062` §3.3.1 Rule 2). A host is shown only the code, never a project name or a path (R8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The session's launch folder is held: every candidate is refused, a healthy one included.
    LaunchHeld,
    /// A later call carried a different launch folder than the session recorded.
    LaunchChanged,
    /// The candidate folder is held.
    Held,
    /// The candidate is in no registered project, or the registry cannot decide.
    Unregistered,
    /// The candidate is registered but fails the health check (a marker problem, a duplicate registration, the default project).
    NotAdmitted,
    /// The host's roots named two or more different admitted projects.
    Ambiguous,
    /// A project was removed or its root is missing.
    Stale,
}

impl Refusal {
    pub fn code(self) -> &'static str {
        match self {
            Refusal::LaunchHeld => "launch_held",
            Refusal::LaunchChanged => "launch_changed",
            Refusal::Held => "held",
            Refusal::Unregistered => "unregistered",
            Refusal::NotAdmitted => "not_admitted",
            Refusal::Ambiguous => "ambiguous",
            Refusal::Stale => "stale",
        }
    }
}

/// The answer of [`admit_checked`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Admission {
    /// Admitted: the project this session may use.
    Project(ProjectId),
    /// The home layer, and why.
    Home(Refusal),
}

/// `specs/062` §3.3.1 Rule 2: the one session-scope check every source passes. Pure and read-only over the registry, the marker walk and the
/// settings, so it runs in the MCP process with no daemon and again in the daemon, where it is authoritative.
///
/// It is admitted as `Project(id)` only if the launch folder is not held (a held launch folder refuses every candidate, a healthy one
/// included), and the candidate resolves through [`resolve`] to a registered project that is not the default, not held, with no
/// diagnostic and no marker problem, and whose root exists. Privacy is not a rule here: a private project may be selected. It registers,
/// writes and scaffolds nothing, and it never reads `Caller.cwd`.
pub fn admit_checked(ws_dir: &Path, launch_cwd: &Path, candidate: Candidate<'_>) -> (Admission, Option<PathBuf>) {
    if resolve(ws_dir, launch_cwd).held.is_some() {
        return (Admission::Home(Refusal::LaunchHeld), None);
    }
    let folder: PathBuf = match candidate {
        Candidate::Folder(p) => {
            if !p.is_absolute() {
                return (Admission::Home(Refusal::NotAdmitted), None);
            }
            match std::fs::canonicalize(p) {
                // The candidate itself must be a directory: a file would resolve to its project's root. The canonical path must be
                // valid UTF-8: the daemon link carries a folder as text and would otherwise rewrite it into another spelling.
                Ok(c) if c.to_str().is_none() => {
                    return (Admission::Home(Refusal::NotAdmitted), None);
                }
                Ok(c) if c.is_dir() => c,
                Ok(_) => return (Admission::Home(Refusal::NotAdmitted), None),
                Err(_) => return (Admission::Home(Refusal::Stale), None),
            }
        }
        Candidate::Project(id) => match project_root(ws_dir, id).and_then(|r| std::fs::canonicalize(r).ok()) {
            Some(root) if root.to_str().is_none() => {
                return (Admission::Home(Refusal::NotAdmitted), None);
            }
            Some(root) => root,
            None => return (Admission::Home(Refusal::Stale), None),
        },
    };
    let active = resolve(ws_dir, &folder);
    if active.held.is_some() {
        return (Admission::Home(Refusal::Held), None);
    }
    if active.diagnostic.is_some() || active.marker_problem.is_some() {
        return (Admission::Home(Refusal::NotAdmitted), None);
    }
    match active.project {
        Some(id) if id.as_str() != DEFAULT_PROJECT => {
            if is_registered(ws_dir, &id) && project_root(ws_dir, &id).is_some_and(|r| r.is_dir()) {
                (Admission::Project(id), Some(folder))
            } else {
                (Admission::Home(Refusal::Stale), None)
            }
        }
        _ => (Admission::Home(Refusal::Unregistered), None),
    }
}

/// Why the app may not start work in a project (`specs/138b` §21.2 items 2 and 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectRefusal {
    ListUnreadable,
    Unregistered,
    FolderMissing,
    OnHold,
    NotUsable,
}

impl ProjectRefusal {
    /// The refusal's `data.reason`.
    pub fn code(self) -> &'static str {
        match self {
            ProjectRefusal::ListUnreadable => "list_unreadable",
            ProjectRefusal::Unregistered => "unregistered",
            ProjectRefusal::FolderMissing => "folder_missing",
            ProjectRefusal::OnHold => "on_hold",
            ProjectRefusal::NotUsable => "not_usable",
        }
    }

    /// What the operator is told. It names no project and no path.
    pub fn line(self) -> &'static str {
        match self {
            ProjectRefusal::ListUnreadable => "the list of projects cannot be read, so nothing was started: run `delphi doctor`",
            ProjectRefusal::Unregistered => "this project is not registered in this workspace",
            ProjectRefusal::FolderMissing => "this project's folder is not where it was registered",
            ProjectRefusal::OnHold => "this project is on hold: Delphi cannot be sure that its folder is the one that was registered. Run `delphi doctor` to see why",
            ProjectRefusal::NotUsable => "this project's registration has a problem: run `delphi doctor` to see it",
        }
    }
}

/// The root of the registered project `id` when [`admit_checked`] admits it now, read from the registry on disk at each call; else why not.
pub fn admit_project(ws_dir: &Path, id: &ProjectId) -> Result<PathBuf, ProjectRefusal> {
    let known = registered_ids(ws_dir).map_err(|_| ProjectRefusal::ListUnreadable)?;
    if !known.contains(id.as_str()) {
        return Err(ProjectRefusal::Unregistered);
    }
    // The launch folder is the workspace's own, inside Delphi's home, where no marker is looked for: the app is started in no project.
    match admit_checked(ws_dir, ws_dir, Candidate::Project(id)) {
        (Admission::Project(got), Some(root)) if got == *id => Ok(root),
        (Admission::Project(_), _) => Err(ProjectRefusal::NotUsable),
        (Admission::Home(why), _) => Err(match why {
            Refusal::Stale => ProjectRefusal::FolderMissing,
            Refusal::Held | Refusal::LaunchHeld | Refusal::LaunchChanged => ProjectRefusal::OnHold,
            Refusal::Unregistered | Refusal::NotAdmitted | Refusal::Ambiguous => ProjectRefusal::NotUsable,
        }),
    }
}

/// A display name as a host may see it: one line, no control characters, bounded.
pub fn clean_name(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(80).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    /// A pipe in place of the list is refused at once, never waited for; a missing list is no project at all.
    #[test]
    fn only_a_regular_file_is_read_as_a_list() {
        let t = tempfile::tempdir().unwrap();
        let ws = t.path().join("workspaces/w");
        std::fs::create_dir_all(ws.join("local")).unwrap();
        let id = ProjectId::parse(A).unwrap();
        assert_eq!(admit_project(&ws, &id), Err(ProjectRefusal::Unregistered));
        let list = ws.join("local/projects.json");
        let c = std::ffi::CString::new(list.to_str().unwrap()).unwrap();
        assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
        assert_eq!(admit_project(&ws, &id), Err(ProjectRefusal::ListUnreadable));
        std::fs::remove_file(&list).unwrap();
        std::fs::File::create(&list).unwrap().set_len(LIST_MAX + 1).unwrap();
        assert!(registered_ids(&ws).unwrap_err().contains("too large"));
    }
}
