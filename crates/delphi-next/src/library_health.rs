//! `delphi library health [--project <name>]` (LIB-16, C6): deterministic, code-only library health report.
//!
//! Reports likely duplicate sources and active claims, active claims with no quote, sources with no citable captured text, and pages
//! citing a superseded claim. Lists relative paths, writes nothing (reusing a fresh `.cache/index.json` when present and falling back to
//! reading files in memory when missing or stale), and states what code alone cannot tell. An empty or missing library is ok.

use crate::capture;
use crate::check;
use crate::cli::{self, fail, Ctx, Outcome};
use crate::library::{self, Captured, Library, Record};
use crate::markers;
use crate::recall;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Minimum plain-word count on each side before comparing two active claims for word overlap.
const MIN_OVERLAP_WORDS: usize = 4;
/// Minimum word count on an explicit frontmatter `title` before treating matching source titles as likely duplicates.
const MIN_DUPLICATE_TITLE_WORDS: usize = 3;

/// One group of likely duplicate sources or claims.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateGroup {
    pub paths: Vec<String>,
    pub reasons: Vec<String>,
}

/// One active claim that carries no quote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimWithoutQuote {
    pub path: String,
    pub reason: String,
}

/// One source that has no citable captured text on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceWithoutText {
    pub path: String,
    pub kind: &'static str,
    pub reason: String,
}

/// One citation in a page to a claim superseded by another claim (LIB-8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SupersededCitation {
    pub page: String,
    pub line: usize,
    pub claim: String,
    pub claim_path: Option<String>,
    pub superseded_by: Vec<String>,
}

/// The complete deterministic health report for one library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub library_present: bool,
    pub used_index: bool,
    pub sources_checked: usize,
    pub claims_checked: usize,
    pub superseded_claims: usize,
    pub pages_checked: usize,
    pub duplicate_sources: Vec<DuplicateGroup>,
    pub duplicate_claims: Vec<DuplicateGroup>,
    pub claims_without_quote: Vec<ClaimWithoutQuote>,
    pub sources_without_text: Vec<SourceWithoutText>,
    pub pages_citing_superseded: Vec<SupersededCitation>,
    pub cannot_tell: Vec<String>,
}

impl Report {
    pub fn issue_count(&self) -> usize {
        self.duplicate_sources.len()
            + self.duplicate_claims.len()
            + self.claims_without_quote.len()
            + self.sources_without_text.len()
            + self.pages_citing_superseded.len()
    }
}

struct ActiveClaim {
    path: String,
    statement_norm: String,
    words: BTreeSet<String>,
    numbers: BTreeSet<String>,
    sources: Vec<String>,
    quotes_norm: Vec<String>,
}

fn claim_id_from_rel(rel: &str) -> Option<String> {
    let after_proj = rel.strip_prefix("projects/")?;
    let (_, after_id) = after_proj.split_once('/')?;
    let rest = after_id.strip_prefix("claims/")?;
    let stem = rest.strip_suffix(".md")?;
    if stem.is_empty() || stem.contains('/') {
        return None;
    }
    Some(stem.strip_prefix("c-").unwrap_or(stem).to_string())
}

fn normalise_claim_id(raw: &str) -> Option<String> {
    let s = raw.trim().trim_start_matches('[').trim_end_matches(']').trim();
    let s = s.split_once("/claims/").map_or(s, |(_, tail)| tail);
    let s = s.strip_prefix("claims/").unwrap_or(s);
    let s = s.strip_suffix(".md").unwrap_or(s);
    let s = s.strip_prefix("c-").unwrap_or(s).trim();
    (!s.is_empty()).then(|| s.to_string())
}

fn normalise_source_id(raw: &str) -> Option<String> {
    let s = raw.trim().trim_start_matches('[').trim_end_matches(']').trim();
    let s = s.split_once("/sources/").map_or(s, |(_, tail)| tail);
    let s = s.strip_prefix("sources/").unwrap_or(s);
    let s = s.strip_suffix(".md").unwrap_or(s);
    let s = s.strip_prefix("s-").unwrap_or(s).trim();
    (!s.is_empty()).then(|| s.to_string())
}

