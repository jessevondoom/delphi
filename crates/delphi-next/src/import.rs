//! One-time import from an old Delphi directory into the file library (LIB-9).

use crate::frontmatter;
use crate::library::{sha256_hex, Library};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub records: usize,
}

#[derive(Debug, Clone)]
pub struct Report {
    pub dry_run: bool,
    pub writes: Vec<String>,
    pub unchanged: usize,
    /// The imported records that already stand here, by path.
    pub already: Vec<String>,
    pub skipped: Vec<String>,
    /// What a person should know of the files that stay behind, counted: side files, folders not looked at, old projects without a name.
    pub notes: Vec<String>,
    pub projects: Vec<ProjectSummary>,
}

#[derive(Debug)]
struct ProjectMapper {
    dry_run: bool,
    existing: BTreeMap<String, String>,
    used_ids: BTreeSet<String>,
    by_name: BTreeMap<String, String>,
    created: BTreeMap<String, String>,
    names: BTreeMap<String, String>,
    /// Old project, by name or old id, to the id of the project here that takes its records.
    moved: BTreeMap<String, String>,
    /// The keys of `moved` that a record answered to.
    used: BTreeSet<String>,
    /// The old library's own list: old project id to name.
    old_names: BTreeMap<String, String>,
    /// The old ids of the projects 0.7 kept private.
    private: BTreeSet<String>,
    /// Private old projects, by the name shown, with the sections their records go to.
    private_into: BTreeSet<(String, String)>,
    /// Every project an old record named, for a message.
    named: BTreeSet<String>,
    /// Old projects that nobody can name, with the records left out because of it.
    nameless: BTreeMap<String, usize>,
}

impl ProjectMapper {
    fn new(reg: &crate::project::Registry, dry_run: bool, moved: BTreeMap<String, String>, (old_names, private): (BTreeMap<String, String>, BTreeSet<String>)) -> Self {
        let mut existing = BTreeMap::new();
        let mut used_ids = BTreeSet::new();
        let mut names = BTreeMap::new();
        names.insert(crate::project::UNFILED.to_string(), crate::project::UNFILED.to_string());
        for (id, entry) in &reg.projects {
            existing.insert(id.clone(), entry.name.clone());
            used_ids.insert(id.clone());
            names.insert(id.clone(), entry.name.clone());
        }
        Self {
            dry_run,
            existing,
            used_ids,
            by_name: BTreeMap::new(),
            created: BTreeMap::new(),
            names,
            moved,
            used: BTreeSet::new(),
            old_names,
            private,
            private_into: BTreeSet::new(),
            named: BTreeSet::new(),
            nameless: BTreeMap::new(),
        }
    }

    /// The section for the record at `rel`, as `section_for` finds it. That a private project's records go there is kept for the report.
    fn resolve(&mut self, rel: &Path, field: Option<&str>, placed: Option<&str>) -> Result<String, String> {
        let section = self.section_for(rel, field, placed)?;
        let of_path = project_in_path(rel);
        if let Some(given) = field.map(str::trim).filter(|s| !s.is_empty()).or(of_path.as_deref()).filter(|_| placed.is_none() && !section.starts_with(LEFT_OUT)) {
            let shown = self.old_names.get(given).cloned().unwrap_or_else(|| crate::project::fit_name(given));
            if self.private.contains(given) || self.private.iter().any(|id| self.old_names.get(id) == Some(&shown)) {
                self.private_into.insert((shown, section.clone()));
            }
        }
        Ok(section)
    }

    /// The section for the record at `rel`: that of the project it names, else of the one its path names. One of an old project that has no
    /// name of its own gets a section under `LEFT_OUT`, which is never written. One that already has its place is only noted.
    fn section_for(&mut self, rel: &Path, field: Option<&str>, placed: Option<&str>) -> Result<String, String> {
        let of_path = project_in_path(rel);
        let Some(given) = field.map(str::trim).filter(|s| !s.is_empty()).or(of_path.as_deref()).filter(|s| *s != NO_PROJECT) else {
            return Ok(placed.unwrap_or(crate::project::UNFILED).to_string());
        };
        // Nobody should have to edit their old library to import it.
        let fitted = crate::project::fit_name(given);
        let known = self.old_names.get(given).cloned();
        let name = known.or_else(|| (!is_old_id(given)).then(|| fitted.clone()));
        let ids: Vec<String> = name.iter().flat_map(|name| self.old_names.iter().filter(move |(_, n)| *n == name)).map(|(id, _)| id.clone()).collect();
        // The words this project answers to. A name that two share is not one of them, unless the record itself gives no more.
        let mut keys = vec![fitted];
        if let (Some(name), [id]) = (&name, ids.as_slice()) {
            keys.extend([name.clone(), id.clone()]);
        }
        self.named.insert(name.as_ref().map_or_else(|| format!("`{given}`"), |n| if ids.is_empty() { format!("`{n}`") } else { format!("`{n}` ({})", ids.join(", ")) }));
        let targets: BTreeSet<&String> = keys.iter().filter_map(|key| self.moved.get(key)).collect();
        if targets.len() > 1 {
            return Err(format!("the old project `{}` is sent into two projects", name.as_deref().unwrap_or(given)));
        }
        let target = targets.into_iter().next().cloned();
        self.used.extend(keys.into_iter().filter(|key| self.moved.contains_key(key)));
        if let Some(place) = placed.map(String::from).or(target) {
            return Ok(place);
        }
        let Some(name) = name.filter(|_| ids.len() < 2) else {
            *self.nameless.entry(given.to_string()).or_default() += 1;
            return Ok(format!("{LEFT_OUT}{given}"));
        };
        let name = name.as_str();
        if let Some(id) = self.by_name.get(name) {
            return Ok(id.clone());
        }
        let matches: Vec<String> = self
            .existing
            .iter()
            .filter(|(_, existing_name)| existing_name.as_str() == name)
            .map(|(id, _)| id.clone())
            .collect();
        if matches.len() > 1 {
            return Err(format!("more than one project is named `{name}`: {}", matches.join(", ")));
        }
        if let Some(id) = matches.into_iter().next() {
            self.by_name.insert(name.to_string(), id.clone());
            return Ok(id);
        }
        let id = if self.dry_run {
            let slug = crate::project::slug_for_name(name);
            let mut candidate = format!("{slug}-new");
            let mut n = 2usize;
            while self.used_ids.contains(&candidate) {
                candidate = format!("{slug}-new-{n}");
                n += 1;
            }
            candidate
        } else {
            crate::project::fresh_id(name, &self.used_ids)?
        };
        self.used_ids.insert(id.clone());
        self.by_name.insert(name.to_string(), id.clone());
        self.created.insert(id.clone(), name.to_string());
        self.names.insert(id.clone(), name.to_string());
        Ok(id)
    }

