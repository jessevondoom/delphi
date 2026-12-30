//! The pointer and quote check of an agent's own answer: the deterministic part of the simple validator of capability benchmark v2
//! (the only arm that beat the bare host: 90.0% against 87.0% of cited claims supported). Ported from the runner's `validate`,
//! `parse` and `resolve` (bench2 `scripts/run.py` and `scripts/common.py`); the small-model entailment step is left out (CHK-10).
//!
//! The answer's shape:
//!
//! ```text
//! ANSWER: <the direct answer>
//!
//! CLAIMS:
//! 1. <one statement> [source: <path>#L<first>-L<last>] "<a short exact quote from those lines>"
//! ```
//!
//! Each claim's citation must parse, name a file under the repository root, lie inside the file and span at most 30 lines; its quote,
//! normalised, must be in the cited lines with 3 lines either side. `[source: none]` is not flagged.
//!
//! Work in any other shape, and what stands outside the claims in this one, is checked line by line (`by_line`): every pointer where it
//! stands, with the quotes and numbers beside it.

use crate::check::{Claim, Finding, Level};
use crate::library::Library;
use crate::markers;
use crate::numbers::{self, Notes, Signs, Text};
use std::path::{Path, PathBuf};

pub const MAX_CLAIMS: usize = 12;
pub const MAX_RANGE: usize = 30;
pub const PAD: usize = 3;
pub const CAP: usize = 80;

/// The one revision after flags (C2): the benchmark's fixed text, as an instruction to the author.
pub const REVISE: &str = "Revise once: fix each flagged claim's citation or quote against the repository; keep every claim you can support and do not weaken or hedge it; keep the same shape;";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    Cited,
    None,
    Malformed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerClaim {
    pub n: usize,
    /// The line (from 1) of the claim in the answer file.
    pub line: usize,
    pub text: String,
    pub source: Option<String>,
    pub path: String,
    pub start: usize,
    pub end: usize,
    pub quote: String,
    pub kind: Kind,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Answer {
    pub has_shape: bool,
    pub claims: Vec<AnswerClaim>,
    pub over_cap: usize,
    /// The lines of each claim, its first and last from 0. One with no source ends where it says so.
    pub lines: Vec<(usize, usize)>,
}

fn is_claims_heading(l: &str) -> bool {
    let t: String = l.chars().filter(|c| c.is_alphanumeric()).collect();
    t.eq_ignore_ascii_case("claims") && !l.chars().any(|c| c.is_ascii_digit())
}

/// Whether a text is in the answer shape (a `CLAIMS` heading line).
pub fn looks_like_answer(text: &str) -> bool {
    text.lines().any(is_claims_heading)
}

/// A numbered item start: optional `**`, one or two digits, `.` or `)`, optional `**`, whitespace. Returns (number, rest).
fn item(line: &str) -> Option<(usize, &str)> {
    let lead = line.len() - line.trim_start().len();
    if lead > 3 {
        return None;
    }
    let t = line.trim_start();
    let t = t.strip_prefix("**").unwrap_or(t);
    let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 || digits > 2 {
        return None;
    }
    let n: usize = t[..digits].parse().ok()?;
    let r = t[digits..].strip_prefix(['.', ')'])?;
    let r = r.strip_prefix("**").unwrap_or(r);
    if !r.starts_with(char::is_whitespace) {
        return None;
    }
    Some((n, r.trim_start()))
}

/// The `[source: …]` of a segment: (byte start, byte end, inner text).
pub(crate) fn source_span(seg: &str) -> Option<(usize, usize, String)> {
    let mut from = 0;
    while let Some(p) = seg[from..].find('[') {
        let s = from + p;
        let rest = seg[s + 1..].trim_start();
        // Compared in place: small letters of the whole text may stand elsewhere than their capitals.
        let word = ["sources", "source"].into_iter().find(|w| rest.get(..w.len()).is_some_and(|r| r.eq_ignore_ascii_case(w)));
        if let Some(inner) = word.and_then(|w| rest[w.len()..].trim_start().strip_prefix(':')) {
            if let Some(close) = inner.find(']') {
                return Some((s, seg.len() - inner.len() + close + 1, inner[..close].trim().to_string()));
            }
        }
        from = s + 1;
    }
    None
}

/// The first `[source:` outside code that no `]` closes, with what follows it.
pub(crate) fn unclosed(text: &str) -> Option<String> {
    let text = markers::without_code(text);
    let rest = &text[source_spans(&text).last().map_or(0, |(_, e)| *e)..];
    let (s, _, _) = source_span(&format!("{rest}]"))?;
    Some(format!("no `]` closes `{}`, so it was not checked", markers::short(&rest[s..])))
}

/// The byte ranges of every `[source: …]` in `text`.
pub(crate) fn source_spans(text: &str) -> Vec<(usize, usize)> {
    let mut at = 0;
    std::iter::from_fn(|| {
        let (s, e, _) = source_span(&text[at..])?;
        let here = (at + s, at + e);
        at += e;
        Some(here)
    })
    .collect()
}

/// `path#L<a>-L<b>` (also `path:12`, `L12–L14`, `12..14`, `12 to 14`). Returns (path, a, b).
pub fn pointer(src: &str) -> Option<(String, usize, usize)> {
    let src = src.trim().trim_matches('`').trim();
    let cut = src.find('#').or_else(|| src.find(':'))?;
    let path = src[..cut].trim().trim_matches('`').to_string();
    if path.is_empty() || path.contains(char::is_whitespace) {
        return None;
    }
    let range = src[cut + 1..].trim().trim_matches('`');
    let num = |s: &str| -> Option<usize> {
        let s = s.trim();
        let s = s.strip_prefix('L').unwrap_or(s);
        (!s.is_empty() && s.chars().all(|c| c.is_ascii_digit())).then(|| s.parse().ok()).flatten()
    };
    let mut parts: Option<(&str, &str)> = None;
    for sep in ["..", "–", "—", " to ", "-"] {
        if let Some((a, b)) = range.split_once(sep) {
            parts = Some((a, b));
            break;
        }
    }
    let (a, b) = match parts {
        Some((a, b)) => (num(a)?, num(b)?),
        None => {
            let a = num(range)?;
            (a, a)
        }
    };
    Some((path, a.min(b), a.max(b)))
}

pub(crate) fn clean_path(p: &str) -> String {
    let p = p.trim_start_matches("./");
    // Delphi's own name for a corpus file (`projects/<32 hex>/files/…`).
    if let Some(rest) = p.strip_prefix("projects/") {
        if let Some((hex, tail)) = rest.split_once('/') {
            if hex.len() == 32 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                if let Some(t) = tail.strip_prefix("files/") {
                    return t.to_string();
                }
            }
        }
    }
    p.to_string()
}

