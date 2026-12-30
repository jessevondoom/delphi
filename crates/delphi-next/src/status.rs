//! Folder status and the session-start hook (HOST-13, HOST-15): what git says at this moment, computed on every call and kept nowhere.
//!
//! These commands run in whatever folder a session opens, so git is called with that repository's hooks, file monitor, pager,
//! signature program, own content filters and network access off, and takes no lock.

use crate::library::{self, Library, Record};
use crate::messaging::Window;
use crate::project::Place;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How many entries of each list are given (HOST-13), and how many bytes of each are printed.
#[derive(Clone, Copy)]
pub struct Limits {
    pub entries: usize,
    pub bytes: usize,
}
pub const TEXT: Limits = Limits { entries: 20, bytes: 240 };

// ---- git, read-only ----

pub(crate) struct Git {
    pub(crate) root: PathBuf,
    /// `filter.<name>` sections the repository's own config defines; turned off, since `git status` would run their commands.
    filters: Vec<String>,
    /// Called from one of git's own hooks: the variables git set there name the repository and the index it is about to commit.
    in_hook: bool,
}

pub(crate) struct Ran {
    pub(crate) ok: bool,
    code: i32,
    pub(crate) out: String,
    pub(crate) err: String,
}

fn git(dir: &Path, filters: &[String], in_hook: bool, args: &[&str]) -> Result<Ran, String> {
    let mut c = command(dir, filters, in_hook, args);
    let o = crate::wait::output(&mut c, READING, LIMIT, "").map_err(|e| format!("git could not run: {e}"))?;
    Ok(Ran { ok: o.status.success(), code: o.status.code().unwrap_or(-1), out: String::from_utf8_lossy(&o.stdout).into_owned(), err: clean(String::from_utf8_lossy(&o.stderr).trim()) })
}

const READING: &str = "reading the git repository";
const LIMIT: Duration = Duration::from_secs(60);

fn command(dir: &Path, filters: &[String], in_hook: bool, args: &[&str]) -> Command {
    let mut config: Vec<(String, &str)> = [
        ("core.fsmonitor", "false"),
        ("core.hooksPath", "/dev/null"),
        ("core.pager", "cat"),
        ("log.showSignature", "false"),
        // A partial clone would otherwise fetch a missing object from its remote.
        ("protocol.allow", "never"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), *v))
    .collect();
    for f in filters {
        config.extend([(format!("{f}.clean"), ""), (format!("{f}.process"), ""), (format!("{f}.required"), "false")]);
    }
    let mut c = Command::new("git");
    // Variables that would point git at another repository, or add settings after ours.
    for v in ["GIT_CONFIG", "GIT_CONFIG_PARAMETERS"] {
        c.env_remove(v);
    }
    for v in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_OBJECT_DIRECTORY", "GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_COMMON_DIR", "GIT_NAMESPACE", "GIT_PREFIX"] {
        if !in_hook {
            c.env_remove(v);
        }
    }
    c.env("GIT_CONFIG_COUNT", config.len().to_string());
    for (i, (k, v)) in config.iter().enumerate() {
        c.env(format!("GIT_CONFIG_KEY_{i}"), k).env(format!("GIT_CONFIG_VALUE_{i}"), v);
    }
    c.env("GIT_OPTIONAL_LOCKS", "0").env("GIT_NO_LAZY_FETCH", "1").env("GIT_TERMINAL_PROMPT", "0").env("LC_ALL", "C");
    c.arg("--no-pager").args(args).current_dir(dir);
    c
}

#[derive(Debug, Default)]
pub(crate) struct State {
    head: Option<String>,
    branch: Option<String>,
    /// The status letters and the path.
    pub(crate) uncommitted: Vec<(String, String)>,
}

pub(crate) enum Opened {
    Repo(Git),
    None,
    Unknown(String),
}

impl Git {
    /// The repository holding `dir`, `None` outside git, or why git could not be read.
    pub(crate) fn open(dir: &Path) -> Opened {
        Git::open_in(dir, false)
    }

