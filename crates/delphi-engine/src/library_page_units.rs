//! The one parsed form of a topic page (`specs/144` §2.2; slice A).
//!
//! Code parses a draft once into **units**: a heading, a sentence of body prose, a list item, a table row, a figure caption or a
//! `Key terms` line. The same parse is what the page renders and what the validator judges ([`parse`]): the units are listed by number
//! in the validator's contract, and every unit but a heading carries at least one citation marker of its own. A marker covers only the
//! unit it ends.
//!
//! **What carries no marker, by a code test:** headings; the `Contents` and `See also` sections and the hatnote, which code writes
//! ([`strip_code_written`] takes a draft's own copies out, [`code_written`] writes them); and a lead-in ending in `:` that is on the
//! fixed list [`LEAD_INS`]. Any other lead-in is a sentence and needs a marker (`a lead-in that states a fact`); without one, the
//! deletion pass cuts it when every item of its list carries a marker (`specs/144` §12 item 3), and otherwise it fails.
//!
//! **What the parse cannot place** fails (`a construct the page check cannot read`): raw HTML, an image with a descriptive text, a
//! footnote, a fenced block. Search pages are not parsed: they keep `specs/057` as it is.

use super::page_check::{markers, strip_markers};

/// The lead-ins that state nothing and carry no marker, compared lowercase with spaces collapsed and emphasis removed.
pub const LEAD_INS: [&str; 24] = [
    "the main approaches are:",
    "it has these parts:",
    "it has these main parts:",
    "the main parts are:",
    "the parts are:",
    "these include:",
    "they include:",
    "it includes:",
    "examples include:",
    "for example:",
    "the steps are:",
    "the main steps are:",
    "the stages are:",
    "the main kinds are:",
    "the main types are:",
    "the kinds are:",
    "the types are:",
    "the options are:",
    "the main options are:",
    "the components are:",
    "the main components are:",
    "the main differences are:",
    "in summary:",
    "the following:",
];

/// How the check names a construct the parse cannot place in a unit class.
pub const UNREADABLE: &str = "a construct the page check cannot read";
/// How the check names a unit that needs a marker and has none.
pub const NO_CITATION: &str = "a statement with no citation";
/// How the check names a lead-in not on [`LEAD_INS`] with no marker.
pub const LEAD_IN_FACT: &str = "a lead-in that states a fact";

/// The sections code writes on a topic page, never the writer (§2.2 item 1), and the daemon's own.
pub const CODE_SECTIONS: [&str; 5] = ["Contents", "See also", "Open questions", "Contested", "Unchecked"];

/// The longest image text that is a label, not a description, in words.
pub const IMAGE_LABEL_WORDS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitKind {
    Heading,
    Sentence,
    Item,
    Row,
    Caption,
    KeyTerm,
}

impl UnitKind {
    pub fn as_str(self) -> &'static str {
        match self {
            UnitKind::Heading => "heading",
            UnitKind::Sentence => "sentence",
            UnitKind::Item => "list item",
            UnitKind::Row => "table row",
            UnitKind::Caption => "caption",
            UnitKind::KeyTerm => "key term",
        }
    }
}

/// One unit of a parsed page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    /// From 1, in page order.
    pub n: usize,
    pub kind: UnitKind,
    /// The unit as the page renders it, markers included, on one line.
    pub text: String,
    /// The labels of the unit's own markers.
    pub cites: Vec<String>,
    /// The number of the heading the unit sits under (0: the lead, before any `## `).
    pub section: usize,
}

impl Unit {
    /// The unit's words without its markers or Markdown emphasis.
    pub fn plain(&self) -> String {
        norm(&strip_markers(&self.text).replace(['*', '`'], "").trim_start_matches('#').replace("  ", " "))
    }
}

/// A parse: the units, and what the check refuses in the draft.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parsed {
    pub units: Vec<Unit>,
    pub findings: Vec<String>,
    /// What failed the marker rule or could not be read, one by one, with the whole text (`specs/144` §10 item 1).
    pub failing: Vec<Failing>,
    /// The paragraphs of prose and the list items, by their lines in the body: what the deletion pass may cut ([`drop_uncited`]).
    pub blocks: Vec<Block>,
}

/// A unit that fails the marker rule, or a construct the parse cannot read (no unit: `n` is `None`, and `after` is the unit before it).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failing {
    pub n: Option<usize>,
    pub after: usize,
    /// The finding's name, with what the construct is when it cannot be read.
    pub what: String,
    /// The whole unit or line, not cut short.
    pub text: String,
}

/// A part of the body the deletion pass looks at, by its lines `[start, end)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A paragraph of prose: each sentence, its unit number (none for a lead-in on the fixed list) and whether code may delete it (it
    /// has no marker and is not a lead-in).
    Prose { lines: (usize, usize), quote: bool, sentences: Vec<(String, Option<usize>, bool)> },
    /// A list item or a `Key terms` line, with its unit number and whether it has no marker.
    Item { lines: (usize, usize), n: usize, uncited: bool },
}

fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let t = line.trim_start();
    let hashes = t.chars().take_while(|c| *c == '#').count();
    (hashes > 0 && hashes <= 6 && t[hashes..].starts_with(' ')).then(|| (hashes, t[hashes..].trim()))
}

fn code_section(name: &str) -> bool {
    CODE_SECTIONS.iter().any(|c| c.eq_ignore_ascii_case(name.trim()))
}

/// An italic one-line pointer to another page (`> *This page is about X. For Y, see [Y](page:y).*`).
pub fn is_hatnote(line: &str) -> bool {
    line.trim_start().strip_prefix('>').map(str::trim).is_some_and(|q| q.len() > 2 && q.starts_with('*') && q.ends_with('*') && q.contains("](page:"))
}

/// A draft without the parts code writes: its own hatnote and its own `Contents` and `See also` sections (and any of the daemon's).
pub fn strip_code_written(body: &str) -> String {
    // A frontmatter block the writer put first: the daemon writes the page's own, so the draft's is no part of the page.
    let body = match body.trim_start().strip_prefix("---\n").and_then(|r| r.split_once("\n---\n")) {
        Some((_, rest)) => rest,
        None => body,
    };
    let mut out: Vec<&str> = Vec::new();
    let mut skip_level: Option<usize> = None;
    let mut fence = false;
    for l in body.lines() {
        if l.trim_start().starts_with("```") {
            fence = !fence;
        }
        if !fence {
            if let Some((level, name)) = heading(l) {
                if skip_level.is_some_and(|s| level <= s) {
                    skip_level = None;
                }
                if level >= 2 && code_section(name) {
                    skip_level = Some(level);
                    continue;
                }
            }
        }
        if skip_level.is_some() || (!fence && is_hatnote(l)) {
            continue;
        }
        out.push(l);
    }
    let s = out.join("\n");
    let mut t = s.trim().to_string();
    while t.contains("\n\n\n") {
        t = t.replace("\n\n\n", "\n\n");
    }
    t + "\n"
}