fn unquote(q: &str) -> String {
    let marks = ['"', '“', '”', '\'', '`'];
    let t = q.trim();
    let t2 = t.trim_end_matches(|c: char| !c.is_alphanumeric() && !marks.contains(&c));
    if t2.starts_with(marks) && t2.ends_with(marks) && t2.chars().count() >= 2 {
        return t2.trim_matches(marks).trim().to_string();
    }
    t.to_string()
}

/// Parse an answer into its claims.
pub fn parse(text: &str) -> Answer {
    let lines: Vec<&str> = text.lines().collect();
    let Some(h) = lines.iter().position(|l| is_claims_heading(l)) else {
        return Answer::default();
    };
    let (mut claims, mut spans) = (Vec::new(), Vec::new());
    let mut i = h + 1;
    while i < lines.len() {
        let Some((n, first)) = item(lines[i]) else {
            i += 1;
            continue;
        };
        let line = i + 1;
        let mut seg = first.to_string();
        i += 1;
        while i < lines.len() && item(lines[i]).is_none() {
            seg.push('\n');
            seg.push_str(lines[i]);
            i += 1;
        }
        let to_source = source_span(&seg).map(|(_, e, _)| seg[..e].matches('\n').count());
        let seg = seg.trim().to_string();
        let mut c = AnswerClaim { n, line, text: seg.clone(), source: None, path: String::new(), start: 0, end: 0, quote: String::new(), kind: Kind::Malformed };
        if let Some((s, e, src)) = source_span(&seg) {
            c.text = seg[..s].trim().to_string();
            c.quote = unquote(&seg[e..]);
            c.source = Some(src.clone());
            let bare = src.trim_matches('`').trim_end_matches('.');
            if bare.eq_ignore_ascii_case("none") {
                c.kind = Kind::None;
            } else if let Some((path, a, b)) = pointer(src.split([';', ',']).next().unwrap_or("")) {
                c.path = clean_path(&path);
                c.start = a;
                c.end = b;
                c.kind = Kind::Cited;
            }
        }
        spans.push((line - 1, to_source.filter(|_| c.kind == Kind::None).map_or(i - 1, |n| line - 1 + n)));
        claims.push(c);
    }
    let over_cap = claims.len().saturating_sub(MAX_CLAIMS);
    claims.truncate(MAX_CLAIMS);
    Answer { has_shape: true, claims, over_cap, lines: spans }
}