    pub(crate) fn open_in(dir: &Path, in_hook: bool) -> Opened {
        let r = match git(dir, &[], in_hook, &["rev-parse", "--show-toplevel"]) {
            Ok(r) => r,
            Err(e) => return Opened::Unknown(e),
        };
        if !r.ok {
            return if r.err.contains("not a git repository") { Opened::None } else { Opened::Unknown(format!("git refuses {}: {}", dir.display(), r.err)) };
        }
        let root = PathBuf::from(r.out.trim_end_matches(['\n', '\r']));
        let r = match git(&root, &[], in_hook, &["config", "--show-scope", "--null", "--name-only", "--get-regexp", r"^filter\."]) {
            Ok(r) => r,
            Err(e) => return Opened::Unknown(e),
        };
        if !matches!(r.code, 0 | 1) {
            return Opened::Unknown(format!("git cannot read the repository's settings: {}", r.err));
        }
        // Pairs of scope and name. The user's own filters (such as a global git-lfs) stay on.
        let words: Vec<&str> = r.out.split('\0').collect();
        let filters: BTreeSet<String> = words.chunks_exact(2).filter(|p| matches!(p[0], "local" | "worktree")).filter_map(|p| p[1].rsplit_once('.').map(|(s, _)| s.to_string())).collect();
        Opened::Repo(Git { root, filters: filters.into_iter().collect(), in_hook })
    }

    pub(crate) fn run(&self, args: &[&str]) -> Result<Ran, String> {
        git(&self.root, &self.filters, self.in_hook, args)
    }

    /// `git cat-file` over these objects, a hundred at a time so that a pipe holds each list whole: what it printed, as bytes.
    pub(crate) fn objects(&self, how: &str, ids: &[&str]) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        for some in ids.chunks(100) {
            let input = some.iter().map(|id| format!("{id}\n")).collect::<String>();
            let _step = crate::wait::start(READING, Some(LIMIT));
            let bounds = crate::wait::Bounds { input: input.as_bytes(), limit: LIMIT, max_bytes: u64::MAX, stop: None, into: None };
            let ran = crate::wait::run(&mut command(&self.root, &self.filters, self.in_hook, &["cat-file", how]), &bounds).map_err(|e| format!("git could not run: {e}"))?;
            if !matches!(ran.end, crate::wait::End::Exited(s) if s.success()) {
                return Err(format!("git could not read a file: {}", clean(String::from_utf8_lossy(&ran.stderr).trim())));
            }
            out.extend(ran.stdout);
        }
        Ok(out)
    }

    fn lines(&self, args: &[&str]) -> Result<Vec<String>, String> {
        let r = self.run(args)?;
        if !r.ok {
            return Err(format!("git {} failed: {}", args[0], r.err));
        }
        Ok(r.out.lines().map(str::to_string).collect())
    }

    pub(crate) fn names(&self, reference: &str) -> bool {
        self.run(&["rev-parse", "--quiet", "--verify", reference]).is_ok_and(|r| r.ok)
    }

    /// The branch, the head commit and the uncommitted paths.
    pub(crate) fn state(&self) -> Result<State, String> {
        let args = ["status", "--porcelain=v2", "--branch", "--no-ahead-behind", "--no-renames", "--untracked-files=normal", "--ignore-submodules=dirty", "-z"];
        let r = self.run(&args)?;
        if !r.ok {
            return Err(format!("git status failed: {}", r.err));
        }
        let mut s = State::default();
        for e in r.out.split('\0').filter(|e| !e.is_empty()) {
            let (kind, rest) = e.split_once(' ').unwrap_or((e, ""));
            match kind {
                "#" => match rest.split_once(' ') {
                    Some(("branch.oid", v)) if v != "(initial)" => s.head = Some(v.to_string()),
                    Some(("branch.head", v)) if v != "(detached)" => s.branch = Some(v.to_string()),
                    _ => {}
                },
                "?" => s.uncommitted.push(("?".into(), rest.to_string())),
                // `1 XY sub mH mI mW hH hI path` and, for a conflict, `u XY sub m1 m2 m3 mW h1 h2 h3 path`.
                "1" | "u" => {
                    let mut fields = rest.splitn(if kind == "1" { 8 } else { 10 }, ' ');
                    if let (Some(xy), Some(p)) = (fields.next(), fields.last()) {
                        s.uncommitted.push((xy.replace('.', ""), p.to_string()));
                    }
                }
                _ => {}
            }
        }
        Ok(s)
    }

    /// The default branch (`origin/HEAD`, else `main`, else `master`) and the local branches not merged into it.
    fn unmerged(&self) -> Result<(String, Vec<String>), String> {
        let order = [("origin/HEAD", "refs/remotes/origin/HEAD"), ("main", "refs/heads/main"), ("master", "refs/heads/master")];
        let (name, base) = order.into_iter().find(|(_, r)| self.names(&format!("{r}^{{commit}}"))).ok_or("no origin/HEAD, main or master, so the default branch is unknown")?;
        let name = if name == "origin/HEAD" { self.lines(&["for-each-ref", "--format=%(symref:short)", base])?.into_iter().find(|l| !l.is_empty()).unwrap_or(name.into()) } else { name.into() };
        let branches = self.lines(&["for-each-ref", "--format=%(refname:lstrip=2)", &format!("--no-merged={base}"), "refs/heads"])?;
        Ok((clean(&name), branches.iter().map(|b| clean(b)).collect()))
    }
}