/// The parts code writes on a topic page (§2.2 item 1): the hatnote under the title, `## Contents` after the lead when there are two or
/// more `## ` sections, and `## See also` last, from `see_also` (slug, title). `body` is a parsed draft without them.
pub fn code_written(body: &str, hatnote: Option<&str>, see_also: &[(String, String)]) -> String {
    let lines: Vec<&str> = body.lines().collect();
    let sections: Vec<&str> = lines.iter().filter_map(|l| heading(l).filter(|(lv, _)| *lv == 2).map(|(_, n)| n)).collect();
    let mut out = String::new();
    let mut put_hat = hatnote.is_some();
    let mut put_contents = sections.len() >= 2;
    for (i, l) in lines.iter().enumerate() {
        if put_contents && heading(l).is_some_and(|(lv, _)| lv == 2) {
            out.push_str("## Contents\n\n");
            for (k, s) in sections.iter().enumerate() {
                out.push_str(&format!("{}. [{}](#{})\n", k + 1, s.replace(['[', ']'], ""), super::page_check::slug_of(s)));
            }
            out.push('\n');
            put_contents = false;
        }
        out.push_str(l);
        out.push('\n');
        if put_hat && i == 0 && heading(l).is_some_and(|(lv, _)| lv == 1) {
            out.push_str(&format!("\n> *{}*\n", hatnote.unwrap_or_default()));
            put_hat = false;
        }
    }
    if put_hat {
        out = format!("> *{}*\n\n{}", hatnote.unwrap_or_default(), out);
    }
    if !see_also.is_empty() {
        out = out.trim_end().to_string();
        out.push_str("\n\n## See also\n\n");
        for (slug, title) in see_also {
            out.push_str(&format!("- [{}](page:{})\n", title.replace(['[', ']', '\n'], ""), slug));
        }
    }
    out
}

const ABBREVIATIONS: [&str; 16] = ["e.g.", "i.e.", "etc.", "vs.", "cf.", "al.", "dr.", "mr.", "mrs.", "ms.", "no.", "fig.", "approx.", "st.", "inc.", "ltd."];

/// The sentences of a run of prose, each with the markers that follow its end. A sentence ends at `.`, `!` or `?` (after any closing
/// quotation mark, bracket or emphasis and any markers) where a space and a capital, a digit, a quotation mark or emphasis follow, or at
/// the end. A known abbreviation or a single capital letter before the stop does not end one.
pub fn sentences(text: &str) -> Vec<String> {
    let text = norm(text);
    let spans = super::page_check::marker_spans(&text);
    let in_marker = |i: usize| spans.iter().any(|(s, e)| i >= *s && i < *e);
    let b: Vec<(usize, char)> = text.char_indices().collect();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut k = 0usize;
    while k < b.len() {
        let (i, c) = b[k];
        if matches!(c, '.' | '!' | '?') && !in_marker(i) {
            let word_start = text[..i].rfind(' ').map_or(0, |p| p + 1);
            let word = text[word_start..=i].to_lowercase();
            let single = word.trim_start_matches(['(', '"', '“', '*']).chars().count() == 2 && word.chars().next().is_some_and(|c| c.is_alphabetic());
            let bare = word.trim_start_matches(['(', '"', '“', '*']);
            let abbreviation = c == '.' && (ABBREVIATIONS.contains(&bare) || single);
            if !abbreviation {
                // Past the closers and any markers.
                let mut j = i + c.len_utf8();
                loop {
                    let rest = &text[j..];
                    if let Some(ch) = rest.chars().next().filter(|ch| matches!(ch, '"' | '”' | '’' | ')' | '*' | '_')) {
                        j += ch.len_utf8();
                        continue;
                    }
                    let trimmed = rest.trim_start();
                    let ws = rest.len() - trimmed.len();
                    if let Some((_, e)) = spans.iter().find(|(s, _)| *s == j + ws) {
                        j = *e;
                        continue;
                    }
                    break;
                }
                let rest = &text[j..];
                let next = rest.trim_start().chars().next();
                let boundary = match next {
                    None => true,
                    Some(n) => rest.starts_with(' ') && (n.is_uppercase() || n.is_ascii_digit() || matches!(n, '"' | '“' | '*' | '(' | '[' | '_')),
                };
                if boundary {
                    out.push(text[start..j].trim().to_string());
                    start = j;
                    while k < b.len() && b[k].0 < j {
                        k += 1;
                    }
                    continue;
                }
            }
        }
        k += 1;
    }
    if start < text.len() && !text[start..].trim().is_empty() {
        out.push(text[start..].trim().to_string());
    }
    out.retain(|s| !s.is_empty());
    out
}

fn list_item(line: &str) -> Option<&str> {
    let t = line.trim_start();
    if let Some(r) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")).or_else(|| t.strip_prefix("+ ")) {
        return Some(r.trim());
    }
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    (digits > 0).then(|| t[digits..].strip_prefix(". ").or_else(|| t[digits..].strip_prefix(") "))).flatten().map(str::trim)
}

fn table_line(line: &str) -> bool {
    line.trim_start().starts_with('|')
}

fn separator_row(l: &str) -> bool {
    let t = l.trim();
    t.starts_with('|') && t.contains('-') && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

/// Raw HTML: a tag or a comment.
fn has_html(s: &str) -> bool {
    let b = s.as_bytes();
    (0..b.len()).any(|i| b[i] == b'<' && b.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic() || *c == b'/' || *c == b'!'))
}

/// The image of a line that is only an image: (its text, its target).
fn image_line(line: &str) -> Option<(&str, &str)> {
    let t = line.trim();
    let r = t.strip_prefix("![")?;
    let (alt, rest) = r.split_once("](")?;
    let target = rest.strip_suffix(')')?;
    (!target.contains(')')).then_some((alt, target))
}

/// Does a lead-in, without its markers and emphasis, match one of [`LEAD_INS`]?
pub fn fixed_lead_in(sentence: &str) -> bool {
    let t = norm(&strip_markers(sentence).replace(['*', '_'], "")).to_lowercase();
    LEAD_INS.contains(&t.as_str())
}

/// Parse a topic page's body (a draft without the parts code writes) into its units, with what the check refuses.
pub fn parse(body: &str) -> Parsed {
    parse_with(body, true)
}

/// Does every item of the list that starts at `lines[from..]` (after any blank lines) carry a marker? `false` when no list follows.
fn list_all_cited(lines: &[&str], from: usize) -> bool {
    let mut i = from;
    let mut items = 0usize;
    loop {
        while i < lines.len() && lines[i].trim().is_empty() {
            i += 1;
        }
        let Some(item) = lines.get(i).and_then(|l| list_item(l)) else { break };
        let mut text = item.to_string();
        i += 1;
        while i < lines.len() && !lines[i].trim().is_empty() && lines[i].starts_with([' ', '\t']) && list_item(lines[i]).is_none() {
            text.push(' ');
            text.push_str(lines[i].trim());
            i += 1;
        }
        if markers(&text).is_empty() {
            return false;
        }
        items += 1;
    }
    items > 0
}

