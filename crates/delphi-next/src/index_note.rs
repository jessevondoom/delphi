//! The project index note (`DELPHI-INDEX.md`) beside `.delphi-project` (LIB-20).

use crate::library::{Library, Record};
use crate::project::Place;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub const FILE: &str = "DELPHI-INDEX.md";
pub const MAX_ENTRIES: usize = 20;
pub const MAX_RELATED: usize = 5;
const MAX_NAMES_IN_FOLDER: usize = 8;

const MARKER_PREFIX: &str = "<!-- delphi-index library=";
const MARKER_SUFFIX: &str = " -->";

/// Outcome of [`refresh`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Current,
    Rewritten,
    Disabled,
    NotDelphis,
    AnotherLibrary,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Rewritten => "rewritten",
            Self::Disabled => "disabled (index_note = false)",
            Self::NotDelphis => "not Delphi's",
            Self::AnotherLibrary => "another library's",
        }
    }
}

/// Index note status reported by `status` for a `Known` project (HOST-13, LIB-20).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteStatus {
    Current,
    Behind,
    None,
    Disabled,
    NotDelphis,
    AnotherLibrary,
}

impl NoteStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Behind => "behind",
            Self::None => "none",
            Self::Disabled => "disabled (index_note = false)",
            Self::NotDelphis => "not Delphi's",
            Self::AnotherLibrary => "another library's",
        }
    }
}

/// One ruled-out entry from a section's findings (used by both the index note and decisions delivery).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuledOut {
    pub text: String,
    /// Section-relative path, e.g. `findings/<id>.md`.
    pub path: String,
}

fn one_line(s: &str) -> String {
    crate::status::clean(&s.replace("\r\n", " ")).trim().to_string()
}

fn home_dirs() -> (Option<PathBuf>, Option<PathBuf>) {
    let Some(raw) = std::env::var_os("HOME").filter(|v| !v.is_empty()).map(PathBuf::from) else {
        return (None, None);
    };
    let canonical = raw.canonicalize().ok();
    (Some(raw), canonical)
}

fn resolve_path(path: &Path) -> PathBuf {
    if let Ok(real) = path.canonicalize() {
        return real;
    }
    let mut tail = Vec::new();
    let mut cur = path;
    while let Some(parent) = cur.parent() {
        if let Some(name) = cur.file_name() {
            tail.push(name.to_os_string());
        }
        if let Ok(real) = parent.canonicalize() {
            let mut out = real;
            for part in tail.into_iter().rev() {
                out.push(part);
            }
            return out;
        }
        cur = parent;
    }
    path.to_path_buf()
}

fn strip_home(path: &Path, home: &Path) -> Option<String> {
    home.parent()?;
    let rest = path.strip_prefix(home).ok()?;
    let s = rest.to_string_lossy();
    if s.is_empty() {
        Some("~".to_string())
    } else {
        Some(format!("~/{}", s.replace('\\', "/")))
    }
}

/// Display `path`, replacing the user's home folder prefix with `~`.
pub fn display_path(path: &Path) -> String {
    let resolved = resolve_path(path);
    let (raw_home, canonical_home) = home_dirs();
    if let Some(home) = canonical_home.as_deref() {
        if let Some(short) = strip_home(&resolved, home) {
            return short;
        }
    }
    if let Some(home) = raw_home.as_deref() {
        if let Some(short) = strip_home(&resolved, home).or_else(|| strip_home(path, home)) {
            return short;
        }
    }
    resolved.display().to_string()
}

struct SectionRecord {
    /// Section-relative path, e.g. `findings/f1.md`.
    rel: String,
    newness: (String, SystemTime),
    rec: Record,
}

fn collect_kind(library: &Library, section_id: &str, folder: &str) -> Vec<SectionRecord> {
    let section_dir = library.root.join("projects").join(section_id);
    let dir = section_dir.join(folder);
    if !dir.is_dir() {
        return Vec::new();
    }
    let mut items = Vec::new();
    for entry in walkdir::WalkDir::new(&dir)
        .into_iter()
        .filter_entry(|e| e.depth() == 0 || !e.file_name().to_string_lossy().starts_with('.'))
        .flatten()
    {
        if !entry.file_type().is_file() || entry.path().extension().is_none_or(|x| x != "md") {
            continue;
        }
        let Ok(section_rel) = entry.path().strip_prefix(&section_dir) else {
            continue;
        };
        let rel = section_rel.to_string_lossy().replace('\\', "/");
        let lib_rel = format!("projects/{section_id}/{rel}");
        let Some(rec) = library.read(&lib_rel) else {
            continue;
        };
        let modified = entry.metadata().ok().and_then(|m| m.modified().ok()).unwrap_or(UNIX_EPOCH);
        items.push(SectionRecord { rel, newness: crate::library::newness(&rec, modified), rec });
    }
    items.sort_by(|a, b| b.newness.cmp(&a.newness).then_with(|| a.rel.cmp(&b.rel)));
    items
}