    fn display_name(&self, id: &str) -> String {
        self.names.get(id).cloned().unwrap_or_else(|| id.to_string())
    }
}

/// How 0.7 wrote that a record has no project.
const NO_PROJECT: &str = "default";
/// No section is called so: a project id has no such letter.
const LEFT_OUT: &str = "?";

fn is_old_id(raw: &str) -> bool {
    raw.len() == 32 && raw.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// The old project that a path names, as `projects/<id>/`.
fn project_in_path(rel: &Path) -> Option<String> {
    let parts = components(rel);
    parts.windows(3).find(|w| w[0] == "projects" && (is_old_id(&w[1]) || w[1] == NO_PROJECT)).map(|w| w[1].clone())
}

/// What 0.7 called its projects, from the list each workspace keeps: the name shown, else that of the project's folder; and which it kept
/// private.
fn old_projects(old: &Path) -> (BTreeMap<String, String>, BTreeSet<String>) {
    let mut lists = vec![old.join("local/projects.json")];
    lists.extend(std::fs::read_dir(old.join("workspaces")).into_iter().flatten().flatten().map(|w| w.path().join("local/projects.json")));
    lists.sort();
    let (mut out, mut private) = (BTreeMap::new(), BTreeSet::new());
    for list in lists {
        for (id, entry) in json_file(&list)["projects"].as_object().into_iter().flatten() {
            if entry["private"] == true {
                private.insert(id.clone());
            }
            let folder = text_field(entry, &["root"]).and_then(|root| Path::new(root).file_name()).and_then(|n| n.to_str());
            if let Some(name) = text_field(entry, &["display_name"]).or(folder) {
                out.entry(id.clone()).or_insert_with(|| crate::project::fit_name(name));
            }
        }
    }
    (out, private)
}

#[derive(Debug)]
struct Plan {
    /// Every file to write, by its path here. The texts of sources (`.captures/`) sort before the records, and are written so.
    writes: BTreeMap<String, Vec<u8>>,
    already: Vec<String>,
    skipped: BTreeSet<String>,
    notes: Vec<String>,
    mapper: ProjectMapper,
}

fn components(path: &Path) -> Vec<String> {
    path.components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect()
}

fn after<'a>(parts: &'a [String], name: &str) -> Option<&'a [String]> {
    parts.iter().rposition(|p| p == name).map(|i| &parts[i + 1..])
}

fn safe_id(raw: &str) -> String {
    let mut out = String::new();
    for c in raw.to_ascii_lowercase().chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_matches(['-', '.']).to_string();
    if out.is_empty() {
        format!("import-{}", &sha256_hex(raw.as_bytes())[..12])
    } else {
        out
    }
}

fn title(raw: &str) -> String {
    raw.chars().map(|c| if c.is_control() { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

pub const DAY_UNKNOWN: &str = "day unknown";

/// Written as `finding save` and `capture` write them, without quotes.
const PLAIN: [&str; 4] = ["cut", "date", "captured", "imported"];

fn markdown(name: &str, body: &str, fields: &[(&str, String)]) -> Vec<u8> {
    let mut out = format!("---\ntitle: {}\n", serde_json::to_string(&title(name)).unwrap_or_else(|_| "\"Imported record\"".into()));
    for (key, value) in fields {
        if PLAIN.contains(key) {
            out.push_str(&format!("{key}: {value}\n"));
        } else if !value.trim().is_empty() {
            out.push_str(&format!("{}: {}\n", key, serde_json::to_string(value).unwrap_or_else(|_| "\"\"".into())));
        }
    }
    out.push_str("---\n\n");
    out.push_str(body.trim());
    out.push('\n');
    out.into_bytes()
}

fn body(text: &str) -> &str {
    frontmatter::split(text).1
}

fn heading(text: &str, fallback: &str) -> String {
    body(text).lines().find_map(|line| line.trim_start().strip_prefix("# ").map(title)).filter(|s| !s.is_empty()).unwrap_or_else(|| title(fallback))
}

fn json_file(path: &Path) -> Value {
    std::fs::read(path).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null)
}

fn text_field<'a>(value: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter().find_map(|k| value[*k].as_str()).filter(|s| !s.trim().is_empty())
}

fn meta_true(meta: &Value, keys: &[&str]) -> bool {
    keys.iter().any(|key| meta[*key] == true)
}

/// One old record, read and not yet placed.
struct Found {
    /// Its place in the old library, as `old_path` keeps it.
    path: String,
    folder: &'static str,
    /// The name it asks for; for a source with an address, its id here (LIB-8).
    id: String,
    addressed: bool,
    /// The id 0.7 knew a source by.
    old_id: Option<String>,
    /// The project its own field names.
    project: Option<String>,
    /// Why it is not to be brought across, where 0.7 held it as private.
    private: Option<&'static str>,
    title: String,
    body: String,
    fields: Vec<(&'static str, String)>,
    capture: Option<Vec<u8>>,
    /// What stays out of its record, each with the reason.
    out: Vec<String>,
    /// Fields of 0.7's own that have no place here.
    dropped: Vec<String>,
}

/// What reading one old file came to.
enum Read {
    /// Not a record this reads.
    No,
    /// A record that stays behind, and why.
    Left(String),
    Record(Box<Found>),
}

const UNREADABLE: &str = "cannot be read";

fn old_path(rel: &Path) -> String {
    components(rel).join("/").chars().map(|c| if c.is_control() { '?' } else { c }).collect()
}

/// The day an old record carries, from the first of its fields that holds one that exists. Never the day of the import.
fn day<'a>(given: impl IntoIterator<Item = (&'a str, Option<&'a str>)>, out: &mut Vec<String>) -> String {
    let given: Vec<(&str, &str)> = given.into_iter().filter_map(|(key, value)| Some((key, value?))).collect();
    let real = given.iter().find_map(|(_, s)| s.get(..10).filter(|d| crate::decisions::is_real_date(d)));
    if let (None, Some((key, _))) = (real, given.first()) {
        out.push(format!("`{key}` is no day"));
    }
    real.unwrap_or(DAY_UNKNOWN).to_string()
}

/// The day of an old Markdown record. Where 0.7 kept a second one, it is of a later look at the record or of its own import.
fn front_day(front: &frontmatter::Front, out: &mut Vec<String>) -> String {
    day(["created", "timestamp", "date", "retrieved"].map(|key| (key, front.text(key))), out)
}

fn last_valid_day(given: Option<&str>, out: &mut Vec<String>) -> String {
    given.map(|s| day([("valid_until", Some(s))], out)).filter(|d| d != DAY_UNKNOWN).unwrap_or_default()
}

/// Whether 0.7 held a record as private: marked so, under the licence `private`, or labelled personal or confidential.
fn held(marked: bool, licence: Option<&str>, labels: &[String]) -> Option<&'static str> {
    if marked || licence.is_some_and(|l| l.trim().eq_ignore_ascii_case("private")) {
        return Some("marked private");
    }
    let labelled = |names: &[&str]| labels.iter().any(|l| names.contains(&l.trim().to_ascii_lowercase().as_str()));
    // 0.7 showed `personal` as "private".
    if labelled(&["personal", "private"]) {
        return Some("labelled personal");
    }
    labelled(&["confidential"]).then_some("labelled confidential")
}