/// [`parse`], with whether an unmarked lead-in not on the fixed list over a fully cited list may be deleted (`specs/144` §12 item 3).
/// The deletion pass's later rounds pass `false`: a lead-in whose list had an uncited item fails, even once that item is cut.
fn parse_with(body: &str, lead_ins_deletable: bool) -> Parsed {
    let mut p = Parsed::default();
    let mut section = 0usize;
    let mut in_key_terms = false;
    let mut skip_level: Option<usize> = None;
    let lines: Vec<&str> = body.lines().collect();
    let mut i = 0usize;
    let push = |p: &mut Parsed, kind: UnitKind, text: &str, section: usize| -> usize {
        let text = norm(text);
        let n = p.units.len() + 1;
        let cites: Vec<String> = markers(&text).iter().map(|c| c.label()).collect();
        if kind != UnitKind::Heading && cites.is_empty() {
            p.findings.push(format!("{}: {}", NO_CITATION, super::page_check::short(&text)));
            p.failing.push(Failing { n: Some(n), after: n - 1, what: NO_CITATION.into(), text: text.clone() });
        }
        p.units.push(Unit { n, kind, text, cites, section });
        n
    };
    let unreadable = |p: &mut Parsed, what: &str, line: &str| {
        p.findings.push(format!("{} ({}): {}", UNREADABLE, what, super::page_check::short(line.trim())));
        p.failing.push(Failing { n: None, after: p.units.len(), what: format!("{} ({})", UNREADABLE, what), text: norm(line) });
    };
    while i < lines.len() {
        let l = lines[i];
        let t = l.trim();
        // A blank line, or a thematic break (`---`, `***`, `___`), states nothing.
        if t.is_empty() || (t.len() >= 3 && (t.chars().all(|c| c == '-') || t.chars().all(|c| c == '*') || t.chars().all(|c| c == '_'))) {
            i += 1;
            continue;
        }
        if t.starts_with("```") {
            unreadable(&mut p, "a fenced block", t);
            i += 1;
            while i < lines.len() && !lines[i].trim().starts_with("```") {
                i += 1;
            }
            i += 1;
            continue;
        }
        if let Some((level, name)) = heading(l) {
            if skip_level.is_some_and(|s| level <= s) {
                skip_level = None;
            }
            if level >= 2 && code_section(name) {
                skip_level = Some(level);
                i += 1;
                continue;
            }
            if skip_level.is_none() {
                in_key_terms = name.eq_ignore_ascii_case(super::topics::KEY_TERMS);
                section = push(&mut p, UnitKind::Heading, t, 0);
                if has_html(t) {
                    unreadable(&mut p, "raw HTML", t);
                }
            }
            i += 1;
            continue;
        }
        if skip_level.is_some() || is_hatnote(l) {
            i += 1;
            continue;
        }
        if has_html(t) {
            unreadable(&mut p, "raw HTML", t);
            i += 1;
            continue;
        }
        if t.contains("[^") {
            unreadable(&mut p, "a footnote", t);
            i += 1;
            continue;
        }
        if let Some((alt, _)) = image_line(t) {
            let words = alt.split_whitespace().count();
            if words > IMAGE_LABEL_WORDS || alt.contains(['.', '!', '?', ';']) {
                unreadable(&mut p, "an image with a descriptive text", t);
            }
            i += 1;
            continue;
        }
        if t.contains("![") {
            unreadable(&mut p, "an image inside text", t);
            i += 1;
            continue;
        }
        // A caption: an italic line under an image, or one that starts `*Figure` or `*Table`.
        let after_image = i > 0 && image_line(lines[i - 1].trim()).is_some();
        if t.len() > 2 && t.starts_with('*') && !t.starts_with("**") && t.ends_with(['*', ']', '.']) && (after_image || t.starts_with("*Figure") || t.starts_with("*Table")) {
            push(&mut p, UnitKind::Caption, t, section);
            i += 1;
            continue;
        }
        if table_line(t) {
            let start = i;
            while i < lines.len() && table_line(lines[i]) {
                i += 1;
            }
            let rows = &lines[start..i];
            let header = rows.get(1).is_some_and(|r| separator_row(r));
            for (k, r) in rows.iter().enumerate() {
                if separator_row(r) || (header && k == 0) {
                    continue;
                }
                push(&mut p, UnitKind::Row, r, section);
            }
            continue;
        }
        if let Some(item) = list_item(l) {
            let mut text = item.to_string();
            let start = i;
            i += 1;
            // Continuation lines of the item: indented, not blank, not another item.
            while i < lines.len() && !lines[i].trim().is_empty() && lines[i].starts_with([' ', '\t']) && list_item(lines[i]).is_none() {
                text.push(' ');
                text.push_str(lines[i].trim());
                i += 1;
            }
            let n = push(&mut p, if in_key_terms { UnitKind::KeyTerm } else { UnitKind::Item }, &text, section);
            let uncited = p.units[n - 1].cites.is_empty();
            p.blocks.push(Block::Item { lines: (start, i), n, uncited });
            continue;
        }
        // A paragraph of prose (a quotation block's lines are prose too): up to a blank line, a heading, a list, a table or an image.
        let mut para: Vec<&str> = Vec::new();
        let start = i;
        let quote = t.starts_with('>');
        while i < lines.len() {
            let x = lines[i].trim();
            if x.is_empty() || (x.len() >= 3 && x.chars().all(|c| c == '-')) || heading(lines[i]).is_some() || table_line(x) || list_item(lines[i]).is_some() || image_line(x).is_some() || x.starts_with("```") || is_hatnote(lines[i]) {
                break;
            }
            para.push(x.trim_start_matches('>').trim());
            i += 1;
        }
        if para.is_empty() {
            i += 1;
            continue;
        }
        let joined = para.join(" ");
        if has_html(&joined) || joined.contains("[^") {
            unreadable(&mut p, if joined.contains("[^") { "a footnote" } else { "raw HTML" }, &joined);
            continue;
        }
        // A lead-in: the paragraph's last sentence ends in `:` and a list or a table follows.
        let next = lines[i..].iter().find(|x| !x.trim().is_empty()).copied().unwrap_or("");
        let leads = list_item(next).is_some() || table_line(next.trim());
        let all = sentences(&joined);
        let last = all.len().saturating_sub(1);
        let mut kept: Vec<(String, Option<usize>, bool)> = Vec::new();
        for (k, s) in all.iter().enumerate() {
            let lead_in = k == last && leads && strip_markers(s).trim_end().ends_with(':');
            if lead_in && fixed_lead_in(s) {
                kept.push((s.clone(), None, false));
                continue;
            }
            if lead_in && markers(s).is_empty() {
                p.findings.push(format!("{}: {}", LEAD_IN_FACT, super::page_check::short(s)));
                let n = p.units.len() + 1;
                p.failing.push(Failing { n: Some(n), after: n - 1, what: LEAD_IN_FACT.into(), text: s.clone() });
                p.units.push(Unit { n, kind: UnitKind::Sentence, text: s.clone(), cites: Vec::new(), section });
                // Deleted only when every item of its list carries a marker (§12 item 3): the list then stands on its own markers.
                // Otherwise it stays, and fails: its list would be left without what introduces it.
                let deletable = lead_ins_deletable && list_item(next).is_some() && list_all_cited(&lines, i);
                kept.push((s.clone(), Some(n), deletable));
                continue;
            }
            let n = push(&mut p, UnitKind::Sentence, s, section);
            let uncited = p.units[n - 1].cites.is_empty();
            kept.push((s.clone(), Some(n), uncited));
        }
        p.blocks.push(Block::Prose { lines: (start, i), quote, sentences: kept });
    }
    p
}

/// How an attempt fails when the deletion pass leaves the lead (the text before the first `## ` section) with no sentence (`specs/144`
/// §10 item 2).
pub const NO_CITED_LEAD: &str = "no cited lead";
/// How an attempt fails when a unit that opens with a pronoun follows a deleted unit in its paragraph (§10 item 4).
pub const PRONOUN_STRANDED: &str = "a pronoun left without its subject";
/// How an attempt fails when the deletion pass cuts more than [`MAX_DELETED_PERCENT`] of the draft's units (§10 item 4).
pub const TOO_MUCH_DELETED: &str = "too much deleted";
/// The most of a draft's units, in percent, the deletion pass may cut before the attempt fails.
pub const MAX_DELETED_PERCENT: usize = 25;
/// The words that, opening a unit, need the unit before it (§10 item 4).
pub const PRONOUNS: [&str; 7] = ["It", "This", "They", "These", "Such", "He", "She"];
/// What the rewrite brief says after the units that fail the marker rule (§10 item 1).
pub const MARKER_REPAIR: &str = "The units above fail the marker rule: delete each, unless a record you were given states that unit itself; do not attach a nearby marker. Add no new statement without a marker.";

/// What the deletion pass did to a draft ([`drop_uncited`]).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Dropped {
    /// The draft without the units it cut.
    pub body: String,
    /// How many units it cut (`dropped_uncited`).
    pub dropped: usize,
    /// The numbers, in the draft as the writer wrote it, of the units it cut.
    pub deleted: Vec<usize>,
    /// What fails the attempt because of the cut: [`NO_CITED_LEAD`], [`PRONOUN_STRANDED`], [`TOO_MUCH_DELETED`].
    pub findings: Vec<String>,
}