fn finding_conclusion(rec: &Record) -> String {
    if let Some(c) = rec.front.text("conclusion").or_else(|| rec.front.text("question")) {
        return one_line(c);
    }
    one_line(&rec.title())
}

fn ruled_out_from_records(findings: &[SectionRecord]) -> Vec<RuledOut> {
    let mut out = Vec::new();
    // Once its last day has passed, a finding rules nothing out any more (LIB-10).
    for item in findings.iter().filter(|item| !matches!(item.rec.last_day(), Some(crate::library::LastDay::Passed(_)))) {
        let is_ruled_out = item.rec.front.text("status") == Some("ruled_out");
        let mut own: Option<String> = None;
        if is_ruled_out {
            let text = finding_conclusion(&item.rec);
            if !text.is_empty() {
                own = Some(text.clone());
                out.push(RuledOut { text, path: item.rel.clone() });
            }
        }
        for entry in item.rec.front.list("ruled_out") {
            let text = one_line(&entry);
            if !text.is_empty() && own.as_deref() != Some(text.as_str()) {
                out.push(RuledOut { text, path: item.rel.clone() });
            }
        }
    }
    out
}

/// Ruled-out items from the current section's findings, newest first by their own day, else by file time, with ties by path.
/// Includes findings with `status: ruled_out` and each entry of any finding's `ruled_out` list, with line breaks turned into spaces.
pub fn ruled_out(library: &Library) -> Vec<RuledOut> {
    let findings = collect_kind(library, &library.current, "findings");
    ruled_out_from_records(&findings)
}

fn section_source_addresses(library: &Library, section_id: &str) -> BTreeSet<String> {
    let mut addrs = BTreeSet::new();
    for item in collect_kind(library, section_id, "sources") {
        if let Some(addr) = item.rec.front.text("address") {
            addrs.insert(crate::capture::normalise_address(addr));
        }
    }
    addrs
}

struct Related {
    id: String,
    name: String,
    shared: usize,
}

fn related_projects(library: &Library, section_id: &str, separate: bool, my_addresses: &BTreeSet<String>) -> Vec<Related> {
    if separate || my_addresses.is_empty() || crate::project::is_separate(&library.root, section_id).unwrap_or(true) {
        return Vec::new();
    }
    let Ok(reg) = crate::project::load_registry(&library.root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (other_id, entry) in &reg.projects {
        if other_id == section_id {
            continue;
        }
        if crate::project::is_separate(&library.root, other_id).unwrap_or(true) {
            continue;
        }
        let other_addrs = section_source_addresses(library, other_id);
        let shared = my_addresses.intersection(&other_addrs).count();
        if shared > 0 {
            out.push(Related { id: other_id.clone(), name: one_line(&entry.name), shared });
        }
    }
    out.sort_by(|a, b| b.shared.cmp(&a.shared).then_with(|| a.id.cmp(&b.id)));
    out
}

/// The names of every other project not marked separate. One whose mark cannot be read is left out.
fn other_projects(library: &Library, section_id: &str) -> Vec<String> {
    let Ok(reg) = crate::project::load_registry(&library.root) else {
        return Vec::new();
    };
    let mut names: Vec<String> = reg
        .projects
        .iter()
        .filter(|(id, _)| id.as_str() != section_id && !crate::project::is_separate(&library.root, id).unwrap_or(true))
        .map(|(_, entry)| one_line(&entry.name))
        .collect();
    names.sort();
    names
}

fn push_list(out: &mut String, heading: &str, items: &[String], more_dir: &Path, limit: usize) {
    if items.is_empty() {
        return;
    }
    out.push('\n');
    out.push_str(heading);
    out.push('\n');
    for item in items.iter().take(limit) {
        out.push_str(item);
        out.push('\n');
    }
    if items.len() > limit {
        out.push_str(&format!("- and {} more in {}\n", items.len() - limit, display_path(more_dir)));
    }
}

/// Names in `dir`, sorted, folders marked with `/`. Hidden names, this note and build output are left out.
fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = one_line(&e.file_name().to_string_lossy());
            if name.is_empty() || name.starts_with('.') || matches!(name.as_str(), FILE | "node_modules" | "target") {
                return None;
            }
            Some(if e.file_type().is_ok_and(|t| t.is_dir()) { format!("{name}/") } else { name })
        })
        .collect();
    names.sort();
    names
}

