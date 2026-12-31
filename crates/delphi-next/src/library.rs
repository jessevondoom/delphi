//! The library as files (LIB-1 to LIB-6): records, captured text, the derived cache and plain search.
//!
//! Field names read from a record's frontmatter (the spec names the contents, not the keys; see plan/BUILD-NOTES.md, P4):
//! a source has `address`, `title`, `captured`, `sha256` (of the captured text), `http_status` and, after a failed capture,
//! `capture: failed` and `reason`; a claim has `statement` (or its body), `sources`, `quote` and `topics`.

use crate::frontmatter::{self, Front};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const FOLDERS: [&str; 5] = ["sources", "claims", "research", "findings", "pages"];
pub const ROOT_RECORD_FOLDERS: [&str; 7] = ["sources", "claims", "research", "findings", "pages", "lessons", "reads"];
pub const INDEX: &str = ".cache/index.json";
pub const MARKS: &str = ".cache/marks";

pub fn sha256_hex(bytes: &[u8]) -> String {
    let d = Sha256::digest(bytes);
    d.iter().map(|b| format!("{:02x}", b)).collect()
}

/// The section id of a library-relative path under `projects/<id>/...`, if any.
pub fn section_of(rel: &str) -> Option<&str> {
    let rest = rel.trim_start_matches("./").strip_prefix("projects/")?;
    let (id, tail) = rest.split_once('/')?;
    (!id.is_empty() && !tail.is_empty()).then_some(id)
}

/// The record kind folder immediately after `projects/<id>/` (e.g. `sources`, `claims`, `research`, `findings`, `pages`, `lessons`, `reads`).
pub fn kind_of(rel: &str) -> Option<&str> {
    let rest = rel.trim_start_matches("./").strip_prefix("projects/")?;
    let (id, after_id) = rest.split_once('/')?;
    if id.is_empty() {
        return None;
    }
    let (kind, tail) = after_id.split_once('/')?;
    (!kind.is_empty() && !tail.is_empty()).then_some(kind)
}

/// How `--project <id|name>` resolves against this library view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProjectFilter {
    /// A section id visible in `Library::order`, or a non-section filter.
    Visible(String),
    /// A separate section named from outside its project: gives no hits and prints `left out: <n> separate`.
    Separate,
}

/// One library file, read.
#[derive(Debug, Clone)]
pub struct Record {
    pub rel: String,
    pub front: Front,
    pub body: String,
}

impl Record {
    pub fn title(&self) -> String {
        if let Some(t) = self.front.text("title") {
            return t.to_string();
        }
        self.body.lines().find_map(|l| l.trim_start().strip_prefix("# ").map(|t| t.trim().to_string())).unwrap_or_else(|| self.rel.clone())
    }

    /// The day the record itself gives, written as a day alone, or "day unknown" where an import found none (LIB-9). `None` leaves the
    /// file's own time to speak: a capture writes a moment in UTC, which may be another day here.
    pub fn own_day(&self) -> Option<&str> {
        let given = self.front.text("captured").or_else(|| self.front.text("date"))?;
        (given == crate::import::DAY_UNKNOWN || crate::decisions::is_real_date(given)).then_some(given)
    }

    /// The status of a finding as every list shows it: with a word on a very long source of which a part was read (LIB-27).
    pub fn status_said(&self) -> Option<String> {
        let status = self.front.text("status")?;
        Some(if self.front.list("read_in_part").is_empty() { status.to_string() } else { format!("{status}, read in part") })
    }

    /// The last day a finding or a claim holds, for what stops being true by itself, by this computer's own day (LIB-10).
    pub fn last_day(&self) -> Option<LastDay> {
        let day = match self.front.fields.get("valid_until")? {
            crate::frontmatter::Value::Text(day) => day,
            crate::frontmatter::Value::List(days) => return Some(LastDay::NoDay(format!("a list, {}", crate::status::clean(&days.join(", "))))),
        };
        Some(if !crate::decisions::is_real_date(day) {
            LastDay::NoDay(crate::status::clean(day))
        } else if *day < crate::decisions::today() {
            LastDay::Passed(day.into())
        } else {
            LastDay::Holds(day.into())
        })
    }

    /// What is said of an old record that nobody has looked at since (LIB-9). Once it is given a status here, it is a record like any other.
    pub fn imported_note(&self) -> Option<String> {
        if self.front.text("imported") != Some("yes") || self.front.fields.contains_key("status") {
            return None;
        }
        // Its conclusion read alone sounds surer than it was, and for a ruled-out finding says the opposite.
        let old = self.front.text("old_status").filter(|s| ["ruled_out", "likely", "open", "superseded", "expired", "unverified", "queued", "running", "partial", "failed", "cancelled"].iter().any(|word| s.split(", ").any(|w| w == *word)));
        Some(IMPORTED.to_string() + &old.map_or(String::new(), |s| format!("; 0.7 called it {}", crate::status::clean(s).replace('_', " "))))
    }
}

/// What a `valid_until` says today. One that is no day never counts as passed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LastDay {
    Holds(String),
    Passed(String),
    NoDay(String),
}

impl LastDay {
    /// The words for a reader of another computer, who may know nothing of Delphi.
    pub fn plain(&self) -> Option<String> {
        match self {
            LastDay::Holds(day) => Some(format!("valid until {day}")),
            LastDay::Passed(day) => Some(format!("valid until {day}, which has passed")),
            LastDay::NoDay(_) => None,
        }
    }
}

impl std::fmt::Display for LastDay {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            LastDay::Holds(day) => write!(f, "valid until {day}"),
            LastDay::Passed(day) => write!(f, "valid until {day}, which has passed: due for another look"),
            LastDay::NoDay(said) if said.is_empty() => write!(f, "`valid_until` is not a day (YYYY-MM-DD): it is empty"),
            LastDay::NoDay(said) => write!(f, "`valid_until` is not a day (YYYY-MM-DD): {said}"),
        }
    }
}