fn json_held(value: &Value) -> Option<&'static str> {
    let labels = &value["handling"];
    let labels: Vec<String> = labels.as_array().or(labels["traits"].as_array()).into_iter().flatten().filter_map(|l| l.as_str().map(String::from)).collect();
    held(meta_true(value, &["private"]) || text_field(value, &["private"]).is_some_and(|p| p.eq_ignore_ascii_case("true")), text_field(value, &["licence"]), &labels)
}

fn front_held(front: &frontmatter::Front) -> Option<&'static str> {
    held(front.text("private").is_some_and(|p| matches!(p.to_ascii_lowercase().as_str(), "true" | "yes")), front.text("licence"), &front.list("handling"))
}

/// The labels 0.7 kept in a file of its own, one for the library and one for each workspace, which may itself be what is imported. They decide; a record's own field only shows
/// them. By the path there, or for a source its folder.
fn kept_labels(old: &Path, unread: &mut BTreeSet<String>) -> BTreeMap<String, Vec<String>> {
    let mut stores = vec![("library/handling".to_string(), String::new()), ("local/handling".to_string(), String::new())];
    let workspaces = std::fs::read_dir(old.join("workspaces")).into_iter().flatten().flatten();
    stores.extend(workspaces.map(|w| old_path(&Path::new("workspaces").join(w.file_name()))).map(|w| (format!("{w}/local/handling"), format!("{w}/"))));
    let mut out = BTreeMap::new();
    for (store, within) in stores {
        let file = format!("{store}/records.json");
        if !old.join(&file).exists() {
            continue;
        }
        let items = json_file(&old.join(&file));
        let Some(items) = items["items"].as_object() else {
            unread.insert(format!("{file}: {UNREADABLE}, so what it labels personal or confidential is not known"));
            continue;
        };
        for (item, record) in items {
            let labels = record["traits"].as_array().into_iter().flatten().filter_map(|t| t["trait"].as_str().map(String::from)).collect();
            out.insert(format!("{within}{item}"), labels);
        }
    }
    out
}

/// The path 0.7 knows a record's labels by.
fn label_path(path: &str) -> String {
    // One name for a session, whichever of its two folders a file is in.
    let path = match path.strip_prefix("local/missions/") {
        Some(rest) => format!("local/sessions/{rest}"),
        None => path.replacen("/local/missions/", "/local/sessions/", 1),
    };
    path.strip_suffix("/meta.json").filter(|p| p.starts_with("library/sources/")).map_or(path.clone(), String::from)
}

/// A Markdown record of 0.7: a note, a page, a summary or a finding.
fn markdown_record(rel: &Path, text: &str, folder: &'static str, id: String, stem: &str) -> Found {
    const READ: [&str; 12] = ["title", "project", "private", "status", "state", "finding_status", "valid_until", "created", "timestamp", "date", "retrieved", "kind"];
    let (front, body_text) = frontmatter::split(text);
    let mut out = Vec::new();
    let fields = vec![("date", front_day(&front, &mut out)), ("old_status", front.text("status").or(front.text("state")).unwrap_or_default().to_string()), ("old_valid_until", last_valid_day(front.text("valid_until"), &mut out))];
    Found {
        path: old_path(rel),
        folder,
        id,
        addressed: false,
        old_id: None,
        project: front.text("project").map(String::from),
        private: front_held(&front),
        title: heading(text, stem),
        body: body_text.to_string(),
        fields,
        capture: None,
        out,
        dropped: front.fields.keys().filter(|key| !READ.contains(&key.as_str())).cloned().collect(),
    }
}

fn json_dropped(value: &Value, read: &[&str]) -> Vec<String> {
    value.as_object().into_iter().flatten().filter(|(key, value)| !read.contains(&key.as_str()) && !value.is_null()).map(|(key, _)| key.clone()).collect()
}

/// Whether the old record calls its capture full, or says nothing of it.
fn is_full_level(meta: &Value) -> bool {
    text_field(meta, &["capture_level"]).is_none_or(|level| level.eq_ignore_ascii_case("full"))
}