fn normalise_phrase(s: &str) -> String {
    check::loose(s).trim_matches(|c: char| matches!(c, '.' | ',' | ';' | ':' | '!' | '?')).trim().to_string()
}

fn valid_sha256(rec: &Record) -> Option<String> {
    let sha = rec.front.text("sha256")?.trim_start_matches("sha256:").to_ascii_lowercase();
    (sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit())).then_some(sha)
}

fn duplicate_title_key(rec: &Record) -> Option<String> {
    let raw = rec.front.text("title")?;
    let norm = normalise_phrase(raw);
    (norm != "untitled" && norm.split_whitespace().count() >= MIN_DUPLICATE_TITLE_WORDS).then_some(norm)
}

fn project_matches(rec: &Record, project: Option<&str>) -> bool {
    project.is_none_or(|want| library::section_of(&rec.rel) == Some(want))
}

fn fresh_index_paths(lib: &Library) -> Option<Vec<String>> {
    if lib.index_stale() {
        return None;
    }
    let text = std::fs::read_to_string(lib.root.join(library::INDEX)).ok()?;
    let index: Value = serde_json::from_str(&text).ok()?;
    let rows = index["files"].as_array()?;
    let mut paths = Vec::new();
    for row in rows {
        let path = row["path"].as_str()?;
        if lib.allows(path) {
            paths.push(path.to_string());
        }
    }
    Some(paths)
}

fn indexed_files(lib: &Library) -> (Vec<String>, bool) {
    match fresh_index_paths(lib) {
        Some(paths) => (paths, true),
        None => (lib.files(), false),
    }
}

fn check_source_text(lib: &Library, rec: &Record) -> Option<SourceWithoutText> {
    let (kind, reason) = match lib.citable(rec) {
        Ok(_) => return None,
        Err(Captured::NoHash) => ("no_hash", "record names no captured text hash".to_string()),
        Err(Captured::Missing) => ("missing_capture", "captured text file is missing on this machine".to_string()),
        Err(Captured::Altered) => ("altered_capture", "captured text does not match its recorded sha256".to_string()),
        Err(Captured::Failed(why)) if rec.front.text("capture") == Some("failed") => ("capture_failed", format!("capture failed: {why}")),
        Err(Captured::Failed(why)) => ("not_citable", why),
        Err(Captured::Text(_)) => ("no_text", "no citable captured text".to_string()),
    };
    Some(SourceWithoutText { path: rec.rel.clone(), kind, reason })
}

fn record_group(groups: &mut BTreeMap<Vec<String>, Vec<String>>, mut paths: Vec<String>, reason: String) {
    paths.sort();
    paths.dedup();
    if paths.len() < 2 {
        return;
    }
    let reasons = groups.entry(paths).or_default();
    if !reasons.contains(&reason) {
        reasons.push(reason);
    }
}

fn into_groups(groups: BTreeMap<Vec<String>, Vec<String>>) -> Vec<DuplicateGroup> {
    groups.into_iter().map(|(paths, reasons)| DuplicateGroup { paths, reasons }).collect()
}

fn duplicate_sources(sources: &[Record]) -> Vec<DuplicateGroup> {
    let mut by_address: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    let mut by_sha: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    let mut by_title: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for rec in sources {
        let sec = library::section_of(&rec.rel).unwrap_or("").to_string();
        if let Some(addr) = rec.front.text("address").map(capture::normalise_address).filter(|a| !a.is_empty()) {
            by_address.entry((sec.clone(), addr)).or_default().push(rec.rel.clone());
        }
        if let Some(sha) = valid_sha256(rec) {
            by_sha.entry((sec.clone(), sha)).or_default().push(rec.rel.clone());
        }
        if let Some(title) = duplicate_title_key(rec) {
            by_title.entry((sec, title)).or_default().push(rec.rel.clone());
        }
    }
    let mut groups: BTreeMap<Vec<String>, Vec<String>> = BTreeMap::new();
    for paths in by_address.into_values() {
        record_group(&mut groups, paths, "same normalised address".into());
    }
    for paths in by_sha.into_values() {
        record_group(&mut groups, paths, "same captured text hash".into());
    }
    for paths in by_title.into_values() {
        record_group(&mut groups, paths, "same normalised title".into());
    }
    into_groups(groups)
}