/// The benchmark's normalisation: Markdown marks and backslashes removed, curly quotes made straight, whitespace collapsed, lowercase.
pub fn norm(s: &str) -> String {
    let s: String = s
        .chars()
        .filter(|c| !matches!(c, '*' | '_' | '`' | '\\'))
        .map(|c| match c {
            '“' | '”' => '"',
            '’' | '‘' => '\'',
            c => c,
        })
        .collect();
    s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Resolved {
    pub resolves: bool,
    /// Whether it begins inside the file, so that some of its lines can be read.
    pub begins: bool,
    pub why: String,
    pub quote_in_range: Option<bool>,
    pub quote_line: Option<usize>,
}

/// Whether a file's bytes are no text that anyone can count lines in.
pub(crate) fn is_packed(bytes: &[u8]) -> bool {
    bytes.starts_with(b"%PDF") || bytes.starts_with(b"PK\x03\x04") || bytes[..bytes.len().min(8_000)].contains(&0)
}

pub(crate) fn file_lines(root: &Path, rel: &str) -> Option<Vec<String>> {
    let root = root.canonicalize().ok()?;
    let full: PathBuf = root.join(rel).canonicalize().ok()?;
    if !full.starts_with(&root) || !full.is_file() {
        return None;
    }
    let bytes = std::fs::read(&full).ok()?;
    // Of a PDF, a workbook and the like the lines are those of the text a capture keeps (LIB-27): its bytes have none.
    let kept = is_packed(&bytes).then(|| crate::capture::text_of(&full).ok()).flatten();
    let mut lines: Vec<String> = kept.map_or_else(|| String::from_utf8_lossy(&bytes), Into::into).split('\n').map(String::from).collect();
    // The newline that ends a file begins no line of its own.
    if lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    Some(lines)
}

/// Whether these lines hold a quote, already in the form of [`norm`]: as it stands, or as its letters and digits in order (CHK-13).
pub(crate) fn holds_quote(lines: &[String], quote: &str) -> bool {
    if norm(&lines.join(" ")).contains(quote) {
        return true;
    }
    let (want, want_after) = kept(quote);
    // A `>` that opens a line of Markdown marks a quotation. Before a number it may be a sign.
    let plain = |l: &String| match l.trim_start().strip_prefix('>') {
        Some(rest) if !rest.trim_start().starts_with(|c: char| c.is_ascii_digit()) => rest.to_string(),
        _ => l.clone(),
    };
    let (have, have_after) = kept(&norm(&lines.iter().map(plain).collect::<Vec<_>>().join(" ")));
    let same = |w: &[Kept], h: &[Kept]| w.iter().zip(h).all(|(w, h)| w.c == h.c);
    want.len() >= 12
        && have.windows(want.len()).enumerate().any(|(at, here)| {
            let next = have.get(at + want.len());
            same(&want, here)
                && want[1..].iter().zip(&here[1..]).all(|(w, h)| w.signs == h.signs && w.minus.agrees(h.minus))
                // The quote may start or stop between a sign and its number, never inside a number.
                && here[0].signs.ends_with(&want[0].signs)
                && (want[0].minus == Minus::No || want[0].minus.agrees(here[0].minus))
                && !(here[0].inside && want[0].signs.is_empty() && want[0].minus == Minus::No)
                && next.map_or(&have_after, |n| &n.signs).starts_with(&want_after)
                && !(next.is_some_and(|n| n.inside) && here[here.len() - 1].c.is_ascii_digit())
        })
}

#[derive(Clone, Copy, PartialEq)]
enum Minus {
    No,
    Yes,
    /// A hyphen or a dash, as in `COVID-19` or `the boats - 15 in all`.
    Unsure,
}

impl Minus {
    fn agrees(self, other: Minus) -> bool {
        self == other || self == Minus::Unsure || other == Minus::Unsure
    }
}

/// A letter or digit, with what stands before it that a looser match must not lose.
struct Kept {
    c: char,
    signs: String,
    minus: Minus,
    /// A digit that directly follows a digit, a decimal point or a minus.
    inside: bool,
}

/// The letters and digits of a text, and the signs after the last one.
fn kept(text: &str) -> (Vec<Kept>, String) {
    let chars: Vec<char> = text.chars().collect();
    let digit = |c: Option<&char>| c.is_some_and(char::is_ascii_digit);
    let (mut out, mut signs, mut minus) = (Vec::new(), String::new(), Minus::No);
    let mut joined = false; // the last character read belongs to the number that follows it
    for (i, &c) in chars.iter().enumerate() {
        let before = i.checked_sub(1).map(|p| chars[p]);
        let last_digit = digit(chars[..i].iter().rev().find(|c| !c.is_whitespace()));
        let (next_digit, touches) = (digit(chars[i + 1..].iter().find(|c| !c.is_whitespace())), digit(chars.get(i + 1)));
        let free = before.is_none_or(|b| !b.is_alphanumeric());
        let was_joined = std::mem::take(&mut joined);
        match c {
            c if c.is_alphanumeric() => {
                joined = c.is_ascii_digit();
                out.push(Kept { c, signs: std::mem::take(&mut signs), minus, inside: joined && was_joined });
                minus = Minus::No;
            }
            '<' | '>' | '=' | '±' | '%' => signs.push(c),
            '≤' => signs.push_str("<="),
            '≥' => signs.push_str(">="),
            '.' | '·' if next_digit && (last_digit || (free && touches && before != Some('.'))) => {
                signs.push('.');
                joined = touches;
            }
            '\u{2212}' | '-' | '\u{2010}'..='\u{2014}' if next_digit => {
                let sure = c == '\u{2212}' || (c != '\u{2014}' && (last_digit || (free && touches)));
                minus = if sure { Minus::Yes } else { Minus::Unsure };
                joined = sure && touches && !last_digit;
            }
            _ => {}
        }
    }
    (out, signs)
}

/// The deterministic checks of one cited claim.
pub fn resolve(root: &Path, c: &AnswerClaim) -> Resolved {
    let mut out = Resolved::default();
    if c.kind != Kind::Cited {
        out.why = "no readable source".into();
        return out;
    }
    let Some(lines) = file_lines(root, &c.path) else {
        out.why = "file not found".into();
        return out;
    };
    let n = lines.len();
    if c.start < 1 || c.start > n {
        out.why = format!("line {} is past the end of the file ({} lines)", c.start, n);
        return out;
    }
    out.begins = true;
    out.resolves = c.end <= n;
    if !out.resolves {
        out.why = format!("line {} is past the end of the file ({} lines)", c.end, n);
    }
    let a = c.start.saturating_sub(PAD).max(1);
    let mut b = (c.end + PAD).min(n);
    if b + 1 - a > CAP {
        b = a + CAP - 1;
    }
    let q = norm(&c.quote);
    if !q.is_empty() {
        let q = q.replace("...", "\0").replace('…', "\0");
        let mut parts: Vec<String> = q.split('\0').map(|p| p.trim().to_string()).filter(|p| p.chars().count() >= 4).collect();
        if parts.is_empty() {
            parts = vec![q.replace('\0', " ")];
        }
        let ok = parts.iter().all(|p| holds_quote(&lines[a - 1..b], p));
        out.quote_in_range = Some(ok);
        if !ok {
            let near = |i: &usize| holds_quote(&lines[*i..(i + 4).min(n)], &parts[0]);
            out.quote_line = (0..n).find(near).map(|i| i + 1);
        }
    }
    out
}

/// A place a pointer names: a path, its first line and its last.
pub(crate) type Place = (String, usize, usize);

/// The pointers of a statement, from what stands inside each `[source: …]`: parted by `;` or `,`, and `L20-L30` alone belongs to the path
/// before it. Each as it is written, with the place it names, if any. A file whose name holds a comma is one pointer.
pub(crate) fn places<'a>(roots: &[&Path], inside: impl Iterator<Item = &'a str>) -> Vec<(String, Option<Place>)> {
    let mut out: Vec<(String, Option<Place>)> = Vec::new();
    let mut last: Option<String> = None;
    let whole = |src: &str| pointer(src).is_some_and(|(path, ..)| roots.iter().any(|r| r.join(clean_path(&path)).is_file()));
    for part in inside.flat_map(|src| if whole(src) { vec![src] } else { src.split([';', ',']).collect() }) {
        let part = part.trim().trim_matches('`');
        if part.is_empty() {
            continue;
        }
        let place = pointer(part).or_else(|| pointer(&format!("{}#{part}", last.as_deref()?)));
        last = place.as_ref().map(|p| p.0.clone()).or(last);
        out.push((part.to_string(), place));
    }
    out
}