fn opens_with_pronoun(sentence: &str) -> bool {
    let t = strip_markers(sentence).replace(['*', '_', '"', '“', '('], "");
    let first: String = t.trim_start().chars().take_while(|c| c.is_alphabetic()).collect();
    PRONOUNS.contains(&first.as_str())
}

/// The sentences of the lead: the units before the first `## ` heading that are sentences.
fn lead_sentences(p: &Parsed) -> usize {
    p.units.iter().take_while(|u| !(u.kind == UnitKind::Heading && u.text.starts_with("## "))).filter(|u| u.kind == UnitKind::Sentence).count()
}

/// One round of the cut: the body without the deletable units, how many it cut and their numbers, and the pronouns it stranded.
fn drop_round(body: &str, p: &Parsed) -> (String, usize, Vec<usize>, Vec<String>) {
    let lines: Vec<&str> = body.lines().collect();
    let mut out: Vec<Option<String>> = lines.iter().map(|l| Some(l.to_string())).collect();
    let mut dropped = 0usize;
    let mut deleted = Vec::new();
    let mut stranded = Vec::new();
    for b in &p.blocks {
        match b {
            Block::Item { lines: (s, e), n, uncited: true } => {
                (*s..*e).for_each(|k| out[k] = None);
                dropped += 1;
                deleted.push(*n);
            }
            Block::Item { .. } => {}
            Block::Prose { lines: (s, e), quote, sentences } => {
                if !sentences.iter().any(|x| x.2) {
                    continue;
                }
                let mut kept: Vec<&str> = Vec::new();
                for (k, (text, n, cut)) in sentences.iter().enumerate() {
                    if *cut {
                        dropped += 1;
                        deleted.extend(n);
                        continue;
                    }
                    if k > 0 && sentences[k - 1].2 && opens_with_pronoun(text) {
                        stranded.push(format!("{}: {}", PRONOUN_STRANDED, text));
                    }
                    kept.push(text);
                }
                (*s..*e).for_each(|k| out[k] = None);
                if !kept.is_empty() {
                    out[*s] = Some(format!("{}{}", if *quote { "> " } else { "" }, kept.join(" ")));
                }
            }
        }
    }
    let mut t = out.into_iter().flatten().collect::<Vec<_>>().join("\n").trim().to_string();
    while t.contains("\n\n\n") {
        t = t.replace("\n\n\n", "\n\n");
    }
    (t + "\n", dropped, deleted, stranded)
}

/// The deletion pass (`specs/144` §10 item 2), run by code on every draft before the page check and the validator: every body sentence,
/// list item and `Key terms` line with no marker is deleted, and so is an unmarked lead-in over a list whose every item carries a marker
/// (§12 item 3). A table row, a figure caption, a heading, any other lead-in that states a fact and what code writes are never deleted
/// (each that fails still fails). Code adds nothing. The cut fails the attempt when it leaves the
/// lead with no sentence, leaves a pronoun without the unit before it, or cuts more than [`MAX_DELETED_PERCENT`] of the draft's units.
pub fn drop_uncited(body: &str) -> Dropped {
    let first = parse(body);
    let total = first.units.iter().filter(|u| u.kind != UnitKind::Heading).count();
    let (mut cur, mut dropped, deleted, mut stranded) = drop_round(body, &first);
    // A lead-in on the fixed list whose items were all cut is left introducing nothing: it is a sentence with no marker now, and goes too.
    for _ in 0..3 {
        let p = parse_with(&cur, false);
        if !p.blocks.iter().any(|b| matches!(b, Block::Item { uncited: true, .. }) || matches!(b, Block::Prose { sentences, .. } if sentences.iter().any(|x| x.2))) {
            break;
        }
        let (next, n, _, more) = drop_round(&cur, &p);
        cur = next;
        dropped += n;
        stranded.extend(more);
    }
    if dropped == 0 {
        return Dropped { body: body.to_string(), ..Default::default() };
    }
    let mut findings = Vec::new();
    if lead_sentences(&first) > 0 && lead_sentences(&parse(&cur)) == 0 {
        findings.push(NO_CITED_LEAD.to_string());
    }
    findings.extend(stranded);
    if dropped * 100 > total * MAX_DELETED_PERCENT {
        findings.push(format!("{}: {} of the draft's {} units had no marker (at most {}% may be deleted)", TOO_MUCH_DELETED, dropped, total, MAX_DELETED_PERCENT));
    }
    Dropped { body: cur, dropped, deleted, findings }
}

/// The rewrite brief's list of what fails the marker rule (`specs/144` §10 item 1): each unit by its number in `draft` (the draft as the
/// writer wrote it) and its whole text, then [`MARKER_REPAIR`]. Units in `deleted` are left out; a construct that cannot be read is named
/// by the unit it follows. Empty when nothing fails the rule.
pub fn marker_findings(draft: &Parsed, deleted: &[usize]) -> Vec<String> {
    let mut out = Vec::new();
    for f in &draft.failing {
        match f.n {
            Some(n) if deleted.contains(&n) => {}
            Some(n) => out.push(format!("{}: unit {} ({}): {}", f.what, n, draft.units[n - 1].kind.as_str(), f.text)),
            None => out.push(format!("{}, after unit {}: {}", f.what, f.after, f.text)),
        }
    }
    if !out.is_empty() {
        out.push(MARKER_REPAIR.to_string());
    }
    out
}

/// The rule text of `specs/144` §2.3 item 3, word for word in the writer's brief and the validator's contract.
pub const RULE_TEXT: &str = "Joining two or more records into a conclusion that none of them states is not support. Neither is a stronger wording than the record's (\"may\" made \"does\", \"some\" made \"all\"), a part made the whole, or a condition the record states left out.";

/// The words that qualify a statement (§2.3 item 4): a negation, a restriction, an exception or a condition. A number qualifies too.
pub const QUALIFIERS: [&str; 14] = ["not", "no", "never", "none", "nor", "only", "unless", "except", "without", "if", "when", "provided", "cannot", "neither"];

/// One part of a record's **source text** as the validator is shown it (`specs/144` §2.3 item 1): the passage shown, and the stored
/// capture it was cut from, which a pinpoint is resolved in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourcePart {
    /// The source the text is from: `s-<id>`, or a passage's own label.
    pub from: String,
    pub shown: String,
    pub capture: String,
}

/// The window a claim's quote is shown in, to the validator and, for an evidence pack's entry, to the writer: about 1,500 characters
/// (`specs/144` A4-cost, 2026-11-29). At A4-S2's 4 KiB a host capture, one long paragraph, gave every claim a 4,000-character window,
/// most of a page's validator material. The pinpoint check resolves a passage against the stored capture, not the window, so a narrower
/// window loses no check.
pub const CLAIM_WINDOW: usize = 1536;

/// The part of `para` (a paragraph of a stored capture) that holds `quote`, in about `max` characters: the whole paragraph when it
/// fits; else whole sentences centred on the quote, its spaces collapsed. The whole sentence that holds the quote is always kept, even
/// past `max`, up to twice `max`; a sentence longer than that (a capture with no sentence ends) gives a window of `max` centred on the
/// quote, cut at sentence ends where it can. `None` when the quote is not in the paragraph.
///
/// A host capture is often one paragraph of tens of thousands of characters: its first `max` characters rarely hold the quote, and a
/// claim shown with them is a claim shown without its source text (`specs/144` A4-S2, the "fabricated citation" defect).
pub fn passage_around(para: &str, quote: &str, max: usize) -> Option<String> {
    let q = norm(quote);
    let flat = norm(para);
    if q.is_empty() {
        return None;
    }
    let at = flat.find(&q)?;
    if para.trim().chars().count() <= max {
        return Some(para.trim().to_string());
    }
    if let Some(s) = sentences_around(&flat, at, at + q.len(), max) {
        return Some(s);
    }
    if q.chars().count() >= max {
        return Some(q);
    }
    let end_q = at + q.len();
    let room = max - q.chars().count();
    let before = room / 2;
    // Byte offsets, `before` characters back from the quote and the rest forward from its end, on character boundaries.
    let start = if before == 0 { at } else { flat[..at].char_indices().rev().nth(before - 1).map_or(0, |(i, _)| i) };
    let after = room - flat[start..at].chars().count();
    let end = flat[end_q..].char_indices().nth(after).map_or(flat.len(), |(i, _)| end_q + i);
    // Whole sentences where the window allows: start after a sentence end, stop at one.
    let start = if start == 0 { 0 } else { flat[start..at].find(". ").map_or(start, |i| start + i + 2) };
    let end = if end == flat.len() { end } else { flat[end_q..end].rfind(". ").map_or(end, |i| end_q + i + 1) };
    Some(flat[start..end].trim().to_string())
}