fn conflicting_numbers(a: &BTreeSet<String>, b: &BTreeSet<String>) -> bool {
    !a.is_empty() && !b.is_empty() && !a.is_subset(b) && !b.is_subset(a)
}

fn duplicate_claims(active: &[ActiveClaim]) -> Vec<DuplicateGroup> {
    let mut by_statement: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut by_source_quote: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    for claim in active {
        if !claim.statement_norm.is_empty() {
            by_statement.entry(claim.statement_norm.clone()).or_default().push(claim.path.clone());
        }
        for src in &claim.sources {
            for quote in &claim.quotes_norm {
                by_source_quote.entry((src.clone(), quote.clone())).or_default().push(claim.path.clone());
            }
        }
    }
    let mut groups: BTreeMap<Vec<String>, Vec<String>> = BTreeMap::new();
    for paths in by_statement.into_values() {
        record_group(&mut groups, paths, "same normalised statement".into());
    }
    for paths in by_source_quote.into_values() {
        record_group(&mut groups, paths, "same source and normalised quote".into());
    }
    let mut covered: BTreeSet<(String, String)> = BTreeSet::new();
    for paths in groups.keys() {
        for (i, left) in paths.iter().enumerate() {
            for right in &paths[i + 1..] {
                covered.insert((left.clone(), right.clone()));
            }
        }
    }
    for (i, a) in active.iter().enumerate() {
        for b in &active[i + 1..] {
            let pair = if a.path <= b.path { (a.path.clone(), b.path.clone()) } else { (b.path.clone(), a.path.clone()) };
            if covered.contains(&pair) {
                continue;
            }
            if a.words.len() < MIN_OVERLAP_WORDS || b.words.len() < MIN_OVERLAP_WORDS {
                continue;
            }
            if conflicting_numbers(&a.numbers, &b.numbers) {
                continue;
            }
            let shared = a.words.intersection(&b.words).count();
            let union = a.words.len() + b.words.len() - shared;
            if union > 0 && shared * 4 >= union * 3 {
                record_group(&mut groups, vec![a.path.clone(), b.path.clone()], format!("high statement word overlap ({shared}/{union} words)"));
            }
        }
    }
    into_groups(groups)
}

fn superseding_targets(start_id: &str, superseded_by: &BTreeMap<String, BTreeSet<String>>) -> Vec<String> {
    let direct: Vec<String> = superseded_by.get(start_id).map(|s| s.iter().cloned().collect()).unwrap_or_default();
    let mut visited = BTreeSet::from([start_id.to_string()]);
    let mut queue = direct.clone();
    let mut leaves = BTreeSet::new();
    while let Some(rel) = queue.pop() {
        let next = claim_id_from_rel(&rel).and_then(|id| superseded_by.get(&id).map(|rels| (id, rels)));
        match next {
            Some((id, rels)) if visited.insert(id.clone()) => queue.extend(rels.iter().cloned()),
            Some(_) => {}
            None => {
                leaves.insert(rel);
            }
        }
    }
    if leaves.is_empty() {
        direct
    } else {
        leaves.into_iter().collect()
    }
}

