//! The list of workspaces (`specs/136` §3.4): the daemons running in a home, merged by workspace hash with a bounded scan of
//! `<home>/workspaces/`, for `delphi workspaces`. The desktop app's `workspaces` read is the same list, written again in
//! `app/src-tauri/src/locate.rs` (the two programs share no code); `workspaces.fixture.json` holds the two equal (AC-7, AC-16).
//!
//! What is read: directory entries of `<home>/workspaces/` (names and file types, never a file's contents), the presence files of
//! `<home>/run/` (data, through [`presence::read`]), and each daemon's narrator socket (`hello`, then one `observe.state`). Nothing
//! is written, started or deleted. A presence file names how its daemon was started (`started_from`): shown only through
//! [`presence::started_from_shown`].

use crate::client::Client;
use crate::presence;
use crate::proto::Scope;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How much one listing reads (`specs/136` §3.4 item 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Entries of `<home>/workspaces/` looked at, in name order.
    pub folders: usize,
    /// Presence files, and narrator sockets, of `<home>/run/` looked at, in name order.
    pub run_entries: usize,
    /// Running daemons asked for a summary; one past this is `not checked`.
    pub summaries: usize,
}

/// `delphi workspaces` reads up to 1,024 folders and run entries, and asks every running daemon it found.
pub const CLI_LIMITS: Limits = Limits { folders: 1024, run_entries: 1024, summaries: 1024 };

/// The app's limits (`app/src-tauri/src/locate.rs`: 64 folders, `RUN_ENTRIES_MAX`, `SUMMARIES_MAX`), for the tests that hold the two
/// lists equal.
pub const APP_LIMITS: Limits = Limits { folders: 64, run_entries: 32, summaries: 8 };

/// No more names than this are taken from one folder before they are sorted, however many it holds.
const NAMES_MAX: usize = 65_536;
/// How long a probe waits for `hello`, as the app waits (`app/src-tauri/src/locate.rs`). A busy machine answers late; a socket that
/// takes the connection and still does not answer in time is `not checked`, never `stopped` (§3.4 item 6).
pub const PROBE_TIMEOUT: Duration = Duration::from_millis(2000);
const SUMMARY_TIMEOUT: Duration = Duration::from_secs(2);
/// Daemons asked at once.
const PARALLEL: usize = 16;

/// The states a listed workspace is in: spec 130's, `not running`, and `not checked` (§3.4 items 2 and 6). The order is the list's.
pub const STATES: [&str; 7] = ["needs you", "not checked", "working", "idle", "stopped", "older daemon", "not running"];

/// A folder of `<home>/workspaces/` that is a workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub name: String,
    pub path: PathBuf,
}

/// The names of a folder's entries in name order, at most [`NAMES_MAX`] of them. Only names are read.
fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().take(NAMES_MAX).map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

/// The workspaces of `<home>/workspaces/` (§3.4 item 1): of the first `max` entries in name order, the ones that are directories
/// (not symbolic links), owned by `uid`, holding a regular `config.toml`. Returns them and how many entries were past `max` and not
/// looked at. Reads names and file types only.
pub fn scan_folders(home: &Path, uid: u32, max: usize) -> (Vec<Folder>, usize) {
    let root = home.join("workspaces");
    let all = names(&root);
    let cut = all.len().saturating_sub(max);
    let found = all
        .into_iter()
        .take(max)
        .filter_map(|name| {
            let path = root.join(&name);
            let meta = std::fs::symlink_metadata(&path).ok()?;
            let config = std::fs::symlink_metadata(path.join("config.toml")).ok()?;
            (meta.file_type().is_dir() && meta.uid() == uid && config.file_type().is_file()).then_some(Folder { name, path })
        })
        .collect();
    (found, cut)
}

/// What a running daemon says through `observe.state`: the counts a list needs. Tokens and money are not read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Summary {
    pub running: u32,
    pub waiting: u32,
    pub escalated: u32,
    /// The cards of every kind waiting in the whole daemon, whatever mission it has open; `None` when it does not say (`specs/138b` §21.2 item 5).
    pub approvals: Option<u32>,
}

