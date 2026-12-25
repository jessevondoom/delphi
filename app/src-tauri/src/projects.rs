//! The list of projects (spec 151 §14.6, §17.1): one line for each project registered in the Delphi home, whichever workspace holds it
//! and whether or not its Delphi runs.
//!
//! * **Read here, asked of nobody.** Each `<home>/workspaces/<name>/local/projects.json` is read by this process: a regular file of the
//!   operator's own, no link followed, at most [`LIST_BYTES_MAX`]. Whether a project's folder is gone or on hold is judged by the code the
//!   daemon judges with: `crates/delphi-core/src/project_scope.rs`, compiled into this app as it is.
//! * **Nothing here starts, attaches or writes** but [`remember`], which keeps the last pick in the app's own folder of the home.
//! * **What the window gets** is names, folder names, counts and fixed words: never a whole path, a command or a key's name.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{json, Value};

use crate::locate::{self, Found, State};
use crate::project_scope::{self, admit_project, clean_name, entries_of, told_apart, ProjectEntry, ProjectId, ProjectRefusal};

/// The most a workspace's list of projects may hold (§14.6 item 1).
pub const LIST_BYTES_MAX: u64 = 1024 * 1024;
/// At most this many folders of `<home>/workspaces/` are read for the list, in name order, as `delphi workspaces` reads at most; past it only
/// those of the open project, of the last pick and of one that waits.
pub const FOLDERS_MAX: usize = 1024;
/// At most this many lines are given to the window; the rest are counted (§17.1 item 6).
pub const LINES_MAX: usize = 200;

/// The words a line may carry beside its name (§14.6 item 1).
pub const UNREADABLE: &str = "can't be read";
pub const NO_FOLDER: &str = "folder not found";
pub const ON_HOLD: &str = "on hold";
pub const NOT_PAIRED: &str = "not paired";
pub const CRASHED: &str = "stopped unexpectedly";

/// What a waiting approval's project is called when no list of projects has its id any more (the words a card uses).
pub const UNKNOWN: &str = "A project Delphi has no record of now";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A registered project.
    Project,
    /// A workspace that has no project: opened by itself, under its own name.
    Plain,
    /// Approvals that belong to no project, in a workspace that has some: opened to answer them, and for no new work.
    Cards,
    /// Approvals of projects that are registered no more: opened to answer them, as [`Kind::Cards`] is.
    Gone,
    /// A workspace whose list of projects cannot be read.
    Unread,
}

/// One line of the list.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Line {
    /// What a pick names: `<workspace hash>/<project id>`, `<hash>/` for a workspace by itself, `<hash>/?` for projects gone.
    pub key: String,
    pub hash: String,
    pub project: Option<String>,
    pub kind: Kind,
    pub name: String,
    /// What tells it from another line of the same name.
    pub under: Option<String>,
    /// Its own waiting cards; `None` when they are not known.
    pub waiting: Option<u32>,
    pub status: Option<&'static str>,
    /// Why picking it starts nothing: the daemon's own word for the refusal, or `not_paired`.
    pub reason: Option<&'static str>,
    /// Whether its Delphi runs now.
    pub running: bool,
}

/// The lines, and how many the app read and did not give.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Lines {
    pub lines: Vec<Line>,
    pub more: usize,
}

/// A workspace's list of projects as the app reads it.
enum Listed {
    Projects(Vec<ProjectEntry>),
    Unreadable,
}

/// The bytes of `<ws>/local/projects.json`; `Ok(None)` when there is none. `Err` for anything but a regular file of `uid`'s, at most
/// [`LIST_BYTES_MAX`], reached through no link. The file is opened once, and what is read is the open file that was checked.
fn read_list(ws_dir: &Path, uid: u32) -> Result<Option<Vec<u8>>, ()> {
    use std::io::Read;
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    let or_none = |e: std::io::Error| if e.kind() == std::io::ErrorKind::NotFound { Ok(None) } else { Err(()) };
    let local = match std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NOFOLLOW | libc::O_DIRECTORY | libc::O_CLOEXEC).open(ws_dir.join("local")) {
        Ok(d) => d,
        Err(e) => return or_none(e),
    };
    // SAFETY: the folder's descriptor is open across the call, the name is NUL-terminated, and the descriptor returned is owned here alone.
    let fd = unsafe { libc::openat(local.as_raw_fd(), c"projects.json".as_ptr(), libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC) };
    if fd < 0 {
        return or_none(std::io::Error::last_os_error());
    }
    // SAFETY: `fd` was just opened and nothing else holds it.
    let file = unsafe { std::fs::File::from_raw_fd(fd) };
    let meta = file.metadata().map_err(|_| ())?;
    if !meta.is_file() || meta.uid() != uid {
        return Err(());
    }
    let mut out = Vec::new();
    file.take(LIST_BYTES_MAX + 1).read_to_end(&mut out).map_err(|_| ())?;
    if out.len() as u64 > LIST_BYTES_MAX { Err(()) } else { Ok(Some(out)) }
}