pub const IMPORTED: &str = "imported, not checked here";

/// The place of a record among the newest: its own day, or its file's, then the file's time. One whose day is unknown comes last.
pub(crate) fn newness(rec: &Record, modified: SystemTime) -> (String, SystemTime) {
    let day = rec.own_day().map_or_else(|| crate::status::format_date(modified), |d| if d == crate::import::DAY_UNKNOWN { String::new() } else { d.to_string() });
    (day, modified)
}

/// What this machine holds of a source's captured text (LIB-6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Captured {
    Text(String),
    /// The record names a hash, and no file for it is on this machine.
    Missing,
    /// The record names no hash: nothing was captured.
    NoHash,
    /// The file's bytes do not match the hash it is named by.
    Altered,
    /// The capture failed, with the reason the record gives.
    Failed(String),
}

#[derive(Debug, Clone)]
pub struct Library {
    pub root: PathBuf,
    pub current: String,
    pub order: Vec<String>,
    pub left_out: usize,
    /// The citable texts read for a check, by record and hash: a page may cite one long source thousands of times.
    held: std::cell::RefCell<std::collections::HashMap<String, std::sync::Arc<crate::numbers::Body>>>,
    /// The records found citable, named the same way.
    fine: std::cell::RefCell<BTreeSet<String>>,
}

fn safe_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.') && !id.starts_with('.')
}

impl Library {
    pub fn new(root: impl Into<PathBuf>) -> Library {
        Library {
            root: root.into(),
            current: crate::project::UNFILED.to_string(),
            order: vec![crate::project::UNFILED.to_string()],
            left_out: 0,
            held: Default::default(),
            fine: Default::default(),
        }
    }