/// The cards waiting in a daemon, out of its `observe.state`'s `waiting`: each project's, and those of none. `None` for a daemon from
/// before that field, or one of another form: its `approvals` are of the open mission alone, so a number made from them could be too low.
fn cards_waiting(state: &Value) -> Option<u32> {
    let mut sum = state["waiting"]["no_project"].as_u64()?;
    for n in state["waiting"]["projects"].as_object()?.values() {
        sum = sum.saturating_add(n.as_u64()?);
    }
    Some(sum.min(u64::from(u32::MAX)) as u32)
}

impl Summary {
    pub fn of(state: &Value) -> Summary {
        let count = |s: &str| state["agents"].as_object().map(|a| a.values().filter(|r| r["state"].as_str() == Some(s)).count() as u32).unwrap_or(0);
        Summary { running: count("running"), waiting: count("waiting on you"), escalated: count("escalated"), approvals: cards_waiting(state) }
    }

    /// `None` when the daemon does not say what waits in all its projects: `not checked`, never 0.
    pub fn needs_you(&self) -> Option<u32> {
        Some(self.approvals?.saturating_add(self.waiting + self.escalated))
    }

    /// Spec 130's rule (`app/src/daemons.ts`, `cardState`): something waits on the operator, else agents run, else idle.
    pub fn state(&self) -> &'static str {
        match self.needs_you() {
            None => "not checked",
            Some(n) if n > 0 => "needs you",
            Some(_) if self.running > 0 => "working",
            Some(_) => "idle",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// Its socket answered, and what answered is the daemon that wrote the file.
    Running,
    /// A file, and nothing behind it that answers as that daemon: its socket refuses a connection (or is gone), or another
    /// daemon answered.
    Stopped,
    /// A narrator socket with no presence file that takes a connection: a daemon from before spec 130. One that refuses a
    /// connection is a dead leftover and is not listed (its folder, if any, is `not running`).
    Older,
    /// A file, and a socket that took the connection but did not answer `hello` in time: `not checked` (§3.4 item 6).
    Unchecked,
}

/// A daemon found in `<home>/run/`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Daemon {
    pub hash: String,
    pub seen: Seen,
    pub name: String,
    pub workspace: String,
    pub version: String,
    pub pid: u64,
    pub started_from: &'static str,
    pub narrator: PathBuf,
}