/// The lines a pointer names with a few around them, as a text and one by one, and the whole file. A range that runs past the end stops
/// there; `None` where no file is, or the range begins past its end.
pub(crate) fn lines_at(root: &Path, (path, start, end): &Place) -> Option<(Text, Vec<String>, Vec<String>)> {
    let all = file_lines(root, path).filter(|l| (1..=l.len()).contains(start))?;
    let from = start.saturating_sub(PAD + 1);
    let near = all[from..(end + PAD).min(all.len())].to_vec();
    Some((Text::new(path.clone(), from + 1, near.join("\n")), near, all))
}

fn cited(root: &Path, c: &AnswerClaim) -> Text {
    lines_at(root, &(c.path.clone(), c.start, c.end)).map_or_else(|| Text::new(c.path.clone(), 1, ""), |(text, ..)| text)
}

/// The quotations of three words or more on a line. A straight mark opens after a space or an opening bracket and closes before anything but a
/// letter or digit, and marks of the other kind inside it belong to it, so the words between two quotations are never taken for one.
pub(crate) fn quotations(line: &str) -> Vec<String> {
    let chars: Vec<char> = line.chars().collect();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < chars.len() {
        let opens = chars[i] == '“' || (chars[i] == '"' && (i == 0 || !chars[i - 1].is_alphanumeric()));
        if !opens {
            i += 1;
            continue;
        }
        let mark = if chars[i] == '“' { '”' } else { '"' };
        let ends = |j: &usize| chars[*j] == mark && (mark == '”' || chars.get(j + 1).is_none_or(|c| !c.is_alphanumeric()));
        let Some(end) = (i + 1..chars.len()).find(ends) else {
            i += 1;
            continue;
        };
        let q = markers::norm(&chars[i + 1..end].iter().collect::<String>());
        if q.split_whitespace().count() >= 3 {
            out.push(q);
        }
        i = end + 1;
    }
    out
}