// ---- small text helpers ----

/// One line of plain text: control characters, line and paragraph separators, direction marks and zero-width characters become spaces,
/// so text taken from the folder or repository can neither start a line of its own nor hide in one.
pub fn clean(s: &str) -> String {
    let hidden = |c: char| c.is_control() || matches!(c, '\u{ad}' | '\u{61c}' | '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}');
    s.chars().map(|c| if hidden(c) { ' ' } else { c }).collect::<String>().trim_end().to_string()
}

pub(crate) fn cut(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max.saturating_sub('…'.len_utf8());
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &s[..end])
}

// ---- the report ----

/// A computed list, or why it is unknown (HOST-13).
type Fact = Result<Vec<String>, String>;

#[derive(Debug, Default)]
struct Counts {
    sources: usize,
    citable_sources: usize,
    claims: usize,
    research: usize,
    findings: usize,
    ruled_out_findings: usize,
    pages: usize,
}

struct NewestItem {
    date: String,
    kind: &'static str,
    title: String,
    rel: String,
    newness: (String, SystemTime),
}

struct SectionSummary {
    path: PathBuf,
    counts: Counts,
    newest: Vec<NewestItem>,
    more: usize,
}

fn singular_kind(folder: &str) -> &'static str {
    match folder {
        "sources" => "source",
        "claims" => "claim",
        "research" => "research",
        "findings" => "finding",
        "pages" => "page",
        _ => "record",
    }
}

fn record_title(kind: &str, rec: &Record) -> String {
    if let Some(t) = rec.front.text("title") {
        return clean(t);
    }
    if kind == "finding" {
        if let Some(c) = rec.front.text("conclusion").or_else(|| rec.front.text("question")) {
            return clean(c);
        }
    }
    if kind == "claim" {
        if let Some(s) = rec.front.text("statement") {
            return clean(s);
        }
    }
    clean(&rec.title())
}

/// The calendar date on the person's own clock: an evening's decision carries that day, not tomorrow's in UTC.
pub fn format_date(time: SystemTime) -> String {
    // C's `struct tm` opens with nine ints on macOS and Linux; the rest is room for what each system adds.
    #[repr(C, align(8))]
    struct Tm {
        ints: [i32; 9],
        room: [u8; 60],
    }
    unsafe extern "C" {
        fn tzset();
        fn localtime_r(time: *const i64, out: *mut Tm) -> *mut Tm;
    }
    let secs = time.duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let mut tm = Tm { ints: [0; 9], room: [0; 60] };
    let read = unsafe {
        tzset();
        !localtime_r(&secs, &mut tm).is_null()
    };
    debug_assert!(read && tm.room.len() == 60);
    format!("{:04}-{:02}-{:02}", tm.ints[5] + 1900, tm.ints[4] + 1, tm.ints[3])
}