fn read_source(old: &Path, rel: &Path) -> Read {
    let parts = components(rel);
    let Some([old_id, _]) = after(&parts, "sources").filter(|rest| rest.len() == 2 && rest[1] == "meta.json") else {
        return Read::No;
    };
    let dir = old.join(rel).parent().map(Path::to_path_buf).unwrap_or_default();
    let meta = json_file(&old.join(rel));
    if !meta.is_object() {
        return Read::Left(UNREADABLE.into());
    }
    let address = text_field(&meta, &["address", "url", "URL", "canonical_url", "locator"]).map(crate::capture::recorded_address);
    let id = address.as_deref().map(crate::capture::source_id).unwrap_or_else(|| safe_id(old_id));
    let capture = ["source.md", "excerpts.md"].iter().find_map(|name| std::fs::read(dir.join(name)).ok().map(|bytes| (*name, bytes)));
    let mut out: Vec<String> = ["source.md", "excerpts.md"].iter().filter_map(|name| unread_text(&old.join(rel), name)).collect();
    let mut fields = vec![("captured", day(["retrieved", "captured", "created"].map(|key| (key, meta[key].as_str())), &mut out))];
    if let Some(address) = &address {
        fields.push(("address", address.clone()));
    }
    if let Some(status) = meta["http_status"].as_u64().filter(|status| *status <= u16::MAX as u64) {
        fields.push(("http_status", status.to_string()));
    } else if let Some(status) = meta["http_status"].as_str().filter(|status| status.parse::<u16>().is_ok()) {
        fields.push(("http_status", status.to_string()));
    }
    let failed = text_field(&meta, &["capture"]).is_some_and(|capture| capture.eq_ignore_ascii_case("failed"));
    if failed {
        fields.push(("capture", "failed".into()));
        fields.push(("reason", text_field(&meta, &["reason", "error"]).unwrap_or("the old capture failed").to_string()));
    }
    let partial =
        capture.as_ref().is_some_and(|(name, _)| *name == "excerpts.md") || !is_full_level(&meta) || meta_true(&meta, &["partial", "unfetched", "handed_over"]);
    let mut not_citable: Vec<String> = Vec::new();
    if partial && !failed {
        not_citable.push("the old record did not contain a verified full capture".into());
    }
    if let Some(kind) = text_field(&meta["retraction"], &["kind"]) {
        let called = crate::status::clean(kind).replace('_', " ");
        let takes_out = matches!(kind, "retracted" | "expression_of_concern");
        out.push(format!("0.7 marks it `{called}`{}", if takes_out { ", so it is not citable here" } else { "" }));
        if takes_out {
            not_citable.insert(0, format!("0.7 marks it as {called}"));
        }
    }
    for (key, said) in [("retired", "0.7 retired it"), ("purged", "0.7 removed its text")] {
        if !meta[key].is_null() && meta[key] != false {
            out.push(format!("{said}, so it is not citable here"));
            not_citable.push(said.into());
        }
    }
    if !not_citable.is_empty() {
        fields.push(("citable", "no".into()));
        // A failed capture has its own reason; one record gives one.
        if let Some((_, reason)) = fields.iter_mut().find(|(key, _)| *key == "reason") {
            not_citable.push(std::mem::take(reason));
            *reason = not_citable.join("; ");
        } else {
            fields.push(("reason", not_citable.join("; ")));
        }
    }
    if text_field(&json_file(&dir.join("capture.json")), &["captured_by"]).is_some_and(|by| by.starts_with("host:")) {
        fields.push(("handed_over", "yes".into()));
    }
    if let Some((name, bytes)) = &capture {
        fields.push(("sha256", sha256_hex(bytes)));
        // LIB-25: the old library says that this text is not the whole; of any other it is not known.
        if *name == "excerpts.md" || !is_full_level(&meta) || meta_true(&meta, &["partial"]) {
            fields.push(("cut", "yes".into()));
        }
    }
    fields.push(("old_status", text_field(&meta, &["status"]).unwrap_or_default().to_string()));
    fields.push(("old_valid_until", last_valid_day(text_field(&meta, &["valid_until"]), &mut out)));
    const READ: [&str; 26] = [
        "retraction", "retired", "purged",
        "address", "url", "URL", "canonical_url", "locator", "retrieved", "captured", "created", "http_status", "capture", "reason", "error", "capture_level", "partial", "unfetched", "handed_over", "status", "valid_until", "title", "name",
        "project", "private", "kind",
    ];
    Read::Record(Box::new(Found {
        path: old_path(rel),
        folder: "sources",
        addressed: address.is_some(),
        old_id: Some(old_id.clone()),
        project: text_field(&meta, &["project"]).map(String::from),
        private: json_held(&meta),
        title: text_field(&meta, &["title", "name"]).unwrap_or(&id).to_string(),
        id,
        body: String::new(),
        fields,
        capture: capture.map(|(_, bytes)| bytes),
        out,
        dropped: json_dropped(&meta, &READ),
    }))
}

fn read_research(old: &Path, rel: &Path) -> Read {
    let parts = components(rel);
    let Some([topic, _]) = after(&parts, "topics").filter(|rest| rest.len() == 2 && rest[1] == "record.json" && parts.iter().any(|p| p == "research")) else {
        return Read::No;
    };
    let record = json_file(&old.join(rel));
    if !record.is_object() {
        return Read::Left(UNREADABLE.into());
    }
    let mut out = Vec::new();
    if record["claims"].as_array().is_some_and(|claims| !claims.is_empty()) {
        out.push("embedded claims are unsupported".into());
    }
    let question = record["question"].as_str().unwrap_or("Imported research");
    let answer_path = old.join(rel).with_file_name("answer.md");
    let answer_file = std::fs::read_to_string(&answer_path).unwrap_or_default();
    if answer_file.is_empty() && std::fs::metadata(&answer_path).is_ok_and(|m| m.len() > 0) {
        out.push(format!("its text `answer.md` {UNREADABLE}"));
    }
    let file_answer = body(&answer_file).trim();
    let answer = if file_answer.is_empty() { record["result"]["answer"].as_str().unwrap_or("") } else { file_answer };
    let answer = if answer.is_empty() { "No written answer was kept in the old record." } else { answer };
    let fields = vec![
        ("date", day([("created", record["created"].as_str())], &mut out)),
        ("old_status", text_field(&record, &["state", "status"]).unwrap_or_default().to_string()),
        ("old_valid_until", last_valid_day(text_field(&record, &["valid_until"]), &mut out)),
    ];
    Read::Record(Box::new(Found {
        path: old_path(rel),
        folder: "research",
        id: safe_id(record["topic_id"].as_str().unwrap_or(topic)),
        addressed: false,
        old_id: None,
        project: text_field(&record, &["project"]).map(String::from),
        private: json_held(&record),
        title: question.to_string(),
        body: format!("# {}\n\n{answer}\n", title(question)),
        fields,
        capture: None,
        out,
        dropped: json_dropped(&record, &["topic_id", "question", "project", "private", "created", "state", "status", "valid_until", "result", "claims"]),
    }))
}

/// What an old finding concluded: 0.7 wrote it under the heading as `Conclusion (<status>): `, before the writer's note and the evidence.
fn old_conclusion(body: &str) -> Option<String> {
    let from = body.lines().skip_while(|l| !l.starts_with("Conclusion (")).take_while(|l| !l.starts_with("## ") && !l.starts_with("What this is for ("));
    let text = from.collect::<Vec<_>>().join(" ");
    text.split_once("): ").map(|(_, said)| title(said)).filter(|s| !s.is_empty())
}

/// An old finding, with what 0.7 called it and no status of its own: nobody has checked it here.
fn finding(rel: &Path, text: &str) -> Option<Found> {
    let (front, body_text) = frontmatter::split(text);
    if front.text("kind") != Some("finding") && front.text("finding_status").is_none() {
        return None;
    }
    let stem = rel.file_stem().and_then(|s| s.to_str()).unwrap_or("finding");
    let day = front_day(&front, &mut Vec::new());
    // Named like one saved here, so that search puts the newer before the older.
    let id = if day == DAY_UNKNOWN { safe_id(stem) } else { safe_id(&format!("{day}-{stem}")) };
    let mut found = markdown_record(rel, text, "findings", id, stem);
    let replaced = front.text("status").filter(|s| *s == "superseded");
    let called = front.text("finding_status").into_iter().chain(replaced).collect::<Vec<_>>().join(", ");
    found.fields.iter_mut().filter(|(key, _)| *key == "old_status").for_each(|(_, value)| *value = called.clone());
    found.fields.push(("conclusion", old_conclusion(body_text).unwrap_or_default()));
    for link in ["supersedes", "superseded_by"].into_iter().filter(|key| front.text(key).is_some()) {
        found.out.push(format!("the link in `{link}` to another finding is not carried"));
        found.dropped.retain(|key| key != link);
    }
    Some(found)
}