fn scan_page_superseded(rec: &Record, claim_paths: &BTreeMap<String, String>, superseded_by: &BTreeMap<String, BTreeSet<String>>, out: &mut Vec<SupersededCitation>) {
    let mut in_fence = false;
    for (idx, line) in rec.body.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let line_no = rec.front.body_line + idx;
        let mut seen_on_line = BTreeSet::new();
        for (_, _, cites) in markers::scan(line) {
            for cite in cites {
                if cite.source {
                    continue;
                }
                let Some(bare) = cite.id.strip_prefix("c-") else {
                    continue;
                };
                if !superseded_by.contains_key(bare) || !seen_on_line.insert(bare.to_string()) {
                    continue;
                }
                out.push(SupersededCitation {
                    page: rec.rel.clone(),
                    line: line_no,
                    claim: format!("c-{bare}"),
                    claim_path: claim_paths.get(bare).cloned(),
                    superseded_by: superseding_targets(bare, superseded_by),
                });
            }
        }
    }
}

fn base_cannot_tell(project: Option<&str>, unreadable: &[String]) -> Vec<String> {
    let mut out = vec![
        "semantic duplicates or paraphrases whose wording falls below exact match or 75% plain-word overlap".to_string(),
        "whether a claim is true, supported by its quote, or still current (run `delphi check <file>` for quote and number checks)".to_string(),
        "unmarked supersession or contradiction where neither claim names the other in `supersedes:`".to_string(),
        "whether captured text missing on this machine exists on another machine".to_string(),
    ];
    if let Some(p) = project {
        out.push(format!("records outside the folder of project `{p}` were skipped"));
    }
    for rel in unreadable {
        out.push(format!("could not read `{rel}` as UTF-8 text"));
    }
    out
}

/// Inspect a library without writing or modifying any file.
pub fn inspect(lib: &Library, project: Option<&str>) -> Result<Report, String> {
    if !lib.root.exists() {
        return Ok(Report {
            library_present: false,
            used_index: false,
            sources_checked: 0,
            claims_checked: 0,
            superseded_claims: 0,
            pages_checked: 0,
            duplicate_sources: Vec::new(),
            duplicate_claims: Vec::new(),
            claims_without_quote: Vec::new(),
            sources_without_text: Vec::new(),
            pages_citing_superseded: Vec::new(),
            cannot_tell: base_cannot_tell(project, &[]),
        });
    }
    if !lib.root.is_dir() {
        return Err(format!("library path {} is not a directory", lib.root.display()));
    }

    let (files, used_index) = indexed_files(lib);
    let mut unreadable = Vec::new();
    let mut sources = Vec::new();
    let mut all_claims = Vec::new();
    let mut pages = Vec::new();

    for rel in files {
        let Some(folder) = library::kind_of(&rel) else {
            continue;
        };
        if !matches!(folder, "sources" | "claims" | "pages") {
            continue;
        }
        let Some(rec) = lib.read(&rel) else {
            unreadable.push(rel);
            continue;
        };
        match folder {
            "sources" if project_matches(&rec, project) => sources.push(rec),
            "claims" => all_claims.push(rec),
            "pages" if project_matches(&rec, project) => pages.push(rec),
            _ => {}
        }
    }

    // Build supersession graph across all claims first so cross-project supersession is still caught.
    let mut claim_paths: BTreeMap<String, String> = BTreeMap::new();
    let mut superseded_by: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for rec in &all_claims {
        let Some(id) = claim_id_from_rel(&rec.rel) else {
            continue;
        };
        claim_paths.insert(id.clone(), rec.rel.clone());
        for raw in rec.front.list("supersedes") {
            if let Some(old) = normalise_claim_id(&raw).filter(|old| old != &id) {
                superseded_by.entry(old).or_default().insert(rec.rel.clone());
            }
        }
    }

    let mut sources_without_text = Vec::new();
    for rec in &sources {
        if let Some(missing) = check_source_text(lib, rec) {
            sources_without_text.push(missing);
        }
    }
    let duplicate_sources = duplicate_sources(&sources);

    let mut claims_checked = 0usize;
    let mut superseded_claims = 0usize;
    let mut claims_without_quote = Vec::new();
    let mut active_claims = Vec::new();
    for rec in &all_claims {
        if !project_matches(rec, project) {
            continue;
        }
        claims_checked += 1;
        let claim_id = claim_id_from_rel(&rec.rel);
        if claim_id.as_deref().is_some_and(|id| superseded_by.contains_key(id)) {
            superseded_claims += 1;
            continue;
        }
        let quotes: Vec<String> = rec.front.list("quote").into_iter().map(|q| q.trim().to_string()).filter(|q| !q.is_empty()).collect();
        if quotes.is_empty() {
            claims_without_quote.push(ClaimWithoutQuote { path: rec.rel.clone(), reason: "claim has no quote".into() });
        }
        let raw_statement = rec.front.text("statement").map(str::to_string).unwrap_or_else(|| markers::norm(&rec.body));
        let mut claim_sources: Vec<String> = rec.front.list("sources").iter().filter_map(|s| normalise_source_id(s)).collect();
        claim_sources.sort();
        claim_sources.dedup();
        let mut quotes_norm: Vec<String> = quotes.iter().map(|q| normalise_phrase(q)).filter(|q| !q.is_empty()).collect();
        quotes_norm.sort();
        quotes_norm.dedup();
        let numbers: BTreeSet<String> = check::numbers(&raw_statement).into_iter().map(|n| check::loose(&n)).collect();
        active_claims.push(ActiveClaim {
            path: rec.rel.clone(),
            statement_norm: normalise_phrase(&raw_statement),
            words: recall::words(&raw_statement),
            numbers,
            sources: claim_sources,
            quotes_norm,
        });
    }
    let duplicate_claims = duplicate_claims(&active_claims);

    let mut pages_citing_superseded = Vec::new();
    for rec in &pages {
        scan_page_superseded(rec, &claim_paths, &superseded_by, &mut pages_citing_superseded);
    }

    Ok(Report {
        library_present: true,
        used_index,
        sources_checked: sources.len(),
        claims_checked,
        superseded_claims,
        pages_checked: pages.len(),
        duplicate_sources,
        duplicate_claims,
        claims_without_quote,
        sources_without_text,
        pages_citing_superseded,
        cannot_tell: base_cannot_tell(project, &unreadable),
    })
}

