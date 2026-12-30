//! Citation markers and the plain-text helpers of the page check: moved from the old engine's `library_page_check.rs` at
//! dd210752160d38066400ecb83bd54b1b5aa26a16 (move map 3.7, MOVE AND CUT). The functions here are unchanged except that private ones are
//! now `pub` so the checker can use them, and that what is code is read in one place. Cut: the banner, the bibliography table, picture credits, figures, topic sections, held and
//! private text, knowledge-base records and every read of the old store; the new checker (`check.rs`) reads the library files instead.
//!
//! A page cites with `[s-<source id>]` and `[c-<claim id>]` markers. A bracket followed by `(` is a link, not a marker.

use std::collections::BTreeSet;

pub const SHOWN: [&str; 6] = ["● validated", "○ not validated", "◆ not validated", "◐ not validated", "✕ disproved", "○ vetted"];

pub fn short(s: &str) -> String {
    let one: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    if one.chars().count() > 80 {
        format!("{}…", one.chars().take(79).collect::<String>())
    } else {
        one
    }
}

/// One citation marker entry: `c-…` for a claim, `s-<source id>` for a source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cite {
    pub id: String,
    pub source: bool,
    /// The lines of its captured text that it names: `[s-tide#L10-L20]`.
    pub lines: Option<(usize, usize)>,
    /// The status text the marker itself printed, if any (`● validated`).
    pub shown: Option<String>,
}

impl Cite {
    pub fn label(&self) -> String {
        if self.source {
            format!("s-{}", self.id)
        } else {
            self.id.clone()
        }
    }
}

/// `s-tide#L10-L20` parted into the source and the lines; a source without lines as it stands. None when what follows the `#` is no line.
pub(crate) fn with_lines(marker: &str) -> Option<(&str, Option<(usize, usize)>)> {
    let Some((id, lines)) = marker.split_once('#') else { return Some((marker, None)) };
    let (from, to) = lines.split_once('-').unwrap_or((lines, lines));
    let line = |l: &str| l.strip_prefix('L').filter(|n| n.bytes().all(|b| b.is_ascii_digit()))?.parse::<usize>().ok().filter(|n| *n > 0);
    let (from, to) = (line(from)?, line(to)?);
    (id.starts_with("s-") && from <= to).then_some((id, Some((from, to))))
}

/// The records one marker names, or `None` when the bracket is not a marker.
pub fn marker(tok: &str) -> Option<Vec<Cite>> {
    let inner = tok.strip_prefix('[')?.strip_suffix(']')?;
    let mut out = Vec::new();
    for seg in inner.split([',', ';']) {
        let seg = seg.trim();
        let (id, rest) = seg.split_once(' ').map_or((seg, ""), |(a, b)| (a, b.trim()));
        let (id, lines) = with_lines(id)?;
        let (source, bare) = match id.strip_prefix("s-") {
            Some(b) => (true, b),
            None if id.starts_with("c-") || id.starts_with("f-") => (false, id),
            None => return None,
        };
        // The library's id characters. A stop or `_` does not begin an id, and a stop does not close one: that is a sentence's.
        let name = if source { bare } else { &bare[2..] };
        let chars = !name.is_empty() && !name.starts_with(['.', '_']) && !name.ends_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
        if !chars || !(rest.is_empty() || SHOWN.contains(&rest)) {
            return None;
        }
        out.push(Cite { id: bare.to_string(), source, lines, shown: (!rest.is_empty()).then(|| rest.to_string()) });
    }
    Some(out)
}

/// Marker spans (byte range and the records named) in `text`. A bracket followed by `(` is a link, not a marker.
pub fn scan(text: &str) -> Vec<(usize, usize, Vec<Cite>)> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(p) = text[i..].find('[') {
        let start = i + p;
        // A marker holds no other bracket.
        let Some(e) = text[start + 1..].find(['[', ']']).map(|e| start + 1 + e) else { break };
        let end = e + 1;
        i = e;
        if text[e..].starts_with(']') && !text[end..].starts_with('(') {
            if let Some(c) = marker(&text[start..end]) {
                out.push((start, end, c));
                i = end;
            }
        }
    }
    out
}

/// The byte ranges of the markers in `text`.
pub fn marker_spans(text: &str) -> Vec<(usize, usize)> {
    scan(text).into_iter().map(|(s, e, _)| (s, e)).collect()
}

pub fn markers(text: &str) -> Vec<Cite> {
    let mut seen = BTreeSet::new();
    scan(text).into_iter().flat_map(|(_, _, c)| c).filter(|c| seen.insert((c.source, c.id.clone()))).collect()
}

pub fn strip_markers(text: &str) -> String {
    let mut out = String::new();
    let mut at = 0;
    for (s, e, _) in scan(text) {
        out.push_str(&text[at..s]);
        at = e;
    }
    out.push_str(&text[at..]);
    out
}

