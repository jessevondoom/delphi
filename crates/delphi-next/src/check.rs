//! `delphi check <file>`: deterministic, no model, no network (CHK-1). It writes nothing but the cache; `check council` also writes its seals (CHK-16).
//!
//! A mark is computed on every run from the claim and the captured text of its source (CHK-2) and stored only in the cache. Each cited
//! unit of a page, and each claim file, gets one mark: `checked`, `noted` or `failed` with the check and the reason.

use crate::answer::Known;
use crate::ground;
use crate::library::{self, Captured, Library, Record};
use crate::markers::{self, Cite};
use crate::numbers::{self, is_iso_date, is_paper_id, Body, Notes, Stand, Text};
use crate::units::{self, UnitKind};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Failed,
    Noted,
    Checked,
    /// Something to know that changes no mark, verdict or exit code (CHK-6, CHK-24).
    Note,
    /// A mark typed into a file: ignored and reported (CHK-2).
    Ignored,
}

impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Level::Failed => "failed",
            Level::Noted => "noted",
            Level::Checked => "checked",
            Level::Note => "note",
            Level::Ignored => "ignored",
        }
    }
}

/// One line of output (CHK-9): path, line, rule id, level, reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub path: String,
    pub line: usize,
    pub rule: &'static str,
    pub level: Level,
    pub reason: String,
}

impl Finding {
    /// Something is wrong with what the text says or cites. A statement that cites nothing fails a page's check, and is no failure for a
    /// final check (CHK-23): whether it needs a source is the reader's to say.
    pub(crate) fn wrong(&self) -> bool {
        self.level == Level::Failed && ![units::NO_CITATION, units::LEAD_IN_FACT].iter().any(|w| self.reason.starts_with(w))
    }

    pub fn line_text(&self) -> String {
        format!("{}:{}: {} {}: {}", self.path, self.line, self.rule, self.level.as_str(), self.reason)
    }

    pub fn to_json(&self) -> Value {
        json!({"path": self.path, "line": self.line, "rule": self.rule, "level": self.level.as_str(), "reason": self.reason})
    }
}

/// Whitespace and typography normalised, Markdown emphasis removed, case folded (CHK-4).
pub fn loose(s: &str) -> String {
    let mapped: String = s
        .chars()
        .filter(|c| !matches!(c, '*' | '_' | '`' | '\\'))
        .map(|c| match c {
            '“' | '”' | '„' | '″' => '"',
            '‘' | '’' | '′' => '\'',
            '–' | '—' | '‐' | '‑' | '−' => '-',
            '∼' | '～' => '~',
            '\u{a0}' | '\u{2009}' | '\u{202f}' => ' ',
            c => c,
        })
        .collect();
    markers::norm(&mapped).to_lowercase()
}

/// The label of a heading or a point, such as `A3`: one capital letter and digits.
fn is_label(word: &str) -> bool {
    word.len() > 1 && word.as_bytes()[0].is_ascii_uppercase() && word.bytes().skip(1).all(|b| b.is_ascii_digit())
}

/// The figures of a statement as two documents are compared by (CHK-8): every word holding a digit, without the punctuation around it. What only
/// says which paper or which point is meant is left out: a paper's number, the date beside it, and the label a statement opens with.
pub fn numbers(statement: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let stripped = markers::strip_markers(statement);
    let bare = |w: &str| w.trim_matches(|c: char| !(c.is_alphanumeric() || c == '%')).trim_end_matches(['.', ',']).to_string();
    let words: Vec<String> = stripped.split_whitespace().map(bare).filter(|w| !w.is_empty()).collect();
    for (i, t) in words.iter().enumerate() {
        let beside_a_paper = || i.checked_sub(1).and_then(|b| words.get(b)).into_iter().chain(words.get(i + 1)).any(|w| is_paper_id(w));
        if !t.chars().any(|c| c.is_ascii_digit()) || is_paper_id(t) || (i == 0 && is_label(t)) || (is_iso_date(t) && beside_a_paper()) {
            continue;
        }
        if !out.contains(t) {
            out.push(t.clone());
        }
    }
    out
}

/// The outcome of one claim's checks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    pub level: Level,
    pub rule: &'static str,
    pub reason: String,
    /// The quotes and the hash of each text the mark was computed from, for the cache key.
    pub material: String,
    /// How each number of the statement stands in what it cites (CHK-6).
    pub numbers: Vec<(String, Stand)>,
    pub quoted: bool,
}

/// What a claim states and cites, wherever it came from.
pub struct Claim<'a> {
    pub statement: &'a str,
    pub quotes: Vec<String>,
    pub sources: Vec<String>,
    pub claims: Vec<String>,
    /// The signs that stand before it in the work, from [`numbers::signs`].
    pub signs: numbers::Signs,
    /// The cited lines of files, one entry for each file it cites, empty where none were read.
    pub files: Vec<Text>,
    /// The quotations that stand elsewhere in a cited file, each with its line there.
    pub elsewhere: &'a [(String, usize)],
}

fn fail(rule: &'static str, reason: String) -> Mark {
    Mark { level: Level::Failed, rule, reason, material: String::new(), numbers: Vec::new(), quoted: true }
}

/// Resolve one source for a claim (CHK-3): its citable text, `None` when this machine holds no text, or the failure.
fn source_text(lib: &Library, section: Option<&str>, id: &str) -> Result<Option<Arc<Body>>, Mark> {
    let Some(rec) = lib.source_for(section, id) else {
        return Err(fail("CHK-3", format!("`s-{}` names no source in the library", id)));
    };
    match lib.citable_once(&rec) {
        Ok(t) => Ok(Some(t)),
        Err(Captured::Missing) | Err(Captured::NoHash) => Ok(None),
        Err(Captured::Altered) => Err(fail("CHK-3", format!("the captured text of `s-{}` does not match its hash", id))),
        Err(Captured::Failed(why)) => Err(fail("CHK-3", format!("`s-{}` cannot be cited: {}", id, why))),
        Err(Captured::Text(_)) => Ok(None),
    }
}