const UNJUDGED: &str = "whether the source supports it is not judged";

const CITED: &str = "the cited lines";

/// Where what a text names is looked for: the folders a pointer to a file starts from, the first that has it, and the library.
#[derive(Clone, Default)]
pub(crate) struct Known<'a> {
    pub roots: Vec<&'a Path>,
    pub library: Option<&'a Library>,
    pub section: Option<&'a str>,
}

impl Known<'_> {
    /// The first folder that has a file. In the library only what this project may read is there (LIB-3).
    fn root_of(&self, rel: &str) -> Option<&Path> {
        let open = |r: &Path| self.library.is_none_or(|l| l.root != r || crate::check::library_file(l, rel));
        self.roots.iter().copied().find(|r| !rel.is_empty() && r.join(rel).is_file() && open(r))
    }

    /// What stands inside a `[source: …]`, with the ids of the operator's own words turned into their lines (LIB-27).
    fn as_lines(&self, src: String) -> String {
        self.library.map(|l| crate::operators_words::as_lines(l, self.section.unwrap_or(&l.current), &src)).unwrap_or(src)
    }

    fn has_file(&self, src: &str) -> bool {
        let src = self.as_lines(src.into());
        let named = |src: &str, place: Option<Place>| clean_path(&place.map_or_else(|| src.to_string(), |p| p.0));
        places(&self.roots, std::iter::once(src.as_str())).into_iter().any(|(src, place)| self.root_of(&named(&src, place)).is_some())
    }

    /// With no library to ask, a marker is taken for one that names something.
    fn has_record(&self, marker: &str) -> bool {
        let held = |l: &Library, c: &markers::Cite| if c.source { l.source_for(self.section, &c.id).is_some() } else { l.claim_for(self.section, c.id.trim_start_matches("c-")).is_some() };
        markers::markers(marker).iter().any(|c| self.library.is_none_or(|l| held(l, c)))
    }

    /// A line or statement without the pointers and markers it shows as examples, and how many those were: in backticks, and naming
    /// neither a file nor a record that is there (CHK-13). One in backticks that names what is there stays, and is checked like any other.
    pub fn without_examples(&self, text: &str) -> (String, usize) {
        let (mut out, mut at, mut examples) = (String::new(), 0, 0);
        for (s, e) in markers::code_spans(text) {
            let code = &text[s..e];
            let shown = markers::examples_in(code);
            if shown == 0 {
                continue;
            }
            let files = source_spans(code).into_iter().map(|(a, b)| (a, b, source_span(&code[a..b]).is_some_and(|(.., src)| self.has_file(&src))));
            let records = markers::marker_spans(code).into_iter().map(|(a, b)| (a, b, self.has_record(&code[a..b])));
            let (real, mut none): (Vec<_>, Vec<_>) = files.chain(records).partition(|(.., real)| *real);
            out.push_str(&text[at..s]);
            at = e;
            examples += shown.saturating_sub(real.len());
            if !real.is_empty() {
                let mut kept = code.to_string();
                none.sort_unstable();
                none.iter().rev().for_each(|(a, b, _)| kept.replace_range(*a..*b, ""));
                out.push_str(&kept);
            }
        }
        (out + &text[at..], examples)
    }

    /// Whether a statement cites a source: a marker, or a pointer that does not say there is none.
    pub fn cites(&self, text: &str) -> bool {
        let said = self.without_examples(text).0;
        let named = |(s, e): (usize, usize)| source_span(&said[s..e]).is_some_and(|(.., src)| !src.trim_matches(['`', '.', ' ']).eq_ignore_ascii_case("none"));
        !markers::markers(&said).is_empty() || source_spans(&said).into_iter().any(named)
    }
}

