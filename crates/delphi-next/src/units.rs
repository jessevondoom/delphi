//! The one parsed form of a page (CHK-5): moved from the old engine's `library_page_units.rs` at
//! dd210752160d38066400ecb83bd54b1b5aa26a16 (move map 3.7, MOVE AND CUT). The cut removed the daemon's writing of code sections
//! (`code_written`, `strip_code_written`), the validator's passages and pinpoints, and the sampling.
//!
//! Code parses a page once into **units**: a heading, a sentence of body prose, a list item, a table row, a figure caption or a
//! `Key terms` line. Every unit but a heading carries a citation marker or a `[source:` pointer of its own, which covers only the unit it ends.
//! Raw HTML, a footnote and a descriptive image text are words like any other. **What is not read** is a code block and a section code
//! writes: each is a [`Place`], and no failure. A line that is in no unit and no code block is kept beside the units, for its pointers.

use crate::markers::{code_blocks, code_spans, markers, strip_markers, Block};
use crate::answer::Known;

/// The heading of a topic page's key-terms section (moved from the old `library_topics.rs`).
pub const KEY_TERMS: &str = "Key terms";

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
    /// The line it begins on, from 0.
    pub line: usize,
}

/// Lines the parse did not read, from 0, and what they are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub first: usize,
    pub last: usize,
    pub what: String,
}

impl From<&Block> for Place {
    fn from(b: &Block) -> Place {
        Place { first: b.first, last: b.last, what: if b.closed { "a code block" } else { "a code block that is never closed" }.into() }
    }
}

impl Place {
    /// `lines 5-9 (a code block)`, counted from 1.
    pub fn named(&self) -> String {
        let (first, last) = (self.first + 1, self.last + 1);
        if first == last { format!("line {first} ({})", self.what) } else { format!("lines {first}-{last} ({})", self.what) }
    }
}

impl Unit {
    /// The unit's words without its markers or Markdown emphasis.
    pub fn plain(&self) -> String {
        norm(&strip_markers(&self.text).replace(['*', '`'], "").trim_start_matches('#').replace("  ", " "))
    }
}

/// A parse: the units, and those that fail the marker rule.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Parsed {
    pub units: Vec<Unit>,
    pub failing: Vec<Failing>,
    /// The other lines outside code blocks: a table's first row, an image, a lead-in, each line of a passed-over section.
    pub others: Vec<(usize, String)>,
    pub places: Vec<Place>,
}

/// A unit that fails the marker rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failing {
    /// Its place in [`Parsed::units`].
    pub unit: usize,
    /// The finding's name.
    pub what: &'static str,
}

impl Parsed {
    /// Every unit and every other line outside code blocks, each with the line it begins on.
    pub fn read(&self) -> impl Iterator<Item = (usize, &str)> {
        self.units.iter().map(|u| (u.line, u.text.as_str())).chain(self.others.iter().map(|(i, l)| (*i, l.as_str())))
    }
}