    /// Fill `current`, `order` (`current`, then `open_ids` without it) and `left_out` from `place` (LIB-3).
    pub fn fill_from_place(&mut self, place: &crate::project::Place) -> Result<(), String> {
        let current = place.section_id().to_string();
        let open = crate::project::open_ids(&self.root)?;
        let mut order = vec![current.clone()];
        for id in open {
            if id != current {
                order.push(id);
            }
        }
        let reg = crate::project::load_registry(&self.root)?;
        let mut all_sections: BTreeSet<String> = reg.projects.keys().cloned().collect();
        if let Ok(rd) = std::fs::read_dir(self.root.join("projects")) {
            for entry in rd.flatten() {
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    if let Ok(name) = entry.file_name().into_string() {
                        if !name.starts_with('.') {
                            all_sections.insert(name);
                        }
                    }
                }
            }
        }
        let left_out = all_sections.iter().filter(|id| !order.iter().any(|o| o == *id)).count();
        self.current = current;
        self.order = order;
        self.left_out = left_out;
        Ok(())
    }

    /// Refuse a library that still keeps records at its root instead of under `projects/<id>/` (LIB-2).
    pub fn refuse_flat_records(&self) -> Result<(), String> {
        let found: Vec<&str> = ROOT_RECORD_FOLDERS
            .iter()
            .copied()
            .filter(|name| self.root.join(name).is_dir())
            .collect();
        if found.is_empty() {
            return Ok(());
        }
        Err(format!(
            "{} keeps records at its root ({}): move them into projects/unfiled/ (nothing was changed)",
            self.root.display(),
            found.join(", ")
        ))
    }

    /// Human-readable project name for a section id: the registry's name when known, else the id itself.
    pub fn project_name(&self, id: &str) -> String {
        if id == crate::project::UNFILED {
            return crate::project::UNFILED.to_string();
        }
        crate::project::load_registry(&self.root)
            .ok()
            .and_then(|reg| reg.projects.get(id).map(|e| e.name.clone()))
            .unwrap_or_else(|| id.to_string())
    }

    /// Resolve `--project <id|name>` against `.local/projects.toml` and `self.order`.
    pub fn resolve_project_filter(&self, want: &str) -> Result<ProjectFilter, String> {
        let reg = crate::project::load_registry(&self.root)?;
        if want == crate::project::UNFILED {
            return Ok(ProjectFilter::Visible(crate::project::UNFILED.to_string()));
        }
        if reg.projects.contains_key(want) || self.root.join("projects").join(want).is_dir() {
            return if self.order.iter().any(|s| s == want) {
                Ok(ProjectFilter::Visible(want.to_string()))
            } else {
                Ok(ProjectFilter::Separate)
            };
        }
        let matches: Vec<String> = reg
            .projects
            .iter()
            .filter(|(_, entry)| entry.name == want)
            .map(|(id, _)| id.clone())
            .collect();
        if matches.len() > 1 {
            return Err(format!("more than one project is named `{want}`: {}", matches.join(", ")));
        }
        if let Some(id) = matches.into_iter().next() {
            return if self.order.iter().any(|s| s == &id) {
                Ok(ProjectFilter::Visible(id))
            } else {
                Ok(ProjectFilter::Separate)
            };
        }
        Ok(ProjectFilter::Visible(want.to_string()))
    }

    /// Whether `rel` belongs to a section visible in `self.order`, or to `runs/`.
    pub fn allows(&self, rel: &str) -> bool {
        if rel.starts_with("runs/") {
            return true;
        }
        section_of(rel).is_some_and(|sec| self.order.iter().any(|s| s == sec))
    }

    pub fn read(&self, rel: &str) -> Option<Record> {
        crate::wait::file_read();
        let text = std::fs::read_to_string(self.root.join(rel)).ok()?;
        let (front, body) = frontmatter::split(&text);
        Some(Record { rel: rel.to_string(), front, body: body.to_string() })
    }

    fn lookup_order<'a>(&'a self, section: Option<&'a str>) -> Vec<&'a str> {
        let mut out = Vec::with_capacity(self.order.len());
        if let Some(sec) = section {
            if self.order.iter().any(|s| s == sec) {
                out.push(sec);
            }
        }
        for s in &self.order {
            if !out.contains(&s.as_str()) {
                out.push(s.as_str());
            }
        }
        out
    }

    /// Look up source `id` in `section` first (when given and in `order`), then through `order`:
    /// the first citable source, else the first found (LIB-8).
    pub fn source_for(&self, section: Option<&str>, id: &str) -> Option<Record> {
        if !safe_id(id) {
            return None;
        }
        let mut first_found: Option<Record> = None;
        for sec in self.lookup_order(section) {
            if let Some(rec) = self.read(&format!("projects/{sec}/sources/{id}.md")) {
                let key = self.held_as(&rec);
                if self.fine.borrow().contains(&key) || self.citable(&rec).is_ok() {
                    self.fine.borrow_mut().insert(key);
                    return Some(rec);
                }
                if first_found.is_none() {
                    first_found = Some(rec);
                }
            }
        }
        first_found
    }

    /// Look up claim `id` in `section` first (when given and in `order`), then through `order` (LIB-8).
    pub fn claim_for(&self, section: Option<&str>, id: &str) -> Option<Record> {
        if !safe_id(id) {
            return None;
        }
        for sec in self.lookup_order(section) {
            if let Some(rec) = self.read(&format!("projects/{sec}/claims/{id}.md")) {
                return Some(rec);
            }
        }
        None
    }

    /// Whether page `slug` exists in `section` (when given and in `order`) or any section in `order`.
    pub fn page_exists(&self, section: Option<&str>, slug: &str) -> bool {
        if !safe_id(slug) {
            return false;
        }
        self.lookup_order(section)
            .into_iter()
            .any(|sec| self.root.join(format!("projects/{sec}/pages/{slug}.md")).is_file())
    }

    /// The captured text of a source, checked against the hash that names it.
    pub fn captured(&self, src: &Record) -> Captured {
        if src.front.text("capture") == Some("failed") {
            return Captured::Failed(src.front.text("reason").unwrap_or("no reason recorded").to_string());
        }
        let Some(sha) = src.front.text("sha256") else {
            return Captured::NoHash;
        };
        let sha = sha.trim_start_matches("sha256:").to_ascii_lowercase();
        if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Captured::NoHash;
        }
        match std::fs::read(self.root.join(".captures").join(format!("{}.txt", sha))) {
            Ok(bytes) if sha256_hex(&bytes) == sha => Captured::Text(String::from_utf8_lossy(&bytes).into_owned()),
            Ok(_) => Captured::Altered,
            Err(_) => Captured::Missing,
        }
    }

    /// Whether a source has citable captured text on this machine (CAP-6): `Ok(text)`, or why not.
    pub fn citable(&self, src: &Record) -> Result<String, Captured> {
        match self.captured(src) {
            // A record that says it is not citable is believed: the field can only lower what may be cited, never raise it.
            // A record of a project file that an older rule refused for want of running text is judged again (CAP-6).
            Captured::Text(_) if src.front.text("citable") == Some("no") && !(crate::ground::is_own_plain(src) && src.front.text("reason").is_some_and(|r| r.contains("of the text is content") || r.contains("only navigation"))) => Err(Captured::Failed(format!("not citable: {}", src.front.text("reason").unwrap_or("the capture said so")))),
            Captured::Text(t) => {
                let status = src.front.text("http_status").and_then(|s| s.parse::<u16>().ok());
                match crate::capture::citable(&t, status, crate::ground::is_data_source(src) || crate::ground::is_own_plain(src)) {
                    Ok(()) => Ok(t),
                    Err(e) => Err(Captured::Failed(format!("not citable text: {}", e))),
                }
            }
            other => Err(other),
        }
    }

    /// A record's place, every field that decides whether its text may be cited, and the size and time of that text, so that a text changed
    /// meanwhile is read again.
    fn held_as(&self, src: &Record) -> String {
        let field = |f: &str| src.front.text(f).unwrap_or_default().to_string();
        let text = std::fs::metadata(self.root.join(".captures").join(format!("{}.txt", field("sha256").trim_start_matches("sha256:").to_ascii_lowercase())));
        let text = text.ok().map(|m| (m.len(), m.modified().ok()));
        format!("{}\0{:?}\0{text:?}", src.rel, ["sha256", "capture", "citable", "reason", "http_status", "data", "own_file", "address", "reader"].map(field))
    }

    /// [`Library::citable`], with the text read once in a run.
    pub(crate) fn citable_once(&self, src: &Record) -> Result<std::sync::Arc<crate::numbers::Body>, Captured> {
        let key = self.held_as(src);
        if let Some(body) = self.held.borrow().get(&key) {
            return Ok(body.clone());
        }
        let body = std::sync::Arc::new(crate::numbers::Body::from(self.citable(src)?));
        self.held.borrow_mut().insert(key, body.clone());
        Ok(body)
    }

    /// All indexable Markdown files across all sections and `runs/`, without `lessons/`, `reviews/` (REV-7), `decisions.md` or `open.md` (LIB-23), relative and sorted.
    pub(crate) fn all_files(&self) -> Vec<String> {
        let mut excluded = vec![self.root.join(delphi_layers::BUNDLES_DIR), self.root.join(delphi_layers::DEFAULT_USER_DIR)];
        if let Ok(pins) = delphi_layers::Pins::load(&self.root) {
            excluded.extend(pins.user_dir.clone());
            excluded.extend(pins.all_teams().into_iter().map(|t| t.dir.clone()));
        }
        let excluded: Vec<_> = excluded.iter().filter_map(|p| p.canonicalize().ok()).collect();
        let mut out = Vec::new();
        for e in walkdir::WalkDir::new(&self.root)
            .into_iter()
            .filter_entry(|e| (e.depth() == 0 || !e.file_name().to_string_lossy().starts_with('.')) && (!e.file_type().is_dir() || e.path().canonicalize().is_ok_and(|p| !excluded.iter().any(|root| p.starts_with(root)))))
            .flatten()
        {
            if e.file_type().is_file() && e.path().extension().is_some_and(|x| x == "md") {
                if let Ok(rel) = e.path().strip_prefix(&self.root) {
                    let rel = rel.to_string_lossy().replace('\\', "/");
                    if rel.starts_with("runs/") {
                        out.push(rel);
                    } else if let Some(sec) = section_of(&rel) {
                        if !matches!(kind_of(&rel), Some("lessons" | "reviews")) && rel != format!("projects/{sec}/decisions.md") && !rel.eq_ignore_ascii_case(&format!("projects/{sec}/{}", crate::open::FILE)) {
                            out.push(rel);
                        }
                    }
                }
            }
        }
        out.sort();
        out
    }

    /// Local Markdown files in sections in `order` (plus `runs/`), without `lessons/`, `reviews/`, `decisions.md` and `open.md`, relative and sorted.
    pub fn files(&self) -> Vec<String> {
        self.all_files().into_iter().filter(|rel| self.allows(rel)).collect()
    }

    fn newest_mtime(&self, files: &[String]) -> Option<SystemTime> {
        files.iter().filter_map(|f| std::fs::metadata(self.root.join(f)).and_then(|m| m.modified()).ok()).max()
    }

    /// Whether the index is missing or older than the files (LIB-4). The cache covers all sections.
    pub fn index_stale(&self) -> bool {
        let path = self.root.join(INDEX);
        let Ok(meta) = std::fs::metadata(&path) else {
            return true;
        };
        let Ok(at) = meta.modified() else { return true };
        let files = self.all_files();
        let Ok(index) = std::fs::read_to_string(&path).and_then(|s| serde_json::from_str::<Value>(&s).map_err(std::io::Error::other)) else {
            return true;
        };
        let Some(listed) = index["files"].as_array() else {
            return true;
        };
        listed.iter().map(|row| row["path"].as_str()).ne(files.iter().map(|f| Some(f.as_str()))) || self.newest_mtime(&files).is_some_and(|m| m > at)
    }

    /// Rebuild `.cache/index.json` and clear `.cache/marks/` from all sections (LIB-4, ARCH-2), leaving other `.cache/` entries untouched. Returns the index written.
    pub fn rebuild(&self) -> std::io::Result<Value> {
        crate::library_ignore::ensure(&self.root)?;
        let cache = self.root.join(".cache");
        let marks = self.root.join(MARKS);
        if marks.exists() {
            std::fs::remove_dir_all(&marks)?;
        }
        std::fs::create_dir_all(&cache)?;
        let files = self.all_files();
        let mut rows = Vec::new();
        let (mut sources, mut citable) = (0usize, 0usize);
        for rel in &files {
            let Some(rec) = self.read(rel) else { continue };
            if kind_of(rel) == Some("sources") {
                sources += 1;
                if self.citable(&rec).is_ok() {
                    citable += 1;
                }
            }
            rows.push(json!({"path": rel, "title": rec.title(), "origin": delphi_guard::origin(&self.root, rel).as_str(), "project": section_of(rel)}));
        }
        let index = json!({"files": rows, "sources": sources, "citable_sources": citable});
        std::fs::write(self.root.join(INDEX), serde_json::to_vec_pretty(&index).unwrap_or_default())?;
        Ok(index)
    }

    /// The index, rebuilt first when it is missing or stale (LIB-4): a command never answers from a stale cache.
    pub fn index(&self) -> std::io::Result<Value> {
        if self.index_stale() {
            return self.rebuild();
        }
        let s = std::fs::read_to_string(self.root.join(INDEX))?;
        match serde_json::from_str(&s) {
            Ok(v) => Ok(v),
            Err(_) => self.rebuild(),
        }
    }

    /// Store a computed mark in the cache, keyed by the hash of the claim and the hash of its material (CHK-2).
    pub fn store_mark(&self, claim: &str, material: &str, mark: &str) {
        if crate::library_ignore::ensure(&self.root).is_err() {
            return;
        }
        let dir = self.root.join(MARKS);
        if std::fs::create_dir_all(&dir).is_ok() {
            let _ = std::fs::write(dir.join(format!("{}-{}", sha256_hex(claim.as_bytes()), sha256_hex(material.as_bytes()))), mark);
        }
    }
}