/// Compute one claim's mark (CHK-2), naming the handed-over sources it rests on (CAP-1). That is told, never held against it.
pub fn mark(lib: &Library, section: Option<&str>, claim: &Claim) -> Mark {
    let mut m = compute(lib, section, claim);
    let mut handed: Vec<String> = claim
        .sources
        .iter()
        .filter(|id| lib.source_for(section, id).is_some_and(|s| s.front.text("handed_over") == Some("yes")))
        .map(|id| format!("`s-{id}`"))
        .collect();
    for cid in &claim.claims {
        if let Some(c) = lib.claim_for(section, cid.trim_start_matches("c-")) {
            let claim_sec = library::section_of(&c.rel).or(section);
            for id in c.front.list("sources") {
                if lib.source_for(claim_sec, &id).is_some_and(|s| s.front.text("handed_over") == Some("yes")) {
                    handed.push(format!("`s-{id}`"));
                }
            }
        }
    }
    handed.sort();
    handed.dedup();
    if !handed.is_empty() {
        m.reason.push_str(&format!("; {} {} handed over: the address is the caller's word", handed.join(", "), if handed.len() == 1 { "was" } else { "were" }));
    }
    m
}

/// CHK-3, CHK-4 and CHK-6 in that order.
fn compute(lib: &Library, section: Option<&str>, claim: &Claim) -> Mark {
    let mut texts: Vec<Text> = Vec::new();
    let mut quote_material: Vec<String> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    let mut quoted = !claim.quotes.is_empty();
    for id in &claim.sources {
        match source_text(lib, section, id) {
            Ok(Some(t)) => texts.push(Text::held(format!("s-{id}"), t)),
            Ok(None) => missing.push(format!("s-{}", id)),
            Err(m) => return m,
        }
    }
    for cid in &claim.claims {
        let bare = cid.trim_start_matches("c-");
        let Some(rec) = lib.claim_for(section, bare) else {
            return fail("CHK-3", format!("`c-{}` names no claim in the library", bare));
        };
        let claim_sec = library::section_of(&rec.rel).or(section);
        let srcs = rec.front.list("sources");
        if srcs.is_empty() {
            return fail("CHK-3", format!("the claim `c-{}` names no source", bare));
        }
        let mut own: Vec<Text> = Vec::new();
        let mut own_missing = false;
        for id in &srcs {
            match source_text(lib, claim_sec, id) {
                Ok(Some(t)) => own.push(Text::held(format!("s-{id}"), t)),
                Ok(None) => {
                    own_missing = true;
                    missing.push(format!("s-{}", id));
                }
                Err(m) => return m,
            }
        }
        if let Some(q) = rec.front.text("quote") {
            quoted = true;
            let lq = loose(q);
            if !own.is_empty() && !own.iter().any(|t| t.body.loose().0.contains(&lq)) && !own_missing {
                return fail("CHK-4", format!("the quote of `c-{}` is not in the captured text of its sources: {}", bare, markers::short(q)));
            }
            quote_material.push(q.to_string());
        }
        texts.extend(own);
    }
    let (mut false_quote, mut unsure) = (None, None);
    for q in &claim.quotes {
        let lq = loose(q);
        let lq = lq.trim_end_matches([',', '.', ';']);
        if texts.iter().any(|t| t.body.loose().0.contains(lq)) || !missing.is_empty() {
            quote_material.push(q.clone());
        } else if let Some(why) = crate::answer::unsure_of(q, claim.elsewhere, &claim.files) {
            if claim.elsewhere.iter().any(|(e, _)| e == q) {
                quote_material.push(q.clone());
            }
            unsure = unsure.or(Some(why));
        } else {
            false_quote = false_quote.or_else(|| Some(fail("CHK-4", format!("quotation not found in the captured text of a cited source: {}", markers::short(q)))));
        }
    }
    let material = format!("{}\n{}", loose(&quote_material.join("\n")), texts.iter().map(|t| t.body.loose().1.as_str()).collect::<Vec<_>>().join("\n"));
    let all: Vec<Text> = quote_material.iter().map(|q| Text::quote(q)).chain(texts).chain(claim.files.iter().cloned()).collect();
    let numbers = numbers::read(claim.statement, claim.signs, &all);
    if let Some(m) = false_quote {
        return Mark { numbers, ..m };
    }
    let told = numbers::said(&numbers, if missing.is_empty() { "what this cites" } else { "what could be read here" });
    let noted = |rule, reason| Mark { level: Level::Noted, rule, reason, material: material.clone(), numbers: numbers.clone(), quoted };
    if let Some(unsure) = unsure {
        return noted("CHK-4", unsure + &told.map(|(_, why)| format!("; {why}")).unwrap_or_default());
    }
    match told {
        Some((true, why)) if missing.is_empty() && claim.files.is_empty() => return Mark { numbers, quoted, ..fail("CHK-6", why) },
        Some((_, why)) if missing.is_empty() => return noted("CHK-6", why),
        _ => {}
    }
    if !missing.is_empty() {
        let told = told.map(|(_, why)| format!("; {why}")).unwrap_or_default();
        return noted("CHK-2", format!("the citation resolves; no captured text on this machine for {}{told}", missing.join(", ")));
    }
    if !quoted {
        return noted("CHK-2", "the citation resolves; the statement carries no quote".into());
    }
    let agree = if numbers.iter().any(|(_, s)| matches!(s, Stand::Rounded { .. })) { "numbers agree or are rounded" } else { "numbers agree" };
    Mark { level: Level::Checked, rule: "CHK-2", reason: format!("citation resolves, quote found, {agree}"), material, numbers, quoted }
}

const TYPED_MARK_KEYS: [&str; 4] = ["mark", "marks", "checked", "validated"];
const MARK_WORDS: [&str; 4] = ["checked", "noted", "failed", "validated"];

/// The marks typed into a file's front matter: a field named for one, or a `status` that says one.
pub fn typed_in(front: &crate::frontmatter::Front) -> Vec<String> {
    let mut out: Vec<String> = TYPED_MARK_KEYS.iter().filter(|k| front.fields.contains_key(**k)).map(|k| k.to_string()).collect();
    if let Some(word) = front.text("status").map(|s| s.trim().to_ascii_lowercase()).filter(|s| MARK_WORDS.contains(&s.as_str())) {
        out.push(format!("status: {word}"));
    }
    out
}

fn typed_marks(path: &str, rec: &Record, out: &mut Vec<Finding>) {
    for k in typed_in(&rec.front) {
        let k = if k.contains(':') { k } else { format!("{k}:") };
        out.push(Finding { path: path.into(), line: 1, rule: "CHK-2", level: Level::Ignored, reason: format!("a mark typed into the file (`{k}`) is ignored; marks are computed") });
    }
}

