//! Computed check marks, source citability and superseding-claim notices for `library search` (LIB-5, LIB-8, LIB-17, CHK-2, CAP-6).
//!
//! Every mark is computed at each search from the claim and its sources' captured text, never read from a file. Failed, unchecked and
//! superseded items are still shown in path order, never hidden or ranked away.

use crate::check::{self, Claim, Level, Mark};
use crate::frontmatter;
use crate::library::{self, Captured, Hit, Library, Record};
use crate::markers;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// One-line key printed with search hits so the reader knows what a computed mark does and does not claim (LIB-17, CHK-2).
pub const KEY_LINE: &str = "key: quote found = the source contains the quote and numbers, not that the claim is true or that the quote supports it; not checked = no quote or no captured text here; failed = a check failed.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HitStatus {
    Claim {
        level: Level,
        rule: &'static str,
        reason: String,
        superseded_by: Vec<String>,
        ignored_marks: Vec<String>,
    },
    Source {
        citable: bool,
        reason: String,
        /// How far it was read (LIB-25).
        read: crate::reading::State,
        ignored_marks: Vec<String>,
    },
    Other {
        kind: &'static str,
        ignored_marks: Vec<String>,
    },
}

#[derive(Debug, Clone)]
pub struct RenderedSearch {
    pub text: String,
    pub data: Value,
}

fn claim_statement(rec: &Record) -> String {
    rec.front.text("statement").map(String::from).unwrap_or_else(|| markers::norm(&rec.body))
}

/// Compute one claim file's mark without trusting any mark typed in the file (CHK-2).
pub fn compute_claim_mark(lib: &Library, rec: &Record) -> Mark {
    let statement = claim_statement(rec);
    let sources = rec.front.list("sources");
    if sources.is_empty() {
        return Mark {
            level: Level::Failed,
            rule: "CHK-3",
            reason: "the claim names no source".into(),
            material: String::new(),
            numbers: Vec::new(),
            quoted: true,
        };
    }
    let quotes: Vec<String> = rec.front.text("quote").map(|q| vec![q.to_string()]).unwrap_or_default();
    check::mark(lib, library::section_of(&rec.rel), &Claim { statement: &statement, signs: Default::default(), quotes, sources, claims: Vec::new(), files: Vec::new(), elsewhere: &[] })
}

/// A claim's mark, computed now. A stored mark is never read back: any program can write the cache, and the rules may have changed since.
pub fn claim_mark(lib: &Library, rec: &Record) -> (Level, &'static str, String) {
    let m = compute_claim_mark(lib, rec);
    (m.level, m.rule, m.reason)
}

/// The word search shows. `checked` reads as "true" to a model, so search says what was found instead.
pub fn shown(level: Level) -> &'static str {
    match level {
        Level::Checked => "quote found",
        Level::Noted | Level::Note | Level::Ignored => "not checked",
        Level::Failed => "failed",
    }
}

/// Whether a source's captured text can be cited on this machine (CAP-6), and why or why not.
pub fn source_citability(lib: &Library, rec: &Record) -> (bool, String) {
    match lib.citable(rec) {
        Ok(_) if rec.front.text("handed_over") == Some("yes") => (
            true,
            "the source has citable captured text, handed over with its address and not fetched by `capture`".to_string(),
        ),
        Ok(_) => (true, "the source has citable captured text".to_string()),
        Err(Captured::Missing) => (false, "no captured text on this machine".to_string()),
        Err(Captured::NoHash) => (false, "the record names no captured text".to_string()),
        Err(Captured::Altered) => (false, "the captured text does not match its hash".to_string()),
        Err(Captured::Failed(why)) => (false, why),
        Err(Captured::Text(_)) => (false, "not citable".to_string()),
    }
}

fn ignored_marks(rec: &Record) -> Vec<String> {
    let mut out = check::typed_in(&rec.front);
    for text in rec.front.text("statement").into_iter().chain(std::iter::once(rec.body.as_str())) {
        for (_, _, cites) in markers::scan(text) {
            for c in cites {
                if let Some(shown) = &c.shown {
                    let label = format!("{} {}", c.label(), shown);
                    if !out.contains(&label) {
                        out.push(label);
                    }
                }
            }
        }
    }
    out
}