/// Twelve lower-case hex characters: the workspace hash that names a daemon's files.
pub fn is_hash(s: &str) -> bool {
    s.len() == 12 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The presence files and narrator sockets of `<home>/run/`, at most `max` of each in name order, and the hashes of the ones past
/// that, which were not looked at.
fn scan_run(home: &Path, uid: u32, max: usize) -> (BTreeMap<String, presence::Presence>, Vec<String>, BTreeSet<String>) {
    let run = home.join("run");
    let (mut files, mut sockets, mut cut) = (BTreeMap::new(), Vec::new(), BTreeSet::new());
    let (mut seen_files, mut seen_sockets) = (0, 0);
    for name in names(&run) {
        if let Some(hash) = name.strip_suffix(".json").filter(|h| is_hash(h)) {
            seen_files += 1;
            if seen_files > max {
                cut.insert(hash.to_string());
                continue;
            }
            let path = run.join(&name);
            let owned = std::fs::symlink_metadata(&path).is_ok_and(|m| m.uid() == uid);
            if let Some(p) = owned.then(|| presence::read(&path)).flatten() {
                files.insert(hash.to_string(), p);
            }
        } else if let Some(hash) = name.strip_suffix(".narrator.sock").filter(|h| is_hash(h)) {
            seen_sockets += 1;
            if seen_sockets > max {
                cut.insert(hash.to_string());
            } else if std::fs::symlink_metadata(run.join(&name)).is_ok_and(|m| m.file_type().is_socket()) {
                sockets.push(hash.to_string());
            }
        }
    }
    (files, sockets, cut)
}

/// What a probe of a narrator socket found (the app's `locate::Probe` has the same three).
#[derive(Debug, Clone, PartialEq)]
pub enum Probe {
    /// It answered `hello`: the reply.
    Answered(Value),
    /// It took the connection, and gave no `hello` in time.
    Silent,
    /// Nothing took the connection: no socket, or one nobody listens on.
    Refused,
}

/// Say hello on a narrator socket, within `timeout`.
pub fn probe_with(socket: &Path, timeout: Duration) -> Probe {
    let Ok(mut c) = Client::connect(socket) else {
        return Probe::Refused;
    };
    let hello = (|| {
        c.set_read_timeout(Some(timeout)).ok()?;
        let token = c.issue_token(Scope::Narrator).ok()?;
        c.hello(&token).ok()
    })();
    hello.map_or(Probe::Silent, Probe::Answered)
}

fn probe(socket: &Path) -> Probe {
    probe_with(socket, PROBE_TIMEOUT)
}

/// The state of a daemon from its presence file (when there is one) and what its probe found (spec 130 §2 items 3 and 4, spec 136
/// §3.4 item 6), as the app's `locate::state_of` decides it. `None`: a socket with no file that refuses a connection, a leftover.
pub fn seen(p: Option<&presence::Presence>, probe: &Probe) -> Option<Seen> {
    Some(match (p, probe) {
        (Some(p), Probe::Answered(h)) if hello_matches(h, p) => Seen::Running,
        (Some(_), Probe::Silent) => Seen::Unchecked,
        (Some(_), _) => Seen::Stopped,
        (None, Probe::Refused) => return None,
        (None, _) => Seen::Older,
    })
}

/// Whether the daemon that answered `hello` is the one that wrote the presence file: by its instance when the reply names one,
/// otherwise by the pid every reply carries (as `app/src-tauri/src/locate.rs` decides).
fn hello_matches(hello: &Value, p: &presence::Presence) -> bool {
    match hello["instance"].as_str() {
        Some(i) => i == p.instance,
        None => hello["pid"].as_u64() == Some(p.pid as u64),
    }
}

/// `observe.state` over a short-lived narrator connection, within [`SUMMARY_TIMEOUT`].
fn read_summary(socket: &Path) -> Option<Summary> {
    let started = Instant::now();
    let mut c = Client::connect(socket).ok()?;
    c.set_read_timeout(Some(SUMMARY_TIMEOUT)).ok()?;
    let token = c.issue_token(Scope::Narrator).ok()?;
    c.hello(&token).ok()?;
    c.set_read_timeout(Some(SUMMARY_TIMEOUT.saturating_sub(started.elapsed()).max(Duration::from_millis(50)))).ok()?;
    let state = c.call("observe.state", json!({})).ok()?;
    state.is_object().then(|| Summary::of(&state))
}

/// Run `f` over `items`, [`PARALLEL`] at a time, keeping the order.
fn parallel<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let mut out = Vec::with_capacity(items.len());
    for chunk in items.chunks(PARALLEL) {
        let got: Vec<R> = std::thread::scope(|s| {
            let jobs: Vec<_> = chunk.iter().map(|i| s.spawn(|| f(i))).collect();
            jobs.into_iter().map(|j| j.join().expect("a probe thread panicked")).collect()
        });
        out.extend(got);
    }
    out
}

/// Every daemon of `home`'s run folder (spec 130 §3.1, read here as the app's `discover` reads it), and the hashes past the limit.
pub fn discover(home: &Path, uid: u32, max: usize) -> (Vec<Daemon>, BTreeSet<String>) {
    let (files, sockets, cut) = scan_run(home, uid, max);
    let mut wanted: Vec<(String, Option<presence::Presence>)> = files.into_iter().map(|(h, p)| (h, Some(p))).collect();
    let bare: Vec<String> = sockets.into_iter().filter(|h| !wanted.iter().any(|(w, _)| w == h)).collect();
    wanted.extend(bare.into_iter().map(|h| (h, None)));
    let run = home.join("run");
    let mut out: Vec<Daemon> = parallel(&wanted, |(hash, p)| {
        let narrator = run.join(format!("{hash}.narrator.sock"));
        let probed = probe(&narrator);
        let seen = seen(p.as_ref(), &probed)?;
        let hello = match probed {
            Probe::Answered(h) => Some(h),
            _ => None,
        };
        Some(match p {
            Some(p) => Daemon {
                hash: hash.clone(),
                seen,
                name: p.workspace_name.clone(),
                workspace: p.workspace.clone(),
                version: p.binary_version.clone(),
                pid: p.pid as u64,
                started_from: presence::started_from_shown(p.started_from.as_deref()),
                narrator,
            },
            None => {
                let version = hello.as_ref().and_then(|h| h["binary_version"].as_str()).unwrap_or("").chars().filter(|c| !c.is_control()).take(64).collect();
                let pid = hello.as_ref().and_then(|h| h["pid"].as_u64()).unwrap_or(0);
                Daemon { hash: hash.clone(), seen, name: String::new(), workspace: String::new(), version, pid, started_from: "unknown", narrator }
            }
        })
    })
    .into_iter()
    .flatten()
    .collect();
    out.sort_by(|a, b| (&a.name, &a.hash).cmp(&(&b.name, &b.hash)));
    (out, cut)
}