/// What a line or a statement says and points at, held to CHK-13: every pointer in it, with the quotes and numbers beside it. None where it
/// points at nothing. `library` says why there is none in `known`, and `signs` what stands before it for its numbers (CHK-6).
pub(crate) fn hold(known: &Known, library: Result<&Library, &str>, path: &str, (line, text): (usize, &str), signs: Signs, notes: &mut Notes) -> Option<Vec<Finding>> {
    let mut out = Vec::new();
    let mut push = |rule: &'static str, level: Level, reason: String| out.push(Finding { path: path.into(), line, rule, level, reason });
    let mut statement = known.without_examples(text).0;
    let (mut sources, mut roots) = (Vec::new(), known.roots.clone());
    while let Some((s, e, src)) = source_span(&statement) {
        let lines = known.as_lines(src.clone());
        // The operator's lists stand in the library, also where a text may name nothing else there.
        roots.extend(known.library.filter(|l| lines != src && !roots.contains(&l.root.as_path())).map(|l| l.root.as_path()));
        sources.push(lines);
        statement.replace_range(s..e, "");
    }
    let known = &Known { roots, ..known.clone() };
    let empty = sources.iter().filter(|src| src.split([';', ',']).all(|part| part.trim().trim_matches('`').is_empty())).count();
    let mut sources = places(&known.roots, sources.iter().map(String::as_str));
    sources.extend(std::iter::repeat_n((String::new(), None), empty));
    let cites = markers::markers(&statement);
    if sources.is_empty() && cites.is_empty() {
        return None;
    }
    let mut quotes = quotations(&markers::strip_markers(&statement));
    let said = quotes.clone();
    let mut elsewhere: Vec<(String, usize)> = Vec::new();
    let mut files: Vec<Text> = Vec::new();
    let (mut failed, mut noted) = (false, false);
    for (src, place) in &sources {
        if src.trim_end_matches('.').eq_ignore_ascii_case("none") {
            push("CHK-2", Level::Noted, "says it has no source".into());
            noted = true;
            continue;
        }
        let Some((rel, start, end)) = place.clone() else {
            let there = known.root_of(&clean_path(src)).is_some();
            push("CHK-3", if there { Level::Noted } else { Level::Failed }, if there { format!("{src} names no lines, so nothing in it was compared") } else { format!("no readable pointer in `{src}` (path#L10-L20)") });
            (noted, failed) = (noted || there, failed || !there);
            if there {
                files.push(Text::new(clean_path(src), 1, ""));
            }
            continue;
        };
        let mut c = AnswerClaim { n: 0, line, text: String::new(), source: None, path: clean_path(&rel), start, end, quote: String::new(), kind: Kind::Cited };
        let read = known.root_of(&c.path).map(|root| (root, resolve(root, &c)));
        let why = read.as_ref().map_or("file not found", |(_, r)| r.why.as_str());
        if !why.is_empty() {
            push("CHK-3", Level::Failed, format!("{src} does not resolve: {why}"));
            failed = true;
        }
        let Some((root, _)) = read.filter(|(_, r)| r.begins) else { continue };
        quotes.retain(|q| {
            c.quote = q.clone();
            let r = resolve(root, &c);
            if let (Some(false), Some(l)) = (r.quote_in_range, r.quote_line) {
                elsewhere.push((q.clone(), l));
            }
            r.quote_in_range != Some(true)
        });
        files.push(cited(root, &c));
    }
    // A line that opens with its marker is an entry in a list of sources, not a statement.
    if said.is_empty() && !(files.is_empty() && cites.is_empty()) && !markers::strip_markers(&statement).trim_matches(|c: char| !c.is_alphanumeric()).is_empty() {
        notes.no_quote(line);
    }
    let read_any = files.iter().any(|t| !t.body.text.is_empty());
    let mut looked_up = false;
    if !cites.is_empty() {
        let pick = |source| cites.iter().filter(|c| c.source == source).map(|c| c.id.clone()).collect();
        match library {
            Ok(lib) => {
                let m = crate::check::mark(lib, known.section, &Claim { statement: &statement, signs, quotes: std::mem::take(&mut quotes), sources: pick(true), claims: pick(false), files: std::mem::take(&mut files), elsewhere: &elsewhere });
                looked_up = true;
                notes.add(line, &m.numbers);
                failed |= m.level == Level::Failed;
                noted |= m.level == Level::Noted;
                if m.level != Level::Checked {
                    push(m.rule, m.level, m.reason);
                }
            }
            Err(why) => {
                let why = if why == crate::cli::NO_LIBRARY { "no library is set up here".to_string() } else { format!("the library could not be read ({why})") };
                push("CHK-3", Level::Noted, format!("{why}, so its `[s-…]` was not looked up"));
                quotes.clear();
                noted = true;
            }
        }
    }
    for q in &quotes {
        if let Some(why) = unsure_of(q, &elsewhere, &files) {
            push("CHK-4", Level::Noted, why);
            noted = true;
        } else if read_any {
            push("CHK-4", Level::Failed, format!("the quote is not in the cited file: {}", markers::short(q)));
            failed = true;
        }
    }
    if !looked_up && read_any {
        files.extend(said.iter().filter(|q| !quotes.contains(q) || elsewhere.iter().any(|(e, _)| e == *q)).map(|q| Text::quote(q)));
        let read = numbers::read(&statement, signs, &files);
        if let Some((_, why)) = numbers::said(&read, CITED) {
            push("CHK-6", Level::Noted, why);
            noted = true;
        }
        notes.add(line, &read);
    }
    if !failed && !noted {
        push("CHK-2", Level::Checked, format!("the pointers resolve and what is quoted is there; {UNJUDGED}"));
    }
    Some(out)
}