/// Whether 0.7 called a note expired, or its last valid day is over.
fn expired(text: &str) -> bool {
    let (front, _) = frontmatter::split(text);
    let until = last_valid_day(front.text("valid_until"), &mut Vec::new());
    front.text("status") == Some("expired") || (!until.is_empty() && until < crate::decisions::today())
}

/// A text kept beside a record that is there and cannot be read.
fn unread_text(record: &Path, name: &str) -> Option<String> {
    let path = record.with_file_name(name);
    (path.exists() && std::fs::read(path).is_err()).then(|| format!("its text `{name}` {UNREADABLE}"))
}

/// Reads one old file that may be a record. What was replaced, ran out, or never held a word stays behind.
fn read_record(old: &Path, rel: &Path) -> Read {
    if rel.extension().and_then(|e| e.to_str()) != Some("md") {
        return match read_source(old, rel) {
            Read::No => read_research(old, rel),
            read => read,
        };
    }
    let parts = components(rel);
    let under = |root: &str| after(&parts, root).filter(|rest| !rest.is_empty());
    let within = |root: &str, names: &[&str]| under(root).is_some_and(|rest| rest[..rest.len() - 1].iter().any(|p| names.contains(&p.as_str())));
    if within("pages", &["versions", "history"]) {
        return Read::Left("an older version of a page".into());
    }
    if within("sources", &["versions"]) && matches!(parts.last().map(String::as_str), Some("source.md" | "excerpts.md")) {
        return Read::Left("an older text of a source".into());
    }
    if within("memory", &["expired"]) {
        return Read::Left("an expired note".into());
    }
    let finding_place = under("findings").is_some_and(|rest| rest.len() == 1);
    let page = under("pages").or(under("summaries").filter(|rest| !rest.last().is_some_and(|name| name.ends_with(".bib.md"))));
    let memory = under("memory");
    if !finding_place && page.is_none() && memory.is_none() {
        return Read::No;
    }
    let Ok(text) = std::fs::read_to_string(old.join(rel)) else {
        return Read::Left(UNREADABLE.into());
    };
    if memory.is_some() && !body(&text).lines().any(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#')) {
        return Read::Left("holds no text".into());
    }
    if memory.is_some() && expired(&text) {
        return Read::Left("an expired note".into());
    }
    if let Some(found) = finding_place.then(|| finding(rel, &text)).flatten() {
        return Read::Record(Box::new(found));
    }
    let stem = |rest: &[String]| rest.join("-").trim_end_matches(".md").to_string();
    let (folder, id, stem) = match (page, memory) {
        (Some(rest), _) => ("pages", safe_id(&stem(rest)), stem(rest)),
        (_, Some(rest)) => ("research", safe_id(&format!("memory-{}", stem(rest))), stem(rest)),
        _ => return Read::No,
    };
    Read::Record(Box::new(markdown_record(rel, &text, folder, id, &stem)))
}

/// The project in the `scope` file beside a record: 0.7 named it once for a whole session.
fn scope(old: &Path, path: &str) -> Option<String> {
    Path::new(path).ancestors().skip(1).take(2).find_map(|dir| std::fs::read_to_string(old.join(dir).join("scope")).ok()).filter(|s| !s.trim().is_empty())
}

/// A file read only together with a record.
fn auxiliary_file(old: &Path, rel: &Path) -> bool {
    let beside = |name: &str| rel.parent().is_some_and(|dir| old.join(dir).join(name).is_file());
    match rel.file_name().and_then(|name| name.to_str()) {
        // A source has one text: the excerpts are read only where there is no full text.
        Some("excerpts.md") => beside("meta.json") && rel.parent().is_some_and(|dir| std::fs::read(old.join(dir).join("source.md")).is_err()),
        Some("source.md") => beside("meta.json"),
        Some("answer.md") => beside("record.json"),
        Some("projects.json") => rel.parent().is_some_and(|dir| dir.ends_with("local")),
        Some("scope" | ".DS_Store") => true,
        _ => false,
    }
}

/// A source's machine-made side file: the raw bytes of a page whose text is kept, or a record in JSON of how it was taken. Texts are not.
fn side_file(old: &Path, rel: &Path) -> Option<PathBuf> {
    let parts = components(rel);
    let depth = after(&parts, "sources").filter(|rest| rest.len() > 1)?.len();
    let source: PathBuf = parts[..parts.len() - depth + 1].iter().collect();
    let dir = old.join(&source);
    let has_text = || ["source.md", "excerpts.md"].iter().any(|name| dir.join(name).is_file());
    let side = rel.extension().is_some_and(|e| e == "json") || (rel.file_name().is_some_and(|n| n == "raw") && has_text());
    (side && dir.join("meta.json").is_file()).then_some(source)
}