/// One workspace of the list. Shown as text; nothing in it is run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub hash: String,
    pub name: String,
    /// One of [`STATES`].
    pub state: &'static str,
    pub path: String,
    pub version: Option<String>,
    /// Approvals, agents waiting on the operator and escalations; `None` when the daemon was not asked or is not running.
    pub needs_you: Option<u32>,
    /// From the presence file, through [`presence::started_from_shown`]; `None` when there is no presence file.
    pub started_from: Option<&'static str>,
    pub pid: Option<u64>,
    /// [`presence::selector`]; `None` for a workspace outside `<home>/workspaces/`.
    pub selector: Option<String>,
    /// The command that opens it, `delphi <selector>`.
    pub command: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Listing {
    pub home: String,
    pub workspaces: Vec<Entry>,
    /// Entries past a limit that were not looked at (§3.4 item 6): folders, and daemons of the run folder not otherwise shown.
    pub not_shown: usize,
    /// The list's last line when `not_shown` is not 0.
    pub overflow: Option<String>,
}

/// The last line of a list a limit cut (§3.4 item 6): how many were not shown, and the command that reads more.
pub fn overflow_line(not_shown: usize) -> Option<String> {
    (not_shown > 0).then(|| format!("{not_shown} more not shown: the list stops at its limit. `delphi workspaces` reads up to 1,024."))
}

/// Whether `name` is a single plain path component, so `<home>/workspaces/<name>` names a folder directly inside it.
fn one_component(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains('/') && !name.contains('\0')
}

/// Merge what the run folder and the scan found (§3.4 item 1), by hash. `summaries` holds the summary of each daemon asked, by hash;
/// a running daemon with none is `not checked`, and so is a folder whose files in the run folder were past the limit (`cut`).
pub fn merge(home: &Path, default_home: Option<&Path>, folders: Vec<Folder>, daemons: Vec<Daemon>, summaries: &BTreeMap<String, Summary>, cut: &BTreeSet<String>, folders_cut: usize) -> Listing {
    let ws_root = std::fs::canonicalize(home.join("workspaces")).ok();
    let mut by_hash: BTreeMap<String, Folder> = BTreeMap::new();
    for f in folders {
        if let Ok(h) = crate::spawn::workspace_hash(&f.path) {
            by_hash.insert(h, f);
        }
    }
    let command = |s: &Option<String>| s.as_ref().map(|s| format!("delphi {s}"));
    let mut out = Vec::new();
    for d in daemons {
        let folder = by_hash.remove(&d.hash);
        let name = folder.as_ref().map(|f| f.name.clone()).unwrap_or_else(|| d.name.clone());
        let path = folder.as_ref().map(|f| f.path.to_string_lossy().into_owned()).unwrap_or_else(|| d.workspace.clone());
        // In the home's folder: found by the scan, or a folder of that name there whose canonical path is the daemon's.
        let in_home = folder.is_some() || (one_component(&name) && ws_root.as_ref().is_some_and(|r| std::fs::canonicalize(r.join(&name)).is_ok_and(|c| c == Path::new(&d.workspace))));
        let summary = summaries.get(&d.hash);
        let state = match d.seen {
            Seen::Running => summary.map(Summary::state).unwrap_or("not checked"),
            Seen::Unchecked => "not checked",
            Seen::Stopped => "stopped",
            Seen::Older => "older daemon",
        };
        let has_file = d.seen != Seen::Older;
        let selector = presence::selector(&name, in_home, home, default_home);
        out.push(Entry {
            hash: d.hash,
            name,
            state,
            path,
            version: (!d.version.is_empty()).then_some(d.version),
            needs_you: if d.seen == Seen::Running { summary.and_then(Summary::needs_you) } else { None },
            started_from: has_file.then_some(d.started_from),
            pid: (d.pid != 0).then_some(d.pid),
            command: command(&selector),
            selector,
        });
    }
    let mut run_cut_shown = 0;
    for (hash, f) in by_hash {
        let unread = cut.contains(&hash);
        run_cut_shown += unread as usize;
        let selector = presence::selector(&f.name, true, home, default_home);
        out.push(Entry {
            hash,
            name: f.name,
            state: if unread { "not checked" } else { "not running" },
            path: f.path.to_string_lossy().into_owned(),
            version: None,
            needs_you: None,
            started_from: None,
            pid: None,
            command: command(&selector),
            selector,
        });
    }
    out.sort_by(|a, b| {
        let rank = |e: &Entry| STATES.iter().position(|s| *s == e.state).unwrap_or(STATES.len());
        (rank(a), &a.name, &a.hash).cmp(&(rank(b), &b.name, &b.hash))
    });
    let not_shown = folders_cut + cut.len() - run_cut_shown.min(cut.len());
    Listing { home: home.to_string_lossy().into_owned(), workspaces: out, not_shown, overflow: overflow_line(not_shown) }
}