fn normalize_claim_id(raw: &str) -> Option<String> {
    let s = raw.trim();
    let s = s.split_once("/claims/").map_or(s, |(_, tail)| tail);
    let s = s.strip_prefix("claims/").unwrap_or(s);
    let s = s.strip_prefix("c-").unwrap_or(s);
    let s = s.strip_suffix(".md").unwrap_or(s);
    (!s.is_empty()).then(|| s.to_string())
}

fn claim_id_from_path(path: &str) -> Option<String> {
    let p = Path::new(path);
    if p.extension().and_then(|e| e.to_str()) != Some("md") {
        return None;
    }
    if p.parent().and_then(|d| d.file_name()).and_then(|n| n.to_str()) != Some("claims") {
        return None;
    }
    p.file_stem().and_then(|s| s.to_str()).filter(|s| !s.is_empty()).map(String::from)
}

/// Map each superseded claim id to the sorted library paths of claims that name it in `supersedes` (LIB-8).
pub fn superseded_map(lib: &Library) -> BTreeMap<String, Vec<String>> {
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for rel in lib.files() {
        if library::kind_of(&rel) != Some("claims") {
            continue;
        }
        let Some(newer_id) = claim_id_from_path(&rel) else {
            continue;
        };
        let Some(rec) = lib.read(&rel) else {
            continue;
        };
        for raw in rec.front.list("supersedes") {
            let Some(old_id) = normalize_claim_id(&raw) else {
                continue;
            };
            if old_id == newer_id {
                continue;
            }
            let entry = map.entry(old_id).or_default();
            if !entry.contains(&rel) {
                entry.push(rel.clone());
            }
        }
    }
    for v in map.values_mut() {
        v.sort();
    }
    map
}

/// Other copies of one source named under its newest (LIB-5).
const COPIES_NAMED: usize = 3;

fn folder_of(path: &str) -> Option<&str> {
    if let Some(kind) = library::kind_of(path) {
        return Some(kind);
    }
    let p = Path::new(path);
    if p.extension().and_then(|e| e.to_str()) != Some("md") {
        return None;
    }
    p.parent().and_then(|d| d.file_name()).and_then(|n| n.to_str())
}

fn read_hit_record(lib: &Library, hit: &Hit) -> Option<Record> {
    if hit.layer == "local" {
        return lib.read(&hit.path);
    }
    let full = if Path::new(&hit.path).is_absolute() {
        PathBuf::from(&hit.path)
    } else {
        lib.root.join(&hit.path)
    };
    let text = std::fs::read_to_string(full).ok()?;
    let (front, body) = frontmatter::split(&text);
    Some(Record { rel: hit.path.clone(), front, body: body.to_string() })
}

pub fn status_for_hit(lib: &Library, hit: &Hit, superseded: &BTreeMap<String, Vec<String>>) -> HitStatus {
    let folder = folder_of(&hit.path);
    let rec = read_hit_record(lib, hit);
    match (folder, rec) {
        (Some("claims"), Some(rec)) => {
            let (level, rule, reason) = claim_mark(lib, &rec);
            let superseded_by = claim_id_from_path(&hit.path).and_then(|id| superseded.get(&id)).cloned().unwrap_or_default();
            let ignored_marks = ignored_marks(&rec);
            HitStatus::Claim { level, rule, reason, superseded_by, ignored_marks }
        }
        (Some("sources"), Some(rec)) => {
            let (citable, reason) = source_citability(lib, &rec);
            let ignored_marks = ignored_marks(&rec);
            HitStatus::Source { citable, reason, read: crate::reading::state(lib, &rec), ignored_marks }
        }
        (other, rec) => {
            let kind = match other {
                Some("pages") => "page",
                Some("research") => "research",
                Some("findings") => "finding",
                _ => "record",
            };
            let ignored_marks = rec.as_ref().map(ignored_marks).unwrap_or_default();
            HitStatus::Other { kind, ignored_marks }
        }
    }
}