fn cites_of(cites: &[Cite]) -> (Vec<String>, Vec<String>) {
    let sources = cites.iter().filter(|c| c.source).map(|c| c.id.clone()).collect();
    let claims = cites.iter().filter(|c| !c.source).map(|c| c.id.clone()).collect();
    (sources, claims)
}

/// What stands on a line before a statement that begins on it.
fn before_on_line<'a>(line: &'a str, statement: &str) -> &'a str {
    let words = statement.split_whitespace().take(3).collect::<Vec<_>>().join(" ");
    line.find(&words).map_or("", |at| &line[..at])
}

/// The numbers and quotations of a conclusion or claim that came with a bundle or lies in a team's folder, held to the sources its
/// page names. Only what these say is told: the rest of its record is for the library it was made in.
fn stated_elsewhere(lib: &Library, repo: &Path, path: &str, rec: &Record, notes: &mut Notes) -> Vec<Finding> {
    let pointers = |lines: &[String]| -> Vec<String> { lines.iter().flat_map(|l| evidence_pointers(l)).map(String::from).collect() };
    let (statement, cited) = match (rec.front.text("conclusion"), rec.front.text("statement")) {
        (Some(c), _) => (c, pointers(&[rec.front.list("evidence"), rec.front.list("corroborates")].concat())),
        (_, Some(s)) => (s, rec.front.list("sources").iter().map(|s| format!("s-{}", s.trim_start_matches("s-"))).collect()),
        _ => return Vec::new(),
    };
    let listed: Vec<String> = rec.body.lines().skip_while(|l| l.trim() != "## Sources").skip(1).take_while(|l| !l.starts_with('#')).map(String::from).collect();
    let cited = if cited.is_empty() { pointers(&listed) } else { cited };
    if cited.is_empty() {
        return Vec::new();
    }
    let told = statement_marks(lib, repo, &rec.rel, (statement, Default::default()), &cited, 1, notes);
    let unread = listed.iter().any(|l| l.contains("of the author's own files")) || told.iter().any(|t| t.1 == "CHK-3");
    told.into_iter()
        .filter(|t| matches!(t.1, "CHK-4" | "CHK-6"))
        .map(|(level, rule, reason)| Finding { path: path.into(), line: 1, rule, level: if unread { Level::Noted } else { level }, reason })
        .collect()
}

/// What is found wrong in a record brought from 0.7 is a note and no failure (LIB-9), after the word that it came from there. The form of
/// a finding saved here is not asked of it: it never had one.
fn imported(path: &str, rec: &Record, found: Vec<Finding>) -> Vec<Finding> {
    let Some(note) = rec.imported_note() else { return found };
    let soften = |f: Finding| Finding { level: if f.level == Level::Failed { Level::Noted } else { f.level }, ..f };
    let first = Finding { path: path.into(), line: 1, rule: "LIB-9", level: Level::Noted, reason: note };
    std::iter::once(first).chain(found.into_iter().filter(|f| f.rule != "LIB-10").map(soften)).collect()
}

/// What a reader is told of a text (CHK-18): how many statements code read, how many of them cite nothing, and the places it did not read.
pub(crate) struct Unread {
    pub statements: usize,
    pub uncited: usize,
    pub places: Vec<String>,
    /// Citations in backticks that name nothing, passed over as examples.
    pub examples: usize,
}

pub(crate) fn unread(known: &Known, text: &str, answer: bool) -> Unread {
    let (front, body) = crate::frontmatter::split(text);
    let parsed = units::parse(body, known);
    let examples = parsed.read().map(|(_, text)| known.without_examples(text).1).sum();
    // An answer is read line by line, its sections too: only its code blocks are left out.
    let places = if answer { markers::code_blocks(body).iter().map(Into::into).collect() } else { parsed.places };
    Unread {
        statements: parsed.units.iter().filter(|u| u.kind != UnitKind::Heading).count(),
        uncited: parsed.failing.len(),
        places: named(places, front.body_line - 1),
        examples,
    }
}

/// Places by their lines in the whole file.
fn named(places: Vec<units::Place>, offset: usize) -> Vec<String> {
    places.into_iter().map(|p| units::Place { first: p.first + offset, last: p.last + offset, ..p }.named()).collect()
}

/// The one note that names the places code did not read, for the reader.
pub(crate) fn not_read(path: &str, rule: &'static str, places: Vec<units::Place>, offset: usize) -> Option<Finding> {
    let line = places.first()?.first + offset + 1;
    Some(Finding { path: path.into(), line, rule, level: Level::Noted, reason: format!("not read by code: {}", named(places, offset).join(", ")) })
}

/// CHK-7: what opens like a marker, outside code, and is none; with what to say of it.
pub(crate) fn raw_marker(text: &str) -> Option<(&'static str, String)> {
    let text = markers::without_code(text);
    let rest = markers::strip_markers(&text);
    ["[s-", "[c-"].into_iter().find(|m| rest.contains(m)).map(|raw| (raw, format!("a marker left as raw text: {}", markers::short(&text))))
}

/// The one note on block quotations that cite something, by a marker in them or in the line that ends in a colon above: only words in
/// quotation marks are compared (CHK-4).
pub(crate) fn block_quotations(known: &Known, path: &str, text: &str, offset: usize) -> Option<Finding> {
    let lines: Vec<&str> = text.lines().collect();
    let blocks = markers::code_blocks(text);
    let quoted = |i: usize| lines.get(i).is_some_and(|l| l.trim_start().starts_with('>') && !units::is_hatnote(l)) && !blocks.iter().any(|b| (b.first..=b.last).contains(&i));
    let (mut runs, mut i): (Vec<(usize, usize)>, usize) = (Vec::new(), 0);
    while i < lines.len() {
        let first = i;
        while quoted(i) {
            i += 1;
        }
        if i > first {
            let above = lines[..first].iter().rfind(|l| !l.trim().is_empty()).filter(|l| l.trim_end().ends_with(':'));
            if known.cites(&lines[first..i].join(" ")) || above.is_some_and(|l| known.cites(l)) {
                runs.push((first + offset + 1, i + offset));
            }
        }
        i = i.max(first + 1);
    }
    let named: Vec<String> = runs.iter().map(|(a, b)| if a == b { format!("line {a}") } else { format!("lines {a}-{b}") }).collect();
    runs.first().map(|(line, _)| Finding { path: path.into(), line: *line, rule: "CHK-4", level: Level::Noted, reason: format!("a block quotation is not compared with its source: {}", named.join(", ")) })
}