fn collect_section(lib: &Library, section_id: &str) -> SectionSummary {
    let section_path = lib.root.join("projects").join(section_id);
    let mut counts = Counts::default();
    let mut items = Vec::new();
    for folder in library::FOLDERS {
        let dir = section_path.join(folder);
        if !dir.is_dir() {
            continue;
        }
        let kind = singular_kind(folder);
        for entry in walkdir::WalkDir::new(&dir)
            .into_iter()
            .filter_entry(|e| e.depth() == 0 || !e.file_name().to_string_lossy().starts_with('.'))
            .flatten()
        {
            if !entry.file_type().is_file() || entry.path().extension().is_none_or(|x| x != "md") {
                continue;
            }
            let Ok(rel) = entry.path().strip_prefix(&lib.root) else {
                continue;
            };
            let rel = rel.to_string_lossy().replace('\\', "/");
            let Some(rec) = lib.read(&rel) else {
                continue;
            };
            match folder {
                "sources" => {
                    counts.sources += 1;
                    if lib.citable(&rec).is_ok() {
                        counts.citable_sources += 1;
                    }
                }
                "claims" => counts.claims += 1,
                "research" => counts.research += 1,
                "findings" => {
                    counts.findings += 1;
                    if rec.front.text("status") == Some("ruled_out") {
                        counts.ruled_out_findings += 1;
                    }
                }
                "pages" => counts.pages += 1,
                _ => {}
            }
            let modified = entry.metadata().ok().and_then(|m| m.modified().ok()).unwrap_or(UNIX_EPOCH);
            items.push(NewestItem {
                date: rec.own_day().map_or_else(|| format_date(modified), String::from),
                kind,
                title: record_title(kind, &rec),
                rel,
                newness: library::newness(&rec, modified),
            });
        }
    }
    items.sort_by(|a, b| b.newness.cmp(&a.newness).then_with(|| a.rel.cmp(&b.rel)));
    let more = items.len().saturating_sub(5);
    items.truncate(5);
    SectionSummary { path: section_path, counts, newest: items, more }
}

fn place_json(place: &Place) -> Value {
    let line = clean(&place.status_line());
    match place {
        Place::None => json!({"case": "none", "line": line}),
        Place::Known { id, name, separate, .. } => json!({"case": "known", "line": line, "id": id, "name": name, "separate": separate}),
        Place::Copy { id, name, separate, other, .. } => json!({"case": "copy", "line": line, "id": id, "name": name, "separate": separate, "other": clean(&other.to_string_lossy())}),
        Place::Unknown { id, name, separate, .. } => json!({"case": "unknown", "line": line, "id": id, "name": name, "separate": separate}),
        Place::Unreadable { path, why } => json!({"case": "unreadable", "line": line, "path": clean(&path.to_string_lossy()), "why": clean(why)}),
    }
}

/// Everything `status` prints. Every string taken from the folder or repository is already one clean line.
pub struct Report {
    pub place: Place,
    pub folder: PathBuf,
    section: Option<SectionSummary>,
    decisions: Result<crate::decisions::Counts, String>,
    /// The open list of a project (LIB-23).
    open: Option<Result<crate::open::Summary, String>>,
    index_note: Option<Result<crate::index_note::NoteStatus, String>>,
    git: GitState,
    /// Which organisation applies (LAYER-13), and whether that is still open.
    organisation: Option<(String, bool)>,
    /// The other windows open on this project (MSG-13).
    windows: Result<Vec<Window>, String>,
}

enum GitState {
    None,
    Unknown(String),
    Repo {
        /// Said as they are printed: `none (…)` or `unknown (…)` where there is no commit or branch to name.
        head: Result<String, String>,
        branch: Result<String, String>,
        default_branch: Result<String, String>,
        lists: Vec<List>,
        notes: Vec<String>,
    },
}

pub struct List {
    pub title: String,
    /// Its name under `--json`.
    pub key: &'static str,
    pub fact: Fact,
    pub origin: &'static str,
}