/// Format search hits with computed marks, source citability, superseding claims, ignored typed marks and the one-line key (LIB-17).
pub fn render(lib: &Library, hits: &[Hit], query: &str, excerpt: fn(&str, &str) -> String) -> RenderedSearch {
    let superseded = if hits.iter().any(|h| folder_of(&h.path) == Some("claims")) {
        superseded_map(lib)
    } else {
        BTreeMap::new()
    };

    let mut text = String::new();
    if !hits.is_empty() {
        text.push_str(KEY_LINE);
        text.push('\n');
    }
    let mut json_hits = Vec::with_capacity(hits.len());

    for h in hits {
        let status = status_for_hit(lib, h, &superseded);
        if let Some(source) = &h.source {
            let what = if h.sender.is_some() { "package".into() } else { format!("layer: {}, source", h.layer) };
            text.push_str(&format!("[{what}: {source}] "));
        }
        if let Some(id) = h.project.as_deref() {
            if id != lib.current {
                text.push_str(&format!("[project: {}] ", lib.project_name(id)));
            }
        }
        let whose = match &h.sender {
            Some(name) => format!("; sent by \"{}\", not checked here", crate::status::clean(name).replace('"', "'")),
            None if h.layer == "org" => "; an organisation's, not checked here".into(),
            None => String::new(),
        };
        text.push_str(&format!("{}  {}  (origin: {}{whose})\n", h.path, h.title, h.origin));
        // What nobody has checked since it was brought from 0.7 (LIB-9).
        let record = read_hit_record(lib, h);
        let imported = record.as_ref().and_then(Record::imported_note);
        let last_day = record.as_ref().filter(|_| matches!(folder_of(&h.path), Some("claims" | "findings"))).and_then(Record::last_day);
        if let Some(note) = &imported {
            text.push_str(&format!("  mark: {note}\n"));
        }
        match &status {
            HitStatus::Claim { level, rule, reason, superseded_by, ignored_marks } => {
                if *level == Level::Failed {
                    text.push_str(&format!("  mark: {} ({}: {})\n", shown(*level), rule, reason));
                } else {
                    text.push_str(&format!("  mark: {} ({})\n", shown(*level), reason));
                }
                if !superseded_by.is_empty() {
                    text.push_str(&format!("  superseded by: {}\n", superseded_by.join(", ")));
                }
                if !ignored_marks.is_empty() {
                    text.push_str(&format!("  ignored typed mark: {}\n", ignored_marks.join(", ")));
                }
            }
            HitStatus::Source { citable, reason, read, ignored_marks } => {
                let word = if *citable { "yes" } else { "no" };
                text.push_str(&format!("  citable: {} ({})\n  how far read: {}\n", word, reason, read.words()));
                if !ignored_marks.is_empty() {
                    text.push_str(&format!("  ignored typed mark: {}\n", ignored_marks.join(", ")));
                }
            }
            HitStatus::Other { ignored_marks, .. } => {
                if !ignored_marks.is_empty() {
                    text.push_str(&format!("  ignored typed mark: {}\n", ignored_marks.join(", ")));
                }
            }
        }
        // LIB-27: worked out anew, for our own claims and findings only.
        let lead = (h.layer == "local" && matches!(folder_of(&h.path), Some("claims" | "findings"))).then(|| crate::ground::note_on(lib, &lib.read(&h.path)?, true)).flatten();
        let in_part = h.layer == "local" && folder_of(&h.path) == Some("findings") && lib.read(&h.path).is_some_and(|r| !r.front.list("read_in_part").is_empty());
        if in_part {
            text.push_str("  read in part\n");
        }
        if let Some(note) = &lead {
            text.push_str(&format!("  {note}\n"));
        }
        if let Some(day) = &last_day {
            text.push_str(&format!("  {day}\n"));
        }
        if !h.copies.is_empty() {
            let more = h.copies.len().saturating_sub(COPIES_NAMED);
            let more = if more > 0 { format!(", {more} more") } else { String::new() };
            text.push_str(&format!("  other saved copies: {}{more}\n", h.copies[..h.copies.len().min(COPIES_NAMED)].join(", ")));
        }
        // Half a decision can say the opposite of the whole, so it is cut only when very long. A sent page's summary opens
        // with how sure its author was and until when it holds, which must not be cut off (LIB-10).
        let (decisions, sent) = (crate::library::is_decisions(&h.path), h.path.starts_with("bundles/"));
        let mut lines = h.lines.clone();
        // So it is shown whatever words found the page, and beside the most lines a hit has. The page's own text may hold such a line too.
        let summary = (sent && !decisions).then(|| std::fs::read_to_string(lib.root.join(&h.path)).unwrap_or_default()).and_then(|text| {
            let front = frontmatter::split(&text).0.body_line - 1;
            text.lines().take(front).enumerate().find(|(_, l)| l.starts_with("summary: ")).map(|(i, l)| (i + 1, l.trim().to_string()))
        });
        let at = summary.as_ref().map(|(n, _)| *n);
        if !lines.iter().any(|(n, _)| Some(*n) == at) {
            lines.extend(summary);
            lines.sort_by_key(|(n, _)| *n);
        }
        for (n, l) in &lines {
            let shown = if decisions || Some(*n) == at { crate::status::cut(&crate::status::clean(l), 600) } else { excerpt(l, query) };
            text.push_str(&format!("  {n}: {shown}\n"));
        }

        let lines_json: Vec<Value> = lines.iter().map(|(n, l)| json!({"line": n, "text": l})).collect();
        let mut obj = json!({
            "path": h.path,
            "title": h.title,
            "project": h.project,
            "layer": h.layer,
            "source": h.source,
            "origin": h.origin,
            "sender": h.sender,
            "lines": lines_json,
            "copies": h.copies,
        });
        if let Some(map) = obj.as_object_mut() {
            if let Some(note) = imported {
                map.insert("mark".into(), json!(note));
            }
            if let Some(note) = lead {
                map.insert("lead".into(), json!(note));
            }
            if in_part {
                map.insert("read_in_part".into(), json!(true));
            }
            if let Some(day) = last_day {
                map.insert("last_day".into(), json!(day.to_string()));
            }
            match status {
                HitStatus::Claim { level, rule, reason, superseded_by, ignored_marks } => {
                    map.insert("kind".into(), json!("claim"));
                    map.insert("mark".into(), json!(shown(level)));
                    map.insert("mark_rule".into(), json!(rule));
                    map.insert("mark_reason".into(), json!(reason));
                    map.insert("superseded_by".into(), json!(superseded_by));
                    map.insert("ignored_marks".into(), json!(ignored_marks));
                }
                HitStatus::Source { citable, reason, read, ignored_marks } => {
                    map.insert("kind".into(), json!("source"));
                    map.insert("citable".into(), json!(citable));
                    map.insert("citable_reason".into(), json!(reason));
                    map.insert("reading".into(), read.json());
                    map.insert("ignored_marks".into(), json!(ignored_marks));
                }
                HitStatus::Other { kind, ignored_marks } => {
                    map.insert("kind".into(), json!(kind));
                    map.insert("ignored_marks".into(), json!(ignored_marks));
                }
            }
        }
        json_hits.push(obj);
    }

    let data = json!({
        "query": query,
        "key": KEY_LINE,
        "hits": json_hits,
    });
    RenderedSearch { text, data }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::sha256_hex;

    const ARTICLE: &str = "# The estuary tide\n\nThe tide in the estuary turns later than on the open coast. Engineers who measured it at the harbour wall found a lag of about 62 minutes in 2004.\n\nThe lag grows in spring, when the river runs high and the channel holds more water.\n";

    fn scratch_lib() -> (tempfile::TempDir, Library) {
        let t = tempfile::tempdir().unwrap();
        let root = t.path().join("library");
        for d in ["projects/unfiled/sources", "projects/unfiled/claims", ".captures"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        let h = sha256_hex(ARTICLE.as_bytes());
        std::fs::write(root.join(format!(".captures/{h}.txt")), ARTICLE).unwrap();
        std::fs::write(
            root.join("projects/unfiled/sources/tide-1.md"),
            format!("---\naddress: https://example.org/tide\ntitle: The estuary tide\nsha256: {h}\nhttp_status: 200\n---\n"),
        )
        .unwrap();
        std::fs::write(
            root.join("projects/unfiled/claims/lag.md"),
            "---\nstatement: The estuary tide lags by about 62 minutes.\nsources: [tide-1]\nquote: \"found a lag of about 62 minutes\"\n---\n",
        )
        .unwrap();
        (t, Library::new(root))
    }

    #[test]
    fn lib_17_chk_2_a_mark_is_computed_each_time_and_nothing_is_stored() {
        let (_t, lib) = scratch_lib();
        let rec = lib.read("projects/unfiled/claims/lag.md").unwrap();
        assert_eq!(claim_mark(&lib, &rec).0, Level::Checked);
        assert!(!lib.root.join(".cache").exists(), "search stores no mark");
        let h = sha256_hex(ARTICLE.as_bytes());
        std::fs::write(lib.root.join(format!(".captures/{h}.txt")), "tampered bytes").unwrap();
        let (level, rule, reason) = claim_mark(&lib, &rec);
        assert_eq!((level, rule), (Level::Failed, "CHK-3"));
        assert!(reason.contains("does not match its hash"), "{reason}");
    }

    #[test]
    fn lib_17_cap_6_source_citability_reports_each_reason() {
        let (_t, lib) = scratch_lib();
        let paywall = "Subscribe to continue reading. Already a subscriber? Sign in to read.";
        let ph = sha256_hex(paywall.as_bytes());
        std::fs::write(lib.root.join(format!(".captures/{ph}.txt")), paywall).unwrap();
        std::fs::write(
            lib.root.join("projects/unfiled/sources/paywall.md"),
            format!("---\ntitle: Locked\nsha256: {ph}\nhttp_status: 200\ncitable: yes\n---\n"),
        )
        .unwrap();
        std::fs::write(lib.root.join("projects/unfiled/sources/no-hash.md"), "---\ntitle: Uncaptured\n---\n").unwrap();
        std::fs::write(
            lib.root.join("projects/unfiled/sources/missing.md"),
            format!("---\ntitle: Elsewhere\nsha256: {}\n---\n", "b".repeat(64)),
        )
        .unwrap();
        std::fs::write(
            lib.root.join("projects/unfiled/sources/handed.md"),
            format!("---\ntitle: Handed\nsha256: {}\nhanded_over: yes\n---\n", sha256_hex(ARTICLE.as_bytes())),
        )
        .unwrap();

        let (ok, why) = source_citability(&lib, &lib.source_for(None, "tide-1").unwrap());
        assert!(ok && why.contains("citable captured text"), "{why}");
        let (ok, why) = source_citability(&lib, &lib.source_for(None, "handed").unwrap());
        assert!(ok && why.contains("handed over"), "{why}");
        let (ok, why) = source_citability(&lib, &lib.source_for(None, "paywall").unwrap());
        assert!(!ok && why.contains("paywall"), "{why}");
        let (ok, why) = source_citability(&lib, &lib.source_for(None, "no-hash").unwrap());
        assert!(!ok && why.contains("names no captured text"), "{why}");
        let (ok, why) = source_citability(&lib, &lib.source_for(None, "missing").unwrap());
        assert!(!ok && why.contains("no captured text on this machine"), "{why}");
    }

    #[test]
    fn lib_8_lib_17_supersedes_handles_scalar_list_prefixes_and_self() {
        let (_t, lib) = scratch_lib();
        std::fs::write(lib.root.join("projects/unfiled/claims/new-a.md"), "---\nstatement: A.\nsources: [tide-1]\nsupersedes: old-1\n---\n").unwrap();
        std::fs::write(lib.root.join("projects/unfiled/claims/new-b.md"), "---\nstatement: B.\nsources: [tide-1]\nsupersedes: [c-old-1, claims/old-2.md, new-b]\n---\n").unwrap();

        let map = superseded_map(&lib);
        assert_eq!(map.get("old-1"), Some(&vec!["projects/unfiled/claims/new-a.md".to_string(), "projects/unfiled/claims/new-b.md".to_string()]));
        assert_eq!(map.get("old-2"), Some(&vec!["projects/unfiled/claims/new-b.md".to_string()]));
        assert!(!map.contains_key("new-b"), "a claim must not supersede itself");
    }
}