/// One search hit (LIB-5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub layer: &'static str,
    pub source: Option<String>,
    pub project: Option<String>,
    pub path: String,
    pub title: String,
    pub origin: String,
    /// Whose findings, for a page of a package (SHARE-13).
    pub sender: Option<String>,
    pub lines: Vec<(usize, String)>,
    /// The other saved copies of this source, newest first.
    pub copies: Vec<String>,
}

/// One file a search may read, with the words it is searched by.
#[derive(Clone)]
struct Searched {
    hit: Hit,
    text: String,
    saved: Option<Saved>,
    /// The first file, in path order, of those that are copies of one another; `None` for what is no source.
    copy_of: Option<usize>,
}

/// What tells that two sources of one project are copies of one another (LIB-5).
#[derive(Clone)]
struct Saved {
    text: Option<String>,
    /// The title with the file name its address ends in, when it ends in one.
    name: Option<(String, String)>,
    at: String,
}

impl Saved {
    fn of(record: &Record) -> Saved {
        let address = record.front.text("address").unwrap_or_default();
        let path = address.split_once("://").map_or(address, |(_, rest)| rest.split_once('/').map_or("", |(_, path)| path));
        let file = path.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/').rsplit('/').next().unwrap_or_default();
        Saved {
            text: record.front.text("sha256").map(String::from),
            name: (!file.is_empty()).then(|| (record.title(), file.to_string())),
            at: record.front.text("captured").filter(|at| *at != crate::import::DAY_UNKNOWN).unwrap_or_default().to_string(),
        }
    }
}