/// Compute the report for `dir`. Writes nothing.
pub fn collect(dir: &Path, lib: &Library, place: Place) -> Result<Report, String> {
    if !dir.is_dir() {
        return Err(format!("no directory at {}", dir.display()));
    }
    let dir_real = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
    let folder = place.folder().map(Path::to_path_buf).unwrap_or_else(|| dir_real.clone());
    let section = match &place {
        Place::Unknown { .. } | Place::Unreadable { .. } => None,
        Place::None | Place::Known { .. } | Place::Copy { .. } => Some(collect_section(lib, place.section_id())),
    };
    let decisions = crate::decisions::counts(lib, &place);
    let index_note = match &place {
        Place::Known { .. } => Some(crate::index_note::note_status(lib, &place)),
        _ => None,
    };
    let open = open_list(lib, &place);
    let windows = open_windows(lib, &place, None);
    let git = match Git::open(&dir_real) {
        Opened::None => GitState::None,
        Opened::Unknown(e) => GitState::Unknown(e),
        Opened::Repo(git) => {
            // The two slow questions are separate processes, so they are asked at once.
            let (state, unmerged) = std::thread::scope(|s| {
                let branches = s.spawn(|| git.unmerged());
                (git.state(), branches.join().unwrap_or_else(|_| Err("the branches could not be read".into())))
            });
            let mut notes = Vec::new();
            if !git.filters.is_empty() {
                notes.push("the repository's own content filters were not run, so a file they manage can show as uncommitted".into());
            }
            let (head, branch) = match &state {
                Ok(s) => (s.head.clone().ok_or("none (no commits yet)".to_string()), s.branch.as_deref().map(clean).ok_or("none (detached head)".to_string())),
                Err(e) => (Err(format!("unknown ({e})")), Err(format!("unknown ({e})"))),
            };
            let base = unmerged.as_ref().map_or("the default branch", |(b, _)| b.as_str());
            let lists = vec![
                List {
                    title: "uncommitted paths".into(),
                    key: "uncommitted",
                    fact: state.as_ref().map(|s| s.uncommitted.iter().map(|(xy, p)| clean(&format!("{xy} {p}"))).collect()).map_err(Clone::clone),
                    origin: "external",
                },
                List {
                    title: format!("local branches not merged into {base}"),
                    key: "unmerged_branches",
                    fact: unmerged.as_ref().map(|(_, b)| b.clone()).map_err(Clone::clone),
                    origin: "external",
                },
            ];
            let default_branch = unmerged.map(|(b, _)| b);
            GitState::Repo { head, branch, default_branch, lists, notes }
        }
    };
    Ok(Report { place, folder, section, decisions, open, index_note, git, organisation: None, windows })
}

impl Report {
    pub fn with_organisation(mut self, a: &crate::organisation::Applying) -> Report {
        self.organisation = a.status_line().map(|l| (l, a.unsettled()));
        self
    }

    /// Verdict `noted` for every case but `Known`, and whenever a fact is unknown or a note was added.
    pub fn noted(&self) -> bool {
        if !matches!(self.place, Place::Known { .. }) {
            return true;
        }
        if self.organisation.as_ref().is_some_and(|o| o.1) || self.decisions.is_err() || self.windows.is_err() || matches!(self.open, Some(Err(_))) || matches!(self.index_note, Some(Err(_))) {
            return true;
        }
        match &self.git {
            GitState::None => false,
            GitState::Unknown(_) => true,
            GitState::Repo { head, lists, notes, .. } => !notes.is_empty() || head.is_err() || lists.iter().any(|l| l.fact.is_err()),
        }
    }