/// The checks of a page (CHK-2 to CHK-7, CHK-13). Links are looked for from `base`, files a pointer names from `repo`, else in the library.
pub fn check_page(lib: &Library, repo: &Path, section: Option<&str>, path: &str, base: &std::path::Path, rec: &Record) -> Vec<Finding> {
    let mut out = Vec::new();
    typed_marks(path, rec, &mut out);
    let offset = rec.front.body_line - 1;
    for (line, badge) in crate::names::invalid_badges(&rec.body) {
        out.push(Finding {
            path: path.into(),
            line: line + offset,
            rule: "ROLE-9",
            level: Level::Failed,
            reason: crate::names::invalid_badge_message(&badge),
        });
    }
    let lines: Vec<&str> = rec.body.lines().collect();
    let at = |line0: usize| line0 + 1 + offset;
    let library = if lib.root.exists() { Ok(lib) } else { Err(crate::cli::NO_LIBRARY) };
    let known = Known { roots: vec![repo, &lib.root], library: library.ok(), section };
    let parsed = units::parse(&rec.body, &known);
    for f in &parsed.failing {
        let u = &parsed.units[f.unit];
        out.push(Finding { path: path.into(), line: at(u.line), rule: "CHK-5", level: Level::Failed, reason: format!("{}: {}", f.what, markers::short(&u.text)) });
    }
    out.extend(not_read(path, "CHK-5", parsed.places.clone(), offset));
    // CHK-7: a marker left as raw text, and a link that leads nowhere, outside code.
    let slugs = markers::heading_slugs(&rec.body);
    for (from, text) in parsed.read() {
        let mut wrong = |what: &str, reason: String| {
            let line = lines[from..].iter().position(|l| l.contains(what)).map_or(from, |i| from + i);
            out.push(Finding { path: path.into(), line: at(line), rule: "CHK-7", level: Level::Failed, reason });
        };
        if let Some((raw, reason)) = raw_marker(text) {
            wrong(raw, reason);
        }
        for (image, target) in markers::refs(&markers::without_code(text)) {
            let bad = if target.starts_with("http://") || target.starts_with("https://") || target.starts_with("mailto:") {
                None
            } else if let Some(a) = target.strip_prefix('#') {
                (!a.is_empty() && !slugs.contains(a)).then(|| format!("the link `#{}` names no heading on the page", a))
            } else if let Some(slug) = target.strip_prefix("page:") {
                (!lib.page_exists(section, slug)).then(|| format!("the link `page:{}` names no page in the library", slug))
            } else if target.contains("://") || target.starts_with("lib:") {
                None
            } else {
                let file = target.split('#').next().unwrap_or("");
                let exists = !file.is_empty() && base.join(file).exists();
                (!exists).then(|| format!("the {} `{}` names no file", if image { "image" } else { "link" }, markers::short(&target)))
            };
            if let Some(reason) = bad {
                wrong(&target, reason);
            }
        }
    }
    // CHK-13: a pointer to a file wherever it stands, and a marker outside a statement, with the statement or else the line it stands in.
    let signs = numbers::signs(&lines);
    let mut notes = Notes::default();
    let mut held = |line: usize, text: &str, signs: numbers::Signs| crate::answer::hold(&known, library, path, (line, text), signs, &mut notes).unwrap_or_default();
    for (line, text) in &rec.front.said {
        out.extend(held(*line, text, Default::default()));
    }
    for (line0, text) in parsed.read() {
        out.extend(crate::answer::unclosed(text).map(|reason| Finding { path: path.into(), line: at(line0), rule: "CHK-13", level: Level::Noted, reason }));
    }
    out.extend(block_quotations(&known, path, &rec.body, offset));
    let mut examples = markers::examples_in_blocks(&rec.body);
    for (line0, text) in &parsed.others {
        examples += known.without_examples(text).1;
        out.extend(held(at(*line0), text, signs.get(*line0).copied().unwrap_or_default()));
    }
    // One mark per cited unit.
    for u in &parsed.units {
        let (said, shown) = known.without_examples(&u.text);
        examples += shown;
        let line = at(u.line);
        let before = signs.get(u.line).copied().unwrap_or_default().after(before_on_line(lines.get(u.line).copied().unwrap_or_default(), &u.text));
        let cites: Vec<Cite> = markers::scan(&said).into_iter().flat_map(|(_, _, c)| c).collect();
        for c in cites.iter().filter(|c| c.shown.is_some()) {
            out.push(Finding { path: path.into(), line, rule: "CHK-2", level: Level::Ignored, reason: format!("the status `{}` typed on `{}` is ignored; marks are computed", c.shown.clone().unwrap_or_default(), c.label()) });
        }
        if u.kind == UnitKind::Heading || crate::answer::source_span(&said).is_some() {
            out.extend(crate::answer::hold(&known, library, path, (line, &said), before, &mut notes).unwrap_or_default());
            continue;
        }
        if cites.is_empty() {
            continue;
        }
        let (sources, claims) = cites_of(&cites);
        // The row of a source in a copied page is no statement: its digits are the title's and the address's own.
        let row = lines.get(u.line).is_some_and(|l| markers::norm(l).contains(&u.text) && claims.is_empty() && matches!(&sources[..], [id] if crate::bundle_take::is_source_row(lib, section, id, l)));
        let quotes: Vec<String> = if row { Vec::new() } else { crate::answer::quotations(&markers::strip_markers(&said)) };
        let m = if lib.root.exists() {
            mark(lib, section, &Claim { statement: if row { "" } else { &said }, signs: before, quotes, sources, claims, files: Vec::new(), elsewhere: &[] })
        } else {
            Mark { level: Level::Noted, rule: "CHK-2", reason: "source not captured: the library is empty".into(), material: String::new(), numbers: Vec::new(), quoted: true }
        };
        notes.add(line, &m.numbers);
        // A line that opens with its marker is an entry in a list of sources, not a statement.
        if !m.quoted && markers::scan(&said).first().is_some_and(|(at, ..)| said[..*at].chars().any(char::is_alphanumeric)) {
            notes.no_quote(line);
        }
        if lib.root.exists() && m.level != Level::Failed {
            lib.store_mark(&u.text, &m.material, m.level.as_str());
        }
        let labels: Vec<String> = cites.iter().map(Cite::label).collect();
        out.push(Finding { path: path.into(), line, rule: m.rule, level: m.level, reason: format!("{} [{}]: {}", u.kind.as_str(), labels.join(", "), m.reason) });
    }
    if library::kind_of(&rec.rel).is_none() && lib.root.exists() {
        out.extend(stated_elsewhere(lib, repo, path, rec, &mut notes));
    }
    out.extend(crate::answer::examples_note(path, examples));
    out.extend(figure_consistency(lib, path, rec));
    out.extend(notes.findings(path));
    imported(path, rec, out)
}

