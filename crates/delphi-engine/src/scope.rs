//! Home and project scope routing for memory and context (`specs/058` PS2, §3.2 and §4).
//!
//! Pure reads: nothing here writes. [`resolve`] maps a working directory to the active [`Active`] scope from the
//! workspace's project registry (most specific registered root wins; outside every root the persistent `default`
//! project applies; a corrupt or ambiguous registry fails closed to the home layer alone). [`layered_sources`] lists
//! the home layer and the active project layer side by side, every item labelled with its layer, a project item that
//! shares a logical path with a home item labelled as an override and never merged into it. [`route_staged`] decides
//! where a staged note may go: the active project by default, anywhere else only by the operator.
//!
//! A project id reaches a path only through [`ProjectId::parse`], so `..`, separators and another project's id typed
//! as a path cannot name a directory outside `local/projects/<id>/`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::kb::{SourceFile, md_files};

/// The reserved id of the fallback project (`specs/058` §3.1).
pub const DEFAULT_PROJECT: &str = "default";

/// A validated project id: `default` or the 32 lowercase hex characters registration assigns.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProjectId(String);

impl ProjectId {
    pub fn parse(s: &str) -> Result<ProjectId, String> {
        let hex = s.len() == 32 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        if s == DEFAULT_PROJECT || hex { Ok(ProjectId(s.to_string())) } else { Err(format!("`{}` is not a project id", s.chars().take(40).collect::<String>())) }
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

/// A held folder (`specs/058` §23.2 R4). The fields after `workspace` are for the operator only: a host is shown [`held_line`].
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

/// The host-facing line for a held folder (`specs/058` §23.2 R8, R10; §23.3.3). It carries no path; a Moved project is named only
/// when it is registered in this workspace and is not private; a Copy never names its project. Since A11-S3, after `delphi relink`
/// exists and is guarded, the Moved and spelling lines name the command the operator runs.
pub fn held_line(ws_dir: &Path, held: &Held) -> String {
    match held.kind {
        HeldKind::Moved => {
            let here = ws_dir.file_name().and_then(|n| n.to_str());
            let name = held
                .id
                .as_deref()
                .filter(|_| held.workspace.as_deref().is_some() && held.workspace.as_deref() == here)
                .and_then(|id| project_entries(ws_dir).into_iter().find(|e| e.id.as_str() == id && !e.private))
                .map(|e| clean_name(&e.name));
            let which = name.map_or_else(|| "a project".to_string(), |n| format!("project {n}"));
            format!("{which} was moved from its registered folder; Delphi uses home scope here: ask the operator to run `delphi relink` in this folder")
        }
        HeldKind::Copy => "this folder is a copy of a project registered elsewhere; Delphi uses home scope here: ask the operator".into(),
        HeldKind::Ambiguous if held.id.is_none() => MALFORMED_LINE.into(),
        HeldKind::Ambiguous if held.spelling => "this folder's registered spelling differs; Delphi uses home scope here: ask the operator to run `delphi relink` here".into(),
        HeldKind::Ambiguous => "Delphi cannot tell whether this folder's project moved; it uses home scope here: ask the operator".into(),
    }
}

/// The operator's line for a held folder (`specs/058` §23.3.3, the CLI row): full paths and names, and the command that fixes it.
/// `delphi project scope` and the start notes show it; a host never does (it gets [`held_line`]).
pub fn operator_line(ws_dir: &Path, held: &Held) -> String {
    let ws_of = |w: &str| if ws_dir.file_name().and_then(|n| n.to_str()) == Some(w) { ws_dir.to_path_buf() } else { ws_dir.with_file_name(w) };
    let id = held.id.as_deref().unwrap_or_default();
    let name = held
        .workspace
        .as_deref()
        .and_then(|w| project_entries(&ws_of(w)).into_iter().find(|e| e.id.as_str() == id))
        .map_or_else(|| id.to_string(), |e| clean_name(&e.name));
    let recorded = held.recorded.as_deref().map_or_else(|| "its registered folder".to_string(), |p| p.display().to_string());
    match held.kind {
        HeldKind::Moved => format!("project {name} isn't at {recorded}: run `delphi relink` in its new folder"),
        HeldKind::Copy => format!("this folder is a copy of project {name} (still at {recorded}): run `delphi project clone` here"),
        HeldKind::Ambiguous if held.id.is_none() => format!("{}: fix or remove that file", held.why),
        HeldKind::Ambiguous if held.spelling => format!("project {name} is registered as {recorded}, another spelling of this folder: run `delphi relink` here"),
        HeldKind::Ambiguous => {
            let ws = held.workspace.as_deref().map(|w| format!(" --workspace {w}")).unwrap_or_default();
            format!("{}. If this folder is project {name}, run `delphi project relink {id} {}{ws}`", held.why, held.marker_dir.display())
        }
    }
}

/// `specs/058` §23.2 R10: the host line for a malformed marker.
pub const MALFORMED_LINE: &str = "a .delphi-project file here is malformed; Delphi uses home scope: ask the operator";

/// A display name as a host may see it: one line, no control characters, bounded.
fn clean_name(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(80).collect()
}

/// The prefix of a held mission's stamp (`<mission>/scope` = `held:<id>`, `specs/058` §23.2 R4).
pub const HELD_STAMP: &str = "held:";

/// A mission's stamped scope (`specs/058` §23.2 R4). A `held:` stamp is its own value, never parsed into `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MissionScope {
    Project(ProjectId),
    /// Opened in a held folder: refuses writes for as long as the mission lives. The id is the marker's (or empty when malformed).
    Held(String),
    None,
}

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
    use delphi_core::project_marker::{Marker, read};
    let held = |kind, id: Option<&str>, workspace: Option<&str>, recorded: Option<&Path>, why: String| {
        Some(Held { kind, id: id.map(String::from), workspace: workspace.map(String::from), marker_dir: dir.to_path_buf(), why, recorded: recorded.map(Path::to_path_buf), spelling: false })
    };
    let id = match read(dir) {
        Marker::Absent => return None,
        // Row 1: malformed holds the folder.
        Marker::Bad(p) => return held(HeldKind::Ambiguous, None, None, None, format!("the .delphi-project file in {} cannot be used: {p}", dir.display())),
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
    let gone = |root: &Path| {
        matches!(std::fs::symlink_metadata(root), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
            && root.parent().is_some_and(|p| std::fs::read_dir(p).is_ok())
            && !mount_location(root)
    };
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

#[cfg(test)]
fn placement_in(home: Option<&Path>, ws_dir: &Path, cwd: &Path, user_home: Option<&Path>) -> Option<Held> {
    placement_walk(home, ws_dir, cwd, user_home).map(|(h, _)| h)
}

fn placement_walk(home: Option<&Path>, ws_dir: &Path, cwd: &Path, user_home: Option<&Path>) -> Option<(Held, bool)> {
    let canonical_home = home.and_then(|h| std::fs::canonicalize(h).ok());
    let bound = canonical_home.clone().or_else(|| std::fs::canonicalize(ws_dir).ok());
    let dirs = walk_dirs(cwd, user_home, bound.as_deref());
    if !dirs.iter().any(|d| std::fs::symlink_metadata(d.join(delphi_core::project_marker::NAME)).is_ok()) {
        return None;
    }
    let every = every_registry(home, ws_dir);
    let this_ws = ws_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (at, held) = dirs.iter().enumerate().find_map(|(i, d)| classify(d, cwd, &this_ws, &every).map(|h| (i, h)))?;
    let malformed = held.id.is_none() || dirs[at + 1..].iter().any(|d| matches!(delphi_core::project_marker::read(d), delphi_core::project_marker::Marker::Bad(_)));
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

fn registry(ws_dir: &Path) -> Result<Vec<(ProjectId, PathBuf)>, String> {
    let path = ws_dir.join("local/projects.json");
    let bytes = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("the project registry cannot be read: {}", e)),
    };
    let reg: Registry = serde_json::from_slice(&bytes).map_err(|e| format!("the project registry is corrupt: {}", e))?;
    if reg.schema != 1 {
        return Err(format!("the project registry has unsupported schema {}", reg.schema));
    }
    let mut out = Vec::new();
    for (key, rec) in reg.projects {
        let id = ProjectId::parse(&key).map_err(|e| format!("the project registry is corrupt: {}", e))?;
        if rec.project_id != key || id.as_str() == DEFAULT_PROJECT {
            return Err("the project registry is corrupt: an entry's id does not match its key or is reserved".into());
        }
        out.push((id, rec.root));
    }
    Ok(out)
}

/// The registered project ids, or `Err` when the registry cannot be trusted.
pub fn registered_ids(ws_dir: &Path) -> Result<std::collections::BTreeSet<String>, String> {
    registry(ws_dir).map(|r| r.into_iter().map(|(i, _)| i.0).collect())
}

/// The root a registered project lives at, or `None` for the default project, an unknown id or an untrusted registry.
pub fn project_root(ws_dir: &Path, id: &ProjectId) -> Option<PathBuf> {
    registry(ws_dir).ok()?.into_iter().find(|(i, _)| i == id).map(|(_, root)| root)
}

/// `(name, root)` of every registered project, by name; the name is the display name, else the directory's. Empty when the registry cannot be trusted.
pub fn project_list(ws_dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(text) = std::fs::read(ws_dir.join("local/projects.json")) else { return Vec::new() };
    if registry(ws_dir).is_err() {
        return Vec::new();
    }
    let Ok(reg) = serde_json::from_slice::<Registry>(&text) else { return Vec::new() };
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

/// Every registered project with its flag, by name. Empty when the registry cannot be trusted, so nothing is shared from a list
/// that cannot be read.
pub fn project_entries(ws_dir: &Path) -> Vec<ProjectEntry> {
    let Ok(text) = std::fs::read(ws_dir.join("local/projects.json")) else { return Vec::new() };
    if registry(ws_dir).is_err() {
        return Vec::new();
    }
    let Ok(reg) = serde_json::from_slice::<Registry>(&text) else { return Vec::new() };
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
    out
}

/// What tells each registered project of one name from the others (`specs/151` §14.6 item 1), by its id: its parent folder's name, with the
/// folders above it as far as they are needed to differ (`work/clients`). Projects in one parent folder show their own folder's name too.
/// `None` for a name no other project has.
pub fn told_apart(entries: &[ProjectEntry]) -> std::collections::BTreeMap<String, Option<String>> {
    let folders = |p: &Path| p.components().filter_map(|c| match c { std::path::Component::Normal(n) => Some(n.to_string_lossy().into_owned()), _ => None }).collect::<Vec<_>>();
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

/// `[projects] research_sharing` (`specs/115` §2 item 1): whether a session may read the research of the workspace's other projects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResearchSharing {
    /// A project's files are visible to that project only: the behaviour before `specs/115`.
    Project,
    /// The research of every project that is not private is readable from the others. The default (operator, 2026-11-14).
    Workspace,
}

impl ResearchSharing {
    pub fn as_str(self) -> &'static str {
        match self {
            ResearchSharing::Project => "project",
            ResearchSharing::Workspace => "workspace",
        }
    }
}

/// The workspace's setting, read from `config.toml` each time it is asked, so a change takes effect at the next search
/// (`specs/115` §2 item 4). A missing file or a missing key is the default, `workspace`. A file that cannot be read or parsed, or
/// a value that is neither word, is `project`: what cannot be read shares nothing.
pub fn research_sharing(ws_dir: &Path) -> ResearchSharing {
    let text = match std::fs::read_to_string(ws_dir.join("config.toml")) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return ResearchSharing::Workspace,
        Err(_) => return ResearchSharing::Project,
    };
    let Ok(root) = toml::from_str::<toml::Value>(&text) else { return ResearchSharing::Project };
    match root.get("projects").map(|p| p.get("research_sharing")) {
        None | Some(None) => ResearchSharing::Workspace,
        Some(Some(v)) if v.as_str() == Some("workspace") => ResearchSharing::Workspace,
        Some(Some(_)) => ResearchSharing::Project,
    }
}

/// What `delphi doctor` prints (`specs/115` §4 item 3): the setting and the private projects, by name.
pub fn research_sharing_line(ws_dir: &Path) -> String {
    let sharing = research_sharing(ws_dir);
    let private: Vec<String> = project_entries(ws_dir).into_iter().filter(|e| e.private).map(|e| e.name).collect();
    let what = match sharing {
        ResearchSharing::Workspace => "a session may read the research of the workspace's other projects, labelled, and nothing else of them",
        ResearchSharing::Project => "a project's research is read by that project only",
    };
    let private = if private.is_empty() { "private projects: none".to_string() } else { format!("private projects ({}): {}", private.len(), private.join(", ")) };
    format!("[projects] research_sharing = \"{}\": {}; {}", sharing.as_str(), what, private)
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
    #[cfg(test)]
    crate::mcp_roots::assert_unlocked();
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
    let Ok(cwd) = std::fs::canonicalize(cwd) else { return closed(format!("the directory {} cannot be resolved", cwd.display())) };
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

/// The answer of [`admit`].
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
                Ok(c) if c.to_str().is_none() => return (Admission::Home(Refusal::NotAdmitted), None),
                Ok(c) if c.is_dir() => c,
                Ok(_) => return (Admission::Home(Refusal::NotAdmitted), None),
                Err(_) => return (Admission::Home(Refusal::Stale), None),
            }
        }
        Candidate::Project(id) => match project_root(ws_dir, id).and_then(|r| std::fs::canonicalize(r).ok()) {
            Some(root) if root.to_str().is_none() => return (Admission::Home(Refusal::NotAdmitted), None),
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

/// [`admit_checked`] without the folder.
pub fn admit(ws_dir: &Path, launch_cwd: &Path, candidate: Candidate<'_>) -> Admission {
    admit_checked(ws_dir, launch_cwd, candidate).0
}

/// The app's mark (`specs/138b` §21.2 item 2): an empty file beside `scope`, written only when `app.project_open` makes the mission and
/// never added to one that exists. It says the mission's work, builds included, belongs to the project it is stamped with.
pub const APP_MARK: &str = "app";

/// Did `app.project_open` make the mission at `mission_dir`? Only a regular file counts, never a link.
pub fn app_marked(mission_dir: &Path) -> bool {
    std::fs::symlink_metadata(mission_dir.join(APP_MARK)).is_ok_and(|m| m.is_file())
}

/// The project a stamp's text names, a held one's included, registered or not; `None` for the default project, no stamp or anything else.
pub fn stamp_project(stamp: &str) -> Option<ProjectId> {
    let stamp = stamp.trim();
    ProjectId::parse(stamp.strip_prefix(HELD_STAMP).unwrap_or(stamp)).ok().filter(|id| id.as_str() != DEFAULT_PROJECT)
}

/// [`stamp_project`] of the mission at `mission_dir`. Unlike [`mission_scope_of`] it still names a project taken out of the registry, so
/// a mission of a removed project is never taken for one that has none.
pub fn stamped_project(mission_dir: &Path) -> Option<ProjectId> {
    stamp_project(&std::fs::read_to_string(mission_dir.join("scope")).ok()?)
}

/// Whether the mission at `mission_dir` has a stamp that names no project: a damaged one, one that cannot be read, or a held folder with
/// no id. Its project is not known, which is not the same as having none.
pub fn stamp_unread(mission_dir: &Path) -> bool {
    match std::fs::read_to_string(mission_dir.join("scope")) {
        Ok(s) => !["", DEFAULT_PROJECT].contains(&s.trim()) && stamp_project(&s).is_none(),
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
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

/// The root of the registered project `id` when [`admit`] admits it now, read from the registry on disk at each call; else why not.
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

/// The host line for a held `cwd`, or `None` when it is not held (`specs/058` §23.2 R4).
pub fn held_here(ws_dir: &Path, cwd: &Path) -> Option<String> {
    resolve(ws_dir, cwd).held.map(|h| held_line(ws_dir, &h))
}

/// `<ws>/local/projects/<id>`: refused when the directory is a symlink, so a layer cannot point at another's files.
pub fn layer_dir(ws_dir: &Path, id: &ProjectId) -> Result<PathBuf, String> {
    let dir = ws_dir.join("local/projects").join(id.as_str());
    match std::fs::symlink_metadata(&dir) {
        Ok(m) if m.file_type().is_symlink() => Err(format!("the layer of project {} is a symlink", id.as_str())),
        _ => Ok(dir),
    }
}

/// One loadable file with the layer it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopedSource {
    /// `home` or `project:<id>`.
    pub layer: String,
    /// For a project file: the home logical path it specializes. Both are listed; neither replaces the other.
    pub overrides: Option<String>,
    pub file: SourceFile,
}

/// The Markdown directories a project layer holds, as `(subdirectory, zone, default source)`. Everything a project
/// layer lists is untrusted until its own tier says otherwise; registration ratifies nothing (`specs/058` §4.1).
const PROJECT_DIRS: [(&str, &str, &str); 4] = [
    ("memory/agents", "memory", "external_untrusted"),
    ("knowledge", "knowledge", "external_untrusted"),
    ("context", "context", "external_untrusted"),
    ("staged", "staged", "external_untrusted"),
];

/// The active project's layer files alone, with the layer label.
fn project_files(ws_dir: &Path, active: &Active) -> (String, Vec<SourceFile>) {
    let mut project: Vec<SourceFile> = Vec::new();
    let mut label = String::new();
    if let Some(id) = &active.project {
        if let Ok(dir) = layer_dir(ws_dir, id) {
            label = id.label();
            for (sub, zone, source) in PROJECT_DIRS {
                md_files(&dir.join(sub), sub, zone, source, &mut project);
            }
        }
    }
    (label, project)
}

/// The home layer, then the active project's layer. A project file's `rel_path` is its logical path inside the layer,
/// so the two layers are told apart by `layer`, never by a rewritten name.
pub fn layered_sources(ws_dir: &Path, active: &Active) -> Vec<ScopedSource> {
    // The index's project layers (`specs/109` §11) are not home files: each project's own text is listed below, for its project only.
    let home: Vec<SourceFile> = crate::kb::sources(ws_dir).into_iter().filter(|f| f.zone != "project").collect();
    let (label, project) = project_files(ws_dir, active);
    let home_paths: std::collections::BTreeSet<String> = home.iter().map(|f| f.rel_path.clone()).collect();
    let mut out: Vec<ScopedSource> = home.into_iter().map(|file| ScopedSource { layer: "home".into(), overrides: None, file }).collect();
    for file in project {
        let overrides = home_paths.contains(&file.rel_path).then(|| file.rel_path.clone());
        out.push(ScopedSource { layer: label.clone(), overrides, file });
    }
    out
}

/// The project whose LAYER a mission reads (`<mission>/scope`): the stamped project while it is the default project or registered
/// here with its recorded root present. For layer reads only (`prompt_layer`, `host_noted::host_scope`).
///
/// `specs/058` §23.2 R4: a `held:` stamp, and a project whose recorded root is gone (it moved since the mission was stamped; its layer
/// is not read until the operator relinks it and a new session starts), give `None` here: a layer read fails closed. `None` here is NOT
/// "home-only" for anything but reading a layer: who may see a mission's records, and where its work goes, is [`mission_scope_of`],
/// where `Project(X)` stays X whether or not its root exists and `Held` is visible to no one and routes nowhere (red-team P0-1).
pub fn mission_layer(ws_dir: &Path, mission_dir: &Path) -> Option<ProjectId> {
    match mission_scope_of(ws_dir, mission_dir) {
        MissionScope::Project(id) if id.as_str() == DEFAULT_PROJECT || project_root(ws_dir, &id).is_some_and(|r| r.is_dir()) => Some(id),
        _ => None,
    }
}

/// Whether a record of a mission stamped `record` may be shown to a session whose own scope is `own` (`specs/115`, `specs/058` §23.2
/// R4): a home-only mission's records are shared, as the home layer is; a project's only inside that same project, whether or not its
/// root still exists; a held mission's to no one.
pub fn visible_to(record: &MissionScope, own: &MissionScope) -> bool {
    match record {
        MissionScope::None => true,
        MissionScope::Held(_) => false,
        MissionScope::Project(x) => matches!(own, MissionScope::Project(y) if y == x),
    }
}

/// The scope a host session sees records with: `Held` for a held folder, else its mission's stamp when the mission exists, else what
/// its folder resolves to (`specs/058` §23.2 R4).
pub fn host_visibility(ws_dir: &Path, mission_dir: &Path, cwd: &Path) -> MissionScope {
    let here = cwd.is_absolute().then(|| resolve(ws_dir, cwd));
    if let Some(h) = here.as_ref().and_then(|a| a.held.as_ref()) {
        return MissionScope::Held(h.id.clone().unwrap_or_default());
    }
    if mission_dir.exists() {
        return mission_scope_of(ws_dir, mission_dir);
    }
    match here.and_then(|a| a.project) {
        Some(id) => MissionScope::Project(id),
        None => MissionScope::None,
    }
}

/// The mission's stamp as typed (`specs/058` §23.2 R4): a project registered here, `held:<id>`, or nothing usable.
pub fn mission_scope_of(ws_dir: &Path, mission_dir: &Path) -> MissionScope {
    let Ok(raw) = std::fs::read_to_string(mission_dir.join("scope")) else { return MissionScope::None };
    let raw = raw.trim();
    if let Some(id) = raw.strip_prefix(HELD_STAMP) {
        return MissionScope::Held(id.chars().filter(char::is_ascii_hexdigit).take(32).collect());
    }
    match ProjectId::parse(raw) {
        Ok(id) if is_registered(ws_dir, &id) => MissionScope::Project(id),
        _ => MissionScope::None,
    }
}

/// The stamp a mission opened in `cwd` gets (`specs/058` §23.2 R4): the project the folder resolves to, `held:<id>` for a held
/// folder, or nothing (home-only).
pub fn stamp_for(ws_dir: &Path, cwd: &Path) -> Option<String> {
    let active = resolve(ws_dir, cwd);
    match (active.held, active.project) {
        (Some(h), _) => Some(format!("{HELD_STAMP}{}", h.id.unwrap_or_default())),
        (None, Some(id)) => Some(id.as_str().to_string()),
        (None, None) => None,
    }
}

/// `specs/058` §23.2 R4: the held line when a host's call is held, by its folder first and then by its mission's stamp; `None` when
/// neither is held. `mission_dir` need not exist.
///
/// Red-team P2: also refused when the session's folder cannot be resolved (a host still holding the old path after a move), and when
/// the mission's stamped project's recorded root is gone (it moved since the session was stamped).
pub fn held_call(ws_dir: &Path, mission_dir: &Path, cwd: &Path) -> Option<String> {
    if cwd.is_absolute() {
        if std::fs::canonicalize(cwd).is_err() {
            return Some(UNRESOLVED_LINE.to_string());
        }
        if let Some(line) = held_here(ws_dir, cwd) {
            return Some(line);
        }
    }
    match mission_scope_of(ws_dir, mission_dir) {
        MissionScope::Held(_) => Some(HELD_MISSION_LINE.to_string()),
        MissionScope::Project(id) if id.as_str() != DEFAULT_PROJECT && !project_root(ws_dir, &id).is_some_and(|r| r.is_dir()) => Some(MOVED_STAMP_LINE.to_string()),
        _ => None,
    }
}

/// The host line for a mission opened in a held folder, after the folder itself is no longer held (`specs/058` §23.2 R4).
pub const HELD_MISSION_LINE: &str = "this session was opened in a held folder and stays read-only; Delphi uses home scope: ask the operator";
/// The host line for a session whose folder cannot be resolved (it was moved or removed while the session ran).
pub const UNRESOLVED_LINE: &str = "this session's folder cannot be found; Delphi uses home scope and writes nothing: ask the operator";
/// The host line for a session stamped with a project whose registered folder is gone.
pub const MOVED_STAMP_LINE: &str = "this session's project was moved from its registered folder; Delphi uses home scope and writes nothing: ask the operator";

/// Most bytes of project layer a span's prompt carries.
const PROMPT_LAYER_BYTES: usize = 12_000;

/// The files of a mission's project layer that a span of `role` may be given, with the layer label: never another project's
/// layer, never another role's memory, never staged notes (those load only through an explicit search). `None` for a home-only
/// mission, a held or moved one, or an empty layer.
fn role_layer(ws_dir: &Path, mission_dir: &Path, role: &str) -> Option<(String, Vec<SourceFile>)> {
    let id = mission_layer(ws_dir, mission_dir)?;
    let (label, files) = project_files(ws_dir, &Active { project: Some(id), ..Active::default() });
    let own_memory = format!("memory/agents/{}/", role);
    let files: Vec<SourceFile> = files.into_iter().filter(|f| f.zone != "staged" && (f.zone != "memory" || f.rel_path.starts_with(&own_memory))).collect();
    (!files.is_empty()).then_some((label, files))
}

/// `files` counted by store and tier, as `context 2 (L0), knowledge 1 (L0)`: the store is the layer folder's fixed zone name and
/// the tier is the folder's (`PROJECT_DIRS`), so the text holds nothing a file wrote, not even its name (`specs/058` §24.8 P2-1(a)).
fn counted(files: &[&SourceFile]) -> String {
    let mut by: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for f in files {
        *by.entry((f.zone, crate::retrieval::tier_of(f.default_source).as_str())).or_default() += 1;
    }
    by.iter().map(|((store, tier), n)| format!("{store} {n} ({tier})")).collect::<Vec<_>>().join(", ")
}

/// What a READ-ONLY span of `role` in a mission scoped to a project reads from that project's layer, as one slice text with each
/// file under its layer label, or `None` for a home-only mission or an empty layer. The caller marks the span tainted: project
/// content is untrusted until its own tier says otherwise. A span with tools is never given this text; it gets
/// [`layer_count_line`] (`specs/058` §24.12, 058-A12-E1). What the byte budget leaves out is named by count, store and tier
/// (`specs/058` §24.4 AC-7: no silent cut).
pub fn prompt_layer(ws_dir: &Path, mission_dir: &Path, role: &str) -> Option<String> {
    let (label, files) = role_layer(ws_dir, mission_dir, role)?;
    let mut text = String::new();
    let mut left: Vec<&SourceFile> = Vec::new();
    for f in &files {
        if !left.is_empty() {
            left.push(f);
            continue;
        }
        let Ok(body) = std::fs::read_to_string(&f.path) else { continue };
        let entry = format!("[layer: {}, path: {}, source: {}]\n{}\n\n", label, f.rel_path, f.default_source, body.trim());
        if text.len() + entry.len() > PROMPT_LAYER_BYTES {
            left.push(f);
            continue;
        }
        text.push_str(&entry);
    }
    if !left.is_empty() {
        text.push_str(&format!("[layer: {}: {} more file(s) left out of this span by the {}-byte budget: {}]\n", label, left.len(), PROMPT_LAYER_BYTES, counted(&left)));
    }
    (!text.is_empty()).then_some(text)
}

/// The one Delphi-written line a span WITH TOOLS gets in place of the project layer (`specs/058` §24.12, 058-A12-E1, item 1): how
/// many of the layer's files exist for its role, by store and tier only, never a file's name, title or text (§24.8 P2-1(a)). It
/// carries nothing a file wrote, so it lowers no ceiling. `None` exactly when [`prompt_layer`] would load nothing, so the line is
/// present whenever files exist (§24.4 AC-7).
pub fn layer_count_line(ws_dir: &Path, mission_dir: &Path, role: &str) -> Option<String> {
    let (_, files) = role_layer(ws_dir, mission_dir, role)?;
    let all: Vec<&SourceFile> = files.iter().collect();
    Some(format!(
        "Project layer: {} file(s) of this mission's project are not shown in this span: {}. Project files are untrusted, so a span with tools is not given their text; a read-only span is, labelled. kb_search finds them by pointer.",
        all.len(),
        counted(&all)
    ))
}

/// Where a staged note goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    Home,
    Project(ProjectId),
}

/// `specs/058` §4.2. With nothing requested a note goes to the active project. An agent can ask for nothing else; the
/// operator may name home or another registered project, and the id is validated here.
pub fn route_staged(ws_dir: &Path, active: &Active, requested: Option<&Destination>, by_operator: bool) -> Result<Destination, String> {
    match (requested, &active.project) {
        (None, Some(id)) => Ok(Destination::Project(id.clone())),
        (None, None) => Err(active.held.as_ref().map(|h| held_line(ws_dir, h)).or_else(|| active.diagnostic.clone()).unwrap_or_else(|| "no project scope is active".into())),
        (Some(Destination::Project(id)), Some(a)) if id == a => Ok(Destination::Project(id.clone())),
        (Some(_), _) if !by_operator => Err("only the operator can choose a scope other than the active one".into()),
        (Some(Destination::Project(id)), _) if is_registered(ws_dir, id) => Ok(Destination::Project(id.clone())),
        (Some(Destination::Project(id)), _) => Err(format!("project {} is not registered in this workspace", id.as_str())),
        (Some(Destination::Home), _) => Ok(Destination::Home),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const C: &str = "cccccccccccccccccccccccccccccccc";

    fn register(ws: &Path, entries: &[(&str, &Path)]) {
        let projects: serde_json::Map<String, serde_json::Value> =
            entries.iter().map(|(id, root)| (id.to_string(), serde_json::json!({"project_id": id, "root": root, "display_name": id, "created_unix": 1}))).collect();
        fs::create_dir_all(ws.join("local")).unwrap();
        fs::write(ws.join("local/projects.json"), serde_json::json!({"schema": 1, "projects": projects}).to_string()).unwrap();
    }

    fn put(path: PathBuf, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    struct Fx {
        _d: tempfile::TempDir,
        ws: PathBuf,
        a: PathBuf,
        b: PathBuf,
        other: PathBuf,
    }

    fn fx() -> Fx {
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let (ws, a, b, other) = (base.join("ws"), base.join("a"), base.join("a/inner/b"), base.join("elsewhere"));
        for p in [&ws, &a, &b, &other, &a.join("src/deep")] {
            fs::create_dir_all(p).unwrap();
        }
        register(&ws, &[(A, &a), (B, &b)]);
        Fx { _d: d, ws, a, b, other }
    }

    fn id(s: &str) -> ProjectId {
        ProjectId::parse(s).unwrap()
    }

    /// `specs/115` §2 items 1 and 4: the default is `workspace`, the key is read at each call, and what cannot be read shares nothing.
    #[test]
    fn research_sharing_defaults_to_workspace_follows_the_file_and_fails_closed() {
        let f = fx();
        assert_eq!(research_sharing(&f.ws), ResearchSharing::Workspace, "no config file: the default");
        let set = |text: &str| fs::write(f.ws.join("config.toml"), text).unwrap();
        set("[workspace]\nname = \"w\"\n");
        assert_eq!(research_sharing(&f.ws), ResearchSharing::Workspace, "no key: the default");
        set("[projects]\nresearch_sharing = \"project\"\n");
        assert_eq!(research_sharing(&f.ws), ResearchSharing::Project);
        set("[projects]\nresearch_sharing = \"workspace\"\n");
        assert_eq!(research_sharing(&f.ws), ResearchSharing::Workspace, "a change takes effect at the next read");
        for bad in ["[projects]\nresearch_sharing = \"all\"\n", "[projects]\nresearch_sharing = true\n", "[projects]\nresearch_sharing = \"Workspace\"\n", "[projects\nresearch_sharing = \"workspace\"\n"] {
            set(bad);
            assert_eq!(research_sharing(&f.ws), ResearchSharing::Project, "{bad}");
        }
    }

    /// `specs/115` §2 item 2, §4 item 3: the private flag is read from the workspace's project list, and the doctor's line names the
    /// setting and the private projects. A list that cannot be trusted names no project at all.
    #[test]
    fn the_private_flag_is_read_from_the_project_list_and_the_doctor_line_names_it() {
        let f = fx();
        assert!(project_entries(&f.ws).iter().all(|e| !e.private), "no project is private until the operator says so");
        assert_eq!(research_sharing_line(&f.ws), "[projects] research_sharing = \"workspace\": a session may read the research of the workspace's other projects, labelled, and nothing else of them; private projects: none");
        fs::write(
            f.ws.join("local/projects.json"),
            serde_json::json!({"schema": 1, "projects": {A: {"project_id": A, "root": f.a, "display_name": "alpha"}, B: {"project_id": B, "root": f.b, "display_name": "beta", "private": true}}}).to_string(),
        )
        .unwrap();
        let entries = project_entries(&f.ws);
        assert_eq!(entries.iter().map(|e| (e.id.as_str(), e.name.as_str(), e.private)).collect::<Vec<_>>(), [(A, "alpha", false), (B, "beta", true)]);
        fs::write(f.ws.join("config.toml"), "[projects]\nresearch_sharing = \"project\"\n").unwrap();
        assert_eq!(research_sharing_line(&f.ws), "[projects] research_sharing = \"project\": a project's research is read by that project only; private projects (1): beta");
        // A flag that is not a boolean, or a registry that is otherwise corrupt, lists nothing.
        for bad in [serde_json::json!({"schema": 1, "projects": {A: {"project_id": A, "root": f.a, "private": "no"}}}).to_string(), "{not json".to_string(), serde_json::json!({"schema": 2, "projects": {}}).to_string()] {
            fs::write(f.ws.join("local/projects.json"), &bad).unwrap();
            assert!(project_entries(&f.ws).is_empty(), "{bad}");
        }
    }

    #[test]
    fn a_subdirectory_of_a_root_resolves_to_it_and_the_most_specific_nested_root_wins() {
        let f = fx();
        assert_eq!(resolve(&f.ws, &f.a.join("src/deep")).project, Some(id(A)));
        assert_eq!(resolve(&f.ws, &f.a.join("inner")).project, Some(id(A)), "the parent resumes outside the child's subtree");
        assert_eq!(resolve(&f.ws, &f.b).project, Some(id(B)));
        assert_eq!(resolve(&f.ws, &f.a.join("inner/b")).project, Some(id(B)));
    }

    #[test]
    fn an_unregistered_directory_gets_the_persistent_default_project_layer() {
        let f = fx();
        let active = resolve(&f.ws, &f.other);
        assert_eq!(active.project, Some(ProjectId::default_project()));
        put(layer_dir(&f.ws, &ProjectId::default_project()).unwrap().join("memory/agents/builder/lessons.md"), "default lesson\n");
        let items = layered_sources(&f.ws, &active);
        assert!(items.iter().any(|s| s.layer == "project:default" && s.file.rel_path == "memory/agents/builder/lessons.md"));
        assert!(resolve(&f.ws, &f.ws.join("nope")).project.is_none(), "a directory that cannot be resolved fails closed");
        let empty = tempfile::tempdir().unwrap();
        assert_eq!(resolve(empty.path(), &f.other).project, Some(ProjectId::default_project()), "no registry at all is the default project");
    }

    #[test]
    fn a_corrupt_or_ambiguous_registry_fails_closed_to_home_only() {
        let f = fx();
        fs::write(f.ws.join("local/projects.json"), "{not json").unwrap();
        let a = resolve(&f.ws, &f.a);
        assert!(a.project.is_none() && a.diagnostic.as_deref().unwrap().contains("corrupt"));
        register(&f.ws, &[(A, &f.a), (C, &f.a)]);
        let a = resolve(&f.ws, &f.a);
        assert!(a.project.is_none() && a.diagnostic.as_deref().unwrap().contains("same root"));
        fs::write(f.ws.join("local/projects.json"), serde_json::json!({"schema": 1, "projects": {"../x": {"project_id": "../x", "root": "/"}}}).to_string()).unwrap();
        assert!(resolve(&f.ws, &f.a).project.is_none(), "a spoofed id in the registry is corrupt");
        put(f.ws.join("local/memory/agents/builder/lessons.md"), "home lesson\n");
        assert!(layered_sources(&f.ws, &resolve(&f.ws, &f.a)).iter().all(|s| s.layer == "home"), "home stays available");
    }

    #[test]
    fn the_read_path_lists_home_and_project_items_with_labels_and_labels_an_override() {
        let f = fx();
        put(f.ws.join("local/memory/agents/builder/lessons.md"), "home lesson\n");
        put(f.ws.join("local/memory/agents/builder/only-home.md"), "x\n");
        let pa = layer_dir(&f.ws, &id(A)).unwrap();
        put(pa.join("memory/agents/builder/lessons.md"), "project lesson\n");
        put(pa.join("context/notes.md"), "project note\n");
        let items = layered_sources(&f.ws, &resolve(&f.ws, &f.a.join("src")));
        let find = |layer: &str, rel: &str| items.iter().find(|s| s.layer == layer && s.file.rel_path == rel);
        assert!(find("home", "memory/agents/builder/lessons.md").unwrap().overrides.is_none());
        assert!(find("home", "memory/agents/builder/only-home.md").is_some());
        let over = find(&id(A).label(), "memory/agents/builder/lessons.md").unwrap();
        assert_eq!(over.overrides.as_deref(), Some("memory/agents/builder/lessons.md"), "labelled, not silently merged");
        assert!(find(&id(A).label(), "context/notes.md").unwrap().overrides.is_none());
        assert_eq!(items.iter().filter(|s| s.file.rel_path == "memory/agents/builder/lessons.md").count(), 2, "both layers are listed");
        assert!(items.iter().filter(|s| s.layer != "home").all(|s| s.file.default_source == "external_untrusted"), "a project file gains no trust");
    }

    #[test]
    fn project_b_never_sees_project_a_and_a_spoofed_id_or_path_is_refused() {
        let f = fx();
        put(layer_dir(&f.ws, &id(A)).unwrap().join("memory/agents/builder/lessons.md"), "SECRET-A\n");
        let items = layered_sources(&f.ws, &resolve(&f.ws, &f.b));
        assert!(items.iter().all(|s| s.layer == "home" || s.layer == id(B).label()));
        assert!(items.iter().all(|s| !fs::read_to_string(&s.file.path).unwrap_or_default().contains("SECRET-A")));
        let default = layered_sources(&f.ws, &resolve(&f.ws, &f.other));
        assert!(default.iter().all(|s| !fs::read_to_string(&s.file.path).unwrap_or_default().contains("SECRET-A")), "nor does the default project");
        for bad in ["../" , "..", "../a", "a/../b", "/etc", "", "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA", "aaaa", "default/../x", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\u{0}"] {
            assert!(ProjectId::parse(bad).is_err(), "{:?}", bad);
        }
        let link = f.ws.join("local/projects").join(C);
        std::os::unix::fs::symlink(layer_dir(&f.ws, &id(A)).unwrap(), &link).unwrap();
        assert!(layer_dir(&f.ws, &id(C)).is_err(), "a layer that is a symlink to another's is refused");
    }

    #[test]
    fn staged_writes_route_to_the_active_scope_and_only_the_operator_chooses_another() {
        let f = fx();
        let in_a = resolve(&f.ws, &f.a);
        assert_eq!(route_staged(&f.ws, &in_a, None, false), Ok(Destination::Project(id(A))));
        assert_eq!(route_staged(&f.ws, &resolve(&f.ws, &f.other), None, false), Ok(Destination::Project(ProjectId::default_project())));
        assert_eq!(route_staged(&f.ws, &in_a, Some(&Destination::Project(id(A))), false), Ok(Destination::Project(id(A))));
        assert!(route_staged(&f.ws, &in_a, Some(&Destination::Project(id(B))), false).is_err(), "an agent cannot reach project B");
        assert!(route_staged(&f.ws, &in_a, Some(&Destination::Home), false).is_err(), "nor the broader home layer");
        assert_eq!(route_staged(&f.ws, &in_a, Some(&Destination::Home), true), Ok(Destination::Home));
        assert_eq!(route_staged(&f.ws, &in_a, Some(&Destination::Project(id(B))), true), Ok(Destination::Project(id(B))));
        assert!(route_staged(&f.ws, &in_a, Some(&Destination::Project(id(C))), true).is_err(), "an unregistered id is refused even for the operator");
        let closed = Active { diagnostic: Some("corrupt".into()), ..Active::default() };
        assert!(route_staged(&f.ws, &closed, None, false).is_err(), "a failed-closed scope writes nowhere");
    }

    /// spec 058 §4, unchanged by §24.12 (058-A12-E1) for a read-only span: the layer is its own project's, labelled, and never
    /// another project's, another role's memory or a staged note. The count line a span with tools gets instead covers the same
    /// files, by store and tier, and is `None` exactly when the layer is.
    #[test]
    fn a_missions_prompt_layer_is_its_own_projects_labelled_and_never_another_projects() {
        let f = fx();
        for (id, body) in [(A, "alpha convention"), (B, "bravo convention")] {
            put(layer_dir(&f.ws, &id_of(id)).unwrap().join("context/conv.md"), body);
            put(layer_dir(&f.ws, &id_of(id)).unwrap().join("memory/agents/builder/lessons.md"), &format!("{} lesson", body));
            put(layer_dir(&f.ws, &id_of(id)).unwrap().join("memory/agents/auditor/lessons.md"), &format!("{} auditor", body));
            put(layer_dir(&f.ws, &id_of(id)).unwrap().join("staged/m/n.md"), &format!("{} staged", body));
        }
        let mission = |name: &str, scope: Option<&str>| {
            let d = delphi_core::sessions::dir(&f.ws, name);
            fs::create_dir_all(&d).unwrap();
            if let Some(s) = scope {
                fs::write(d.join("scope"), s).unwrap();
            }
            d
        };
        let text = prompt_layer(&f.ws, &mission("ma", Some(A)), "builder").unwrap();
        assert!(text.contains(&format!("[layer: project:{}, path: context/conv.md, source: external_untrusted]", A)), "{}", text);
        assert!(text.contains("alpha convention") && text.contains("alpha convention lesson"));
        assert!(!text.contains("bravo") && !text.contains("auditor") && !text.contains("staged"));
        assert!(prompt_layer(&f.ws, &mission("mb", Some(B)), "builder").unwrap().contains("bravo convention"));
        assert_eq!(layer_count_line(&f.ws, &mission("ma", Some(A)), "builder").as_deref(), Some("Project layer: 2 file(s) of this mission's project are not shown in this span: context 1 (L0), memory 1 (L0). Project files are untrusted, so a span with tools is not given their text; a read-only span is, labelled. kb_search finds them by pointer."));
        assert_eq!(prompt_layer(&f.ws, &mission("none", None), "builder"), None, "a mission without scope loads nothing extra");
        assert_eq!(layer_count_line(&f.ws, &mission("none", None), "builder"), None);
        let unregistered = format!("{}ccc", &C[..29]);
        for bad in [C, "../b", "", unregistered.as_str()] {
            assert_eq!(prompt_layer(&f.ws, &mission("bad", Some(bad)), "builder"), None, "{:?}", bad);
            assert_eq!(layer_count_line(&f.ws, &mission("bad", Some(bad)), "builder"), None, "{:?}", bad);
        }
    }

    /// spec 058 §24.4 AC-7 and §24.8 P2-1(a) (058-A12-S1): what the read-only layer's byte budget leaves out is named by count,
    /// store and tier, never cut silently and never by file name.
    #[test]
    fn spec_058_ac_7_the_layer_budget_names_what_it_left_out_by_count_store_and_tier() {
        let f = fx();
        let layer = layer_dir(&f.ws, &id(A)).unwrap();
        // Folder order is memory, knowledge, context, and each folder by name.
        put(layer.join("knowledge/a-first.md"), &"x".repeat(PROMPT_LAYER_BYTES - 200));
        put(layer.join("context/b-second.md"), &"y".repeat(500));
        put(layer.join("context/c-third.md"), "small");
        let d = delphi_core::sessions::dir(&f.ws, "mc");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("scope"), A).unwrap();
        let text = prompt_layer(&f.ws, &d, "builder").unwrap();
        assert!(text.contains("a-first.md") && !text.contains("yyyy") && !text.contains("small"), "the first file fits, the rest do not");
        assert!(text.ends_with("2 more file(s) left out of this span by the 12000-byte budget: context 2 (L0)]\n"), "{}", &text[text.len() - 200..]);
        assert!(!text.contains("b-second") && !text.contains("c-third"), "what was left out is not named");
    }

    /// spec 058 §24.8 P2-1(b), narrowed by §24.12 item 3 (058-A12-E1): once spans with tools stop receiving the layer, its
    /// `context/` and `knowledge/` are still in the knowledge index (as the project's untrusted layer files), and the count line is
    /// present whenever the role has layer files. Findability by pointer, and indexing `memory/agents/<role>/`, are A12-S3's.
    #[test]
    fn spec_058_a12_e1_the_layer_stays_indexed_and_the_count_line_is_never_silent() {
        let f = fx();
        let layer = layer_dir(&f.ws, &id(A)).unwrap();
        let d = delphi_core::sessions::dir(&f.ws, "md");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("scope"), A).unwrap();
        assert_eq!(layer_count_line(&f.ws, &d, "builder"), None, "an empty layer: nothing to count");
        put(layer.join("context/conv.md"), "alpha convention");
        put(layer.join("knowledge/kb.md"), "alpha knowledge");
        let mut indexed: Vec<(String, &str, &str)> = crate::kb::sources(&f.ws).into_iter().filter(|s| s.rel_path.contains("/layer/")).map(|s| (s.rel_path, s.zone, s.default_source)).collect();
        indexed.sort();
        assert_eq!(indexed, [(format!("projects/{A}/layer/context/conv.md"), "project", "external_untrusted"), (format!("projects/{A}/layer/knowledge/kb.md"), "project", "external_untrusted")]);
        for (sub, n) in [("context/two.md", 3), ("knowledge/two.md", 4), ("memory/agents/builder/l.md", 5)] {
            put(layer.join(sub), "more");
            let line = layer_count_line(&f.ws, &d, "builder").expect("files exist: the line is there");
            assert!(line.starts_with(&format!("Project layer: {n} file(s)")), "{line}");
            assert!(!line.contains(".md") && !line.contains("alpha"), "store and tier only: {line}");
        }
        assert_eq!(layer_count_line(&f.ws, &d, "auditor").as_deref().map(|l| l.contains("memory")), Some(false), "another role's memory is not counted");
    }

    fn id_of(s: &str) -> ProjectId {
        ProjectId::parse(s).unwrap()
    }

    // ---- specs/058 A11 (§23): the held state ----

    /// A Delphi home with two workspaces, `w1` and `w2`, and folders outside it. Every path is canonical.
    struct Home {
        _d: tempfile::TempDir,
        base: PathBuf,
        w1: PathBuf,
        w2: PathBuf,
    }

    fn home() -> Home {
        let d = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(d.path()).unwrap();
        let (w1, w2) = (base.join("home/workspaces/w1"), base.join("home/workspaces/w2"));
        for p in [&w1, &w2] {
            fs::create_dir_all(p.join("local")).unwrap();
        }
        Home { _d: d, base, w1, w2 }
    }

    /// Register `entries` in `ws` (replacing its list) with markers at the roots that exist.
    fn reg(ws: &Path, entries: &[(&str, &Path)]) {
        register(ws, entries);
        for (id, root) in entries {
            if root.is_dir() {
                delphi_core::project_marker::write(root, id).unwrap();
            }
        }
    }

    fn dir(p: PathBuf) -> PathBuf {
        fs::create_dir_all(&p).unwrap();
        p
    }

    fn held_kind(ws: &Path, cwd: &Path) -> Option<HeldKind> {
        let a = resolve(ws, cwd);
        if a.held.is_some() {
            assert_eq!(a.project, None, "a held folder has no project layer, not even the default project's");
            assert_eq!(a.diagnostic, None, "held travels in its own field (R10)");
        }
        a.held.map(|h| h.kind)
    }

    /// specs/058 A11 AC-3, AC-19: a moved project is held at home scope, from its folder and every subfolder, never the default
    /// project; a copy is held as a copy; and a planted marker naming a registered id is one or the other, never that project's layer.
    #[test]
    fn a_moved_folder_and_its_subfolders_are_held_and_a_copy_is_a_copy() {
        let h = home();
        let a = dir(h.base.join("a"));
        reg(&h.w1, &[(A, &a)]);
        dir(a.join("src/deep"));
        assert_eq!(resolve(&h.w1, &a.join("src")).project, Some(id(A)), "consistent: the marker at the root leaves the project");
        assert_eq!(held_kind(&h.w1, &a), None);

        // A copy while the original is live, in this workspace (AC-19 first case: a planted marker with the root present).
        let copy = dir(h.base.join("elsewhere/copy"));
        fs::copy(a.join(".delphi-project"), copy.join(".delphi-project")).unwrap();
        assert_eq!(held_kind(&h.w1, &copy), Some(HeldKind::Copy));
        assert_eq!(resolve(&h.w1, &copy).held.unwrap().workspace.as_deref(), Some("w1"));

        // The move (AC-19 second case: the root is gone).
        let moved = h.base.join("moved");
        fs::rename(&a, &moved).unwrap();
        for cwd in [moved.clone(), moved.join("src"), moved.join("src/deep")] {
            assert_eq!(held_kind(&h.w1, &cwd), Some(HeldKind::Moved), "{}", cwd.display());
        }
        let held = resolve(&h.w1, &moved).held.unwrap();
        assert_eq!((held.id.as_deref(), held.workspace.as_deref()), (Some(A), Some("w1")));
        assert_eq!(held.marker_dir, moved);
        // With the original gone, the old copy is a moved folder too: a relink at a terminal decides which one it was.
        assert_eq!(held_kind(&h.w1, &copy), Some(HeldKind::Moved));
        // A folder in no project, and with no marker, keeps the default project.
        assert_eq!(resolve(&h.w1, &dir(h.base.join("plain"))).project, Some(ProjectId::default_project()));
    }

    /// specs/058 A11 AC-3, R3: an old root that cannot be judged holds the folder as Ambiguous: a changed marker, a missing marker,
    /// a missing parent, an absent mount location and an unreadable root.
    #[test]
    fn an_old_root_that_cannot_be_judged_is_ambiguous() {
        let h = home();
        let a = dir(h.base.join("a"));
        reg(&h.w1, &[(A, &a)]);
        let folder = dir(h.base.join("folder"));
        delphi_core::project_marker::write(&folder, A).unwrap();
        // The recorded root is present with another id's marker, then with none.
        delphi_core::project_marker::write(&a, B).unwrap();
        assert_eq!(held_kind(&h.w1, &folder), Some(HeldKind::Ambiguous), "a changed marker");
        fs::remove_file(a.join(".delphi-project")).unwrap();
        assert_eq!(held_kind(&h.w1, &folder), Some(HeldKind::Ambiguous), "a missing marker");
        // A missing parent.
        register(&h.w1, &[(A, &h.base.join("gone/deeper/a"))]);
        assert_eq!(held_kind(&h.w1, &folder), Some(HeldKind::Ambiguous), "a missing parent");
        // An absent mount location (on a machine without /Volumes the parent is missing too: Ambiguous either way).
        register(&h.w1, &[(A, Path::new("/Volumes/delphi-058-a11-absent-volume"))]);
        assert_eq!(held_kind(&h.w1, &folder), Some(HeldKind::Ambiguous), "an absent mount");
        assert!(mount_location(Path::new("/Volumes/Ext")) && mount_location(Path::new("/mnt/x")) && mount_location(Path::new("/media/u/x")) && mount_location(Path::new("/run/media/u/x")));
        assert!(!mount_location(Path::new("/Volumes/Ext/proj")) && !mount_location(Path::new("/srv/u/x")));
        // An unreadable root: its parent cannot be listed (skipped as root, where permissions do not bind).
        // SAFETY: geteuid has no preconditions.
        if unsafe { libc::geteuid() } != 0 {
            use std::os::unix::fs::PermissionsExt;
            let locked = dir(h.base.join("locked"));
            let inner = dir(locked.join("a"));
            register(&h.w1, &[(A, &inner)]);
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
            let kind = held_kind(&h.w1, &folder);
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(kind, Some(HeldKind::Ambiguous), "an unreadable root");
        }
    }

    /// specs/058 A11 AC-2 (R1): `resolve` never returns a project the path rule did not choose. A Moved or Copy marker under a
    /// registered parent drops to home-only (not the parent, not the claimed project); a marker at the parent's root naming it
    /// leaves it; a marker naming an id registered nowhere leaves the path rule.
    #[test]
    fn a_marker_narrows_the_path_rule_and_never_substitutes_a_project() {
        let h = home();
        let (p, a) = (dir(h.base.join("p")), dir(h.base.join("a")));
        reg(&h.w1, &[(C, &p), (A, &a)]);
        assert_eq!(resolve(&h.w1, &p).project, Some(id(C)), "a marker at P's root naming P leaves P");
        let unknown = dir(p.join("unknown"));
        delphi_core::project_marker::write(&unknown, B).unwrap();
        assert_eq!(resolve(&h.w1, &unknown).project, Some(id(C)), "an id registered nowhere leaves the path rule");
        let copy = dir(p.join("vendor/copy-of-a"));
        delphi_core::project_marker::write(&copy, A).unwrap();
        let r = resolve(&h.w1, &copy);
        assert_eq!((r.project, r.held.map(|x| x.kind)), (None, Some(HeldKind::Copy)), "not P, not A");
        fs::remove_dir_all(&a).unwrap();
        let r = resolve(&h.w1, &copy);
        assert_eq!((r.project, r.held.map(|x| x.kind)), (None, Some(HeldKind::Moved)), "not P, not A");
        // Explicit or not, the scope of another folder is what the path rule says.
        assert_eq!(resolve(&h.w1, &p).project, Some(id(C)));
    }

    /// specs/058 A11 AC-3, AC-5 (nested), R5: any marker on the walk holds the folder, not only the nearest. A folder below a
    /// nested foreign marker is held even when the nearest marker is consistent or unknown.
    #[test]
    fn a_nested_foreign_marker_holds_its_whole_subtree() {
        let h = home();
        let (p, a) = (dir(h.base.join("p")), dir(h.base.join("a")));
        let child = dir(h.base.join("p/vendor/x/child"));
        reg(&h.w1, &[(C, &p), (A, &a), (B, &child)]);
        let foreign = h.base.join("p/vendor/x");
        delphi_core::project_marker::write(&foreign, A).unwrap();
        assert_eq!(held_kind(&h.w1, &dir(foreign.join("src"))), Some(HeldKind::Copy));
        assert_eq!(held_kind(&h.w1, &child), Some(HeldKind::Copy), "the nearest marker (the child's own) is consistent; the foreign one above still holds");
        let unknown = dir(foreign.join("archive"));
        delphi_core::project_marker::write(&unknown, "dddddddddddddddddddddddddddddddd").unwrap();
        assert_eq!(held_kind(&h.w1, &unknown), Some(HeldKind::Copy), "the nearest marker is unknown");
        assert_eq!(resolve(&h.w1, &dir(p.join("docs"))).project, Some(id(C)), "outside the foreign subtree P is unchanged");
    }

    /// specs/058 A11 AC-6: a malformed marker anywhere on the walk holds the folder, and a link, a hardlink, a directory or an
    /// oversized file at the marker's name is reported, never skipped.
    #[test]
    fn a_malformed_marker_anywhere_on_the_walk_holds_the_folder() {
        let h = home();
        let p = dir(h.base.join("p"));
        reg(&h.w1, &[(C, &p)]);
        let deep = dir(p.join("a/b"));
        let marker = p.join("a/.delphi-project");
        let other = dir(h.base.join("other"));
        delphi_core::project_marker::write(&other, A).unwrap();
        type Plant = Box<dyn Fn()>;
        let (m, o) = (marker.clone(), other.join(".delphi-project"));
        let plants: Vec<(&str, Plant)> = vec![
            ("not JSON", Box::new({ let m = m.clone(); move || fs::write(&m, "{oops").unwrap() })),
            ("a symbolic link", Box::new({ let (m, o) = (m.clone(), o.clone()); move || std::os::unix::fs::symlink(&o, &m).unwrap() })),
            ("a dangling link", Box::new({ let m = m.clone(); move || std::os::unix::fs::symlink("/nonexistent-058", &m).unwrap() })),
            ("a hardlink", Box::new({ let (m, o) = (m.clone(), o.clone()); move || fs::hard_link(&o, &m).unwrap() })),
            ("a directory", Box::new({ let m = m.clone(); move || fs::create_dir(&m).unwrap() })),
            ("over 4 KiB", Box::new({ let m = m.clone(); move || fs::write(&m, format!("{{\"schema\":1,\"project_id\":\"{A}\",\"x\":\"{}\"}}", "y".repeat(5000))).unwrap() })),
        ];
        for (what, plant) in plants {
            plant();
            let r = resolve(&h.w1, &deep);
            assert_eq!((r.project.clone(), r.held.as_ref().map(|x| x.kind)), (None, Some(HeldKind::Ambiguous)), "{what}");
            assert_eq!(r.marker_problem.as_deref(), Some(MALFORMED_LINE), "{what}");
            assert!(r.held.unwrap().why.contains("cannot be used"), "{what}: reported to the operator");
            let _ = fs::remove_file(&marker).or_else(|_| fs::remove_dir(&marker));
        }
        assert_eq!(resolve(&h.w1, &deep).project, Some(id(C)));
        // Red-team P3 (R10): a malformed marker FURTHER up the walk is reported even when a nearer marker decides the held kind.
        let a = dir(h.base.join("a"));
        reg(&h.w1, &[(C, &p), (A, &a)]);
        delphi_core::project_marker::write(&deep, A).unwrap();
        fs::write(&marker, "{oops").unwrap();
        let r = resolve(&h.w1, &deep);
        assert_eq!(r.held.as_ref().map(|x| x.kind), Some(HeldKind::Copy), "the nearest marker decides the kind");
        assert_eq!(r.marker_problem.as_deref(), Some(MALFORMED_LINE), "the malformed one above is still reported");
    }

    /// specs/058 A11 AC-6 (R5): the walk climbs at most 32 levels, stops before `/` and before the user's home and anything above it,
    /// and does not run inside the Delphi home.
    #[test]
    fn the_walk_is_bounded() {
        let deep: PathBuf = (0..40).fold(PathBuf::from("/x"), |p, i| p.join(format!("d{i}")));
        let dirs = walk_dirs(&deep, None, None);
        assert_eq!(dirs.len(), WALK_LEVELS);
        assert_eq!(dirs[0], deep);
        assert!(walk_dirs(Path::new("/a/b"), None, None).iter().all(|d| d != Path::new("/")), "never `/`");
        assert_eq!(walk_dirs(Path::new("/a/b"), None, None), [PathBuf::from("/a/b"), PathBuf::from("/a")]);
        let user = Path::new("/hh/u");
        assert_eq!(walk_dirs(Path::new("/hh/u/p/src"), Some(user), None), [PathBuf::from("/hh/u/p/src"), PathBuf::from("/hh/u/p")], "stops before the user's home");
        assert!(walk_dirs(Path::new("/hh"), Some(user), None).is_empty(), "nor above it");
        assert!(walk_dirs(Path::new("/hh/u"), Some(user), None).is_empty());
        assert!(walk_dirs(Path::new("/d/dhome/workspaces/w/x"), None, Some(Path::new("/d/dhome"))).is_empty(), "no walk inside the Delphi home");
        // And for real: a marker in the user's home or the Delphi home is never read.
        let h = home();
        let a = dir(h.base.join("a"));
        reg(&h.w1, &[(A, &a)]);
        let user_home = dir(h.base.join("user"));
        let inside = dir(user_home.join("proj/src"));
        delphi_core::project_marker::write(&user_home, A).unwrap();
        assert_eq!(placement_in(Some(&h.base.join("home")), &h.w1, &inside, Some(&user_home)), None, "a marker at the user's home is not read");
        delphi_core::project_marker::write(&h.w1, A).unwrap();
        assert_eq!(placement_in(Some(&h.base.join("home")), &h.w1, &h.w1.join("local"), None), None, "no walk inside the Delphi home");
        assert!(placement_in(Some(&h.base.join("home")), &h.w1, &inside, None).is_some(), "the same folder, unbounded, is held");
    }

    /// specs/058 A11 AC-3 (R3): the same folder by another spelling is judged by identity; a root recorded under a spelling the path
    /// rule cannot match is held as Ambiguous, and a link left at the old path to the same folder is not a move.
    #[test]
    fn identity_not_spelling_decides() {
        let h = home();
        let a = dir(h.base.join("a"));
        let link = h.base.join("link-to-a");
        std::os::unix::fs::symlink(&a, &link).unwrap();
        reg(&h.w1, &[(A, &a)]);
        delphi_core::project_marker::write(&a, A).unwrap();
        register(&h.w1, &[(A, &link)]);
        let r = resolve(&h.w1, &a);
        assert_eq!((r.project, r.held.as_ref().map(|x| x.kind)), (None, Some(HeldKind::Ambiguous)));
        assert!(r.held.unwrap().why.contains("spelling"));
        // The same identity recorded in another workspace leaves this workspace's path rule alone.
        register(&h.w1, &[]);
        register(&h.w2, &[(A, &link)]);
        assert_eq!(resolve(&h.w1, &a).held, None);
    }

    /// specs/058 A11 AC-3, R3: a live root holding the same id in ANOTHER workspace makes this folder a copy, named by that workspace.
    #[test]
    fn a_copy_of_a_project_in_another_workspace_is_a_copy() {
        let h = home();
        let a = dir(h.base.join("a"));
        reg(&h.w2, &[(A, &a)]);
        let copy = dir(h.base.join("copy"));
        delphi_core::project_marker::write(&copy, A).unwrap();
        let held = resolve(&h.w1, &copy).held.unwrap();
        assert_eq!((held.kind, held.workspace.as_deref()), (HeldKind::Copy, Some("w2")));
        assert_eq!(resolve(&h.w1, &copy).project, None, "w1's default project is dropped too");
    }

    /// specs/058 A11 AC-17, AC-18 (R8, R10): the host lines carry no absolute path and say "ask the operator"; a Moved project is
    /// named only when it is in this workspace and not private; a Copy never names its project.
    #[test]
    fn the_host_lines_name_no_path_no_private_and_no_foreign_project() {
        let h = home();
        let a = dir(h.base.join("alpha-secret-path"));
        fs::write(
            h.w1.join("local/projects.json"),
            serde_json::json!({"schema": 1, "projects": {A: {"project_id": A, "root": a, "display_name": "alpha"}}}).to_string(),
        )
        .unwrap();
        let held = |kind, ws: Option<&str>| Held { kind, id: Some(A.into()), workspace: ws.map(String::from), marker_dir: a.clone(), why: format!("at {}", a.display()), recorded: Some(a.clone()), spelling: false };
        let lines = [
            held_line(&h.w1, &held(HeldKind::Moved, Some("w1"))),
            held_line(&h.w1, &held(HeldKind::Moved, Some("w2"))),
            held_line(&h.w1, &held(HeldKind::Copy, Some("w1"))),
            held_line(&h.w1, &held(HeldKind::Copy, Some("w2"))),
            held_line(&h.w1, &held(HeldKind::Ambiguous, Some("w1"))),
            held_line(&h.w1, &Held { kind: HeldKind::Ambiguous, id: None, workspace: None, marker_dir: a.clone(), why: String::new(), recorded: None, spelling: false }),
            held_line(&h.w1, &Held { spelling: true, ..held(HeldKind::Ambiguous, Some("w1")) }),
        ];
        // specs/058 A11 AC-24 (§23.3.3): S3 names `delphi relink` in the Moved and spelling lines, now that the command exists.
        assert_eq!(lines[0], "project alpha was moved from its registered folder; Delphi uses home scope here: ask the operator to run `delphi relink` in this folder");
        assert_eq!(lines[1], "a project was moved from its registered folder; Delphi uses home scope here: ask the operator to run `delphi relink` in this folder", "a project of another workspace is not named");
        for l in &lines[2..4] {
            assert_eq!(l, "this folder is a copy of a project registered elsewhere; Delphi uses home scope here: ask the operator");
        }
        assert_eq!(lines[4], "Delphi cannot tell whether this folder's project moved; it uses home scope here: ask the operator");
        assert_eq!(lines[5], MALFORMED_LINE);
        assert_eq!(lines[6], "this folder's registered spelling differs; Delphi uses home scope here: ask the operator to run `delphi relink` here");
        fs::write(
            h.w1.join("local/projects.json"),
            serde_json::json!({"schema": 1, "projects": {A: {"project_id": A, "root": a, "display_name": "alpha", "private": true}}}).to_string(),
        )
        .unwrap();
        let private = held_line(&h.w1, &held(HeldKind::Moved, Some("w1")));
        assert!(!private.contains("alpha"), "a private project is not named: {private}");
        for l in lines.iter().chain([&private]) {
            assert!(l.contains("ask the operator"), "{l}");
            assert!(!l.contains('/'), "{l}");
            assert!(!l.contains(&h.base.display().to_string()) && !l.contains("secret") && !l.contains(A), "{l}");
            assert!(!l.contains("no project scope"), "held is not a diagnostic: {l}");
            assert!(!l.contains("relink") || l.contains("ask the operator to run `delphi relink`"), "the command is the operator's to run: {l}");
        }
    }

    /// specs/058 A11 AC-24 (§23.3.3): the operator's line, from a real held folder, carries the paths and names and the command that
    /// fixes it: `delphi relink` for a move or a spelling, `delphi project clone` for a copy, the long form for an old root that
    /// cannot be judged; and `describe()`'s host line for the same folder carries none of the paths.
    #[test]
    fn the_operator_lines_name_the_paths_and_the_fix() {
        let h = home();
        let a = dir(h.base.join("a"));
        reg(&h.w1, &[(A, &a)]);
        let line = |cwd: &Path| {
            let held = resolve(&h.w1, cwd).held.expect("held");
            (operator_line(&h.w1, &held), held_line(&h.w1, &held))
        };
        let copy = dir(h.base.join("copy"));
        delphi_core::project_marker::write(&copy, A).unwrap();
        let (op, host) = line(&copy);
        assert_eq!(op, format!("this folder is a copy of project {A} (still at {}): run `delphi project clone` here", a.display()));
        assert!(!host.contains('/') && !host.contains(A), "{host}");

        let moved = h.base.join("moved");
        fs::rename(&a, &moved).unwrap();
        let (op, host) = line(&moved);
        assert_eq!(op, format!("project {A} isn't at {}: run `delphi relink` in its new folder", a.display()));
        assert!(host.ends_with("ask the operator to run `delphi relink` in this folder") && !host.contains('/'), "{host}");

        // An old root that cannot be judged (a missing parent): what was seen, and the long form with this folder.
        register(&h.w1, &[(A, &h.base.join("gone/deeper/a"))]);
        let (op, host) = line(&moved);
        assert!(op.contains(&h.base.join("gone/deeper/a").display().to_string()), "{op}");
        assert!(op.ends_with(&format!("run `delphi project relink {A} {} --workspace w1`", moved.display())), "{op}");
        assert!(!host.contains('/') && !host.contains("relink"), "{host}");

        // A spelling of this folder the path rule cannot match.
        let link = h.base.join("link-to-moved");
        std::os::unix::fs::symlink(&moved, &link).unwrap();
        register(&h.w1, &[(A, &link)]);
        let (op, host) = line(&moved);
        assert_eq!(op, format!("project {A} is registered as {}, another spelling of this folder: run `delphi relink` here", link.display()));
        assert!(host.ends_with("ask the operator to run `delphi relink` here") && !host.contains('/'), "{host}");

        // A malformed marker: what is wrong, and where.
        let bad = dir(h.base.join("bad"));
        fs::write(bad.join(".delphi-project"), "not an id\n").unwrap();
        let (op, host) = line(&bad);
        assert!(op.contains(&bad.display().to_string()) && op.ends_with("fix or remove that file"), "{op}");
        assert_eq!(host, MALFORMED_LINE);
    }

    /// specs/058 A11 AC-4 (R4): a mission opened in a held folder is stamped `held:<id>`, which `mission_scope_of` returns as `Held`,
    /// never `None`; it stays held after the folder is relinked; and a mission stamped with a project before it moved reads none of
    /// that project's layer from the moved folder.
    #[test]
    fn held_missions_stay_held_and_the_folder_outranks_the_stamp() {
        let h = home();
        let a = dir(h.base.join("a"));
        reg(&h.w1, &[(A, &a)]);
        put(layer_dir(&h.w1, &id(A)).unwrap().join("context/conv.md"), "alpha convention");
        let mission = |name: &str, stamp: Option<String>| {
            let d = delphi_core::sessions::dir(&h.w1, name);
            fs::create_dir_all(&d).unwrap();
            if let Some(s) = stamp {
                fs::write(d.join("scope"), s).unwrap();
            }
            d
        };
        // Before the move: a session stamped with A.
        let before = mission("host-before0001", stamp_for(&h.w1, &a));
        assert_eq!(mission_scope_of(&h.w1, &before), MissionScope::Project(id(A)));
        assert!(prompt_layer(&h.w1, &before, "builder").is_some());
        assert!(layer_count_line(&h.w1, &before, "builder").is_some());
        let moved = h.base.join("moved");
        fs::rename(&a, &moved).unwrap();
        // Continued from the moved folder: no A layer, for reads or writes.
        assert_eq!(crate::host_noted::host_scope(&h.w1, "host-before0001", &moved), None);
        assert_eq!(mission_layer(&h.w1, &before), None, "the stamped project's root is gone: its layer is not read");
        assert_eq!(prompt_layer(&h.w1, &before, "builder"), None);
        assert_eq!(layer_count_line(&h.w1, &before, "builder"), None, "spec 058 §24.12 (058-A12-E1): nor its count, for a span with tools");
        assert!(held_call(&h.w1, &before, &moved).is_some(), "writes from the moved folder are refused");
        // Red-team P2: a host still holding the old path after the move, and the same session from an unrelated folder.
        assert_eq!(held_call(&h.w1, &before, &a).as_deref(), Some(UNRESOLVED_LINE), "the old path cannot be resolved");
        assert_eq!(held_call(&h.w1, &before, &dir(h.base.join("unrelated"))).as_deref(), Some(MOVED_STAMP_LINE), "the stamped project's root is gone");
        assert_eq!(mission_scope_of(&h.w1, &before), MissionScope::Project(id(A)), "visibility and routing keep the project's own scope");
        // A new session in the held folder is stamped held.
        let stamp = stamp_for(&h.w1, &moved).unwrap();
        assert_eq!(stamp, format!("held:{A}"));
        let held = mission("host-held00000001", Some(stamp));
        assert_eq!(mission_scope_of(&h.w1, &held), MissionScope::Held(A.into()));
        assert_eq!(mission_layer(&h.w1, &held), None);
        // The operator relinks (here: the record is pointed at the new folder): the folder is no longer held, the held mission is.
        reg(&h.w1, &[(A, &moved)]);
        assert_eq!(resolve(&h.w1, &moved).project, Some(id(A)));
        assert_eq!(held_call(&h.w1, &held, &moved).as_deref(), Some(HELD_MISSION_LINE), "a held mission refuses writes for as long as it lives");
        assert_eq!(held_call(&h.w1, &before, &moved), None, "the earlier session is back in its project after the relink");
        assert_eq!(held_call(&h.w1, &delphi_core::sessions::dir(&h.w1, "host-new0000001"), &moved), None, "a new session gets the project");
        // A held stamp never routes staged notes anywhere (learn::staged_target parses no id out of it).
        assert!(ProjectId::parse(&format!("held:{A}")).is_err());
    }
}

#[cfg(test)]
mod admit_tests {
    use super::*;

    /// `<home>/workspaces/w` with the `(id, root)` projects registered, roots created.
    fn fixture(roots: &[(&str, &Path)]) -> (tempfile::TempDir, PathBuf) {
        let home = tempfile::tempdir().unwrap();
        let ws = home.path().join("workspaces/w");
        std::fs::create_dir_all(ws.join("local")).unwrap();
        let mut projects = serde_json::Map::new();
        for (id, root) in roots {
            std::fs::create_dir_all(root).unwrap();
            projects.insert((*id).into(), serde_json::json!({"project_id": id, "root": std::fs::canonicalize(root).unwrap()}));
        }
        std::fs::write(ws.join("local/projects.json"), serde_json::json!({"schema": 1, "projects": projects}).to_string()).unwrap();
        (home, ws)
    }

    fn id(s: &str) -> ProjectId {
        ProjectId::parse(s).unwrap()
    }

    #[test]
    fn a_registered_healthy_folder_is_admitted_and_nesting_is_unchanged() {
        let t = tempfile::tempdir().unwrap();
        let (outer, inner) = (t.path().join("33333333333333333333333333333333"), t.path().join("outer/inner"));
        let (_h, ws) = fixture(&[("33333333333333333333333333333333", &outer), ("44444444444444444444444444444444", &inner)]);
        let launch = t.path().join("elsewhere");
        std::fs::create_dir_all(&launch).unwrap();
        assert_eq!(admit(&ws, &launch, Candidate::Folder(&outer)), Admission::Project(id("33333333333333333333333333333333")));
        // The most specific registered root wins, as `resolve` has always chosen.
        assert_eq!(admit(&ws, &launch, Candidate::Folder(&inner)), Admission::Project(id("44444444444444444444444444444444")));
        std::fs::create_dir_all(inner.join("src")).unwrap();
        assert_eq!(admit(&ws, &launch, Candidate::Folder(&inner.join("src"))), Admission::Project(id("44444444444444444444444444444444")));
    }

    #[test]
    fn refusals_carry_one_closed_code_each() {
        let t = tempfile::tempdir().unwrap();
        let (a, gone, outside) = (t.path().join("a"), t.path().join("gone"), t.path().join("outside"));
        let (_h, ws) = fixture(&[("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", &a), ("dddddddddddddddddddddddddddddddd", &gone)]);
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::remove_dir_all(&gone).unwrap();
        let launch = outside.clone();
        assert_eq!(admit(&ws, &launch, Candidate::Folder(&outside)), Admission::Home(Refusal::Unregistered));
        assert_eq!(admit(&ws, &launch, Candidate::Folder(Path::new("rel"))), Admission::Home(Refusal::NotAdmitted));
        assert_eq!(admit(&ws, &launch, Candidate::Folder(&gone)), Admission::Home(Refusal::Stale));
        assert_eq!(admit(&ws, &launch, Candidate::Project(&id("dddddddddddddddddddddddddddddddd"))), Admission::Home(Refusal::Stale));
        assert_eq!(admit(&ws, &launch, Candidate::Project(&id("eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"))), Admission::Home(Refusal::Stale));
        assert_eq!(admit(&ws, &launch, Candidate::Project(&ProjectId::default_project())), Admission::Home(Refusal::Stale));
        for r in [Refusal::LaunchHeld, Refusal::LaunchChanged, Refusal::Held, Refusal::Unregistered, Refusal::NotAdmitted, Refusal::Ambiguous, Refusal::Stale] {
            assert!(!r.code().is_empty() && r.code().chars().all(|c| c.is_ascii_lowercase() || c == '_'));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_that_canonicalizes_to_a_non_utf8_folder_is_refused_before_binding() {
        use std::os::unix::ffi::OsStrExt;
        let t = tempfile::tempdir().unwrap();
        let a = t.path().join("a");
        let (_h, ws) = fixture(&[(&"a".repeat(32), &a)]);
        let mut bytes = t.path().as_os_str().as_bytes().to_vec();
        bytes.extend_from_slice(b"/odd\xFF");
        let odd = PathBuf::from(std::ffi::OsStr::from_bytes(&bytes));
        if std::fs::create_dir(&odd).is_err() {
            return; // this file system refuses names that are not UTF-8 (macOS); the Linux run covers it
        }
        let link = t.path().join("link");
        std::os::unix::fs::symlink(&odd, &link).unwrap();
        let launch = t.path().join("l");
        std::fs::create_dir_all(&launch).unwrap();
        assert!(std::fs::canonicalize(&link).unwrap().to_str().is_none(), "the fixture canonicalizes to a non-UTF-8 path");
        // Refused as not_admitted, not as unregistered: the check runs on the canonical path before anything is looked up.
        assert_eq!(admit_checked(&ws, &launch, Candidate::Folder(&link)), (Admission::Home(Refusal::NotAdmitted), None));
    }

    #[test]
    fn a_regular_file_is_not_a_candidate_even_inside_a_project() {
        let t = tempfile::tempdir().unwrap();
        let a = t.path().join("a");
        let (_h, ws) = fixture(&[(&"a".repeat(32), &a)]);
        let file = a.join("README.md");
        std::fs::write(&file, "x").unwrap();
        let launch = t.path().join("l");
        std::fs::create_dir_all(&launch).unwrap();
        assert_eq!(admit(&ws, &launch, Candidate::Folder(&file)), Admission::Home(Refusal::NotAdmitted));
        assert_eq!(admit(&ws, &launch, Candidate::Folder(&a)), Admission::Project(id(&"a".repeat(32))));
    }

    #[test]
    fn a_duplicate_registration_is_not_admitted() {
        let t = tempfile::tempdir().unwrap();
        let a = t.path().join("a");
        let (_h, ws) = fixture(&[("11111111111111111111111111111111", &a), ("22222222222222222222222222222222", &a)]);
        let launch = t.path().join("x");
        std::fs::create_dir_all(&launch).unwrap();
        assert_eq!(admit(&ws, &launch, Candidate::Folder(&a)), Admission::Home(Refusal::NotAdmitted));
    }

    #[test]
    fn a_held_folder_is_refused_and_a_held_launch_folder_refuses_every_candidate() {
        let t = tempfile::tempdir().unwrap();
        let (a, b) = (t.path().join("a"), t.path().join("b"));
        let (_h, ws) = fixture(&[("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", &a), ("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", &b)]);
        // A copy: a second folder holding the marker of a project that is live at its own root is held.
        let held = t.path().join("held");
        std::fs::create_dir_all(&held).unwrap();
        delphi_core::project_marker::write(&a, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
        delphi_core::project_marker::write(&held, "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
        assert!(resolve(&ws, &held).held.is_some(), "the fixture holds the folder");
        assert_eq!(admit(&ws, &a, Candidate::Folder(&held)), Admission::Home(Refusal::Held));
        // With the launch folder held, a healthy folder and a healthy project id are both refused `launch_held`.
        assert_eq!(admit(&ws, &held, Candidate::Folder(&a)), Admission::Home(Refusal::LaunchHeld));
        assert_eq!(admit(&ws, &held, Candidate::Project(&id("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"))), Admission::Home(Refusal::LaunchHeld));
    }

    /// Parity (`specs/062` Rule 2, "where it runs"): the function is pure, so the MCP process and the daemon, which run the same one,
    /// agree. Here the two spellings of one candidate, folder and project id, and a repeat call must agree on a fixture table; the
    /// daemon-side call joins this table when the daemon calls `admit` (a later part of S13a).
    #[test]
    fn admit_is_pure_and_its_spellings_agree_on_a_fixture_table() {
        let t = tempfile::tempdir().unwrap();
        let (a, b) = (t.path().join("a"), t.path().join("b"));
        let (_h, ws) = fixture(&[("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", &a), ("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", &b)]);
        let launch = t.path().join("l");
        std::fs::create_dir_all(&launch).unwrap();
        let before = std::fs::read(ws.join("local/projects.json")).unwrap();
        for (pid, root) in [("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", &a), ("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", &b)] {
            let by_folder = admit(&ws, &launch, Candidate::Folder(root));
            let by_id = admit(&ws, &launch, Candidate::Project(&id(pid)));
            assert_eq!(by_folder, Admission::Project(id(pid)));
            assert_eq!(by_folder, by_id);
            assert_eq!(by_folder, admit(&ws, &launch, Candidate::Folder(root)), "no hidden state");
        }
        // A symlink to a project is the project (the folder is canonicalised first).
        #[cfg(unix)]
        {
            let link = t.path().join("link");
            std::os::unix::fs::symlink(&a, &link).unwrap();
            assert_eq!(admit(&ws, &launch, Candidate::Folder(&link)), Admission::Project(id("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")));
        }
        assert_eq!(std::fs::read(ws.join("local/projects.json")).unwrap(), before, "read-only: the registry is untouched");
        assert!(!a.join(delphi_core::project_marker::NAME).exists() && !b.join(delphi_core::project_marker::NAME).exists(), "it writes no marker");
    }
}