pub fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn blocks(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur: Vec<&str> = Vec::new();
    for l in body.lines() {
        if l.trim().is_empty() {
            if !cur.is_empty() {
                out.push(cur.join("\n"));
                cur.clear();
            }
        } else {
            cur.push(l);
        }
    }
    if !cur.is_empty() {
        out.push(cur.join("\n"));
    }
    out
}

pub fn separator_row(l: &str) -> bool {
    let t = l.trim();
    t.starts_with('|') && t.contains('-') && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

pub fn is_table(block: &str) -> bool {
    let lines: Vec<&str> = block.lines().collect();
    lines.windows(2).any(|w| w[0].trim_start().starts_with('|') && separator_row(w[1]))
}

/// A block of code: its first and last line from 0, its fences included. One that no fence closes runs to the end of the text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    pub first: usize,
    pub last: usize,
    pub closed: bool,
}

/// The blocks of code in a text, between fences of three or more backticks or tildes, also where a list item opens one. This and
/// [`code_spans`] are the one reading of what is code in the checks (CHK-5).
pub fn code_blocks(text: &str) -> Vec<Block> {
    let mut out = Vec::new();
    let mut open: Option<(usize, char, usize)> = None;
    let mut last = 0;
    for (i, line) in text.lines().enumerate() {
        last = i;
        let t = line.trim();
        let t = if open.is_none() { crate::units::list_item(line).unwrap_or(t) } else { t };
        let Some(mark) = t.chars().next().filter(|c| matches!(c, '`' | '~')) else { continue };
        let run = t.chars().take_while(|c| *c == mark).count();
        match open {
            // A fence is closed by its own kind, at least as long, with nothing after it.
            Some((first, m, n)) if m == mark && run >= n && run == t.len() => {
                out.push(Block { first, last: i, closed: true });
                open = None;
            }
            // Backticks after the opening ones make it code within a line.
            None if run >= 3 && !(mark == '`' && t[run..].contains('`')) => open = Some((i, mark, run)),
            _ => {}
        }
    }
    out.extend(open.map(|(first, ..)| Block { first, last, closed: false }));
    out
}

/// What stands in backticks in one line or statement, the marks included: from a run of them to the next run of as many.
pub fn code_spans(text: &str) -> Vec<(usize, usize)> {
    let run = |at: usize| text[at..].bytes().take_while(|b| *b == b'`').count();
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(open) = text[at..].find('`').map(|i| at + i) {
        let marks = run(open);
        let mut close = open + marks;
        at = loop {
            let Some(next) = text[close..].find('`').map(|i| close + i) else { break open + marks };
            close = next + run(next);
            if close - next == marks {
                out.push((open, close));
                break close;
            }
        };
    }
    out
}

/// Where a quotation stands in a line or statement: its opening mark and its closing one, by the same signs as [`crate::answer::quotations`].
/// A mark with a space where its words should be opens or closes none.
pub fn quoted(text: &str) -> Vec<(usize, usize)> {
    let c: Vec<(usize, char)> = text.char_indices().collect();
    let is = |i: usize, f: fn(char) -> bool| c.get(i).is_some_and(|(_, c)| f(*c));
    let (mut out, mut i) = (Vec::new(), 0);
    while i < c.len() {
        let opens = c[i].1 == '“' || (c[i].1 == '"' && !(i > 0 && is(i - 1, char::is_alphanumeric)));
        let mark = if c[i].1 == '“' { '”' } else { '"' };
        let ends = |j: &usize| c[*j].1 == mark && !is(j - 1, char::is_whitespace) && (mark == '”' || !is(j + 1, char::is_alphanumeric));
        match (i + 1..c.len()).find(ends).filter(|_| opens && !is(i + 1, char::is_whitespace)) {
            Some(end) => {
                out.push((c[i].0, c[end].0));
                i = end + 1;
            }
            None => i += 1,
        }
    }
    out
}

/// A line or statement with a space for each piece of code in it.
pub fn without_code(text: &str) -> String {
    let (mut out, mut at) = (String::new(), 0);
    for (s, e) in code_spans(text) {
        out.push_str(&text[at..s]);
        out.push(' ');
        at = e;
    }
    out + &text[at..]
}

/// How many markers and pointers a piece of code shows, placeholders such as `[s-<id>]` included.
pub fn examples_in(code: &str) -> usize {
    let code = code.to_lowercase();
    ["[source", "[s-", "[c-"].iter().map(|m| code.matches(m).count()).sum()
}

/// How many markers and pointers the code blocks of a text show.
pub fn examples_in_blocks(text: &str) -> usize {
    let lines: Vec<&str> = text.lines().collect();
    code_blocks(text).iter().flat_map(|b| &lines[b.first..=b.last]).map(|l| examples_in(l)).sum()
}