/// The keys under which two statements speak of the same thing (CHK-8): a cited claim, or a cited source with the same quoted passage.
fn figure_keys(text: &str) -> Vec<String> {
    let cites: Vec<Cite> = markers::scan(text).into_iter().flat_map(|(_, _, c)| c).collect();
    let quotes: Vec<String> = markers::quotes_of(text).into_iter().map(|(q, _)| loose(&q)).collect();
    let mut keys = Vec::new();
    for c in &cites {
        if c.source {
            for q in &quotes {
                keys.push(format!("{} \u{1f}{}", c.label(), q));
            }
        } else {
            keys.push(c.label());
        }
    }
    keys
}

/// The statements of a document with figures, by key: (line, numbers).
fn figures_of(text: &str, line_offset: usize) -> Vec<(String, usize, Vec<String>)> {
    let parsed = units::parse(text, &Known::default());
    let mut out = Vec::new();
    for u in parsed.units.iter().filter(|u| u.kind != UnitKind::Heading) {
        let nums: Vec<String> = numbers(&u.text).iter().map(|n| loose(n)).collect();
        if nums.is_empty() {
            continue;
        }
        for k in figure_keys(&u.text) {
            out.push((k, u.line + 1 + line_offset, nums.clone()));
        }
    }
    out
}

/// The figures of a document. A finding's conclusion rests on the sources its evidence names, whether or not it says so in place.
fn figures_in(rec: &Record) -> Vec<(String, usize, Vec<String>)> {
    let mut out = figures_of(&rec.body, rec.front.body_line - 1);
    if let Some(conclusion) = rec.front.text("conclusion") {
        let nums: Vec<String> = numbers(conclusion).iter().map(|n| loose(n)).collect();
        let cited: String = markers::markers(&[rec.front.list("evidence"), rec.front.list("corroborates")].concat().join(" ")).iter().map(|c| format!(" [{}]", c.label())).collect();
        for key in figure_keys(&format!("{conclusion}{cited}")) {
            // The usual body repeats the conclusion.
            if !nums.is_empty() && !out.iter().any(|(k, _, n)| *k == key && *n == nums) {
                out.push((key, 1, nums.clone()));
            }
        }
    }
    out
}

/// CHK-8: when another library document cites the same claim or the same source passage and states different numbers, report both
/// places. Different means each side has a number the other lacks; a statement that only adds a figure (a year beside the same count)
/// is not reported. A report, not a failure: two wordings can both be right.
pub(crate) fn figure_consistency(lib: &Library, path: &str, rec: &Record) -> Vec<Finding> {
    let mine = figures_in(rec);
    if mine.is_empty() {
        return Vec::new();
    }
    let me = lib.root.join(path).canonicalize().or_else(|_| std::path::Path::new(path).canonicalize()).ok();
    let mut out = Vec::new();
    for rel in lib.files() {
        if !matches!(library::kind_of(&rel), Some("pages" | "research" | "findings")) || lib.root.join(&rel).canonicalize().ok() == me {
            continue;
        }
        let Some(rec) = lib.read(&rel) else { continue };
        for (key, other_line, other_nums) in figures_in(&rec) {
            for (k, line, nums) in mine.iter().filter(|(k, _, _)| *k == key) {
                let only_mine: Vec<&String> = nums.iter().filter(|n| !other_nums.contains(n)).collect();
                let only_theirs: Vec<&String> = other_nums.iter().filter(|n| !nums.contains(n)).collect();
                if !only_mine.is_empty() && !only_theirs.is_empty() {
                    let what = k.split('\u{1f}').next().unwrap_or(k).trim();
                    out.push(Finding {
                        path: path.into(),
                        line: *line,
                        rule: "CHK-8",
                        level: Level::Noted,
                        reason: format!(
                            "states {} citing `{}`; {}:{} states {} citing the same",
                            only_mine.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "),
                            what,
                            rel,
                            other_line,
                            only_theirs.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
                        ),
                    });
                }
            }
        }
    }
    out
}

/// The checks of one claim file.
pub fn check_claim(lib: &Library, path: &str, rec: &Record) -> Vec<Finding> {
    let mut out = Vec::new();
    typed_marks(path, rec, &mut out);
    let statement = rec.front.text("statement").map(String::from).unwrap_or_else(|| numbers::one_line(&rec.body));
    let sources = rec.front.list("sources");
    if sources.is_empty() {
        out.push(Finding { path: path.into(), line: 1, rule: "CHK-3", level: Level::Failed, reason: "the claim names no source".into() });
        return out;
    }
    let quotes: Vec<String> = rec.front.text("quote").map(|q| vec![q.to_string()]).unwrap_or_default();
    let m = mark(lib, library::section_of(&rec.rel), &Claim { statement: &statement, signs: Default::default(), quotes, sources, claims: Vec::new(), files: Vec::new(), elsewhere: &[] });
    if m.level != Level::Failed {
        lib.store_mark(&statement, &m.material, m.level.as_str());
    }
    out.push(Finding { path: path.into(), line: 1, rule: m.rule, level: m.level, reason: m.reason });
    let mut notes = Notes::default();
    notes.add(1, &m.numbers);
    if !m.quoted {
        notes.no_quote(1);
    }
    out.extend(notes.findings(path));
    out
}

/// The check of one source file: whether it can be cited (CHK-3, CAP-6).
pub fn check_source(lib: &Library, path: &str, rec: &Record) -> Vec<Finding> {
    let mut out = Vec::new();
    typed_marks(path, rec, &mut out);
    let (level, rule, reason) = match lib.citable(rec) {
        Ok(_) if rec.front.text("handed_over") == Some("yes") => (Level::Checked, "CHK-3", "the source has citable captured text, handed over with its address and not fetched by `capture`".to_string()),
        Ok(_) => (Level::Checked, "CHK-3", "the source has citable captured text".to_string()),
        Err(Captured::Missing) => (Level::Noted, "CHK-2", "no captured text on this machine".to_string()),
        Err(Captured::NoHash) => (Level::Noted, "CHK-2", "the record names no captured text".to_string()),
        Err(Captured::Altered) => (Level::Failed, "CHK-3", "the captured text does not match its hash".to_string()),
        Err(Captured::Failed(why)) => (Level::Failed, "CHK-3", format!("cannot be cited: {}", why)),
        Err(Captured::Text(_)) => (Level::Noted, "CHK-2", String::new()),
    };
    out.push(Finding { path: path.into(), line: 1, rule, level, reason });
    imported(path, rec, out)
}