fn listed(ws_dir: &Path, uid: u32) -> Listed {
    match read_list(ws_dir, uid).map(|b| b.map(|b| entries_of(&b))) {
        Ok(None) => Listed::Projects(Vec::new()),
        Ok(Some(Ok(entries))) => Listed::Projects(entries),
        Ok(Some(Err(_))) | Err(()) => Listed::Unreadable,
    }
}

/// The word of a line for a project that is refused, and the refusal's own.
fn refused(ws_dir: &Path, id: &ProjectId) -> Option<(&'static str, &'static str)> {
    let why = admit_project(ws_dir, id).err()?;
    let word = match why {
        ProjectRefusal::FolderMissing => NO_FOLDER,
        ProjectRefusal::OnHold | ProjectRefusal::NotUsable => ON_HOLD,
        ProjectRefusal::ListUnreadable | ProjectRefusal::Unregistered => UNREADABLE,
    };
    Some((word, why.code()))
}

/// A line before its words: with the workspace's folder name and, for a project, its folder.
struct Raw {
    line: Line,
    ws: String,
    dir: PathBuf,
    root: Option<PathBuf>,
}

/// What tells lines of one name apart (§14.6 item 1): a project its parent folder's name, with the folders above as far as they are needed
/// ([`told_apart`], the daemon's own rule for a card's project); the same folder registered in two workspaces, and a line that is no
/// project, the workspace folder's name.
fn tell_apart(rows: &mut [Raw]) {
    let mut by_name: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        by_name.entry(r.line.name.clone()).or_default().push(i);
    }
    for (name, group) in by_name.into_iter().filter(|(_, g)| g.len() > 1) {
        let mut roots: Vec<PathBuf> = group.iter().filter_map(|&i| rows[i].root.clone()).collect();
        roots.sort();
        roots.dedup();
        // `told_apart` names entries by id, and one id may be registered in two workspaces: here each folder gets an id of its own.
        let id = |n: usize| ProjectId::parse(&format!("{n:032x}")).expect("32 hex digits");
        let entries: Vec<ProjectEntry> = roots.iter().enumerate().map(|(n, root)| ProjectEntry { id: id(n), name: name.clone(), root: root.clone(), private: false }).collect();
        let told = told_apart(&entries);
        let parent = |root: &Path| root.parent().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned());
        for &i in &group {
            let of_workspace = || rows[i].ws.clone();
            let under = match &rows[i].root {
                Some(root) if group.iter().filter(|&&o| rows[o].root.as_ref() == Some(root)).count() == 1 => {
                    let at = roots.binary_search(root).expect("its folder is in the group");
                    told.get(id(at).as_str()).cloned().flatten().or_else(|| parent(root)).unwrap_or_else(of_workspace)
                }
                _ => of_workspace(),
            };
            rows[i].line.under = Some(under.chars().filter(|c| !c.is_control()).collect());
        }
        // Two ids of one folder in one workspace, or a parent folder with a workspace's name, may still read the same.
        for step in 0..2 {
            let mut seen: BTreeMap<Option<String>, usize> = BTreeMap::new();
            for &i in &group {
                *seen.entry(rows[i].line.under.clone()).or_default() += 1;
            }
            for &i in &group {
                if seen[&rows[i].line.under] > 1 {
                    let more: String = if step == 0 { rows[i].ws.clone() } else { rows[i].line.key.chars().skip(13).take(6).collect() };
                    rows[i].line.under = Some(format!("{}, {more}", rows[i].line.under.clone().unwrap_or_default()));
                }
            }
        }
    }
}