/// The list for `home`, read with `limits`, for the operator whose user id is `uid`.
pub fn list_as(home: &Path, default_home: Option<&Path>, uid: u32, limits: Limits) -> Listing {
    let (folders, folders_cut) = scan_folders(home, uid, limits.folders);
    let (daemons, cut) = discover(home, uid, limits.run_entries);
    let asked: Vec<&Daemon> = daemons.iter().filter(|d| d.seen == Seen::Running).take(limits.summaries).collect();
    let read = parallel(&asked, |d| (d.hash.clone(), read_summary(&d.narrator)));
    let summaries: BTreeMap<String, Summary> = read.into_iter().filter_map(|(h, s)| s.map(|s| (h, s))).collect();
    merge(home, default_home, folders, daemons, &summaries, &cut, folders_cut)
}

/// The list for `home` as `delphi workspaces` reads it: as this user, with [`CLI_LIMITS`].
pub fn list(home: &Path, default_home: Option<&Path>) -> Listing {
    // SAFETY: geteuid has no preconditions.
    list_as(home, default_home, unsafe { libc::geteuid() }, CLI_LIMITS)
}

/// Text with every control character replaced, for a terminal.
fn shown(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { '?' } else { c }).collect()
}

/// `delphi workspaces` as text: a table of name, state, needs-you count, version, how it was started and path, then the overflow
/// line when a limit cut the list.
pub fn render(l: &Listing) -> String {
    if l.workspaces.is_empty() && l.overflow.is_none() {
        return format!("No workspace in {}, and no daemon running.\n", shown(&Path::new(&l.home).join("workspaces").to_string_lossy()));
    }
    let rows: Vec<[String; 6]> = l
        .workspaces
        .iter()
        .map(|e| {
            [
                if e.name.is_empty() { "(unnamed)".into() } else { shown(&e.name) },
                e.state.to_string(),
                e.needs_you.map(|n| n.to_string()).unwrap_or_else(|| "-".into()),
                e.version.as_deref().map(shown).unwrap_or_else(|| "-".into()),
                e.started_from.unwrap_or("-").to_string(),
                shown(&e.path),
            ]
        })
        .collect();
    let head = ["NAME", "STATE", "NEEDS YOU", "VERSION", "STARTED BY", "PATH"];
    let mut width = head.map(|h| h.chars().count());
    for r in &rows {
        for (i, c) in r.iter().enumerate() {
            width[i] = width[i].max(c.chars().count());
        }
    }
    let line = |cells: [&str; 6]| {
        let mut s = String::new();
        for (i, c) in cells.iter().enumerate() {
            if i == 5 {
                s.push_str(c);
            } else {
                s.push_str(&format!("{c:<w$}  ", w = width[i]));
            }
        }
        s.trim_end().to_string() + "\n"
    };
    let mut out = line(head);
    for r in &rows {
        out.push_str(&line(r.each_ref().map(String::as_str)));
    }
    if let Some(o) = &l.overflow {
        out.push_str(o);
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests;