/// What each bracket of a finding points at. A marker that names several records is parted, as on a page.
pub(crate) fn evidence_pointers(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        rest = &rest[open + 1..];
        let Some(close) = rest.find(']') else { break };
        let inner = rest[..close].trim();
        if inner.starts_with("s-") && inner.contains([',', ';']) && markers::marker(&format!("[{inner}]")).is_some() {
            out.extend(inner.split([',', ';']).map(str::trim));
        } else if inner.starts_with("s-") || inner.to_ascii_lowercase().starts_with("source:") {
            out.push(inner);
        }
        rest = &rest[close + 1..];
    }
    out
}

type Told = (Level, &'static str, String);
const NOT_READ: &str = "not read here:";

/// The lines of a file that a pointer names, and the whole file, from the project's folder or as a library path.
fn pointed(lib: &Library, repo: &Path, place: &crate::answer::Place) -> Option<(Text, Vec<String>, Vec<String>)> {
    let (path, start, end) = place;
    crate::answer::lines_at(repo, &(crate::answer::clean_path(path), *start, *end)).or_else(|| crate::answer::lines_at(&lib.root, place).filter(|_| library_file(lib, path)))
}

/// CHK-3, CHK-4 and CHK-6 for one statement of a finding, against everything it names together: each number or quotation needs one of
/// its sources, not all of them. A number is told and not failed when a file is among them (CHK-13): authors rightly work numbers out,
/// and a measurement of our own stands there as raw results.
fn statement_marks(lib: &Library, repo: &Path, rel: &str, (statement, signs): (&str, numbers::Signs), pointers: &[String], line: usize, notes: &mut Notes) -> Vec<Told> {
    let section = library::section_of(rel);
    let statement = &Known { roots: vec![repo, &lib.root], library: Some(lib), section }.without_examples(statement).0;
    let mut out: Vec<Told> = Vec::new();
    let mut sources: Vec<(Option<String>, String)> = Vec::new();
    let mut add = |section: Option<&str>, id: &str| {
        let one = (section.map(String::from), id.to_string());
        if !sources.contains(&one) {
            sources.push(one);
        }
    };
    let mut texts: Vec<Arc<Body>> = Vec::new();
    let (mut near, mut whole): (Vec<Vec<String>>, Vec<Vec<String>>) = Default::default();
    let (mut read, mut quoted): (Vec<Text>, bool) = (Vec::new(), false);
    let mut unread: Vec<String> = Vec::new();
    for pointer in pointers {
        if let Some(id) = pointer.strip_prefix("s-") {
            add(section, id.split('#').next().unwrap_or(id));
        } else if let Some((_, value)) = pointer.split_once(':') {
            for (src, place) in ground::parts(repo, &crate::operators_words::as_lines(lib, section.unwrap_or(&lib.current), value)) {
                if let Some(id) = src.strip_prefix("s-").map(|id| id.split('#').next().unwrap_or(id)).filter(|id| lib.source_for(section, id).is_some()) {
                    add(section, id);
                    continue;
                }
                // A document named whole is held to its text as a capture keeps it, which for a PDF is not the file's own bytes.
                if let Some(text) = document(lib, repo, &src).filter(|_| place.is_none()).and_then(|f| crate::capture::text_of(&f).ok()) {
                    let text: Arc<Body> = Arc::new(text.into());
                    read.push(Text::held(src, text.clone()));
                    texts.push(text);
                    continue;
                }
                match place.and_then(|place| pointed(lib, repo, &place)) {
                    Some((text, lines, all)) => {
                        read.push(text);
                        near.push(lines);
                        whole.push(all);
                    }
                    None => unread.push(src),
                }
            }
        }
    }
    for cite in markers::markers(statement) {
        if cite.source {
            add(section, &cite.id);
            continue;
        }
        let bare = cite.id.trim_start_matches("c-");
        let Some(claim) = lib.claim_for(section, bare) else {
            out.push((Level::Failed, "CHK-3", format!("`c-{bare}` names no claim in the library")));
            continue;
        };
        let of = library::section_of(&claim.rel).or(section);
        claim.front.list("sources").iter().for_each(|id| add(of, id));
        if let Some(q) = claim.front.text("quote") {
            quoted = true;
            read.push(Text::quote(q));
            texts.push(Arc::new(q.into()));
        }
    }
    for (of, id) in &sources {
        match source_text(lib, of.as_deref(), id) {
            Ok(Some(text)) => {
                read.push(Text::held(format!("s-{id}"), text.clone()));
                texts.push(text);
            }
            Ok(None) => unread.push(format!("s-{id}")),
            Err(m) => out.push((m.level, m.rule, m.reason)),
        }
    }
    let files = !whole.is_empty();
    // What cannot be read here may hold the words, so nothing is failed for want of them.
    let level = if unread.is_empty() { Level::Failed } else { Level::Noted };
    let quotes = crate::answer::quotations(&markers::strip_markers(statement));
    for q in &quotes {
        let (words, plain) = (loose(q), crate::answer::norm(q));
        let words = words.trim_end_matches([',', '.', ';']);
        let plain = plain.trim_end_matches([',', '.', ';']);
        if texts.iter().any(|t| t.loose().0.contains(words)) || near.iter().chain(&texts.iter().map(|t| vec![t.text.clone()]).collect::<Vec<_>>()).any(|l| crate::answer::holds_quote(l, plain)) {
            read.push(Text::quote(q));
            continue;
        }
        if whole.iter().any(|l| crate::answer::holds_quote(l, plain)) {
            out.push((Level::Noted, "CHK-4", format!("the quote stands elsewhere in a cited file, not in the lines the evidence names: {}", markers::short(q))));
        } else {
            out.push((level, "CHK-4", format!("the quotation is in nothing the finding cites: {}", markers::short(q))));
        }
    }
    let numbers = numbers::read(statement, signs, &read);
    if let Some((missing, why)) = numbers::said(&numbers, if unread.is_empty() { "what this cites" } else { "what could be read here" }).filter(|_| !read.is_empty() || !unread.is_empty()) {
        out.push((if files || !missing { Level::Noted } else { level }, "CHK-6", why));
    }
    notes.add(line, &numbers);
    if !quoted && quotes.is_empty() {
        notes.no_quote(line);
    }
    if !unread.is_empty() {
        unread.dedup();
        out.push((Level::Noted, "CHK-2", format!("{NOT_READ} {}", unread.join(", "))));
    }
    out
}

fn has_substantive_hypothesis(text: &str) -> bool {
    let mut without_pointers = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        without_pointers.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find(']') else {
            without_pointers.push_str(&rest[open..]);
            rest = "";
            break;
        };
        let inner = after_open[..close].trim();
        if !(inner.starts_with("s-") || inner.to_ascii_lowercase().starts_with("source:")) {
            without_pointers.push_str(&rest[open..open + close + 2]);
        }
        rest = &after_open[close + 1..];
    }
    without_pointers.push_str(rest);
    // Three letters or digits make a word; two do in a script of syllables or of whole words, such as Chinese, Japanese, Korean or Thai.
    let dense = |c: char| matches!(c, '\u{ac00}'..='\u{d7a3}' | '\u{0e00}'..='\u{0eff}' | '\u{1000}'..='\u{109f}' | '\u{1780}'..='\u{17ff}' | '\u{3040}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{20000}'..='\u{3ffff}');
    // An ASCII sign parts words; another one, such as a vowel sign, may stand inside a word.
    without_pointers.split(|c: char| c.is_whitespace() || (c.is_ascii() && !c.is_ascii_alphanumeric())).any(|word| {
        let letters = || word.chars().filter(|c| c.is_alphanumeric());
        letters().count() >= 3 || letters().filter(|c| dense(*c)).count() >= 2
    })
}