/// What the lines are made from beside the home's own files.
pub struct With<'a> {
    /// The daemons [`locate::discover_as`] found, with the summaries that were read.
    pub found: &'a [Found],
    /// Whether this app holds a paired key for the home.
    pub paired: bool,
    /// `DELPHI_WORKSPACE`: the one workspace the list is narrowed to (§14.6 item 7).
    pub only: Option<&'a str>,
    /// Keys that are listed whatever the limit: the project that is open, and the last pick.
    pub keep: &'a [String],
    pub max: usize,
}

/// The list for `home` (§14.6 items 1, 3 and 4; §17.1 item 6): in the order of name, then of what tells equal names apart, then of id,
/// which no summary changes. Reads the home's files, and starts nothing.
pub fn lines(home: &Path, uid: u32, with: &With) -> Lines {
    let waits = |f: &&Found| f.summary.as_ref().and_then(|s| s.approvals).is_some_and(|n| n > 0);
    let wanted: BTreeSet<String> = with.keep.iter().filter_map(|k| k.split_once('/')).map(|(h, _)| h.to_string()).chain(with.found.iter().filter(waits).map(|f| f.hash.clone())).collect();
    let (folders, cut) = locate::scan_folders(home, uid, FOLDERS_MAX, &wanted);
    let mut rows: Vec<Raw> = Vec::new();
    for (ws, dir) in folders.into_iter().filter(|(n, _)| with.only.is_none_or(|o| o == n)) {
        let Some(hash) = locate::workspace_hash(&dir) else { continue };
        let found = with.found.iter().find(|f| f.hash == hash);
        let running = found.is_some_and(|f| f.answers || f.state == State::Unchecked);
        let crashed = found.is_some_and(|f| f.state == State::Stopped);
        let counts = found.filter(|f| f.state == State::Running).and_then(|f| f.summary.as_ref()).filter(|s| s.approvals.is_some());
        let line = |rest: &str, kind: Kind, name: &str, waiting: Option<u32>| {
            let project = (kind == Kind::Project).then(|| rest.to_string());
            Line { key: format!("{hash}/{rest}"), hash: hash.clone(), project, kind, name: name.to_string(), under: None, waiting, status: crashed.then_some(CRASHED), reason: None, running }
        };
        let mut push = |line: Line, root: Option<PathBuf>| rows.push(Raw { line, ws: ws.clone(), dir: dir.clone(), root });
        let shown = clean_name(&ws);
        match listed(&dir, uid) {
            Listed::Unreadable => {
                push(Line { status: Some(UNREADABLE), reason: Some(ProjectRefusal::ListUnreadable.code()), ..line("", Kind::Unread, &shown, None) }, None);
            }
            Listed::Projects(entries) if entries.is_empty() => push(line("", Kind::Plain, &shown, counts.map(|c| c.no_project)), None),
            Listed::Projects(entries) => {
                let mut left: BTreeSet<&str> = counts.map(|c| c.by_project.keys().map(String::as_str).collect()).unwrap_or_default();
                for e in &entries {
                    let id = e.id.as_str();
                    left.remove(id);
                    let name = Some(clean_name(&e.name)).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "project".into());
                    push(line(id, Kind::Project, &name, counts.map(|c| c.by_project.get(id).copied().unwrap_or(0))), Some(e.root.clone()));
                }
                let none = counts.map_or(0, |c| c.no_project);
                if none > 0 {
                    push(line("", Kind::Cards, &shown, Some(none)), None);
                }
                let gone = left.iter().filter_map(|id| counts.and_then(|c| c.by_project.get(*id))).fold(0u32, |a, n| a.saturating_add(*n));
                if gone > 0 {
                    push(line("?", Kind::Gone, UNKNOWN, Some(gone)), None);
                }
            }
        }
    }
    tell_apart(&mut rows);
    rows.sort_by(|a, b| (a.line.name.to_lowercase(), &a.line.name, &a.line.under, &a.line.key).cmp(&(b.line.name.to_lowercase(), &b.line.name, &b.line.under, &b.line.key)));
    let all = rows.len();
    if all > with.max {
        let first = |r: &Raw| with.keep.contains(&r.line.key) || r.line.waiting.is_some_and(|n| n > 0);
        let kept = rows.iter().filter(|r| first(r)).count();
        let mut room = with.max.saturating_sub(kept);
        rows.retain(|r| {
            let fits = first(r) || room > 0;
            room -= usize::from(fits && !first(r));
            fits
        });
    }
    let more = all - rows.len() + if with.only.is_some() { 0 } else { cut };
    let lines = rows
        .into_iter()
        .map(|mut r| {
            // Judged for the lines that are shown only: each reads folders.
            if let Some((word, why)) = r.line.project.as_deref().and_then(|id| ProjectId::parse(id).ok()).and_then(|id| refused(&r.dir, &id)) {
                (r.line.status, r.line.reason) = (Some(word), Some(why));
            }
            if r.line.reason.is_none() && !with.paired {
                (r.line.status, r.line.reason) = (Some(NOT_PAIRED), Some("not_paired"));
            }
            r.line
        })
        .collect();
    Lines { lines, more }
}