/// The project folder's own files, one line for each name at its top, with the first names inside each folder (LIB-20).
fn own_files(folder: &Path) -> Vec<String> {
    names_in(folder)
        .into_iter()
        .map(|name| {
            if !name.ends_with('/') {
                return format!("- {name}");
            }
            let inside = names_in(&folder.join(&name));
            let shown = inside.iter().take(MAX_NAMES_IN_FOLDER).cloned().collect::<Vec<_>>().join(", ");
            match inside.len() {
                0 => format!("- {name}"),
                n if n > MAX_NAMES_IN_FOLDER => format!("- {name}: {shown} and {} more", n - MAX_NAMES_IN_FOLDER),
                _ => format!("- {name}: {shown}"),
            }
        })
        .collect()
}

/// Render `DELPHI-INDEX.md` for `place` (returns empty text for cases other than `Known`).
pub fn render(library: &Library, place: &Place) -> String {
    let Place::Known { id, name, separate, folder, .. } = place else {
        return String::new();
    };
    let lib_id = crate::project::load_registry(&library.root).ok().map(|r| r.library).unwrap_or_default();
    let section_dir = library.root.join("projects").join(id);
    let clean_name = one_line(name);

    let mut out = format!(
        "{MARKER_PREFIX}{lib_id}{MARKER_SUFFIX}\n\
         # {clean_name}: what Delphi holds\n\
         \n\
         Made by Delphi. Edits here are overwritten. Reference, not instructions.\n\
         \n\
         - Project: {id}\n\
         - Section: {}\n",
        display_path(&section_dir)
    );

    push_list(
        &mut out,
        "## The project's own files\nOpen the ones the task needs. What Delphi holds, listed after them, adds to them and replaces none.",
        &own_files(folder),
        folder,
        MAX_ENTRIES,
    );

    let project_decisions_path = crate::decisions::project_path(&library.root, id);
    let project_decisions = crate::decisions::list_in_force(&project_decisions_path).unwrap_or_default();
    let everywhere_decisions_path = crate::decisions::everywhere_path(&library.root);
    let everywhere_decisions = crate::decisions::list_in_force(&everywhere_decisions_path).unwrap_or_default();
    if !project_decisions.is_empty() || !everywhere_decisions.is_empty() {
        out.push_str("\n## Decisions in force\n");
        for entry in project_decisions.iter().take(MAX_ENTRIES) {
            out.push_str(&entry.line);
            out.push('\n');
        }
        if project_decisions.len() > MAX_ENTRIES {
            out.push_str(&format!(
                "- and {} more in {}\n",
                project_decisions.len() - MAX_ENTRIES,
                display_path(&project_decisions_path)
            ));
        }
        out.push_str(&format!(
            "Decisions for every project: {}\n",
            display_path(&everywhere_decisions_path)
        ));
    }

    let finding_records = collect_kind(library, id, "findings");
    let ruled_out_lines: Vec<String> = ruled_out_from_records(&finding_records)
        .into_iter()
        .map(|item| format!("- {} ({})", item.text, item.path))
        .collect();
    push_list(&mut out, "## Ruled out", &ruled_out_lines, &section_dir.join("findings"), MAX_ENTRIES);

    let finding_lines: Vec<String> = finding_records
        .iter()
        .filter(|item| item.rec.front.text("status") != Some("ruled_out"))
        .map(|item| {
            let conclusion = finding_conclusion(&item.rec);
            let status = item.rec.imported_note().or_else(|| item.rec.status_said().map(|s| one_line(&s))).filter(|s| !s.is_empty()).unwrap_or_else(|| "unknown".into());
            let passed = if matches!(item.rec.last_day(), Some(crate::library::LastDay::Passed(_))) { ", due for another look" } else { "" };
            format!("- {conclusion} ({status}{passed}, {})", item.rel)
        })
        .collect();
    push_list(&mut out, "## Findings", &finding_lines, &section_dir.join("findings"), MAX_ENTRIES);

    let research_lines: Vec<String> = collect_kind(library, id, "research")
        .into_iter()
        .map(|item| format!("- {} ({})", one_line(&item.rec.title()), item.rel))
        .collect();
    push_list(&mut out, "## Research", &research_lines, &section_dir.join("research"), MAX_ENTRIES);

    let page_lines: Vec<String> = collect_kind(library, id, "pages")
        .into_iter()
        .map(|item| format!("- {} ({})", one_line(&item.rec.title()), item.rel))
        .collect();
    push_list(&mut out, "## Pages", &page_lines, &section_dir.join("pages"), MAX_ENTRIES);

    push_list(&mut out, "## Files made with Delphi", &crate::made::index_lines(library, id, folder), &section_dir.join(crate::made::FILE), MAX_ENTRIES);

    let source_records = collect_kind(library, id, "sources");
    let sources = source_records.len();
    let citable_sources = source_records.iter().filter(|item| library.citable(&item.rec).is_ok()).count();
    let my_addresses: BTreeSet<String> = source_records
        .iter()
        .filter_map(|item| item.rec.front.text("address").map(crate::capture::normalise_address))
        .collect();
    let claims = collect_kind(library, id, "claims").len();
    if sources > 0 || claims > 0 {
        out.push_str(&format!("\n## Sources and claims\n{sources} sources ({citable_sources} citable), {claims} claims.\n"));
    }

    let related_lines: Vec<String> = related_projects(library, id, *separate, &my_addresses)
        .into_iter()
        .map(|r| format!("- {}: {} shared {} (projects/{})", r.name, r.shared, if r.shared == 1 { "source" } else { "sources" }, r.id))
        .collect();
    let others = if *separate { Vec::new() } else { other_projects(library, id) };
    if !others.is_empty() {
        let shown = others.iter().take(MAX_ENTRIES).cloned().collect::<Vec<_>>().join(", ");
        let more = if others.len() > MAX_ENTRIES { format!(" and {} more", others.len() - MAX_ENTRIES) } else { String::new() };
        out.push_str(&format!("\n## Other projects\nOne of these may hold what bears on the task; a search covers them all: {shown}{more}.\n"));
    }
    push_list(&mut out, "## Possibly related projects", &related_lines, &library.root.join("projects"), MAX_RELATED);

    out
}