fn counted(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// Any file left behind in a folder of records, whatever its type.
fn reportable_skip(rel: &Path) -> bool {
    components(rel).iter().any(|part| matches!(part.as_str(), "claims" | "councils" | "findings" | "memory" | "pages" | "research" | "sources" | "staged" | "summaries" | "topics"))
}

/// The kind of folder a file lies in, the same in every workspace: `workspaces/*/local/sessions`.
fn kind_of_folder(rel: &Path) -> String {
    let parts = components(rel);
    let folders = &parts[..parts.len().saturating_sub(1)];
    let shown = |all: &[String]| all.join("/");
    match folders {
        [] => "loose files at the top".into(),
        [top, _, local, ..] if top == "workspaces" && local == "local" => format!("workspaces/*/{}", shown(&folders[2..folders.len().min(4)])),
        [top, _, rest @ ..] if top == "workspaces" => format!("workspaces/*{}", rest.first().map_or(String::new(), |r| format!("/{r}"))),
        _ => shown(&folders[..folders.len().min(2)]),
    }
}

/// Everything the old library holds, read and named, before anything is asked of the library here.
struct Old {
    records: Vec<Found>,
    skipped: BTreeSet<String>,
    side_files: usize,
    side_sources: BTreeSet<PathBuf>,
    /// Files nothing else lists, by the folder they are in.
    unlisted: BTreeMap<String, usize>,
}

fn read_old(old: &Path) -> Result<Old, String> {
    let mut all = Old { records: Vec::new(), skipped: BTreeSet::new(), side_files: 0, side_sources: BTreeSet::new(), unlisted: BTreeMap::new() };
    let labels = kept_labels(old, &mut all.skipped);
    let mut looked_at = BTreeSet::new();
    let mut unlisted: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut entries = walkdir::WalkDir::new(old).follow_links(false).sort_by_file_name().into_iter();
    while let Some(entry) = entries.next() {
        let entry = match entry {
            Ok(entry) => entry,
            Err(e) if e.depth() > 0 => {
                let rel = e.path().and_then(|p| p.strip_prefix(old).ok()).unwrap_or(Path::new("?"));
                all.skipped.insert(format!("{}: {UNREADABLE}", old_path(rel)));
                continue;
            }
            Err(e) => return Err(e.to_string()),
        };
        let rel = entry.path().strip_prefix(old).map_err(|e| e.to_string())?;
        let shown = old_path(rel);
        let top = components(rel).into_iter().next().unwrap_or_default();
        if entry.file_type().is_symlink() {
            all.skipped.insert(format!("{shown}: a symbolic link, not followed"));
            continue;
        }
        if entry.file_type().is_dir() {
            let name = entry.file_name().to_string_lossy();
            if entry.depth() > 0 && (name.starts_with('.') || name.eq_ignore_ascii_case("quarantine")) {
                let files = walkdir::WalkDir::new(entry.path()).into_iter().flatten().filter(|e| !e.file_type().is_dir()).count();
                // Sessions leave the same hidden folders in every scratch folder and worktree: one line for a kind.
                let kind = match kind_of_folder(rel) {
                    within if within.starts_with("workspaces/*/") => format!("{within}/**/{name}"),
                    _ => shown,
                };
                *all.unlisted.entry(kind).or_default() += files;
                entries.skip_current_dir();
            }
            continue;
        }
        if !entry.file_type().is_file() {
            continue;
        }
        crate::wait::file_read();
        match read_record(old, rel) {
            Read::Left(why) => _ = all.skipped.insert(format!("{shown}: {why}")),
            Read::Record(mut found) => {
                found.private = found.private.or_else(|| held(false, None, labels.get(&label_path(&found.path))?));
                all.records.push(*found);
            }
            Read::No => {
                if let Some(source) = side_file(old, rel) {
                    all.side_files += 1;
                    all.side_sources.insert(source);
                } else if auxiliary_file(old, rel) {
                    continue;
                } else if reportable_skip(rel) {
                    all.skipped.insert(format!("{shown}: not a kind of record the import reads"));
                } else {
                    *unlisted.entry((top, kind_of_folder(rel))).or_default() += 1;
                    continue;
                }
            }
        }
        looked_at.insert(top);
    }
    for ((top, kind), n) in unlisted {
        // A folder in which nothing is a record is one line; in another, and in the workspaces, each kind of folder.
        *all.unlisted.entry(if looked_at.contains(&top) || top == "workspaces" || kind == kind_of_folder(Path::new("x")) { kind } else { top }).or_default() += n;
    }
    Ok(all)
}

/// The names of all old records, by their old path. They rest on the old library alone, so that every import finds the same: where two
/// would share one, both take in their old path.
fn names(records: &[Found]) -> BTreeMap<String, String> {
    // Search takes files of these names for the operator's own lists.
    let wanted = |r: &Found| if !r.addressed && matches!(r.id.as_str(), "decisions" | "open") { format!("old-{}", r.id) } else { r.id.clone() };
    let mut asked: BTreeMap<(&str, String), usize> = BTreeMap::new();
    for r in records.iter().filter(|r| r.private.is_none()) {
        *asked.entry((r.folder, wanted(r))).or_default() += 1;
    }
    let mut out = BTreeMap::new();
    for r in records {
        let id = wanted(r);
        let name = if r.addressed || asked.get(&(r.folder, id.clone())).is_none_or(|n| *n < 2) {
            id
        } else {
            let hash = sha256_hex(r.path.as_bytes());
            [8, 16, 64].iter().map(|n| format!("{id}-{}", &hash[..*n])).find(|name| !asked.contains_key(&(r.folder, name.clone()))).unwrap_or(id)
        };
        out.insert(r.path.clone(), name);
    }
    out
}

/// Every imported record that stands in this library, by its old path, whatever its project is called now; and the ids of its sources.
fn standing(root: &Path) -> (BTreeMap<String, String>, BTreeSet<String>) {
    let (mut by_old_path, mut sources) = (BTreeMap::new(), BTreeSet::new());
    for entry in walkdir::WalkDir::new(root.join("projects")).sort_by_file_name().into_iter().flatten().filter(|e| e.file_type().is_file() && e.path().extension().is_some_and(|x| x == "md")) {
        let Some(rel) = entry.path().strip_prefix(root).ok().map(|p| components(p).join("/")) else { continue };
        if crate::library::kind_of(&rel) == Some("sources") {
            sources.extend(stem_of(&rel));
        }
        let Ok(text) = std::fs::read_to_string(entry.path()) else { continue };
        if let Some(old) = frontmatter::split(&text).0.text("old_path") {
            by_old_path.entry(old.to_string()).or_insert(rel);
        }
    }
    (by_old_path, sources)
}

fn stem_of(rel: &str) -> Option<String> {
    Path::new(rel).file_stem().and_then(|s| s.to_str()).map(String::from)
}

/// `text` with the new id in place of each old source id it cites, and the cited ids that lead to no source here. A citation is a marker,
/// `[s-<id>]`, or the bare id where it ends in the eight signs 0.7 gave an address: a short name may be any word.
fn with_new_ids(text: &str, new_ids: &BTreeMap<&str, Option<String>>, here: &BTreeSet<String>) -> (String, BTreeSet<String>) {
    let is_id = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    let hashed = |id: &str| id.rsplit_once('-').is_some_and(|(_, tail)| tail.len() == 8 && tail.bytes().all(|b| b.is_ascii_hexdigit()));
    let spans = crate::markers::marker_spans(text);
    if spans.is_empty() && !new_ids.keys().any(|id| text.contains(id)) {
        return (text.to_string(), BTreeSet::new());
    }
    let mut span = spans.iter().peekable();
    let (mut out, mut lost) = (String::with_capacity(text.len()), BTreeSet::new());
    let mut at = 0;
    while at < text.len() {
        let rest = &text[at..];
        let len = rest.find(|c| !is_id(c)).unwrap_or(rest.len());
        if len == 0 {
            let c = rest.chars().next().map_or(1, char::len_utf8);
            out.push_str(&rest[..c]);
            at += c;
            continue;
        }
        let word = rest[..len].trim_end_matches('.');
        while span.next_if(|(_, end)| *end <= at).is_some() {}
        let marked = span.peek().is_some_and(|(start, _)| *start <= at);
        let (prefix, id) = word.strip_prefix("s-").map_or(("", word), |id| ("s-", id));
        // Part of an address or a file's path is no citation.
        let in_path = !marked && (text[..at].ends_with('/') || rest[len..].starts_with('/'));
        let cited = !in_path && ((marked && prefix == "s-") || (hashed(id) && new_ids.contains_key(id)));
        match new_ids.get(id).filter(|_| cited) {
            Some(Some(new)) => {
                out.push_str(prefix);
                out.push_str(new);
            }
            known => {
                if cited && (known.is_some() || !here.contains(id)) {
                    lost.insert(id.to_string());
                }
                out.push_str(word);
            }
        }
        out.push_str(&rest[word.len()..len]);
        at += len;
    }
    (out, lost)
}

fn plan(old: &Path, library: &Path, reg: &crate::project::Registry, dry_run: bool, moved: BTreeMap<String, String>) -> Result<Plan, String> {
    let mut mapper = ProjectMapper::new(reg, dry_run, moved, old_projects(old));
    let Old { records, mut skipped, side_files, side_sources, unlisted } = read_old(old)?;
    let names = names(&records);
    let (here, source_ids_here) = standing(library);
    let mut writes: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut already = Vec::new();
    // Which old source an address belongs to: the one that stands here, else the first that arrives.
    let mut owners: BTreeMap<String, String> = here.iter().filter(|(_, rel)| crate::library::kind_of(rel) == Some("sources")).filter_map(|(old, rel)| Some((stem_of(rel)?, old.clone()))).collect();
    let mut places: Vec<(&Found, String, String)> = Vec::new();
    // Of two sources of one address, the one that has a text.
    let mut in_turn: Vec<&Found> = records.iter().collect();
    in_turn.sort_by_key(|r| r.addressed && r.capture.is_none());
    for r in in_turn {
        let stands = here.get(&r.path);
        let project = r.project.clone().filter(|p| !p.trim().is_empty()).or_else(|| scope(old, &r.path));
        let section = mapper.resolve(Path::new(&r.path), project.as_deref(), stands.and_then(|rel| crate::library::section_of(rel)).or(r.private.map(|_| LEFT_OUT)))?;
        let name = &names[&r.path];
        let text_too = if r.capture.is_some() { ", and its text with it" } else { "" };
        if let Some(rel) = stands {
            already.push(rel.clone());
        } else if let Some(why) = r.private {
            skipped.insert(format!("{}: {why}{text_too}", r.path));
        } else if let Some(id) = section.strip_prefix(LEFT_OUT) {
            skipped.insert(format!("{}: its old project `{id}` has no name of its own{text_too}", r.path));
        } else if let Some(first) = owners.get(name).filter(|first| r.addressed && **first != r.path) {
            skipped.insert(format!("{}: a second source of one address, which `{first}` has{text_too}", r.path));
        } else {
            let rel = format!("projects/{section}/{}/{name}.md", r.folder);
            refuse_symlink(library, &rel)?;
            if std::fs::symlink_metadata(library.join(&rel)).is_ok() {
                skipped.insert(format!("{}: its name is already taken here, by {rel}{text_too}", r.path));
                continue;
            }
            if r.addressed {
                owners.insert(name.clone(), r.path.clone());
            }
            places.push((r, section, rel));
        }
    }
    if let Some(name) = mapper.moved.keys().find(|name| !mapper.used.contains(*name) && !mapper.old_names.iter().any(|(id, n)| id == *name || n == *name)) {
        let there = if mapper.named.is_empty() { "none of its records names a project".into() } else { format!("its records name {}", mapper.named.iter().cloned().collect::<Vec<_>>().join(", ")) };
        return Err(format!("no old project `{name}` in {}: {there}", old.display()));
    }
    // Where each old source is now. An address has one id everywhere, so any record of it here will do.
    let arriving: BTreeSet<&str> = places.iter().map(|(r, ..)| r.path.as_str()).collect();
    let mut new_ids: BTreeMap<&str, Option<String>> = BTreeMap::new();
    for r in &records {
        let Some(old_id) = &r.old_id else { continue };
        let name = &names[&r.path];
        let new = if arriving.contains(r.path.as_str()) || (r.addressed && (owners.contains_key(name) || source_ids_here.contains(name))) { Some(name.clone()) } else { here.get(&r.path).and_then(|rel| stem_of(rel)) };
        let entry = new_ids.entry(old_id.as_str()).or_insert_with(|| new.clone());
        // Two old sources of one id that lead to two places: which was meant cannot be told.
        if *entry != new {
            *entry = None;
        }
    }
    let mut dropped: BTreeMap<&str, usize> = BTreeMap::new();
    for (r, section, rel) in &places {
        let mut lost = BTreeSet::new();
        let mut now = |text: &str| {
            let (text, missing) = with_new_ids(text, &new_ids, &source_ids_here);
            lost.extend(missing);
            text
        };
        let mut fields = vec![("project", section.clone())];
        fields.extend(r.fields.iter().map(|(key, value)| (*key, if *key == "conclusion" { now(value) } else { value.clone() })));
        fields.extend([("imported", "yes".to_string()), ("old_path", r.path.clone())]);
        let text = if r.folder == "sources" { markdown(&r.title, "", &fields) } else { markdown(&now(&r.title), &now(&r.body), &fields) };
        writes.insert(rel.clone(), text);
        if let Some(bytes) = &r.capture {
            writes.insert(format!(".captures/{}.txt", sha256_hex(bytes)), bytes.clone());
        }
        skipped.extend(r.out.iter().map(|why| format!("{}: {why}", r.path)));
        skipped.extend(lost.iter().map(|id| format!("{}: cites the old source `{id}`, which is not here; the old id stays in the text", r.path)));
        for key in &r.dropped {
            *dropped.entry(key).or_default() += 1;
        }
    }
    let mut notes: Vec<String> = mapper
        .nameless
        .iter()
        .map(|(id, n)| {
            let shared = mapper.old_names.contains_key(id) || mapper.old_names.values().any(|name| name == id);
            format!("old project `{id}` has no name in the old library{}: {} left out; to bring them, add `--project {id}=<project id>`", if shared { " that is its own" } else { "" }, counted(*n, "record"))
        })
        .collect();
    // A private project of 0.7 kept its records from the others: here that is a separate one.
    for (name, section) in mapper.private_into.iter().filter(|(_, section)| places.iter().any(|(_, to, _)| to == section)) {
        if mapper.created.contains_key(section) {
            notes.push(format!("old project `{name}` was private: it becomes a separate project here, and no other project's search shows it"));
        } else if !reg.projects.get(section).is_some_and(|entry| entry.separate) {
            notes.push(format!("old project `{name}` was private, and `{section}`, where its records go, is not separate: every project's search shows them"));
        }
    }
    if side_files > 0 {
        notes.push(format!("{} of {} (raw bytes, capture records) are not copied", counted(side_files, "side file"), counted(side_sources.len(), "source")));
    }
    if !dropped.is_empty() {
        notes.push(format!("fields left out of their records, since nothing here reads them: {}", dropped.iter().map(|(key, n)| format!("{} ({n})", crate::status::clean(key))).collect::<Vec<_>>().join(", ")));
    }
    notes.extend(unlisted.iter().map(|(folder, n)| format!("not looked into: {folder} ({})", counted(*n, "file"))));
    already.sort();
    Ok(Plan { writes, already, skipped, notes, mapper })
}

/// The `--project <old name or id>=<project id or unfiled>` pairs, each id one that this library holds.
fn moves(given: &[String], reg: &crate::project::Registry) -> Result<BTreeMap<String, String>, String> {
    let mut out = BTreeMap::new();
    for pair in given {
        let (name, id) = pair.rsplit_once('=').map(|(name, id)| (name.trim(), id.trim())).filter(|(name, id)| !name.is_empty() && !id.is_empty()).ok_or_else(|| format!("`--project {pair}` is not `<old name>=<project id>`"))?;
        if id != crate::project::UNFILED && !reg.projects.contains_key(id) {
            let here = reg.projects.iter().map(|(id, entry)| format!("`{id}` ({})", crate::status::clean(&entry.name))).collect::<Vec<_>>();
            return Err(format!("no project `{id}` in this library, which holds {}", if here.is_empty() { "none".into() } else { here.join(", ") }));
        }
        if out.insert(crate::project::fit_name(name), id.to_string()).is_some_and(|other| other != id) {
            return Err(format!("the old project `{name}` is sent into two projects"));
        }
    }
    Ok(out)
}

pub fn import(old: &Path, library: &Library, dry_run: bool) -> Result<Report, String> {
    import_into(old, library, dry_run, &[])
}

/// `import` with the old projects that go into one that exists here, as `<old name>=<project id>`.
pub fn import_into(old: &Path, library: &Library, dry_run: bool, projects: &[String]) -> Result<Report, String> {
    if !old.is_dir() {
        return Err(format!("the old Delphi directory {} does not exist", old.display()));
    }
    let old = old.canonicalize().map_err(|e| e.to_string())?;
    let target = future_path(&library.root)?;
    if target.starts_with(&old) || old.starts_with(&target) {
        return Err(format!("the old Delphi directory {} and the new library {} must be separate", old.display(), target.display()));
    }
    let reg = crate::project::load_registry(&library.root)?;
    let planned = plan(&old, &library.root, &reg, dry_run, moves(projects, &reg)?)?;
    if planned.writes.is_empty() && planned.already.is_empty() && planned.skipped.is_empty() {
        return Err("no old Delphi memory notes, research records, findings, sources or pages were found".into());
    }
    let mut writes = Vec::new();
    for (rel, bytes) in &planned.writes {
        // The records were looked for when they were named. A source's text may stand here from another source.
        refuse_symlink(&library.root, rel)?;
        match std::fs::read(library.root.join(rel)) {
            Ok(there) if there == *bytes => {}
            Ok(_) => return Err(format!("refusing to overwrite existing `{rel}`")),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => writes.push(rel.clone()),
            Err(e) => return Err(format!("cannot read {rel}: {e}")),
        }
    }
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for rel in &writes {
        if let Some(sec) = crate::library::section_of(rel) {
            *counts.entry(sec.to_string()).or_default() += 1;
        }
    }
    let mut projects: Vec<ProjectSummary> = counts
        .iter()
        .map(|(id, &records)| ProjectSummary { id: id.clone(), name: planned.mapper.display_name(id), records })
        .collect();
    projects.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    let to_register: Vec<(String, String, bool)> = planned
        .mapper
        .created
        .iter()
        .filter(|(id, _)| counts.contains_key(*id))
        .map(|(id, name)| (id.clone(), name.clone(), planned.mapper.private_into.iter().any(|(_, section)| section == id)))
        .collect();
    if !dry_run && !writes.is_empty() {
        crate::library_ignore::ensure(&library.root).map_err(|e| e.to_string())?;
        crate::project::register_imported(&library.root, &to_register)?;
        let step = crate::wait::start("writing the library files", None);
        let tmp = temporary(&library.root)?;
        for (done, (rel, bytes)) in planned.writes.iter().filter(|(rel, _)| writes.binary_search(rel).is_ok()).enumerate() {
            step.count(done, writes.len());
            let path = library.root.join(rel);
            std::fs::create_dir_all(path.parent().unwrap_or(&library.root)).map_err(|e| e.to_string())?;
            // Whole or not at all: a file cut off by a stop would be taken for a finished record by the next import.
            std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
            if path.exists() {
                return Err(format!("refusing to overwrite existing `{rel}`"));
            }
            std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
    }
    let already = planned.already;
    Ok(Report { dry_run, writes, unchanged: already.len(), already, skipped: planned.skipped.into_iter().collect(), notes: planned.notes, projects })
}

/// Where each file is written before it gets its name, in the library's ignored `.local/`. What a killed import left there is removed.
fn temporary(root: &Path) -> Result<PathBuf, String> {
    let dir = root.join(".local");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for old in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?.flatten() {
        let name = old.file_name().to_string_lossy().into_owned();
        if name.starts_with(".import-") && name.ends_with(".tmp") {
            let _ = std::fs::remove_file(old.path());
        }
    }
    Ok(dir.join(format!(".import-{}.tmp", std::process::id())))
}

pub fn report_json(report: &Report) -> Value {
    json!({
        "dry_run": report.dry_run,
        "writes": &report.writes,
        "unchanged": report.unchanged,
        "already_here": &report.already,
        "skipped": &report.skipped,
        "notes": &report.notes,
        "projects": report.projects.iter().map(|p| json!({"id": p.id, "name": p.name, "records": p.records})).collect::<Vec<_>>(),
    })
}

fn future_path(path: &Path) -> Result<PathBuf, String> {
    if path.exists() {
        return path.canonicalize().map_err(|e| e.to_string());
    }
    let mut missing = Vec::new();
    let path = &std::path::absolute(path).map_err(|e| e.to_string())?;
    let mut parent = path.as_path();
    while !parent.exists() {
        let name = parent.file_name().ok_or_else(|| format!("cannot resolve {}", path.display()))?;
        missing.push(name.to_os_string());
        parent = parent.parent().ok_or_else(|| format!("cannot resolve {}", path.display()))?;
    }
    let mut out = parent.canonicalize().map_err(|e| e.to_string())?;
    for name in missing.iter().rev() {
        out.push(name);
    }
    Ok(out)
}

fn refuse_symlink(root: &Path, rel: &str) -> Result<(), String> {
    let mut path = root.to_path_buf();
    for part in Path::new(rel).components() {
        let Component::Normal(part) = part else {
            return Err(format!("invalid import path `{rel}`"));
        };
        path.push(part);
        match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(format!("refusing symlink {}", path.display()));
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("cannot inspect {}: {e}", path.display())),
        }
    }
    Ok(())
}