/// What a pick names, read again from the home's own files at the moment it is picked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub hash: String,
    /// The workspace's folder name: what it is started by.
    pub workspace: String,
    /// The project to open. `None`: the workspace by itself.
    pub project: Option<String>,
    /// Opened to answer approvals only ([`Kind::Cards`], [`Kind::Gone`]): new work is refused there.
    pub cards_only: bool,
}

/// The pick `key` names, or the word for why it cannot be opened: `unregistered` for one that is in no list any more, else what the
/// daemon would say ([`ProjectRefusal::code`]).
pub fn target(home: &Path, uid: u32, only: Option<&str>, key: &str) -> Result<Target, &'static str> {
    let gone = ProjectRefusal::Unregistered.code();
    let (hash, rest) = key.split_once('/').filter(|(h, _)| locate::is_hash(h)).ok_or(gone)?;
    let (folders, _) = locate::scan_folders(home, uid, FOLDERS_MAX, &BTreeSet::from([hash.to_string()]));
    let (workspace, dir) = folders.into_iter().filter(|(n, _)| only.is_none_or(|o| o == n)).find(|(_, d)| locate::workspace_hash(d).as_deref() == Some(hash)).ok_or(gone)?;
    let Listed::Projects(entries) = listed(&dir, uid) else { return Err(ProjectRefusal::ListUnreadable.code()) };
    let hash = hash.to_string();
    match rest {
        "" | "?" => Ok(Target { hash, workspace, project: None, cards_only: !entries.is_empty() }),
        id => {
            let id = ProjectId::parse(id).ok().filter(|i| i.as_str() != project_scope::DEFAULT_PROJECT).ok_or(gone)?;
            admit_project(&dir, &id).map_err(ProjectRefusal::code)?;
            Ok(Target { hash, workspace, project: Some(id.as_str().to_string()), cards_only: false })
        }
    }
}

/// The last pick, as it is kept: its line's key, and the name it had, for the sentence said when it is gone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Last {
    pub key: String,
    pub name: String,
}

const LAST_VERSION: u64 = 1;
const LAST_FILE: &str = "last-pick.json";

/// The last pick (§14.6 item 7), or `None` when there is none, or the file is not one this app wrote.
pub fn last(home: &Path) -> Option<Last> {
    let v = crate::marks::read_app_file(home, LAST_FILE, 4096)?;
    if v["version"].as_u64() != Some(LAST_VERSION) {
        return None;
    }
    let (hash, project) = (v["workspace"].as_str().filter(|h| locate::is_hash(h))?, v["project"].as_str().unwrap_or(""));
    if !project.is_empty() {
        ProjectId::parse(project).ok()?;
    }
    Some(Last { key: format!("{hash}/{project}"), name: clean_name(v["name"].as_str().unwrap_or("")) })
}

/// Keep `target` as the last pick, in the app's own folder of the home. One opened only for its approvals is not a pick to come back to.
pub fn remember(home: &Path, target: &Target, name: &str) -> Result<(), String> {
    if target.cards_only {
        return Ok(());
    }
    let kept: Value = json!({ "version": LAST_VERSION, "workspace": target.hash, "project": target.project, "name": clean_name(name) });
    crate::marks::write_app_file(home, LAST_FILE, &serde_json::to_vec(&kept).map_err(|e| e.to_string())?)
}