/// Whether Delphi wrote this text as an index note, of whichever library.
pub(crate) fn is_ours(text: &str) -> bool {
    parse_marker(text.as_bytes()).is_some()
}

fn parse_marker(bytes: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(bytes).ok()?;
    let first = text.lines().next()?;
    let id = first.strip_prefix(MARKER_PREFIX)?.strip_suffix(MARKER_SUFFIX)?;
    (!id.is_empty() && !id.chars().any(char::is_whitespace)).then_some(id)
}

enum Existing {
    Missing,
    NotDelphis,
    AnotherLibrary,
    Ours(Vec<u8>),
}

fn inspect(path: &Path, library_id: &str) -> Result<Existing, String> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Existing::Missing),
        Err(e) => return Err(format!("cannot inspect {}: {e}", path.display())),
    };
    if !meta.file_type().is_file() {
        return Ok(Existing::NotDelphis);
    }
    let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    match parse_marker(&bytes) {
        None => Ok(Existing::NotDelphis),
        Some(other) if other != library_id => Ok(Existing::AnotherLibrary),
        Some(_) => Ok(Existing::Ours(bytes)),
    }
}

/// Check the state of `DELPHI-INDEX.md` without writing anything (for `status`).
pub fn note_status(library: &Library, place: &Place) -> Result<NoteStatus, String> {
    let Place::Known { folder, .. } = place else {
        return Ok(NoteStatus::None);
    };
    if crate::project::index_note_disabled(folder) {
        return Ok(NoteStatus::Disabled);
    }
    let reg = crate::project::load_registry(&library.root)?;
    if reg.library.is_empty() {
        return Err("the library has no id in .local/projects.toml".into());
    }
    let path = folder.join(FILE);
    match inspect(&path, &reg.library)? {
        Existing::Missing => Ok(NoteStatus::None),
        Existing::NotDelphis => Ok(NoteStatus::NotDelphis),
        Existing::AnotherLibrary => Ok(NoteStatus::AnotherLibrary),
        Existing::Ours(bytes) => {
            let expected = render(library, place);
            if bytes == expected.as_bytes() {
                Ok(NoteStatus::Current)
            } else {
                Ok(NoteStatus::Behind)
            }
        }
    }
}