/// Give every source the first of its copies: those of one project with the same saved text, or the same title and file name. It joins all
/// the way, over every file a search may read, so that a third that is a copy of two makes them one, whether or not it holds the words.
fn join_copies(files: &mut [Searched]) {
    fn first(of: &mut [usize], mut i: usize) -> usize {
        while of[i] != i {
            of[i] = of[of[i]];
            i = of[i];
        }
        i
    }
    let mut of: Vec<usize> = (0..files.len()).collect();
    let mut seen: BTreeMap<(Option<&str>, &str, &str), usize> = BTreeMap::new();
    for (i, file) in files.iter().enumerate() {
        let Some(saved) = &file.saved else { continue };
        let project = file.hit.project.as_deref();
        let text = saved.text.as_deref().map(|t| (project, t, "\0text"));
        let name = saved.name.as_ref().map(|(title, name)| (project, title.as_str(), name.as_str()));
        for key in text.into_iter().chain(name) {
            let other = *seen.entry(key).or_insert(i);
            let (a, b) = (first(&mut of, i), first(&mut of, other));
            of[a.max(b)] = a.min(b);
        }
    }
    for (i, file) in files.iter_mut().enumerate() {
        file.copy_of = file.saved.is_some().then(|| first(&mut of, i));
    }
}

fn copies(a: &Searched, b: &Searched) -> bool {
    a.copy_of.is_some() && a.copy_of == b.copy_of
}

/// Copies of one source take one place, that of the first of them: the newest stands there and names the others.
fn one_place(files: Vec<Searched>) -> Vec<Hit> {
    let mut places: Vec<Vec<Searched>> = Vec::new();
    for file in files {
        match places.iter_mut().find(|p| copies(&file, &p[0])) {
            Some(place) => place.push(file),
            None => places.push(vec![file]),
        }
    }
    places
        .into_iter()
        .map(|mut place| {
            place.sort_by(|a, b| b.saved.as_ref().map(|s| &s.at).cmp(&a.saved.as_ref().map(|s| &s.at)).then(b.hit.path.cmp(&a.hit.path)));
            let mut place = place.into_iter().map(|f| f.hit);
            let mut newest = place.next().expect("a place holds a file");
            newest.copies = place.map(|h| h.path).collect();
            newest
        })
        .collect()
}

/// `text` with the bookkeeping lines of its record left empty, so that every other line keeps its number: a fingerprint, a day of saving
/// or a reader's name is never what somebody looks for (LIB-5).
fn without_bookkeeping(text: &str) -> String {
    const KEPT_FOR_THE_RECORD: [&str; 21] = ["lines_of", "data", "own_file", "looked_up", "last_asked", "licence_from", "licence_seen", "cut", "original_from", "read", "read_part", "read_abstract", "read_full", "old_path", "sha256", "captures", "captured", "last_attempt_failed", "receipt", "reader", "project"];
    let (front, body) = frontmatter::split(text);
    if front.body_line == 1 {
        return text.to_string();
    }
    // A finding's date is the day it was saved; another file's own date is part of what it says.
    let finding = front.text("conclusion").is_some();
    let mut dropping = false;
    let mut out = String::with_capacity(text.len());
    for line in text[..text.len() - body.len()].lines() {
        if let Some((key, _)) = line.split_once(':').filter(|_| !line.starts_with([' ', '-', '\t'])) {
            dropping = KEPT_FOR_THE_RECORD.contains(&key) || (finding && key == "date");
        } else if line.starts_with("---") {
            dropping = false;
        }
        out.push_str(if dropping { "" } else { line });
        out.push('\n');
    }
    out + body
}

pub const MAX_LINES_PER_HIT: usize = 5;

/// A list of decisions: the operator's, or an organisation's in a bundle. Each line stands alone.
pub(crate) fn is_decisions(path: &str) -> bool {
    if path.starts_with("bundles/") { is_agreed(path) } else { path == crate::decisions::FILE || path.ends_with("/decisions.md") }
}

fn is_agreed(path: &str) -> bool {
    path.starts_with("bundles/") && path.ends_with(delphi_bundle::carry::AGREED)
}

/// Whether `word` begins a word of `line`, both in lower case: "ping" is in "pings" and not in "dropping".
fn starts_a_word(line: &str, word: &str) -> bool {
    line.match_indices(word).any(|(at, _)| !line[..at].ends_with(|c: char| c.is_alphanumeric()))
}

fn matching_lines(text: &str, words: &[String]) -> Option<Vec<(usize, String)>> {
    let lower = text.to_lowercase();
    if !words.iter().all(|w| lower.contains(w.as_str())) {
        return None;
    }
    Some(
        text.lines()
            .enumerate()
            .filter(|(_, l)| {
                let l = l.to_lowercase();
                words.iter().any(|w| l.contains(w.as_str()))
            })
            .take(MAX_LINES_PER_HIT)
            .map(|(i, l)| (i + 1, l.trim().to_string()))
            .collect(),
    )
}