fn norm(s: &str) -> String {
    crate::numbers::one_line(s)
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

const ABBREVIATIONS: [&str; 17] = ["e.g.", "i.e.", "etc.", "vs.", "cf.", "al.", "dr.", "mr.", "mrs.", "ms.", "no.", "fig.", "approx.", "st.", "inc.", "ltd.", "p."];

/// The sentences of a run of prose, each with the markers that follow its end. A sentence ends at `.`, `!` or `?` (after any closing
/// quotation mark, bracket or emphasis and any markers) where a space and a capital, a digit, a quotation mark or emphasis follow, or at
/// the end. A known abbreviation or a single capital letter before the stop does not end one, nor does a stop within a quotation.
pub fn sentences(text: &str) -> Vec<String> {
    let text = norm(text);
    let spans: Vec<(usize, usize)> = crate::markers::marker_spans(&text).into_iter().chain(crate::answer::source_spans(&text)).collect();
    let code = code_spans(&text);
    let quoted = crate::markers::quoted(&text);
    let closes = |c: char| matches!(c, '.' | '!' | '?' | '’' | ')' | '*' | '_');
    let inside = |i: usize| spans.iter().chain(&code).any(|(s, e)| i >= *s && i < *e) || quoted.iter().any(|(s, e)| i > *s && i < *e && !text[i..*e].chars().all(closes));
    let b: Vec<(usize, char)> = text.char_indices().collect();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut k = 0usize;
    while k < b.len() {
        let (i, c) = b[k];
        if matches!(c, '.' | '!' | '?') && !inside(i) {
            let word_start = text[..i].rfind(' ').map_or(0, |p| p + 1);
            let raw_bare = text[word_start..=i].trim_start_matches(['(', '"', '“', '*']);
            let after_dot = text[i + c.len_utf8()..].trim_start().chars().next();
            let single_upper = raw_bare.chars().count() == 2 && raw_bare.chars().next().is_some_and(char::is_uppercase);
            let single_lower = raw_bare.chars().count() == 2 && raw_bare.chars().next().is_some_and(char::is_lowercase);
            let lower_abbr = single_lower && (after_dot.is_some_and(|n| n.is_ascii_digit()) || (raw_bare == "v." && after_dot.is_some_and(char::is_uppercase)));
            let bare = raw_bare.to_lowercase();
            let abbreviation = c == '.' && (ABBREVIATIONS.contains(&bare.as_str()) || single_upper || lower_abbr);
            if !abbreviation {
                // Past the closers and any markers.
                let mut j = i + c.len_utf8();
                loop {
                    let rest = &text[j..];
                    if let Some(ch) = rest.chars().next().filter(|ch| matches!(ch, '"' | '”' | '’' | ')' | '*' | '_')) {
                        j += ch.len_utf8();
                        continue;
                    }
                    // A footnote's number belongs to the sentence it follows; `[^1]:` opens the note itself.
                    if let Some(e) = rest.strip_prefix("[^").and_then(|r| r.find(']')).filter(|e| !rest[e + 3..].starts_with(':')) {
                        j += e + 3;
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
                    Some(n) => rest.starts_with(' ') && (n.is_uppercase() || n.is_ascii_digit() || matches!(n, '"' | '“' | '\'' | '‘' | '`' | '*' | '(' | '[' | '_' | '<')),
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

pub(crate) fn list_item(line: &str) -> Option<&str> {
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

/// Parse a topic page's body (a draft without the parts code writes) into its units, with what stands outside them. `known`
/// tells a citation in backticks from an example.
pub(crate) fn parse(body: &str, known: &Known) -> Parsed {
    let mut p = Parsed::default();
    let mut section = 0usize;
    let mut in_key_terms = false;
    // The passed-over section being walked through: its level, its heading and its lines.
    let mut skipped: Option<(usize, Place)> = None;
    let lines: Vec<&str> = body.lines().collect();
    let blocks = code_blocks(body);
    let block_at = |i: usize| blocks.iter().find(|b| b.first == i);
    let mut i = 0usize;
    let push = |p: &mut Parsed, kind: UnitKind, text: &str, line: usize, section: usize| -> usize {
        let text = norm(text);
        let n = p.units.len() + 1;
        let cites: Vec<String> = markers(&known.without_examples(&text).0).iter().map(|c| c.label()).collect();
        if kind != UnitKind::Heading && !known.cites(&text) {
            p.failing.push(Failing { unit: p.units.len(), what: NO_CITATION });
        }
        p.units.push(Unit { n, kind, text, cites, section, line });
        n
    };
    let end = |p: &mut Parsed, skipped: &mut Option<(usize, Place)>| p.places.extend(skipped.take().map(|(_, place)| place).filter(|place| place.last > place.first));
    while i < lines.len() {
        let l = lines[i];
        let t = l.trim();
        if let Some(block) = block_at(i) {
            match &mut skipped {
                Some((_, place)) => place.last = block.last,
                None => p.places.push(block.into()),
            }
            i = block.last + 1;
            continue;
        }
        // A blank line, or a thematic break (`---`, `***`, `___`), states nothing.
        if t.is_empty() || (t.len() >= 3 && (t.chars().all(|c| c == '-') || t.chars().all(|c| c == '*') || t.chars().all(|c| c == '_'))) {
            i += 1;
            continue;
        }
        if let Some((level, name)) = heading(l) {
            if skipped.as_ref().is_some_and(|(s, _)| level <= *s) {
                end(&mut p, &mut skipped);
            }
            if level >= 2 && code_section(name) {
                end(&mut p, &mut skipped);
                p.others.push((i, t.into()));
                skipped = Some((level, Place { first: i, last: i, what: format!("the section \"{name}\"") }));
                i += 1;
                continue;
            }
            if skipped.is_none() {
                in_key_terms = name.eq_ignore_ascii_case(KEY_TERMS);
                section = push(&mut p, UnitKind::Heading, t, i, 0);
                i += 1;
                continue;
            }
        }
        if skipped.is_some() || is_hatnote(l) {
            if let Some((_, place)) = &mut skipped {
                place.last = i;
            }
            p.others.push((i, t.into()));
            i += 1;
            continue;
        }
        if let Some((alt, _)) = image_line(t) {
            // A label states nothing; a description is a statement.
            if alt.split_whitespace().count() > IMAGE_LABEL_WORDS || alt.contains(['.', '!', '?', ';']) {
                push(&mut p, UnitKind::Sentence, t, i, section);
            } else {
                p.others.push((i, t.into()));
            }
            i += 1;
            continue;
        }
        // A caption: an italic line under an image, or one that starts `*Figure` or `*Table`.
        let after_image = i > 0 && image_line(lines[i - 1].trim()).is_some();
        if t.len() > 2 && t.starts_with('*') && !t.starts_with("**") && t.ends_with(['*', ']', '.']) && (after_image || t.starts_with("*Figure") || t.starts_with("*Table")) {
            push(&mut p, UnitKind::Caption, t, i, section);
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
                if header && k == 0 {
                    p.others.push((start, r.trim().into()));
                } else if !separator_row(r) {
                    push(&mut p, UnitKind::Row, r, start + k, section);
                }
            }
            continue;
        }
        if let Some(item) = list_item(l) {
            let (mut text, line) = (item.to_string(), i);
            i += 1;
            // Continuation lines of the item: indented, not blank, not another item.
            while i < lines.len() && !lines[i].trim().is_empty() && lines[i].starts_with([' ', '\t']) && list_item(lines[i]).is_none() && block_at(i).is_none() {
                text.push(' ');
                text.push_str(lines[i].trim());
                i += 1;
            }
            push(&mut p, if in_key_terms { UnitKind::KeyTerm } else { UnitKind::Item }, &text, line, section);
            continue;
        }
        // A paragraph of prose (a quotation block's lines are prose too): up to a blank line, a heading, a list, a table or an image.
        let mut joined = String::new();
        // Where each of its lines begins in it.
        let mut starts: Vec<(usize, usize)> = Vec::new();
        while i < lines.len() {
            let x = lines[i].trim();
            if x.is_empty() || (x.len() >= 3 && x.chars().all(|c| c == '-')) || heading(lines[i]).is_some() || table_line(x) || list_item(lines[i]).is_some() || image_line(x).is_some() || block_at(i).is_some() || is_hatnote(lines[i]) {
                break;
            }
            let words = norm(x.trim_start_matches('>'));
            if !words.is_empty() {
                if !joined.is_empty() {
                    joined.push(' ');
                }
                starts.push((joined.len(), i));
                joined.push_str(&words);
            }
            i += 1;
        }
        // A lead-in: the paragraph's last sentence ends in `:` and a list or a table follows.
        let next = lines[i..].iter().find(|x| !x.trim().is_empty()).copied().unwrap_or("");
        let leads = list_item(next).is_some() || table_line(next.trim());
        let all = sentences(&joined);
        let last = all.len().saturating_sub(1);
        let mut from = 0;
        for (k, s) in all.iter().enumerate() {
            let at = joined[from..].find(s.as_str()).map_or(from, |x| from + x);
            from = at + s.len();
            let line = starts.iter().rev().find(|(b, _)| *b <= at).map_or(0, |s| s.1);
            let lead_in = k == last && leads && strip_markers(s).trim_end().ends_with(':');
            if lead_in && fixed_lead_in(s) {
                p.others.push((line, s.clone()));
                continue;
            }
            push(&mut p, UnitKind::Sentence, s, line, section);
            if let Some(f) = p.failing.last_mut().filter(|f| lead_in && f.unit + 1 == p.units.len()) {
                f.what = LEAD_IN_FACT;
            }
        }
    }
    end(&mut p, &mut skipped);
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    // Moved unchanged from the old module's tests (CHK-5).
    #[test]
    fn chk_5_sentences_end_at_a_stop_and_keep_the_markers_that_follow() {
        assert_eq!(sentences("Tides lag. [s-kb-0000000000000001] The lag is an hour [c-1]. It grows in spring."), vec!["Tides lag. [s-kb-0000000000000001]", "The lag is an hour [c-1].", "It grows in spring."]);
        assert_eq!(sentences("See e.g. the gauge at St. Ives. It is 1.5 m deep [c-2]."), vec!["See e.g. the gauge at St. Ives.", "It is 1.5 m deep [c-2]."]);
        assert_eq!(sentences("J. Smith measured it. \"It lags,\" he said."), vec!["J. Smith measured it.", "\"It lags,\" he said."]);
    }

    /// AC-5: every sentence, item, row, caption and key-term line needs a marker of its own; a marker covers only what it ends; headings
    /// need none; a lead-in on the fixed list needs none, any other does; code-written sections are not units.
    #[test]
    fn chk_5_every_unit_but_a_heading_needs_its_own_marker() {
        let body = "# Tides\n\n**Tides** lag in a shallow estuary [c-1]. The lag grows in spring.\n\n## Parts\n\nThe main parts are:\n\n- The channel [c-2]\n- The bar\n\n| Place | Lag |\n| :-- | :-- |\n| Harbour | 1 h [c-1] |\n| Quay | 2 h |\n\n![Chart](lib:s-1/chart.png)\n*Figure 1: The lag by month [c-1].*\n\n## Key terms\n\n- **Bar**: a ridge of sand [c-2]\n- **Lag**: the delay\n\n## See also\n\n- [Waves](page:waves)\n";
        let p = parse(body, &Known::default());
        let kinds: Vec<UnitKind> = p.units.iter().map(|u| u.kind).collect();
        use UnitKind::*;
        assert_eq!(kinds, vec![Heading, Sentence, Sentence, Heading, Item, Item, Row, Row, Caption, Heading, KeyTerm, KeyTerm], "{:#?}", p.units);
        let missing: Vec<(&str, &str)> = p.failing.iter().map(|f| (f.what, p.units[f.unit].text.as_str())).collect();
        assert_eq!(missing.len(), 4, "{missing:?}");
        for want in ["The lag grows in spring.", "The bar", "| Quay | 2 h |", "**Lag**: the delay"] {
            assert!(missing.iter().any(|(what, text)| *what == NO_CITATION && text.contains(want)), "{want}: {missing:?}");
        }
        assert_eq!(p.units[2].cites, Vec::<String>::new(), "the marker of the first sentence does not cover the second");
        assert_eq!(p.units[4].section, 4, "an item sits under its heading");
        // A lead-in that states a fact needs a marker; the same with one passes.
        let lead = parse("# T\n\nBenchmarks show X is twice as fast as Y:\n\n- A [c-1]\n", &Known::default());
        assert!(lead.failing.iter().any(|f| f.what == LEAD_IN_FACT), "{:?}", lead.failing);
        assert!(parse("# T\n\nBenchmarks show X is twice as fast as Y [c-2]:\n\n- A [c-1]\n", &Known::default()).failing.is_empty());
    }

    #[test]
    fn chk_5_html_a_footnote_and_an_image_text_are_words_and_a_block_is_a_place() {
        for body in [
            "# T\n\n<div>Tides lag.</div> [c-1]\n",
            "# T\n\n![The chart shows that the lag doubled after the dredging [c-1].](lib:s-1/c.png)\n*Figure 1: Lag [c-1].*\n",
            "# T\n\nTides lag.[^1] [c-1]\n\n[^1]: Since 1900 [c-1].\n",
            "# T\n\n![Chart](lib:s-1/c.png)\n*Figure 1: Lag [c-1].*\n",
        ] {
            let p = parse(body, &Known::default());
            assert!(p.failing.is_empty() && p.places.is_empty(), "{body}: {p:?}");
        }
        let p = parse("# T\n\nTides\nlag [c-1]. They\ngrow [c-2].\n\n```\nlag = 1h\n```\n\n## See also\n\n```\nx\n```\n### More\n\n## Contents\n", &Known::default());
        assert!(p.failing.is_empty(), "{p:?}");
        assert_eq!(p.places.iter().map(Place::named).collect::<Vec<_>>(), ["lines 7-9 (a code block)", "lines 11-16 (the section \"See also\")"]);
        assert_eq!(p.units.iter().map(|u| u.line).collect::<Vec<_>>(), [0, 2, 3]);
    }
}