/// [`passage_around`]'s sentence window over `flat` (spaces collapsed) for the quote at `at..end_q`: the sentence or sentences holding
/// the quote, then whole sentences before and after it while the window stays within `max` characters, half the room before it and the
/// rest after. `None` when the quote's own sentences pass twice `max`.
fn sentences_around(flat: &str, at: usize, end_q: usize, max: usize) -> Option<String> {
    // Sentence ends: the byte just past a `.`, `?` or `!` that a space follows. Each is ASCII, so every offset is a character boundary.
    let b = flat.as_bytes();
    let ends: Vec<usize> = (0..b.len().saturating_sub(1)).filter(|&i| matches!(b[i], b'.' | b'?' | b'!') && b[i + 1] == b' ').map(|i| i + 1).collect();
    // The quote's own sentences: from the start after the last end before it to the first end at or after its end.
    let s0 = ends.iter().rev().find(|&&e| e < at).map_or(0, |e| e + 1);
    let e0 = ends.iter().copied().find(|&e| e >= end_q).unwrap_or(flat.len());
    let chars = |a: usize, z: usize| flat[a..z].chars().count();
    let core = chars(s0, e0);
    if core > 2 * max {
        return None;
    }
    let room = max.saturating_sub(core);
    // Back from the quote's sentence, whole sentences, within `budget` characters: the earliest start that fits.
    let back = |budget: usize| -> usize {
        let mut start = s0;
        for &e in ends.iter().rev().filter(|&&e| e + 1 < s0) {
            if chars(e + 1, s0) > budget {
                return start;
            }
            start = e + 1;
        }
        if chars(0, s0) <= budget { 0 } else { start }
    };
    // Forward from it, whole sentences, within `budget` characters: the latest end that fits.
    let forward = |budget: usize| -> usize {
        let mut end = e0;
        for &e in ends.iter().filter(|&&e| e > e0) {
            if chars(e0, e) > budget {
                return end;
            }
            end = e;
        }
        if chars(e0, flat.len()) <= budget { flat.len() } else { end }
    };
    let start = back(room / 2);
    let end = forward(room - chars(start, s0));
    // What the end left unused goes to the start.
    let start = back(room - chars(e0, end));
    Some(flat[start..end].trim().to_string())
}


/// A change code makes to one unit of a topic page as it publishes it (`specs/144` §13 items 2 and 3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnitEdit {
    /// Its markers become one marker naming this record (a repaired citation).
    Cites(String),
    /// A mark shown after the statement (`[citation needed]`, `[failed verification]`).
    Mark(&'static str),
}

/// Where `needle`'s words lie in `hay` at or after `from`, whatever whitespace (and a quotation's `>`) lies between them: the byte range.
pub fn find_loose(hay: &str, needle: &str, from: usize) -> Option<(usize, usize)> {
    let words: Vec<&str> = needle.split_whitespace().collect();
    let first = *words.first()?;
    let mut at = from;
    while at <= hay.len() {
        let s = at + hay.get(at..)?.find(first)?;
        let mut i = s + first.len();
        let mut ok = true;
        for w in &words[1..] {
            let rest = &hay[i..];
            let skipped = rest.len() - rest.trim_start_matches(|c: char| c.is_whitespace() || c == '>').len();
            if skipped == 0 || !rest[skipped..].starts_with(w) {
                ok = false;
                break;
            }
            i += skipped + w.len();
        }
        if ok {
            return Some((s, i));
        }
        at = s + first.len();
    }
    None
}

/// `body` (the draft a topic page's units were parsed from) with `edits` made, each to its unit by number. Units are found in page order;
/// one that cannot be found keeps its text (its mark is still in the page's record).
pub fn edit_units(body: &str, units: &[Unit], edits: &[(usize, UnitEdit)]) -> String {
    let mut out = body.to_string();
    let mut cursor = 0usize;
    for u in units {
        let Some((s, mut e)) = find_loose(&out, &u.text, cursor) else { continue };
        for (_, edit) in edits.iter().filter(|(n, _)| *n == u.n) {
            match edit {
                UnitEdit::Cites(to) => {
                    let seg = out[s..e].to_string();
                    let spans = super::page_check::marker_spans(&seg);
                    let Some(&(ls, le)) = spans.last() else { continue };
                    let mut new = String::new();
                    let mut at = 0usize;
                    for &(ms, me) in &spans[..spans.len() - 1] {
                        new.push_str(seg[at..ms].trim_end_matches(' '));
                        at = me;
                    }
                    new.push_str(&seg[at..ls]);
                    new.push_str(&format!("[{to}]"));
                    new.push_str(&seg[le..]);
                    out.replace_range(s..e, &new);
                    e = s + new.len();
                }
                UnitEdit::Mark(m) => {
                    let seg = &out[s..e];
                    let (at, text) = if u.kind == UnitKind::Row {
                        match seg.trim_end().rfind('|') {
                            Some(p) if p > 0 => (s + p, format!("{m} ")),
                            _ => (e, format!(" {m}")),
                        }
                    } else if u.kind == UnitKind::Heading {
                        (e, format!("\n\n{m}"))
                    } else {
                        let trimmed = seg.trim_end_matches(['*', '_', '"', '”', '’', ')']);
                        match trimmed.chars().last() {
                            Some(c) if matches!(c, '.' | '!' | '?' | ':') => (s + trimmed.len() - c.len_utf8(), format!(" {m}")),
                            _ => (e, format!(" {m}")),
                        }
                    };
                    out.insert_str(at, &text);
                    e += text.len();
                }
            }
        }
        cursor = e;
    }
    out
}

/// Text for comparing a passage with a capture: emphasis and code marks gone, a line's heading or list mark gone, spaces collapsed.
fn plain_text(s: &str) -> String {
    let t: String = s.chars().filter(|c| !matches!(c, '*' | '`' | '_')).collect();
    norm(t.trim_start_matches(['#', '-', '>', ' ']).trim().trim_matches(['"', '“', '”', '\'']))
}