fn render_text(lib: &Library, report: &Report) -> String {
    let mut text = String::new();
    if !report.library_present {
        text.push_str(&format!("library: absent (no folder at {}; treated as empty)\n", lib.root.display()));
    } else if report.superseded_claims > 0 {
        text.push_str(&format!(
            "checked: {} sources, {} claims ({} superseded skipped for duplicate/quote checks), {} pages\n",
            report.sources_checked, report.claims_checked, report.superseded_claims, report.pages_checked
        ));
    } else {
        text.push_str(&format!("checked: {} sources, {} claims, {} pages\n", report.sources_checked, report.claims_checked, report.pages_checked));
    }

    if !report.duplicate_sources.is_empty() {
        text.push_str(&format!("likely duplicate sources ({}):\n", report.duplicate_sources.len()));
        for group in &report.duplicate_sources {
            text.push_str(&format!("  {}  ({})\n", group.paths.join(", "), group.reasons.join("; ")));
        }
    }
    if !report.duplicate_claims.is_empty() {
        text.push_str(&format!("likely duplicate claims ({}):\n", report.duplicate_claims.len()));
        for group in &report.duplicate_claims {
            text.push_str(&format!("  {}  ({})\n", group.paths.join(", "), group.reasons.join("; ")));
        }
    }
    if !report.claims_without_quote.is_empty() {
        text.push_str(&format!("claims with no quote ({}):\n", report.claims_without_quote.len()));
        for item in &report.claims_without_quote {
            text.push_str(&format!("  {}  ({})\n", item.path, item.reason));
        }
    }
    if !report.sources_without_text.is_empty() {
        text.push_str(&format!("sources with no captured text ({}):\n", report.sources_without_text.len()));
        for item in &report.sources_without_text {
            text.push_str(&format!("  {}  ({})\n", item.path, item.reason));
        }
    }
    if !report.pages_citing_superseded.is_empty() {
        text.push_str(&format!("pages citing a superseded claim ({}):\n", report.pages_citing_superseded.len()));
        for item in &report.pages_citing_superseded {
            let old = item.claim_path.as_deref().unwrap_or("no claim file");
            text.push_str(&format!("  {}:{}  cites [{}] ({}), superseded by {}\n", item.page, item.line, item.claim, old, item.superseded_by.join(", ")));
        }
    }
    text.push_str("cannot tell:\n");
    for line in &report.cannot_tell {
        text.push_str(&format!("  - {line}\n"));
    }
    if lib.left_out > 0 {
        text.push_str(&format!("left out: {} separate\n", lib.left_out));
    }
    text
}