/// The anchors the headings of `body` make: lowercase, letters and digits kept, spaces and hyphens as hyphens, the rest dropped
/// (the same rule the reader uses for `#section` links).
pub fn heading_slugs(body: &str) -> BTreeSet<String> {
    let blocks = code_blocks(body);
    let mut out = BTreeSet::new();
    for (i, line) in body.lines().enumerate() {
        let t = line.trim_start();
        let hashes = t.chars().take_while(|c| *c == '#').count();
        if blocks.iter().any(|b| (b.first..=b.last).contains(&i)) || hashes == 0 || hashes > 6 || !t[hashes..].starts_with(' ') {
            continue;
        }
        out.insert(slug_of(t[hashes..].trim()));
    }
    out
}

pub fn slug_of(heading: &str) -> String {
    heading
        .to_lowercase()
        .chars()
        .filter_map(|c| {
            if c.is_alphanumeric() {
                Some(c)
            } else if c == ' ' || c == '-' {
                Some('-')
            } else {
                None
            }
        })
        .collect()
}

/// Every `](target)` of a markdown link or image, and bare http(s) URLs, with whether it is an image.
pub fn refs(text: &str) -> Vec<(bool, String)> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(p) = text[i..].find("](") {
        let at = i + p;
        let after = at + 2;
        let Some(close) = text[after..].find(')') else {
            break;
        };
        let image = text[..at].rfind('[').is_some_and(|o| text[..o].ends_with('!'));
        out.push((image, text[after..after + close].trim().to_string()));
        i = after + close + 1;
    }
    for scheme in ["https://", "http://"] {
        let mut j = 0;
        while let Some(p) = text[j..].find(scheme) {
            let s = j + p;
            let e = text[s..].find(|c: char| c.is_whitespace() || matches!(c, ')' | '>' | ']' | '"' | '<')).map_or(text.len(), |x| s + x);
            let url = text[s..e].to_string();
            if !out.iter().any(|(_, t)| *t == url) {
                out.push((false, url));
            }
            j = e.max(s + 1);
        }
    }
    out
}

/// An italic one-line pointer to another page of the encyclopedia, with no quotation marks in it (`specs/097` §3).
pub fn is_hatnote(q: &str) -> bool {
    q.len() > 2 && q.starts_with('*') && q.ends_with('*') && q.contains("](page:") && !q.contains(['"', '“', '”'])
}

pub fn quotes_of(block: &str) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    let mut quoted = Vec::new();
    let mut rest = Vec::new();
    for l in block.lines() {
        match l.trim_start().strip_prefix('>') {
            // A hatnote (`> *This page is about X. For Y, see [Y](page:y).*`) quotes nothing: it is the page's own pointer.
            Some(q) if is_hatnote(q.trim()) => {}
            Some(q) => quoted.push(q.trim().to_string()),
            None => rest.push(l),
        }
    }
    if !quoted.is_empty() {
        out.push((norm(&strip_markers(&quoted.join(" "))), true));
    }
    let text = strip_markers(&rest.join(" "));
    let mut open: Option<usize> = None;
    for (i, c) in text.char_indices() {
        match (c, open) {
            ('"' | '“', None) => open = Some(i + c.len_utf8()),
            ('"' | '”', Some(s)) => {
                let q = norm(&text[s..i]);
                if q.split_whitespace().count() >= 3 {
                    out.push((q, false));
                }
                open = None;
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chk_3_markers_name_sources_and_claims_and_a_link_is_not_a_marker() {
        let m = markers("A [s-tide-1] and [c-lag, s-far-2] but [s-x](http://x) and [not a marker].");
        let labels: Vec<String> = m.iter().map(Cite::label).collect();
        assert_eq!(labels, vec!["s-tide-1", "c-lag", "s-far-2"]);
        assert_eq!(strip_markers("A [s-tide-1]."), "A .");
    }

    #[test]
    fn chk_3_a_marker_takes_the_library_id_characters_but_not_a_leading_or_a_closing_stop() {
        let labels = |t: &str| markers(t).iter().map(Cite::label).collect::<Vec<_>>();
        assert_eq!(labels("A [s-arxiv.org_2401.1] and [c-lag_v1.2; s-a_b ● validated]."), vec!["s-arxiv.org_2401.1", "c-lag_v1.2", "s-a_b"]);
        for bad in ["[s-.hidden]", "[s-_x]", "[c-.x]", "[c-_x]", "[s-tide-1.]", "[c-lag.]", "[s-]", "[c-]", "[s-a/../b]"] {
            assert!(markers(bad).is_empty(), "{bad}");
        }
        assert_eq!(strip_markers("It turned [s-a.b]. Then."), "It turned . Then.");
    }

    #[test]
    fn chk_2_a_status_typed_on_a_marker_is_parsed_so_it_can_be_ignored() {
        let m = markers("A [s-tide-1 ● validated].");
        assert_eq!(m[0].shown.as_deref(), Some("● validated"));
    }

    #[test]
    fn chk_4_quotes_of_a_block() {
        let q = quotes_of("He said \"the tide turns later\" [s-tide-1].\n> A quoted block line.");
        assert!(q.contains(&("the tide turns later".to_string(), false)), "{q:?}");
        assert!(q.contains(&("A quoted block line.".to_string(), true)), "{q:?}");
    }
}