    pub fn line(&self) -> String {
        let name = self
            .folder
            .file_name()
            .map(|n| clean(&n.to_string_lossy()))
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| clean(&self.folder.to_string_lossy()));
        format!("where {name} stands")
    }

    pub fn next(&self) -> String {
        self.place.next()
    }

    pub fn text(&self, limits: Limits) -> String {
        let mut out = format!("{}\n", clean(&self.place.status_line()));
        out.push_str(&format!("folder: {}\n", clean(&self.folder.to_string_lossy())));
        if let Some((line, _)) = &self.organisation {
            out.push_str(&format!("{line}\n"));
        }
        let decisions_line = match &self.decisions {
            Ok(d) => format!("decisions: {} for this project, {} for every project\n", d.project, d.everywhere),
            Err(e) => format!("decisions: unknown ({})\n", cut(e, limits.bytes)),
        };
        match &self.section {
            None => {
                out.push_str("section: none\n");
                out.push_str(&decisions_line);
            }
            Some(sec) => {
                out.push_str(&format!("section: {}\n", clean(&sec.path.to_string_lossy())));
                out.push_str(&decisions_line);
                let c = &sec.counts;
                out.push_str(&format!(
                    "records: {} sources ({} citable), {} claims, {} research, {} findings ({} ruled out), {} pages\n",
                    c.sources, c.citable_sources, c.claims, c.research, c.findings, c.ruled_out_findings, c.pages
                ));
                if !sec.newest.is_empty() {
                    out.push_str("newest:\n");
                    for item in &sec.newest {
                        out.push_str(&format!("- {} {}: {}\n", item.date, item.kind, cut(&item.title, limits.bytes)));
                    }
                    if sec.more > 0 {
                        out.push_str(&format!("- and {} more\n", sec.more));
                    }
                }
            }
        }
        if let Some(note) = &self.index_note {
            match note {
                Ok(s) => out.push_str(&format!("index note: {}\n", s.as_str())),
                Err(e) => out.push_str(&format!("index note: unknown ({})\n", cut(e, limits.bytes))),
            }
        }
        match &self.open {
            Some(Ok(s)) => out.push_str(&s.status_text(limits)),
            Some(Err(e)) => out.push_str(&format!("open list: unknown ({})\n", cut(e, limits.bytes))),
            None => {}
        }
        match &self.git {
            GitState::None => out.push_str("git: none\n"),
            GitState::Unknown(e) => out.push_str(&format!("git: unknown ({})\n", cut(e, limits.bytes))),
            GitState::Repo { head, branch, lists, notes, .. } => {
                let say = |f: &Result<String, String>| f.clone().unwrap_or_else(|e| e);
                out.push_str(&format!("branch: {}\nhead: {}\n", cut(&say(branch), limits.bytes), cut(&say(head), limits.bytes)));
                for l in lists {
                    let title = cut(&format!("{} (origin: {})", l.title, l.origin), limits.bytes);
                    match &l.fact {
                        Err(e) => out.push_str(&format!("{title}: unknown ({})\n", cut(e, limits.bytes))),
                        Ok(entries) => {
                            out.push_str(&format!("{title}: {}\n", entries.len()));
                            for e in entries.iter().take(limits.entries) {
                                out.push_str(&format!("  - {}\n", cut(e, limits.bytes)));
                            }
                            if entries.len() > limits.entries {
                                out.push_str(&format!("  ({} more left out)\n", entries.len() - limits.entries));
                            }
                        }
                    }
                }
                for n in notes {
                    out.push_str(&format!("note: {n}\n"));
                }
            }
        }
        match &self.windows {
            Ok(windows) if windows.is_empty() => {}
            Ok(windows) => out.push_str(&format!("{}\n", windows_text(windows))),
            Err(e) => out.push_str(&format!("other sessions open on this project: unknown ({})\n", cut(e, limits.bytes))),
        }
        out
    }

    pub fn json(&self) -> Value {
        let folder = clean(&self.folder.to_string_lossy());
        let project = place_json(&self.place);
        let (section, records, newest) = match &self.section {
            None => (Value::Null, Value::Null, Value::Null),
            Some(sec) => {
                let c = &sec.counts;
                let entries: Vec<Value> = sec
                    .newest
                    .iter()
                    .map(|i| json!({"date": i.date, "kind": i.kind, "title": i.title, "path": i.rel}))
                    .collect();
                (
                    json!(clean(&sec.path.to_string_lossy())),
                    json!({
                        "sources": c.sources,
                        "citable_sources": c.citable_sources,
                        "claims": c.claims,
                        "research": c.research,
                        "findings": c.findings,
                        "ruled_out_findings": c.ruled_out_findings,
                        "pages": c.pages,
                    }),
                    json!({"entries": entries, "more": sec.more}),
                )
            }
        };
        let mut obj = match &self.git {
            GitState::None => json!({"folder": folder, "git": "none"}),
            GitState::Unknown(e) => json!({"folder": folder, "git": {"unknown": e}}),
            GitState::Repo { head, branch, default_branch, lists, notes } => {
                let lists: serde_json::Map<String, Value> = lists
                    .iter()
                    .map(|l| {
                        let v = match &l.fact {
                            Ok(e) => json!({
                                "count": e.len(),
                                "entries": e.iter().take(TEXT.entries).collect::<Vec<_>>(),
                                "left_out": e.len().saturating_sub(TEXT.entries),
                                "origin": l.origin,
                            }),
                            Err(e) => json!({"unknown": e, "origin": l.origin}),
                        };
                        (l.key.to_string(), v)
                    })
                    .collect();
                let fact = |f: &Result<String, String>| f.as_ref().map_or_else(|e| json!({"unknown": e}), |v| json!(v));
                json!({
                    "folder": folder,
                    "branch": fact(branch),
                    "head": fact(head),
                    "default_branch": fact(default_branch),
                    "facts": lists,
                    "notes": notes,
                })
            }
        };
        let decisions = match &self.decisions {
            Ok(d) => json!({"project": d.project, "everywhere": d.everywhere}),
            Err(e) => json!({"unknown": e}),
        };
        let index_note = match &self.index_note {
            None => Value::Null,
            Some(Ok(s)) => json!(s.as_str()),
            Some(Err(e)) => json!({"unknown": e}),
        };
        let windows = match &self.windows {
            Ok(w) => w.iter().map(|w| json!({"host": w.host, "session": w.session, "active_minutes_ago": w.active_minutes_ago, "about": w.about})).collect(),
            Err(e) => json!({"unknown": e}),
        };
        if let Some(map) = obj.as_object_mut() {
            map.insert("project".into(), project);
            map.insert("organisation".into(), json!(self.organisation.as_ref().map(|o| &o.0)));
            map.insert("section".into(), section);
            map.insert("decisions".into(), decisions);
            map.insert("open".into(), self.open.as_ref().map_or(Value::Null, |o| o.as_ref().map_or_else(|e| json!({"unknown": e}), |s| s.status_json(TEXT.entries))));
            map.insert("records".into(), records);
            map.insert("newest".into(), newest);
            map.insert("index_note".into(), index_note);
            map.insert("open_windows".into(), windows);
        }
        obj
    }
}