pub(crate) fn file_pointer_exists(root: &Path, pointer: &str) -> bool {
    let Some((rel, start, end)) = crate::answer::pointer(pointer) else {
        return false;
    };
    crate::answer::file_lines(root, &rel).is_some_and(|lines| start >= 1 && start <= end && end <= lines.len())
}

/// Whether a pointer such as `projects/<id>/research/<file>.md#L8` names lines of a library file this project may read (LIB-3).
pub(crate) fn library_pointer_exists(lib: &Library, pointer: &str) -> bool {
    let Some((rel, ..)) = crate::answer::pointer(pointer) else {
        return false;
    };
    library_file(lib, &rel) && file_pointer_exists(&lib.root, pointer)
}

/// Whether this is a path in the library that this project may read.
pub(crate) fn library_file(lib: &Library, rel: &str) -> bool {
    // The real path decides, so neither `..` nor a link reaches a separate project.
    let real = match (lib.root.canonicalize(), lib.root.join(rel).canonicalize()) {
        (Ok(root), Ok(file)) => file.strip_prefix(&root).ok().and_then(|p| p.to_str().map(String::from)),
        _ => None,
    };
    real.is_some_and(|rel| lib.allows(&rel) || rel == crate::decisions::FILE || ground::is_test_output(lib, &rel))
}

/// The same for `s-<source>`, alone or with lines of its captured text.
fn source_errors(lib: &Library, section: Option<&str>, pointer: &str) -> Vec<String> {
    let Some((name, lines)) = markers::with_lines(pointer) else { return vec![format!("`{pointer}` names no lines: write them as `s-<source>#L10-L20`")] };
    let id = &name[2..];
    let Some(src) = lib.source_for(section, id) else { return vec![format!("`s-{id}` names no source in the library")] };
    match lib.citable(&src) {
        Err(Captured::Failed(why)) => vec![format!("`s-{id}` cannot be cited: {why}")],
        Err(Captured::Altered) => vec![format!("the captured text of `s-{id}` does not match its hash")],
        Ok(text) => {
            let of = text.lines().count();
            lines.filter(|(_, to)| *to > of).map(|_| format!("`{pointer}` names lines that are not there: the text of `s-{id}` has {of} lines")).into_iter().collect()
        }
        _ => vec![],
    }
}

/// Why an evidence pointer names nothing that can be cited: a source, lines of a file, a document of the project by its path, a commit or
/// the output of `test` (LIB-10, LIB-27). None when it does.
pub(crate) fn pointer_errors(lib: &Library, repo: &Path, section: Option<&str>, pointer: &str) -> Vec<String> {
    if pointer.starts_with("s-") {
        return source_errors(lib, section, pointer);
    }
    let Some((_, value)) = pointer.split_once(':') else {
        return vec![format!("`{pointer}` is no evidence pointer: name the sources it rests on")];
    };
    let mut out = Vec::new();
    for (src, place) in ground::parts(repo, value) {
        let whole = place.is_none();
        if src.starts_with("s-") && lib.source_for(section, src.split('#').next().unwrap_or_default().trim_start_matches("s-")).is_some() {
            out.extend(source_errors(lib, section, &src));
            continue;
        }
        if let Some(found) = crate::operators_words::find(lib, section.unwrap_or(&lib.current), &src).filter(|_| whole) {
            out.extend(found.err());
            continue;
        }
        let value = place.map_or(src.clone(), |(path, start, end)| format!("{path}#L{start}-L{end}"));
        if file_pointer_exists(repo, &value) || library_pointer_exists(lib, &value) || (whole && names_a_whole(lib, repo, &src)) {
            continue;
        }
        let code = whole && document(lib, repo, &src).is_none() && library::path_in(repo, &repo.join(crate::answer::clean_path(&src))).is_some_and(|rel| repo.join(rel).is_file());
        if let Some(why) = ground::not_asked(repo, &src) {
            out.push(format!("{src}: {why}"));
            continue;
        }
        out.push(match code {
            true => format!("`{src}` is code: name the lines this rests on, as `{src}#L1-L9`"),
            false => format!("`{src}` does not resolve inside {} or as a library path (`projects/<id>/...`)", repo.display()),
        });
    }
    out
}

/// A document of the project, named by its path alone.
fn document(lib: &Library, repo: &Path, src: &str) -> Option<std::path::PathBuf> {
    let rel = library::path_in(repo, &repo.join(crate::answer::clean_path(src)))?;
    let file = repo.join(&rel);
    (file.is_file() && (ground::is_document(&file) || crate::made::Made::read(lib, &lib.current).is_prose(&rel))).then_some(file)
}