/// Why a quotation that is in nothing read here is noted and not failed: it stands elsewhere in a cited file, or a file is cited whole.
pub(crate) fn unsure_of(q: &str, elsewhere: &[(String, usize)], files: &[Text]) -> Option<String> {
    if let Some((_, l)) = elsewhere.iter().find(|(e, _)| e == q) {
        return Some(format!("the quote stands near line {l} of that file, not in the cited lines: {}", markers::short(q)));
    }
    files.iter().any(|t| t.body.text.is_empty()).then(|| format!("the quote is in nothing read here, and a cited file names no lines: {}", markers::short(q)))
}

/// The note on the pointers a text only shows, if any.
pub(crate) fn examples_note(path: &str, examples: usize) -> Option<Finding> {
    let (s, was) = if examples == 1 { ("", "was") } else { ("s", "were") };
    (examples > 0).then(|| Finding { path: path.into(), line: 1, rule: "CHK-13", level: Level::Noted, reason: format!("{examples} pointer{s} in code {was} read as an example and not checked") })
}

/// Every pointer line by line, outside the lines of `claims`; then how many lines point somewhere, and how many state a number and do not.
fn by_line(root: &Path, library: Result<&Library, &str>, path: &str, text: &str, claims: &[(usize, usize)], notes: &mut Notes) -> (Vec<Finding>, usize, usize) {
    let mut out = Vec::new();
    let known = Known { roots: vec![root], library: library.ok(), section: None };
    // A block that holds claims is how the whole answer was given.
    let blocks: Vec<markers::Block> = markers::code_blocks(text).into_iter().filter(|b| !claims.iter().any(|(first, last)| *first <= b.last && b.first <= *last)).collect();
    let within = |i: usize| blocks.iter().any(|b| (b.first..=b.last).contains(&i));
    let (mut pointed, mut bare, mut examples) = (0, 0, 0);
    let lines: Vec<&str> = text.lines().collect();
    let signs = numbers::signs(&lines);
    for (i, line) in lines.iter().copied().enumerate() {
        if within(i) {
            examples += markers::examples_in(line);
            continue;
        }
        out.extend(crate::check::raw_marker(line).map(|(_, reason)| Finding { path: path.into(), line: i + 1, rule: "CHK-7", level: Level::Failed, reason }));
        if claims.iter().any(|(first, last)| (*first..=*last).contains(&i)) {
            continue;
        }
        examples += known.without_examples(line).1;
        out.extend(unclosed(line).map(|reason| Finding { path: path.into(), line: i + 1, rule: "CHK-3", level: Level::Failed, reason }));
        match hold(&known, library, path, (i + 1, line), signs[i], notes) {
            Some(found) => {
                pointed += 1;
                out.extend(found);
            }
            None => bare += usize::from(!line.starts_with('#') && numbers::states_one(line)),
        }
    }
    out.extend(crate::check::block_quotations(&known, path, text, 0));
    out.extend(examples_note(path, examples));
    out.extend(crate::check::not_read(path, "CHK-13", blocks.iter().map(Into::into).collect(), 0));
    (out, pointed, bare)
}

/// Work of any shape, line by line. A line that points nowhere is not failed; those that state a number are counted.
pub(crate) fn check_ordinary(root: &Path, library: Result<&Library, &str>, path: &str, text: &str) -> Vec<Finding> {
    let mut notes = Notes::default();
    let (mut out, pointed, bare) = by_line(root, library, path, text, &[], &mut notes);
    let mut push = |reason: String| out.push(Finding { path: path.into(), line: 1, rule: "CHK-13", level: Level::Noted, reason });
    if pointed == 0 {
        push("no pointer in it (`[source: path#L10-L20]` or `[s-…]`), so nothing was checked".into());
    } else if bare > 0 {
        push(format!("{bare} line{} with a number {} to no source", if bare == 1 { "" } else { "s" }, if bare == 1 { "points" } else { "point" }));
    }
    out.extend(notes.findings(path));
    out
}