/// A capture's paragraphs, each as its sentences (a line is a sentence boundary too), in plain text.
fn capture_sentences(capture: &str) -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    for line in capture.lines() {
        if line.trim().is_empty() {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            continue;
        }
        for s in sentences(&plain_text(line)) {
            cur.push(s);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// The qualifiers of a sentence: the [`QUALIFIERS`] words in it, words ending `n't`, and its numbers.
pub fn qualifiers(s: &str) -> Vec<String> {
    s.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’' || c == '.' || c == ','))
        .map(|w| w.trim_matches(['.', ',', '\'', '’']).to_lowercase())
        .filter(|w| !w.is_empty() && (QUALIFIERS.contains(&w.as_str()) || w.ends_with("n't") || w.ends_with("n’t") || w.chars().any(|c| c.is_ascii_digit())))
        .collect()
}

/// How many units the validator judges at build beyond the lead, the headings and the units with a number or a negation (`specs/144`
/// §13 item 4).
pub const SAMPLED: usize = 5;

/// The units of a topic page the validator judges at build (`specs/144` §13 item 4): the lead (the units before the first `## `
/// heading), every heading, every unit whose words hold a number or a negation ([`qualifiers`]), and [`SAMPLED`] of the rest drawn at
/// random, the draw seeded by `seed` (the page's content hash) so the same page draws the same units. A unit with no marker is `citation
/// needed` and never drawn. By number, in page order.
pub fn sampled_units(units: &[Unit], seed: &str) -> Vec<usize> {
    let (mut out, drawn) = sample_draw(units, seed);
    out.extend(drawn);
    out.sort_unstable();
    out
}

/// [`sampled_units`] in its two parts: the units always judged (the lead, the headings, a number or a negation), by number in page
/// order, and the [`SAMPLED`] drawn at random, in the order drawn. A build whose validator material would pass its cap judges fewer of
/// the drawn units, the last drawn first (`specs/144` §13 item 4, the A4 fix of 2026-11-29).
pub fn sample_draw(units: &[Unit], seed: &str) -> (Vec<usize>, Vec<usize>) {
    use sha2::{Digest, Sha256};
    let first_section = units.iter().find(|u| u.kind == UnitKind::Heading && u.text.starts_with("## ")).map_or(usize::MAX, |u| u.n);
    let eligible = |u: &&Unit| u.kind == UnitKind::Heading || !u.cites.is_empty();
    let fixed: Vec<usize> = units.iter().filter(eligible).filter(|u| u.kind == UnitKind::Heading || u.n < first_section || !qualifiers(&u.plain()).is_empty()).map(|u| u.n).collect();
    let mut rest: Vec<usize> = units.iter().filter(eligible).map(|u| u.n).filter(|n| !fixed.contains(n)).collect();
    let mut drawn = Vec::new();
    let mut k = 0u64;
    while !rest.is_empty() && k < SAMPLED as u64 {
        let h = Sha256::digest(format!("{seed}\0{k}").as_bytes());
        let r = u64::from_be_bytes([h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]]);
        drawn.push(rest.remove((r % rest.len() as u64) as usize));
        k += 1;
    }
    (fixed, drawn)
}

/// The words that, opening a sentence next to a pinpoint passage, limit it, so code adds that sentence to the passage (`specs/144` §12
/// item 1).
pub const LIMITING_OPENERS: [&str; 12] = ["however", "but", "yet", "although", "though", "unless", "except", "only", "not", "instead", "nevertheless", "still"];
/// The words that open a negation referring back, when one of [`NEGATIONS_BACK`] follows within the next two words (§12 item 1).
pub const REFERRING_BACK: [&str; 4] = ["this", "that", "it", "they"];
/// The negations of a sentence that refers back (§12 item 1).
pub const NEGATIONS_BACK: [&str; 7] = ["is not", "does not", "do not", "cannot", "isn't", "doesn't", "don't"];
/// How a pinpoint fails when code extends a fragment to its whole sentence and that sentence holds a qualifier outside the fragment that
/// the statement drops (§12 item 2).
pub const FRAGMENT_QUALIFIER: &str = "the fragment leaves out a qualifier of its own sentence";

/// Does a sentence next to a pinpoint passage limit it (§12 item 1): does it open with a limiting connective, or with a negation that
/// refers back? Compared lowercase, leading punctuation ignored.
pub fn limits_neighbour(sentence: &str) -> bool {
    let words: Vec<String> = sentence
        .replace('’', "'")
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !(c.is_alphanumeric() || c == '\'')).trim_matches('\'').to_lowercase())
        .filter(|w| !w.is_empty())
        .collect();
    let Some(first) = words.first() else { return false };
    if LIMITING_OPENERS.contains(&first.as_str()) {
        return true;
    }
    if !REFERRING_BACK.contains(&first.as_str()) {
        return false;
    }
    // Within the next two words: the negation begins at the second word or the third.
    (1..=2).any(|k| {
        NEGATIONS_BACK.iter().any(|neg| {
            let parts: Vec<&str> = neg.split(' ').collect();
            words.len() >= k + parts.len() && words[k..k + parts.len()].iter().zip(&parts).all(|(w, p)| w == p)
        })
    })
}

/// A pinpoint passage that counts: its place in its capture as (part, paragraph, first sentence, sentences), and the passage as code
/// extended it to whole sentences and the neighbours that limit it (`specs/144` §12). What records or shows the passage uses this one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pinpoint {
    pub part: usize,
    pub paragraph: usize,
    pub first: usize,
    pub sentences: usize,
    pub passage: String,
}