fn render_json(lib: &Library, report: &Report) -> Value {
    json!({
        "library_present": report.library_present,
        "used_index": report.used_index,
        "left_out": lib.left_out,
        "counts": {
            "sources": report.sources_checked,
            "claims": report.claims_checked,
            "superseded_claims": report.superseded_claims,
            "pages": report.pages_checked,
            "issues": report.issue_count(),
        },
        "duplicate_sources": report.duplicate_sources.iter().map(|g| json!({"paths": g.paths, "reasons": g.reasons})).collect::<Vec<_>>(),
        "duplicate_claims": report.duplicate_claims.iter().map(|g| json!({"paths": g.paths, "reasons": g.reasons})).collect::<Vec<_>>(),
        "claims_without_quote": report.claims_without_quote.iter().map(|c| json!({"path": c.path, "reason": c.reason})).collect::<Vec<_>>(),
        "sources_without_text": report.sources_without_text.iter().map(|s| json!({"path": s.path, "kind": s.kind, "reason": s.reason})).collect::<Vec<_>>(),
        "pages_citing_superseded": report.pages_citing_superseded.iter().map(|p| json!({
            "page": p.page,
            "line": p.line,
            "claim": p.claim,
            "claim_path": p.claim_path,
            "superseded_by": p.superseded_by,
        })).collect::<Vec<_>>(),
        "cannot_tell": report.cannot_tell,
    })
}

fn next_step(report: &Report) -> String {
    if !report.library_present || (report.sources_checked == 0 && report.claims_checked == 0 && report.pages_checked == 0) {
        return "run `delphi capture <file> --address <url>` to add a source".to_string();
    }
    if !report.pages_citing_superseded.is_empty() {
        return "update the listed page markers to the superseding claim, then run `delphi check <page>`".to_string();
    }
    if !report.sources_without_text.is_empty() {
        return "capture each source without text (`delphi capture <file> --address <url>`), then run `delphi library health`".to_string();
    }
    if !report.claims_without_quote.is_empty() {
        return "add a `quote:` to each listed claim, then run `delphi check <claim>`".to_string();
    }
    if !report.duplicate_sources.is_empty() || !report.duplicate_claims.is_empty() {
        return "review the likely duplicate paths and supersede or remove redundant records, then run `delphi library health`".to_string();
    }
    "nothing to fix; run `delphi check <page>` to verify quotes and numbers".to_string()
}

fn verdict_detail(report: &Report) -> String {
    if !report.library_present {
        return "0 health issues; the library is empty".to_string();
    }
    let total = report.issue_count();
    if total == 0 {
        return format!("0 health issues ({} sources, {} claims, {} pages)", report.sources_checked, report.claims_checked, report.pages_checked);
    }
    let mut parts = Vec::new();
    if !report.duplicate_sources.is_empty() {
        parts.push(format!("{} duplicate source groups", report.duplicate_sources.len()));
    }
    if !report.duplicate_claims.is_empty() {
        parts.push(format!("{} duplicate claim groups", report.duplicate_claims.len()));
    }
    if !report.claims_without_quote.is_empty() {
        parts.push(format!("{} claims without quote", report.claims_without_quote.len()));
    }
    if !report.sources_without_text.is_empty() {
        parts.push(format!("{} sources without captured text", report.sources_without_text.len()));
    }
    if !report.pages_citing_superseded.is_empty() {
        parts.push(format!("{} superseded claim citations", report.pages_citing_superseded.len()));
    }
    format!("{} health {}: {}", total, if total == 1 { "issue" } else { "issues" }, parts.join(", "))
}