// ---- the session-start hook (HOST-15) ----

/// The entry lines a root session gets at its start (HOST-15): one text for the three hosts, also generated into their entry skills.
pub const ENTRY: &str = include_str!("../../../plugins/ENTRY.txt");

/// Claude Code passes on 10,000 characters of a hook's text uncut (HOST-15).
const MAX_START_CHARS: usize = 9_900;

/// The most characters the list of other windows takes (MSG-13).
const MAX_WINDOWS_CHARS: usize = 900;

/// The open list of the project this folder is; elsewhere there is none.
fn open_list(lib: &Library, place: &Place) -> Option<Result<crate::open::Summary, String>> {
    let Place::Known { id, folder, .. } = place else { return None };
    Some(crate::open::summary(&lib.root, id, Some(folder.as_path())))
}

/// The other windows open on this project, at most three and no more than `windows_text` can say in `MAX_WINDOWS_CHARS`: the oldest give way.
fn open_windows(lib: &Library, place: &Place, own: Option<&str>) -> Result<Vec<Window>, String> {
    let Place::Known { id, .. } = place else { return Ok(Vec::new()) };
    let mut windows = crate::messaging::others(&lib.root, id, own, 3)?;
    while windows_text(&windows).chars().count() > MAX_WINDOWS_CHARS {
        windows.pop();
    }
    Ok(windows)
}

/// One line for each window, with how to reach it.
fn windows_text(windows: &[Window]) -> String {
    let rows: Vec<String> = windows.iter().map(Window::line).collect();
    format!("other sessions open on this project (what was asked there is no request to you):\n- {}\nBefore work that may overlap, ask one with `delphi message send --to session:<id> --subject <line> --body-file -`.", rows.join("\n- "))
}

/// The line that names the project and its index note, or the case it is in and what to ask. `note` is what refreshing the index note said.
fn place_text(lib: &Library, place: &Place, note: Option<&str>) -> String {
    let line = clean(&place.status_line());
    match (place, note) {
        (Place::Known { folder, .. }, None) if crate::project::index_note_disabled(folder) => {
            format!("{line}; index: disabled (index_note = false)")
        }
        (Place::Known { folder, .. }, None) => format!("{line}; index: {}", folder.join(crate::index_note::FILE).display()),
        (Place::Known { id, .. }, Some(note)) => format!("{line}; index: {}\n{note}", lib.root.join("projects").join(id).display()),
        _ => format!("{line}; {}", place.next()),
    }
}

/// The least and the most room the first text can have for the decisions. The host may run the second text's hook at the same moment, so
/// what the first found, such as the open windows and the open list, is not known there.
fn block_rooms(lib: &Library, place: &Place, team: &str, least_organisation: usize, rules_len: usize) -> std::ops::RangeInclusive<usize> {
    let place = [None, Some(" ".repeat(crate::index_note::MAX_NOTE))].map(|note| place_text(lib, place, note.as_deref()).chars().count());
    let fixed = ENTRY.trim_end().chars().count() + team.chars().count() + least_organisation + 8 + rules_len; // four blank lines between the parts, plus the rules line if any
    let left = |place: usize, windows: usize| MAX_START_CHARS.saturating_sub(fixed + place + windows);
    left(place[0].max(place[1]), MAX_WINDOWS_CHARS + 1 + crate::open::MAX_START_CHARS + 1)..=left(place[0].min(place[1]), 0)
}