/// Whether this names a document of the project, a commit or an output of `test`, each whole.
pub(crate) fn names_a_whole(lib: &Library, repo: &Path, src: &str) -> bool {
    document(lib, repo, src).is_some() || ground::is_commit(repo, src) || ground::is_test_output(lib, src)
}

/// The checks of one finding file (LIB-10): its record fields and every evidence pointer.
///
/// Its conclusion is held to the evidence, and each line of its body that cites something to what it cites.
pub fn check_finding(lib: &Library, repo: &Path, path: &str, rec: &Record) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut fail = |reason: String| out.push(Finding { path: path.into(), line: 1, rule: "LIB-10", level: Level::Failed, reason });
    if rec.front.text("question").is_none() {
        fail("the finding has no `question`".into());
    }
    if rec.front.text("conclusion").is_none() {
        fail("the finding has no `conclusion`".into());
    }
    if !matches!(rec.front.text("status"), Some("confirmed" | "likely" | "ruled_out" | "open")) {
        fail("status must be one of confirmed, likely, ruled_out or open".into());
    }

    let evidence = rec.front.list("evidence");
    if evidence.is_empty() {
        fail("the finding has no `evidence` pointers".into());
    }
    let (backed, ruled_out) = (rec.front.list("corroborates"), rec.front.list("ruled_out"));
    let mut pointer_count = 0usize;
    for (kind, entries) in [("evidence", evidence.as_slice()), ("corroborating source", backed.as_slice()), ("ruled-out hypothesis", ruled_out.as_slice())] {
        for (i, entry) in entries.iter().enumerate() {
            let pointers = evidence_pointers(entry);
            if pointers.is_empty() {
                fail(format!("{} {} has no evidence pointer", kind, i + 1));
                continue;
            }
            if kind == "ruled-out hypothesis" && !has_substantive_hypothesis(entry) {
                fail(format!("ruled-out hypothesis {} has no substantive hypothesis text", i + 1));
            }
            pointer_count += pointers.len();
            let section = library::section_of(&rec.rel);
            for pointer in pointers {
                pointer_errors(lib, repo, section, pointer).into_iter().for_each(&mut fail);
            }
        }
    }
    let sound = out.is_empty();
    let evidence: Vec<String> = evidence.iter().chain(&backed).flat_map(|e| evidence_pointers(e)).map(String::from).collect();
    let conclusion = rec.front.text("conclusion").unwrap_or_default();
    // An evidence pointer that names nothing has been said above.
    let said = |t: &Told| t.2.starts_with(NOT_READ) && evidence.iter().all(|e| !e.starts_with("s-")) || out.iter().any(|f| f.reason == t.2);
    let mut notes = Notes::default();
    let mut told: Vec<(usize, Told)> = statement_marks(lib, repo, &rec.rel, (conclusion, Default::default()), &evidence, 1, &mut notes).into_iter().filter(|t| !said(t)).map(|t| (1, t)).collect();
    let known = Known { roots: vec![repo, &lib.root], library: Some(lib), section: library::section_of(&rec.rel) };
    let blocks = markers::code_blocks(&rec.body);
    let lines: Vec<&str> = rec.body.lines().collect();
    let signs = numbers::signs(&lines);
    for (i, line) in lines.iter().enumerate().filter(|(i, _)| !blocks.iter().any(|b| (b.first..=b.last).contains(i))) {
        let line = known.without_examples(line).0;
        let line = line.as_str();
        let own = evidence_pointers(line);
        // The usual body repeats the conclusion, which was looked at with all of the evidence.
        if line == conclusion || line.strip_prefix("# ") == Some(conclusion) || (own.is_empty() && markers::markers(line).is_empty()) {
            continue;
        }
        let own: Vec<String> = own.into_iter().map(String::from).collect();
        let at = i + rec.front.body_line;
        told.extend(statement_marks(lib, repo, &rec.rel, (line, signs[i]), &own, at, &mut notes).into_iter().map(|t| (at, t)));
    }
    out.extend(told.into_iter().map(|(line, (level, rule, reason))| Finding { path: path.into(), line, rule, level, reason }));
    out.extend(figure_consistency(lib, path, rec));
    if sound {
        out.push(Finding { path: path.into(), line: 1, rule: "LIB-10", level: Level::Checked, reason: format!("finding has a question, conclusion, valid status, and {} evidence pointers that resolve", pointer_count) });
    }
    out.extend(notes.findings(path));
    imported(path, rec, out)
}

/// Check one library file, by the folder it is in.
pub fn check_library_file(lib: &Library, repo: &Path, rel: &str) -> Result<Vec<Finding>, String> {
    let rec = lib.read(rel).ok_or_else(|| format!("cannot read {}", rel))?;
    let kind = library::kind_of(rel);
    let mut out = match kind {
        Some("sources") => check_source(lib, rel, &rec),
        Some("claims") => check_claim(lib, rel, &rec),
        Some("findings") => check_finding(lib, repo, rel, &rec),
        _ => {
            let base = lib.root.join(rel).parent().map(|p| p.to_path_buf()).unwrap_or_else(|| lib.root.clone());
            check_page(lib, repo, library::section_of(rel), rel, &base, &rec)
        }
    };
    // A day that has passed says nothing about the record itself, so it changes neither the verdict nor the exit code (LIB-10).
    if let Some(day) = rec.last_day().filter(|day| matches!(kind, Some("claims" | "findings")) && !matches!(day, library::LastDay::Holds(_))) {
        out.push(Finding { path: rel.into(), line: 1, rule: "LIB-10", level: Level::Note, reason: day.to_string() });
    }
    Ok(out)
}

/// The verdict detail, the fixed verdict word (C3) and the exit code for a set of findings (CHK-9).
pub fn verdict(findings: &[Finding]) -> (String, &'static str, i32) {
    let count = |l: Level| findings.iter().filter(|f| f.level == l).count();
    let (failed, noted, checked, ignored) = (count(Level::Failed), count(Level::Noted), count(Level::Checked), count(Level::Ignored));
    let mut v = format!("{} failed, {} noted, {} checked", failed, noted, checked);
    if ignored > 0 {
        v.push_str(&format!(", {} typed marks ignored", ignored));
    }
    let word = if failed > 0 {
        "failed"
    } else if noted > 0 {
        "noted"
    } else {
        "ok"
    };
    (v, word, if failed > 0 { 1 } else { 0 })
}