/// Plain text search (LIB-5): a file is a hit when every word of the query occurs in it, case ignored; the lines shown are those holding
/// any of the words. Hits come in path order (`shortlist` puts them in reading order); `nearest` adds the files that hold only some. `project` filters to one section id when given (LIB-3).
pub fn search(lib: &Library, query: &str, project: Option<&str>) -> std::io::Result<Vec<Hit>> {
    search_with_core(lib, query, project, crate::roles::default_dir().ok())
}

pub fn search_with_core(lib: &Library, query: &str, project: Option<&str>, core: Option<PathBuf>) -> std::io::Result<Vec<Hit>> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Ok(Vec::new());
    }
    let mut found_in = Vec::new();
    for mut file in readable(lib, project, core)? {
        let text = &file.text;
        // Each decision stands alone: words spread over several of them are not a match.
        let found = if is_decisions(&file.hit.path) {
            let lines = text.lines().enumerate().filter(|(_, l)| words.iter().all(|w| starts_a_word(&l.to_lowercase(), w)));
            let lines: Vec<_> = lines.take(MAX_LINES_PER_HIT).map(|(i, l)| (i + 1, l.to_string())).collect();
            (!lines.is_empty()).then_some(lines)
        } else {
            matching_lines(text, &words)
        };
        if let Some(lines) = found {
            file.hit.lines = lines;
            found_in.push(file);
        }
    }
    Ok(one_place(found_in))
}

/// The most files one search lists: more, and a host saves the answer to a file that the agent may never open.
pub const MAX_LISTED: usize = 12;
const PLACES_ELSEWHERE: usize = 4;

const NOTES: u8 = 4;
/// The title of the list an organisation agreed on, where that organisation applies (LAYER-12).
const APPLIES: &str = "What the organisation has decided";

/// What was concluded comes before the notes it came from, and newer dated files before older ones (LIB-5).
fn reading_order(hit: &Hit) -> (u8, std::cmp::Reverse<String>) {
    let name = hit.path.rsplit('/').next().unwrap_or(&hit.path);
    let kind = if name == "decisions.md" { Some("decisions") } else { kind_of(&hit.path) };
    let rank = match kind {
        // By layer first: a bundle's page may be called `decisions.md`, and only the operator's own come at the top.
        _ if hit.layer == "org" => if hit.title == APPLIES { 1 } else { 3 },
        Some("decisions") => 0,
        Some("findings") => 2,
        Some("claims" | "pages") => 3,
        _ => NOTES,
    };
    let is_date = |w: &&[u8]| w.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() });
    let date = name.as_bytes().windows(10).find(is_date).map(|w| String::from_utf8_lossy(w).into_owned());
    (rank, std::cmp::Reverse(date.unwrap_or_default()))
}

/// Put `hits` in reading order and keep at most `MAX_LISTED`, four of them for places other than `current` when both have more than fit,
/// so what another project knows is not crowded out. Also returns how many were left out here and elsewhere.
pub fn shortlist(mut hits: Vec<Hit>, current: Option<&str>) -> (Vec<Hit>, usize, usize) {
    hits.sort_by_key(reading_order);
    if hits.len() <= MAX_LISTED {
        return (hits, 0, 0);
    }
    let (mut here, mut elsewhere): (Vec<Hit>, Vec<Hit>) = hits.into_iter().partition(|h| h.project.as_deref() == current);
    let for_elsewhere = elsewhere.len().min(PLACES_ELSEWHERE.max(MAX_LISTED.saturating_sub(here.len())));
    let for_here = here.len().min(MAX_LISTED - for_elsewhere);
    let left = (here.len() - for_here, elsewhere.len() - for_elsewhere);
    here.truncate(for_here);
    elsewhere.truncate(for_elsewhere);
    here.append(&mut elsewhere);
    (here, left.0, left.1)
}

/// The other projects that hold the words of `query`: name, what to read first there, and how many files. All its words in one file count
/// first; when no file elsewhere holds them all, any word of more than three letters in a decision, finding, claim or page does.
/// The project whose files hold most of the words comes first, then the one with most files.
pub fn elsewhere(lib: &Library, query: &str, kept: &str, core: Option<PathBuf>) -> std::io::Result<Vec<(String, String, usize)>> {
    let outside = |hits: Vec<Hit>| hits.into_iter().filter(|h| h.project.as_deref().is_some_and(|p| p != kept)).collect::<Vec<_>>();
    let mut held: Vec<(usize, Hit)> = outside(search_with_core(lib, query, None, core.clone())?).into_iter().map(|h| (1, h)).collect();
    if held.is_empty() {
        let mut words: Vec<String> = query.split_whitespace().map(str::to_lowercase).filter(|w| w.chars().count() > 3).collect();
        words.sort();
        words.dedup();
        for word in words {
            for hit in outside(search_with_core(lib, &word, None, core.clone())?) {
                match held.iter_mut().find(|(_, h)| h.path == hit.path) {
                    Some(row) => row.0 += 1,
                    None if reading_order(&hit).0 < NOTES => held.push((1, hit)),
                    None => {}
                }
            }
        }
    }
    // A title says more than a line out of a list, so a decision is quoted only where nothing else is found.
    held.sort_by_key(|(n, h)| (std::cmp::Reverse(*n), is_decisions(&h.path), reading_order(h)));
    let mut out: Vec<(usize, String, String, usize)> = Vec::new();
    for (n, hit) in held {
        let name = lib.project_name(hit.project.as_deref().unwrap_or_default());
        match out.iter_mut().find(|(_, known, ..)| *known == name) {
            Some(row) => row.3 += 1,
            None => {
                let first = match hit.lines.first() {
                    Some((_, line)) if is_decisions(&hit.path) => line.trim_start_matches("- ").to_string(),
                    _ => hit.title,
                };
                out.push((n, name, crate::status::cut(&crate::status::clean(&first), 110), 1));
            }
        }
    }
    out.sort_by_key(|(n, _, _, files)| std::cmp::Reverse((*n, *files)));
    Ok(out.into_iter().map(|(_, name, first, files)| (name, first, files)).collect())
}