/// Entry point for `delphi library health [--project <name>]`.
pub fn run(ctx: &Ctx) -> Outcome {
    if ctx.args.len() > 1 {
        return fail(2, "library health takes no positional arguments", "run `delphi library health [--project <name>]`");
    }
    let lib = match cli::library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "configure the library"),
    };
    let report = match ctx.project.as_deref() {
        Some(want) => match lib.resolve_project_filter(want) {
            Err(e) => return fail(2, e, "pass `--project <id>` with one of the listed ids"),
            Ok(library::ProjectFilter::Separate) => Report {
                library_present: lib.root.exists(),
                used_index: false,
                sources_checked: 0,
                claims_checked: 0,
                superseded_claims: 0,
                pages_checked: 0,
                duplicate_sources: Vec::new(),
                duplicate_claims: Vec::new(),
                claims_without_quote: Vec::new(),
                sources_without_text: Vec::new(),
                pages_citing_superseded: Vec::new(),
                cannot_tell: base_cannot_tell(Some(want), &[]),
            },
            Ok(library::ProjectFilter::Visible(id)) => match inspect(&lib, Some(&id)) {
                Ok(r) => r,
                Err(e) => return fail(2, e, "pass `--library <dir>` pointing to a library folder"),
            },
        },
        None => match inspect(&lib, None) {
            Ok(r) => r,
            Err(e) => return fail(2, e, "pass `--library <dir>` pointing to a library folder"),
        },
    };
    let word = (report.issue_count() > 0).then_some("noted");
    Outcome { code: 0, text: render_text(&lib, &report), verdict: verdict_detail(&report), next: next_step(&report), data: render_json(&lib, &report), word, exact: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lib_16_normalises_claim_and_source_ids_and_phrases() {
        assert_eq!(normalise_claim_id("c-lag"), Some("lag".to_string()));
        assert_eq!(normalise_claim_id("[c-lag]"), Some("lag".to_string()));
        assert_eq!(normalise_claim_id("claims/lag.md"), Some("lag".to_string()));
        assert_eq!(normalise_claim_id("  "), None);
        assert_eq!(normalise_source_id("s-tide-1"), Some("tide-1".to_string()));
        assert_eq!(normalise_source_id("sources/tide-1.md"), Some("tide-1".to_string()));
        assert_eq!(normalise_phrase("The “tide” lags — 62 minutes."), normalise_phrase("the \"tide\" lags - 62 minutes"));
    }

    #[test]
    fn lib_16_superseding_targets_follow_chains_and_break_cycles() {
        let mut chain = BTreeMap::new();
        chain.insert("v1".to_string(), BTreeSet::from(["projects/unfiled/claims/v2.md".to_string()]));
        chain.insert("v2".to_string(), BTreeSet::from(["projects/unfiled/claims/v3.md".to_string()]));
        assert_eq!(superseding_targets("v1", &chain), vec!["projects/unfiled/claims/v3.md".to_string()]);

        let mut cycle = BTreeMap::new();
        cycle.insert("a".to_string(), BTreeSet::from(["projects/unfiled/claims/b.md".to_string()]));
        cycle.insert("b".to_string(), BTreeSet::from(["projects/unfiled/claims/a.md".to_string()]));
        assert_eq!(superseding_targets("a", &cycle), vec!["projects/unfiled/claims/b.md".to_string()]);
    }

    #[test]
    fn lib_16_conflicting_numbers_do_not_merge_contradictions_as_duplicates() {
        let a = BTreeSet::from(["62".to_string(), "2004".to_string()]);
        let b = BTreeSet::from(["90".to_string(), "2004".to_string()]);
        let c = BTreeSet::from(["62".to_string()]);
        assert!(conflicting_numbers(&a, &b));
        assert!(!conflicting_numbers(&a, &c));
        assert!(!conflicting_numbers(&a, &a));
    }
}