/// Why a pinpoint passage does not count (`specs/144` §2.3 item 4, as amended by §12), or the passage as code extended it. `parts` are
/// the source text of the records the unit cites, `other` the claim, finding and summary text shown with them, `statement` the unit's
/// words. A passage within a sentence or run of sentences of the capture is extended to them, and fails only when they hold a qualifier
/// outside it that the statement drops ([`FRAGMENT_QUALIFIER`]); a sentence next to it that limits it ([`limits_neighbour`]) is added.
pub fn pinpoint(passage: &str, parts: &[SourcePart], other: &[&str], statement: &str) -> Result<Pinpoint, &'static str> {
    let want = plain_text(passage);
    if want.is_empty() || want == "-" {
        return Err("no passage was given");
    }
    let Some(pi) = parts.iter().position(|p| plain_text(&p.shown.replace('\n', " ")).contains(&want) || capture_sentences(&p.shown).iter().any(|para| para.join(" ").contains(&want))) else {
        return Err(if other.iter().any(|o| plain_text(&o.replace('\n', " ")).contains(&want)) { "the passage is claim, finding or summary text, not source text" } else { "the passage is not in the cited record's source text" });
    };
    // Resolved in the stored capture, not only in what was shown.
    let said: Vec<String> = qualifiers(statement);
    let paras = capture_sentences(&parts[pi].capture);
    for (k, para) in paras.iter().enumerate() {
        let joined = para.join(" ");
        let Some(at) = joined.find(&want) else { continue };
        let end = at + want.len();
        // The sentences the passage lies in, by their offsets in the joined paragraph.
        let mut offsets = Vec::with_capacity(para.len());
        let mut o = 0usize;
        for s in para {
            offsets.push((o, o + s.len()));
            o += s.len() + 1;
        }
        let Some(mut i) = offsets.iter().position(|(_, e)| *e > at) else { continue };
        let Some(mut j) = offsets.iter().position(|(_, e)| *e >= end) else { continue };
        // A fragment: the words of its own sentences outside it must not hold a qualifier the statement drops.
        let (from, to) = (offsets[i].0, offsets[j].1);
        let outside = format!("{} {}", &joined[from..at], &joined[end..to]);
        if qualifiers(&outside).iter().any(|q| !said.contains(q)) {
            return Err(FRAGMENT_QUALIFIER);
        }
        // The neighbours that limit it are added, as many as follow one another.
        while i > 0 && limits_neighbour(&para[i - 1]) {
            i -= 1;
        }
        while j + 1 < para.len() && limits_neighbour(&para[j + 1]) {
            j += 1;
        }
        return Ok(Pinpoint { part: pi, paragraph: k, first: i, sentences: j + 1 - i, passage: para[i..=j].join(" ") });
    }
    Err("the passage is not in the stored capture")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(text: &str) -> SourcePart {
        SourcePart { from: "s-1".into(), shown: text.into(), capture: text.into() }
    }

    fn at(r: Result<Pinpoint, &'static str>) -> Result<(usize, usize, usize, usize), &'static str> {
        r.map(|p| (p.part, p.paragraph, p.first, p.sentences))
    }

    /// AC-8, as amended by AC-A3 (`specs/144` §12): a pinpoint counts when it is source text found in the stored capture; code extends
    /// it to whole sentences and adds a neighbour that limits it. Cases that failed before A3 pass now: a passage whose next sentence
    /// ("It does not turn ... if the wind holds") holds a qualifier the statement drops is extended by that sentence, which opens with a
    /// negation that refers back; a fragment is extended to its sentence.
    #[test]
    fn a_pinpoint_is_whole_sentences_of_source_text_with_the_qualifiers_it_needs() {
        let src = "# Tides\n\nThe tide turns twice a day. It does not turn at the neap if the wind holds. Spring tides are higher.\n\nA second paragraph says the lag is one hour.";
        let p = [part(src)];
        assert_eq!(at(pinpoint("A second paragraph says the lag is one hour.", &p, &[], "The lag is one hour")), Ok((0, 2, 0, 1)));
        // The sentence before opens "It does not": it is added to the passage.
        let spring = pinpoint("Spring tides are higher.", &p, &[], "Spring tides are higher").unwrap();
        assert_eq!((spring.first, spring.sentences), (1, 2));
        assert_eq!(spring.passage, "It does not turn at the neap if the wind holds. Spring tides are higher.");
        assert!(pinpoint("It does not turn at the neap if the wind holds. Spring tides are higher.", &p, &[], "Spring tides are higher; the tide does not turn at the neap if the wind holds").is_ok());
        // A fragment is extended to its sentence, then its limiting neighbour.
        assert_eq!(at(pinpoint("tides are higher", &p, &[], "x")), Ok((0, 1, 1, 2)));
        assert_eq!(pinpoint("The moon is made of cheese.", &p, &[], "x"), Err("the passage is not in the cited record's source text"));
        // Before A3 these two failed (`it leaves out an adjacent sentence whose qualifier the statement drops`); the next sentence is now
        // added to the passage instead.
        assert_eq!(at(pinpoint("The tide turns twice a day.", &p, &["The tide turns twice a day."], "x")), Ok((0, 1, 0, 2)));
        let twice = pinpoint("The tide turns twice a day.", &p, &[], "The tide turns twice a day, always").unwrap();
        assert_eq!(twice.passage, "The tide turns twice a day. It does not turn at the neap if the wind holds.");
        assert!(pinpoint("The tide turns twice a day. It does not turn at the neap if the wind holds.", &p, &[], "The tide turns twice a day, but not at the neap if the wind holds").is_ok());
        // Claim text is not source text.
        assert_eq!(pinpoint("Tides are made by the moon.", &p, &["Tides are made by the moon."], "x"), Err("the passage is claim, finding or summary text, not source text"));
        // Shown, but not in the stored capture (a shown excerpt that is not what was captured).
        let changed = [SourcePart { from: "s-1".into(), shown: "Spring tides are higher.".into(), capture: "Neap tides are lower.".into() }];
        assert_eq!(pinpoint("Spring tides are higher.", &changed, &[], "x"), Err("the passage is not in the stored capture"));
        assert_eq!(pinpoint("-", &p, &[], "x"), Err("no passage was given"));
    }

    /// AC-A3 item 1: a neighbour that opens with a limiting connective is added to the passage; one that merely holds "when" or a year
    /// is not, and does not fail the unit.
    #[test]
    fn a_limiting_neighbour_is_added_and_any_other_is_left() {
        let p = [part("Gauges read the lag hourly. However, the gauge at the quay was moved in 1998.\n\nThe lag is longest when the bar is high. It was 2 h in 2004.")];
        let lag = pinpoint("Gauges read the lag hourly.", &p, &[], "Gauges read the lag hourly").unwrap();
        assert_eq!((lag.first, lag.sentences), (0, 2), "the \"However,\" sentence is added");
        assert_eq!(lag.passage, "Gauges read the lag hourly. However, the gauge at the quay was moved in 1998.");
        // "when" and the years of the sentences beside it are not dropped qualifiers any more: the passage stands alone.
        let longest = pinpoint("The lag is longest when the bar is high.", &p, &[], "The lag is longest at a high bar").unwrap();
        assert_eq!((longest.paragraph, longest.first, longest.sentences), (1, 0, 1), "{longest:?}");
        let year = pinpoint("It was 2 h in 2004.", &p, &[], "It was two hours").unwrap();
        assert_eq!((year.paragraph, year.first, year.sentences), (1, 1, 1));
        for (s, want) in [
            ("However, it lags.", true),
            ("\"But it lags.", true),
            ("NEVERTHELESS it lags.", true),
            ("This does not hold at the neap.", true),
            ("They plainly cannot reach it.", true),
            ("That rule isn't kept.", true),
            ("It is not dredged.", true),
            ("This rule is plainly not kept.", false),
            ("Engineers do not dredge it.", false),
            ("The lag grows when it rains.", false),
            ("Butter floats.", false),
        ] {
            assert_eq!(limits_neighbour(s), want, "{s}");
        }
    }

    /// AC-A3 item 2: a fragment of a real sentence is extended to it and passes; one whose sentence holds "only" outside it, which the
    /// statement drops, stays unchecked.
    #[test]
    fn a_fragment_is_extended_unless_it_leaves_out_a_qualifier_of_its_sentence() {
        let p = [part("The bar shifts in winter storms. Dredging cuts the lag only at the quay.")];
        let bar = pinpoint("shifts in winter storms", &p, &[], "The bar shifts in winter storms").unwrap();
        assert_eq!((bar.first, bar.sentences), (0, 1));
        assert_eq!(bar.passage, "The bar shifts in winter storms.");
        assert_eq!(pinpoint("Dredging cuts the lag", &p, &[], "Dredging cuts the lag"), Err(FRAGMENT_QUALIFIER));
        // The statement that keeps the qualifier passes, and so does a fragment that holds it.
        assert!(pinpoint("Dredging cuts the lag", &p, &[], "Dredging cuts the lag only at the quay").is_ok());
        assert!(pinpoint("cuts the lag only at the quay", &p, &[], "Dredging cuts the lag only at the quay").is_ok());
    }

    #[test]
    fn sentences_end_at_a_stop_and_keep_the_markers_that_follow() {
        assert_eq!(sentences("Tides lag. [s-kb-0000000000000001] The lag is an hour [c-1]. It grows in spring."), vec!["Tides lag. [s-kb-0000000000000001]", "The lag is an hour [c-1].", "It grows in spring."]);
        assert_eq!(sentences("See e.g. the gauge at St. Ives. It is 1.5 m deep [c-2]."), vec!["See e.g. the gauge at St. Ives.", "It is 1.5 m deep [c-2]."]);
        assert_eq!(sentences("J. Smith measured it. \"It lags,\" he said."), vec!["J. Smith measured it.", "\"It lags,\" he said."]);
    }

    /// AC-5: every sentence, item, row, caption and key-term line needs a marker of its own; a marker covers only what it ends; headings
    /// need none; a lead-in on the fixed list needs none, any other does; code-written sections are not units.
    #[test]
    fn every_unit_but_a_heading_needs_its_own_marker() {
        let body = "# Tides\n\n**Tides** lag in a shallow estuary [c-1]. The lag grows in spring.\n\n## Parts\n\nThe main parts are:\n\n- The channel [c-2]\n- The bar\n\n| Place | Lag |\n| :-- | :-- |\n| Harbour | 1 h [c-1] |\n| Quay | 2 h |\n\n![Chart](lib:s-1/chart.png)\n*Figure 1: The lag by month [c-1].*\n\n## Key terms\n\n- **Bar**: a ridge of sand [c-2]\n- **Lag**: the delay\n\n## See also\n\n- [Waves](page:waves)\n";
        let p = parse(body);
        let kinds: Vec<UnitKind> = p.units.iter().map(|u| u.kind).collect();
        use UnitKind::*;
        assert_eq!(kinds, vec![Heading, Sentence, Sentence, Heading, Item, Item, Row, Row, Caption, Heading, KeyTerm, KeyTerm], "{:#?}", p.units);
        let missing: Vec<&String> = p.findings.iter().collect();
        assert_eq!(missing.len(), 4, "{missing:?}");
        for want in ["The lag grows in spring.", "The bar", "| Quay | 2 h |", "**Lag**: the delay"] {
            assert!(p.findings.iter().any(|f| f.starts_with(NO_CITATION) && f.contains(want)), "{want}: {:?}", p.findings);
        }
        assert_eq!(p.units[2].cites, Vec::<String>::new(), "the marker of the first sentence does not cover the second");
        assert_eq!(p.units[4].section, 4, "an item sits under its heading");
        // A lead-in that states a fact needs a marker; the same with one passes.
        let lead = parse("# T\n\nBenchmarks show X is twice as fast as Y:\n\n- A [c-1]\n");
        assert!(lead.findings.iter().any(|f| f.starts_with(LEAD_IN_FACT)), "{:?}", lead.findings);
        assert!(parse("# T\n\nBenchmarks show X is twice as fast as Y [c-2]:\n\n- A [c-1]\n").findings.is_empty());
    }

    /// AC-18: raw HTML, a descriptive image text, a footnote and a fenced block cannot be read.
    #[test]
    fn a_construct_the_parse_cannot_place_fails() {
        for body in ["# T\n\n<div>Tides lag.</div> [c-1]\n", "# T\n\n![The chart shows that the lag doubled after the dredging.](lib:s-1/c.png)\n*Figure 1: Lag [c-1].*\n", "# T\n\nTides lag.[^1] [c-1]\n\n[^1]: Since 1900.\n", "# T\n\n```\nlag = 1h\n```\n"] {
            let p = parse(body);
            assert!(p.findings.iter().any(|f| f.starts_with(UNREADABLE)), "{body}: {:?}", p.findings);
        }
        assert!(parse("# T\n\n![Chart](lib:s-1/c.png)\n*Figure 1: Lag [c-1].*\n").findings.is_empty());
    }

    /// `specs/144` §10 item 2: code deletes a sentence, a list item and a `Key terms` line with no marker, and nothing else: a table row,
    /// a caption, a heading and a lead-in that states a fact stay (and still fail). A lead-in on the fixed list whose items all went goes
    /// too. The units still failing are listed by their number in the draft as written, with their whole text.
    #[test]
    fn the_deletion_pass_cuts_only_sentences_items_and_key_terms() {
        let body = "# Tides\n\nTides lag in a shallow estuary [c-1]. The lag grows in spring. Spring tides are higher [c-1].\n\n## Parts\n\nThe main parts are:\n\n- The bar\n- The spit\n\nGauges show the lag doubled:\n\n- The quay [c-2]\n- The pier\n\n| Place | Lag |\n| :-- | :-- |\n| Quay | 2 h |\n\n![Chart](lib:s-1/chart.png)\n*Figure 1: The lag by month.*\n\n## Key terms\n\n- **Bar**: a ridge of sand [c-2]\n- **Lag**: the delay\n";
        let d = drop_uncited(body);
        assert_eq!(d.dropped, 6, "{}", d.body);
        for gone in ["The lag grows", "The bar", "The spit", "The main parts are:", "the delay", "The pier"] {
            assert!(!d.body.contains(gone), "{gone}: {}", d.body);
        }
        for kept in ["Tides lag in a shallow estuary [c-1]. Spring tides are higher [c-1].", "Gauges show the lag doubled:", "| Quay | 2 h |", "*Figure 1: The lag by month.*", "## Key terms", "- **Bar**: a ridge of sand [c-2]"] {
            assert!(d.body.contains(kept), "{kept}: {}", d.body);
        }
        assert!(d.findings.is_empty() || d.findings.iter().all(|f| f.starts_with(TOO_MUCH_DELETED)), "{:?}", d.findings);
        let left = parse(&d.body);
        assert_eq!(left.findings.len(), 3, "the lead-in, the row and the caption still fail: {:?}", left.findings);
        let listed = marker_findings(&parse(body), &d.deleted);
        assert_eq!(listed.len(), 4, "{listed:#?}");
        assert!(listed[0].starts_with(LEAD_IN_FACT) && listed[0].contains("Gauges show the lag doubled:"), "{listed:#?}");
        assert!(listed.iter().any(|l| l == &format!("{}: unit 11 (table row): | Quay | 2 h |", NO_CITATION)), "{listed:#?}");
        assert_eq!(listed[3], MARKER_REPAIR);
        // Nothing to cut: the draft is left as it is.
        let clean = "# Tides\n\nTides lag [c-1].\n";
        assert_eq!(drop_uncited(clean), Dropped { body: clean.into(), ..Default::default() });
    }

    /// AC-A3 item 3: an unmarked lead-in not on the fixed list is deleted when every item of its list carries a marker; over a list with
    /// an uncited item it stays and fails, even after that item is cut.
    #[test]
    fn a_lead_in_over_a_fully_cited_list_is_deleted() {
        let cited = "# Tides\n\nTides lag in a shallow estuary [c-1].\n\nThe gauges along the harbour record:\n\n- The lag at the quay [c-1]\n- The lag at the pier\n  in spring [c-2]\n";
        let d = drop_uncited(cited);
        assert_eq!(d.dropped, 1, "{}", d.body);
        assert!(!d.body.contains("The gauges along the harbour record:") && d.body.contains("- The lag at the quay [c-1]"), "{}", d.body);
        assert!(parse(&d.body).findings.is_empty(), "{:?}", parse(&d.body).findings);
        assert!(marker_findings(&parse(cited), &d.deleted).is_empty());
        let uncited = "# Tides\n\nTides lag in a shallow estuary [c-1].\n\nThe gauges along the harbour record:\n\n- The lag at the quay [c-1]\n- The lag at the pier\n";
        let d = drop_uncited(uncited);
        assert!(d.body.contains("The gauges along the harbour record:") && !d.body.contains("the pier"), "{}", d.body);
        let left = parse(&d.body);
        assert!(left.findings.len() == 1 && left.findings[0].starts_with(LEAD_IN_FACT), "{:?}", left.findings);
        // A lead-in over a table is not a list's: it still fails.
        let table = "# Tides\n\nTides lag [c-1].\n\nThe gauges record:\n\n| Place | Lag |\n| :-- | :-- |\n| Quay | 2 h [c-1] |\n";
        assert!(parse(&drop_uncited(table).body).findings.iter().any(|f| f.starts_with(LEAD_IN_FACT)));
    }

    /// Code writes the hatnote, `Contents` and `See also`; a draft's own copies are taken out first.
    #[test]
    fn code_writes_the_hatnote_contents_and_see_also() {
        let draft = "# Tides\n\n> *For the music, see [Tides](page:tides-music).*\n\nLead [c-1].\n\n## Contents\n\n1. [Wrong](#wrong)\n\n## Cause\n\nA [c-1].\n\n## Effect\n\nB [c-1].\n\n## See also\n\n- [Made up](page:made-up)\n";
        let stripped = strip_code_written(draft);
        assert!(!stripped.contains("Wrong") && !stripped.contains("made-up") && !stripped.contains("> *"), "{stripped}");
        let page = code_written(&stripped, Some("This page is about Tides. For Tides (music), see [Tides (music)](page:tides-music)."), &[("waves".into(), "Waves".into())]);
        assert!(page.starts_with("# Tides\n\n> *This page is about Tides."), "{page}");
        assert!(page.contains("## Contents\n\n1. [Cause](#cause)\n2. [Effect](#effect)\n\n## Cause"), "{page}");
        assert!(page.trim_end().ends_with("## See also\n\n- [Waves](page:waves)"), "{page}");
        // The written parts are not units.
        assert_eq!(parse(&page).units, parse(&stripped).units);
    }
}