/// Nearest matches are looked for when fewer files than this hold every word.
pub const NEAR_BELOW: usize = 5;
const NEAR_HERE: usize = 5;
const NEAR_ELSEWHERE: usize = 3;
const NEAR_LINES: usize = 2;

/// A word asked for, in any of its forms.
struct Asked {
    word: String,
    stem: String,
}

impl Asked {
    /// The words of a question that can find something: the common words of a sentence only when there is nothing else.
    fn of(query: &str) -> Vec<Asked> {
        let words: BTreeSet<String> = query.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase).filter(|w| w.chars().count() > 2).collect();
        if words.len() < 2 {
            return Vec::new();
        }
        let common = |w: &String| crate::skill_find::SENTENCE_WORDS.split_whitespace().chain(["the", "and", "for", "from", "with"]).any(|c| c == w);
        let telling: BTreeSet<String> = words.iter().filter(|w| !common(w)).cloned().collect();
        let used = if telling.is_empty() { words } else { telling };
        used.into_iter().map(|word| Asked { stem: crate::skill_find::stem(&word), word }).collect()
    }

    /// Whether a word of `line`, in lower case, begins with this one or is another form of it.
    fn is_in(&self, line: &str) -> bool {
        line.match_indices(&self.stem).any(|(at, _)| {
            let rest = &line[at..];
            !line[..at].ends_with(|c: char| c.is_alphanumeric())
                && (rest.starts_with(&self.word) || crate::skill_find::stem(rest.split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default()) == self.stem)
        })
    }
}

/// The files that hold some of the words, nearest first (LIB-5): each word a file holds counts more the fewer files hold it. At most five
/// from `current`, then at most three from anywhere else, so what another project knows is not crowded out. The files in `found` are left
/// out; a copy of one of them is named there and takes no place here.
pub fn nearest(lib: &Library, query: &str, project: Option<&str>, core: Option<PathBuf>, current: Option<&str>, found: &mut [Hit]) -> std::io::Result<Vec<Hit>> {
    let words = Asked::of(query);
    if words.is_empty() || found.len() >= NEAR_BELOW {
        return Ok(Vec::new());
    }
    let files: Vec<(Searched, String)> = readable(lib, project, core)?.into_iter().map(|f| (f.clone(), f.text.to_lowercase())).collect();
    // Whole numbers keep the order the same on every machine. Squared, so that two rare words outweigh the many a long file happens to hold.
    let weigh = |w: &Asked| {
        let held = files.iter().filter(|(_, lower)| w.is_in(lower)).count().max(1);
        (1 + u64::from((files.len() / held).max(1).ilog2())).pow(2)
    };
    let weights: Vec<(Asked, u64)> = words.into_iter().map(|w| (weigh(&w), w)).map(|(n, w)| (w, n)).collect();
    let already: Vec<(usize, &Searched)> = found.iter().enumerate().flat_map(|(i, hit)| files.iter().filter(move |(f, _)| f.hit.path == hit.path || hit.copies.contains(&f.hit.path)).map(move |(f, _)| (i, f))).collect();
    let mut also: Vec<(usize, &Searched)> = Vec::new();
    let mut scored: Vec<(u64, Searched)> = Vec::new();
    for (file, lower) in &files {
        if already.iter().any(|(_, f)| f.hit.path == file.hit.path) {
            continue;
        }
        if let Some((i, _)) = already.iter().find(|(_, f)| copies(f, file)) {
            also.push((*i, file));
            continue;
        }
        let mut held: Vec<&(Asked, u64)> = weights.iter().filter(|(w, _)| w.is_in(lower)).collect();
        if is_decisions(&file.hit.path) {
            // The nearest single decision counts, not the words the whole list holds between them.
            let in_line = |l: &str| weights.iter().filter(|(w, _)| w.is_in(l)).collect::<Vec<_>>();
            held = lower.lines().map(in_line).max_by_key(|h| h.iter().map(|(_, n)| n).sum::<u64>()).unwrap_or_default();
        }
        if held.is_empty() {
            continue;
        }
        let mut file = file.clone();
        let mut lines: Vec<(u64, usize, String)> = file
            .text
            .lines()
            .enumerate()
            .map(|(i, l)| {
                let lower = l.to_lowercase();
                (held.iter().filter(|(w, _)| w.is_in(&lower)).map(|(_, n)| n).sum(), i + 1, l.trim().to_string())
            })
            .filter(|(n, ..)| *n > 0)
            .collect();
        lines.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        file.hit.lines = lines.into_iter().take(NEAR_LINES).map(|(_, i, l)| (i, l)).collect();
        scored.push((held.iter().map(|(_, n)| n).sum(), file));
    }
    also.sort_by_key(|(_, f)| std::cmp::Reverse(f.saved.as_ref().map(|s| s.at.clone())));
    for (i, copy) in also {
        found[i].copies.push(copy.hit.path.clone());
    }
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.hit.path.cmp(&b.1.hit.path)));
    let (here, elsewhere): (Vec<Hit>, Vec<Hit>) = one_place(scored.into_iter().map(|(_, f)| f).collect()).into_iter().partition(|h| h.project.as_deref() == current);
    Ok(here.into_iter().take(NEAR_HERE).chain(elsewhere.into_iter().take(NEAR_ELSEWHERE)).collect())
}