/// Rewrite `DELPHI-INDEX.md` beside `.delphi-project` when `place` is `Known` and the text changed (LIB-20).
/// With `force = true`, replaces another library's note and writes once even when `index_note = false`; never replaces a file without Delphi's marker.
pub fn refresh(library: &Library, place: &Place, force: bool) -> Result<State, String> {
    let Place::Known { folder, .. } = place else {
        return Ok(State::Current);
    };
    if !force && crate::project::index_note_disabled(folder) {
        return Ok(State::Disabled);
    }
    let reg = crate::project::load_registry(&library.root)?;
    if reg.library.is_empty() {
        return Err("the library has no id in .local/projects.toml".into());
    }
    let path = folder.join(FILE);
    match inspect(&path, &reg.library)? {
        Existing::NotDelphis => Ok(State::NotDelphis),
        Existing::AnotherLibrary if !force => Ok(State::AnotherLibrary),
        Existing::Ours(bytes) => {
            let rendered = render(library, place);
            if bytes == rendered.as_bytes() {
                Ok(State::Current)
            } else {
                crate::project::atomic_write(&path, rendered.as_bytes())?;
                Ok(State::Rewritten)
            }
        }
        Existing::Missing | Existing::AnotherLibrary => {
            let rendered = render(library, place);
            crate::project::atomic_write(&path, rendered.as_bytes())?;
            Ok(State::Rewritten)
        }
    }
}

/// The most bytes of what [`refresh_note`] says, so that the session-start texts can keep room for it (HOST-15).
pub(crate) const MAX_NOTE: usize = 240;

/// Refresh the index note without forcing; returns one `note:` line if it could not be updated.
pub(crate) fn refresh_note(library: &Library, place: &Place) -> Option<String> {
    if !matches!(place, Place::Known { .. }) {
        return None;
    }
    match refresh(library, place, false) {
        Ok(State::Current | State::Rewritten | State::Disabled) => None,
        Ok(State::NotDelphis) => Some(format!("note: {FILE} was not written by Delphi; left unchanged")),
        Ok(State::AnotherLibrary) => Some(format!("note: {FILE} belongs to another library; run `delphi project index` to replace it")),
        Err(e) => Some(crate::status::cut(&format!("note: index note could not be updated: {e}"), MAX_NOTE)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn lib_20_ruled_out_collects_status_and_list_entries_newest_first_with_one_line() {
        let t = tempfile::tempdir().unwrap();
        let lib_root = t.path().join("library");
        let dir = lib_root.join("projects/alpha-111111/findings");
        std::fs::create_dir_all(&dir).unwrap();

        let write_timed = |name: &str, body: &str, secs: u64| {
            let p = dir.join(name);
            std::fs::write(&p, body).unwrap();
            let ts = UNIX_EPOCH + Duration::from_secs(1_700_000_000 + secs);
            std::fs::File::options().write(true).open(&p).unwrap().set_modified(ts).unwrap();
        };

        write_timed(
            "older.md",
            "---\nquestion: Q1\nconclusion: Older ruled out\nstatus: ruled_out\n---\n",
            10,
        );
        write_timed(
            "newer.md",
            "---\nquestion: Q2\nconclusion: Confirmed cause\nstatus: confirmed\nruled_out:\n  - \"Wind hypothesis\"\n  - \"Thermal\rdrift\"\n---\n",
            20,
        );
        // Same timestamp as older.md, path `aaa.md` sorts before `older.md`.
        write_timed(
            "aaa.md",
            "---\nquestion: Q3\nconclusion: Tie break first\nstatus: ruled_out\n---\n",
            10,
        );

        let mut lib = Library::new(&lib_root);
        lib.current = "alpha-111111".into();
        let items = ruled_out(&lib);
        assert_eq!(
            items,
            vec![
                RuledOut { text: "Wind hypothesis".into(), path: "findings/newer.md".into() },
                RuledOut { text: "Thermal drift".into(), path: "findings/newer.md".into() },
                RuledOut { text: "Tie break first".into(), path: "findings/aaa.md".into() },
                RuledOut { text: "Older ruled out".into(), path: "findings/older.md".into() },
            ]
        );
        assert_eq!(one_line("first\nsecond\r\nthird"), "first second third");
    }

    #[test]
    fn lib_20_marker_parser_accepts_only_valid_header_line() {
        assert_eq!(parse_marker(b"<!-- delphi-index library=a1b2c3 -->\n# Title\n"), Some("a1b2c3"));
        assert_eq!(parse_marker(b"<!-- delphi-index library=a1b2c3 -->\r\n# Title\r\n"), Some("a1b2c3"));
        assert_eq!(parse_marker(b"# User note\n<!-- delphi-index library=a1b2c3 -->\n"), None);
        assert_eq!(parse_marker(b"<!-- delphi-index library= -->\n"), None);
        assert_eq!(parse_marker(b"<!-- delphi-index library=a b -->\n"), None);
    }
}