/// Check an answer against the files under `root`. One finding per claim (its mark) and one per flag.
pub fn check(root: &Path, library: Result<&Library, &str>, path: &str, text: &str) -> Vec<Finding> {
    let a = parse(text);
    if !a.has_shape || a.claims.is_empty() {
        return check_ordinary(root, library, path, text);
    }
    let mut notes = Notes::default();
    let mut out = by_line(root, library, path, text, &a.lines, &mut notes).0;
    let mut push = |line: usize, rule: &'static str, level: Level, reason: String| out.push(Finding { path: path.into(), line, rule, level, reason });
    if a.over_cap > 0 {
        push(1, "CHK-5", Level::Noted, format!("{} claims past the first {} were not checked", a.over_cap, MAX_CLAIMS));
    }
    let signs = numbers::signs(&text.lines().collect::<Vec<_>>());
    for c in &a.claims {
        match c.kind {
            Kind::Malformed => push(c.line, "CHK-3", Level::Failed, format!("claim {}: no readable [source: path#Lstart-Lend]", c.n)),
            Kind::None => push(c.line, "CHK-2", Level::Noted, format!("claim {}: cites no source", c.n)),
            Kind::Cited => {
                let r = resolve(root, c);
                let src = c.source.clone().unwrap_or_default();
                if !r.begins || (!r.resolves && c.end + 1 - c.start <= MAX_RANGE) {
                    push(c.line, "CHK-3", Level::Failed, format!("claim {}: the citation {} does not resolve: {}", c.n, src, r.why));
                } else if c.end + 1 - c.start > MAX_RANGE {
                    push(c.line, "CHK-3", Level::Failed, format!("claim {}: the cited range is longer than {} lines", c.n, MAX_RANGE));
                } else if c.quote.is_empty() {
                    push(c.line, "CHK-4", Level::Failed, format!("claim {}: no quote given", c.n));
                } else if r.quote_in_range == Some(false) {
                    let near = r.quote_line.map_or(" or anywhere in that file".to_string(), |l| format!(" (text like it is near line {} of that file)", l));
                    push(c.line, "CHK-4", Level::Failed, format!("claim {}: the quote is not in {}#L{}-L{}{}", c.n, c.path, c.start, c.end, near));
                } else {
                    let read = numbers::read(&c.text, signs.get(c.line.saturating_sub(1)).copied().unwrap_or_default(), &[Text::quote(&c.quote), cited(root, c)]);
                    notes.add(c.line, &read);
                    match numbers::said(&read, CITED) {
                        None => push(c.line, "CHK-2", Level::Checked, format!("claim {}: citation resolves and the quote is in the cited lines; {UNJUDGED}", c.n)),
                        Some((_, why)) => push(c.line, "CHK-6", Level::Noted, format!("claim {}: {why}", c.n)),
                    }
                }
            }
        }
    }
    out.extend(notes.findings(path));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chk_3_pointer_forms_parse() {
        assert_eq!(pointer("src/a.rs#L10-L12"), Some(("src/a.rs".into(), 10, 12)));
        assert_eq!(pointer("`src/a.rs`:7"), Some(("src/a.rs".into(), 7, 7)));
        assert_eq!(pointer("a.md#L12–L9"), Some(("a.md".into(), 9, 12)));
        assert_eq!(pointer("a.md#12..14"), Some(("a.md".into(), 12, 14)));
        assert_eq!(pointer("nothing here"), None);
    }

    #[test]
    fn chk_4_the_words_between_two_quotations_are_not_one() {
        let l = "\"“Alice is an admin” grants it\" [x]; \"the lone exception is this\" and more words here. It said “one two three” (\"four five six\").";
        assert_eq!(quotations(l), vec!["“Alice is an admin” grants it", "the lone exception is this", "one two three", "four five six"]);
        assert!(quotations("a 5\" pipe and a 6\" pipe").is_empty());
    }

    #[test]
    fn chk_4_answer_claims_parse_with_quote_and_none() {
        let a = parse("ANSWER: It lags.\n\nCLAIMS:\n1. The tide lags [source: t.md#L1-L2] \"turns later\"\n2. **Unsourced** [source: none]\n3. No source at all\n");
        assert!(a.has_shape);
        assert_eq!(a.claims.len(), 3);
        assert_eq!((a.claims[0].kind.clone(), a.claims[0].quote.as_str(), a.claims[0].line), (Kind::Cited, "turns later", 4));
        assert_eq!(a.claims[1].kind, Kind::None);
        assert_eq!(a.claims[2].kind, Kind::Malformed);
    }
}