/// Every file a search may read, with its text, in path order. `lines` is empty. A separate project's files are never here (LIB-3).
fn readable(lib: &Library, project: Option<&str>, core: Option<PathBuf>) -> std::io::Result<Vec<Searched>> {
    delphi_layers::Pins::load(&lib.root).map_err(std::io::Error::other)?;
    let index = lib.index()?;
    let mut hits = Vec::new();
    for row in index["files"].as_array().into_iter().flatten() {
        let Some(rel) = row["path"].as_str() else {
            continue;
        };
        if !lib.allows(rel) {
            continue;
        }
        let row_project = row["project"].as_str().or_else(|| section_of(rel));
        if project.is_some_and(|p| row_project != Some(p)) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(lib.root.join(rel)) else {
            continue;
        };
        let mut text = without_bookkeeping(&text);
        let mut saved = None;
        if kind_of(rel) == Some("sources") {
            if let Some(record) = lib.read(rel) {
                saved = Some(Saved::of(&record));
                if let Captured::Text(captured) = lib.captured(&record) {
                    text.push('\n');
                    text.push_str(&captured);
                }
            }
        }
        let hit = Hit {
            layer: "local",
            source: None,
            project: row_project.map(String::from),
            path: rel.to_string(),
            title: row["title"].as_str().unwrap_or(rel).to_string(),
            origin: delphi_guard::origin(&lib.root, rel).as_str().to_string(),
            sender: None,
            lines: Vec::new(),
            copies: Vec::new(),
        };
        hits.push(Searched { hit, text, saved, copy_of: None });
    }
    // Decisions are left out of the index, which lists records; a search still finds those in force, here and in other projects (LIB-5).
    let places = std::iter::once((crate::decisions::FILE.to_string(), None))
        .chain(lib.order.iter().map(|id| (format!("projects/{id}/{}", crate::decisions::FILE), Some(id.clone()))));
    for (rel, owner) in places {
        if owner.as_deref().is_some_and(|_| !lib.allows(&rel)) || project.is_some_and(|p| owner.as_deref() != Some(p)) {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(lib.root.join(&rel)) else {
            continue;
        };
        let hit = Hit {
            layer: "local",
            source: None,
            project: owner,
            title: "Decisions in force".into(),
            origin: delphi_guard::origin(&lib.root, &rel).as_str().to_string(),
            sender: None,
            path: rel,
            lines: Vec::new(),
            copies: Vec::new(),
        };
        hits.push(Searched { hit, text: crate::decisions::in_force_only(&text), saved: None, copy_of: None });
    }
    // Use the same verified records as delphi_layers::search, with LIB-5's file-wide matching and line cap.
    let layers = delphi_layers::load(&delphi_layers::Stack::new(&lib.root, core).for_project(crate::organisation::choice_of(&lib.root, project.unwrap_or(&lib.current))));
    // Kept to one project, a search still covers the organisation that applies there (LAYER-13).
    let theirs = layers.applying;
    for r in layers.records {
        let org = r.layer == delphi_layers::Layer::Org;
        let applies = org && theirs.as_deref() == Some(r.source.as_str());
        let (front, body) = frontmatter::split(&r.text);
        let rec_project = front.text("project").map(String::from);
        if project.is_some_and(|p| rec_project.as_deref() != Some(p) && !applies) {
            continue;
        }
        let path = path_in(&lib.root, &r.path).unwrap_or_else(|| r.path.display().to_string());
        let rec = Record { rel: path.clone(), front, body: body.to_string() };
        let agreed = org && r.rel == delphi_bundle::carry::AGREED;
        let hit = Hit {
            layer: r.layer.as_str(),
            source: Some(r.source),
            project: rec_project,
            path,
            // Not the list's own title, which could be the one the operator's list has.
            title: match (agreed, rec.title()) {
                (true, _) if applies => APPLIES.into(),
                (true, _) => "What an organisation has decided, not applied here".into(),
                (_, title) if org && title == APPLIES => format!("{title} (a page)"),
                (_, title) => title,
            },
            origin: r.origin.as_str().into(),
            sender: r.sender,
            lines: Vec::new(),
            copies: Vec::new(),
        };
        let text = if agreed { crate::organisation::decisions_only(&r.text) } else { without_bookkeeping(&r.text) };
        hits.push(Searched { hit, text, saved: None, copy_of: None });
    }
    hits.sort_by(|a, b| a.hit.path.cmp(&b.hit.path));
    join_copies(&mut hits);
    Ok(hits)
}

pub fn path_in(root: &Path, file: &Path) -> Option<String> {
    let root = root.canonicalize().ok()?;
    let file = file.canonicalize().ok()?;
    file.strip_prefix(&root).ok().map(|p| p.to_string_lossy().replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rebuild_clears_only_marks_and_preserves_other_cache_dirs() {
        let tmp = tempfile::tempdir().unwrap();
        let lib = Library::new(tmp.path());
        let tests_log = tmp.path().join(".cache/tests/run.log");
        let ask_file = tmp.path().join(".cache/ask-test/work.txt");
        let mark_file = tmp.path().join(MARKS).join("old-mark");
        std::fs::create_dir_all(tests_log.parent().unwrap()).unwrap();
        std::fs::create_dir_all(ask_file.parent().unwrap()).unwrap();
        std::fs::create_dir_all(mark_file.parent().unwrap()).unwrap();
        std::fs::write(&tests_log, "evidence").unwrap();
        std::fs::write(&ask_file, "working").unwrap();
        std::fs::write(&mark_file, "stale").unwrap();

        lib.rebuild().unwrap();

        assert_eq!(std::fs::read_to_string(&tests_log).unwrap(), "evidence");
        assert_eq!(std::fs::read_to_string(&ask_file).unwrap(), "working");
        assert!(!mark_file.exists());
        assert!(tmp.path().join(INDEX).exists());
    }
}