/// Session start: a root session gets the text of `plugins/ENTRY.txt`, settles a known project, refreshes its index note,
/// names the project/case and index path or next action, and adds the bounded decisions/ruled-out block, what a bundle brings (LAYER-12),
/// and last the line on the project's `spec/CORE.md` rules file when there is one (HOST-15); a subagent gets nothing and writes nothing.
pub fn start(host: crate::host::Host, input: &Value, team: &str, lib_place: Option<(&Library, &Place)>, core: Option<PathBuf>) -> String {
    if !crate::host::is_root(host, input) {
        return String::new();
    }
    let rules = input["cwd"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(Path::new)
        .and_then(|cwd| crate::decisions::rules_line(cwd, lib_place.map(|(_, p)| p)));
    let rules_room = rules.as_ref().map_or(0, |r| 2 + r.chars().count());
    let mut text = format!("{}\n\n{team}", ENTRY.trim_end());
    if let Some((lib, place)) = lib_place {
        let _ = crate::project::settle(&lib.root, place);
        text.push_str("\n\n");
        text.push_str(&place_text(lib, place, crate::index_note::refresh_note(lib, place).as_deref()));
        if let Place::Known { id, folder, .. } = place {
            let open = crate::open::start_summary(&lib.root, id, Some(folder.as_path())).map_or_else(|e| Some(crate::open::unread_text(&e)), |s| s.start_text());
            if let Some(open) = open {
                text.push('\n');
                text.push_str(&open);
            }
        }
        // A message store it cannot read is left out: a hook says nothing of it (HOST-15).
        if let Some(windows) = open_windows(lib, place, input["session_id"].as_str()).ok().filter(|w| !w.is_empty()) {
            text.push('\n');
            text.push_str(&windows_text(&windows));
        }
        // The operator's own decisions first, then the organisation's in the space that is left, with room kept for the rules line last.
        let organisation = crate::organisation::applying(&lib.root, core, place);
        let left = MAX_START_CHARS.saturating_sub(text.chars().count() + 4 + rules_room);
        let least = organisation.session_text(0).chars().count();
        let second = host.second_start_text();
        // Room for the line that opens the text when decisions are in no text.
        let room = left.saturating_sub(least + if second { 0 } else { crate::decisions::unseen_line(9_999).len() });
        if let Some((block, unseen)) = crate::decisions::session_block(lib, place, room, second) {
            text.push_str("\n\n");
            text.push_str(&block);
            if unseen > 0 {
                text.insert_str(0, &crate::decisions::unseen_line(unseen));
            }
        }
        let left = MAX_START_CHARS.saturating_sub(text.chars().count() + 2 + rules_room);
        let theirs = organisation.session_text(left);
        if !theirs.is_empty() {
            text.push_str("\n\n");
            text.push_str(&theirs);
        }
    }
    if let Some(line) = &rules {
        text.push_str("\n\n");
        text.push_str(line);
    }
    host.context("SessionStart", &text).to_string() + "\n"
}

/// The second session-start text, for a host proven to pass it on: the decisions the first left out. It writes nothing. The host may run
/// both at once, so it allows for every room the first may have had, and may repeat an entry but never lose one.
pub fn start_more(host: crate::host::Host, input: &Value, team: &str, lib_place: Option<(&Library, &Place)>, core: Option<PathBuf>) -> String {
    let Some((lib, place)) = lib_place.filter(|_| host.second_start_text() && crate::host::is_root(host, input)) else { return String::new() };
    let least = crate::organisation::applying(&lib.root, core, place).session_text(0).chars().count();
    let rules_len = input["cwd"]
        .as_str()
        .filter(|s| !s.is_empty())
        .map(Path::new)
        .and_then(|cwd| crate::decisions::rules_line(cwd, Some(place)))
        .map_or(0, |r| 2 + r.chars().count());
    let rest = crate::decisions::session_rest(lib, place, block_rooms(lib, place, team, least, rules_len), 9_500);
    rest.map_or(String::new(), |text| host.context("SessionStart", &text).to_string() + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_13_clean_lines() {
        assert_eq!(clean("a\u{2028}b\rc\u{202e}d\u{85}e"), "a b c d e");
        assert_eq!((cut("ééé", 5), cut("éé", 4)), ("é…".into(), "éé".into()));
    }
}
