//! Where the headings of a Markdown text stand, as CommonMark reads its blocks. What a `##` section holds decides which guidance is given
//! (LAYER-3), so a `#` line in a code block, a comment, a list or a quotation must not count, and a heading in any of its forms must.
//! Only what bears on that is read: no inline text, and no link definitions. It leaves the standard in two places, for the reader of this
//! text is a model, which sees a heading there or none: a `#` or `##` heading, or a fence, ends a block that a tag opened, and an underline makes a
//! heading only of one line that stands alone.

/// What the block that is open last can still take.
#[derive(Clone, Copy)]
enum Leaf {
    None,
    /// A paragraph, from this line.
    Text(usize),
    /// A fenced code block: its character and length.
    Fence(char, usize),
    /// An HTML block, and the text that ends it; an empty line when that is empty.
    Html(&'static str),
}

/// The blocks of one container that are still open.
struct Blocks {
    leaf: Leaf,
    /// The quotation (`None`) or the list item, with the width of its indent, that is open in it.
    inside: Option<(Option<usize>, Box<Blocks>)>,
    /// Whether it has held anything yet.
    seen: bool,
    /// How many containers it stands in.
    depth: usize,
}

/// Past this many containers in one another a line is only text: no page needs more, and a damaged one must not use up the stack.
const DEEP: usize = 100;

/// The names that open an HTML block which an empty line ends.
const HTML: &str = " address article aside base basefont blockquote body caption center col colgroup dd details dialog dir div dl dt fieldset figcaption figure footer form frame frameset h1 h2 h3 h4 h5 h6 head header hr html iframe legend li link main menu menuitem nav noframes ol optgroup option p param search section summary table tbody td tfoot th thead title tr track ul ";

/// The headings of a Markdown text as (line index, level, text): the ones that stand in no list and no quotation. An underlined heading
/// starts at the first line of its text.
pub fn headings(text: &str) -> Vec<(usize, usize, String)> {
    read(text).0
}

/// One section of a Markdown text: from the heading whose text is `heading` (case ignored) to the next heading of the same or a higher
/// level.
pub fn section_of(text: &str, heading: &str) -> Option<String> {
    let want = heading.trim().trim_start_matches('#').trim().to_lowercase();
    let lines: Vec<&str> = text.lines().collect();
    let all = headings(text);
    let at = all.iter().position(|h| h.2.to_lowercase() == want)?;
    let (start, lv, _) = all[at];
    let end = all[at + 1..].iter().find(|h| h.1 <= lv).map_or(lines.len(), |h| h.0);
    Some(lines[start..end].join("\n").trim_end().to_string() + "\n")
}

/// The headings, and for each line whether it stands in a code block or a comment that somebody closed.
fn read(text: &str) -> (Vec<(usize, usize, String)>, Vec<bool>) {
    let lines: Vec<&str> = text.lines().collect();
    let mut open = Blocks::new();
    let (mut found, mut code, mut since) = (Vec::new(), vec![false; lines.len()], None);
    for n in 0..lines.len() {
        found.extend(open.take(&spaced(lines[n], 0), n, &lines));
        if open.in_code() {
            since.get_or_insert(n);
        } else if let Some(from) = since.take() {
            code[from..n].fill(true);
        }
    }
    (found, code)
}

/// The lines that may have been meant as a heading and were not read as one, as (line index, text): a `##` line wherever it stands, and,
/// where no closed block holds it, a `#` line, one with no space after its signs, and a line with an underline.
pub(crate) fn doubtful(text: &str) -> Vec<(usize, &str)> {
    let (found, code) = read(text);
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let meant = |n: usize| {
        let l = lines[n];
        let signs = run_of(l, '#');
        let next = l[signs..].chars().next();
        let spaced = next.is_some_and(|c| c == ' ' || c == '\t');
        let word = next.is_some_and(char::is_alphanumeric);
        let under = lines.get(n + 1).is_some_and(|u| u.len() > 2 && ['-', '='].iter().any(|c| u.chars().all(|x| x == *c)));
        signs == 2 && (spaced || word) || !code[n] && (signs == 1 && (spaced || word) || signs == 0 && word && marker(l).is_none() && under)
    };
    (0..lines.len()).filter(|n| meant(*n) && !found.iter().any(|h| h.0 == *n)).map(|n| (n, lines[n])).collect()
}

/// The line with the tabs it opens with as spaces; `at` is the column it starts at.
fn spaced(line: &str, at: usize) -> String {
    let rest = line.trim_start_matches([' ', '\t']);
    let to = line[..line.len() - rest.len()].chars().fold(at, |c, x| if x == '\t' { c / 4 * 4 + 4 } else { c + 1 });
    " ".repeat(to - at) + rest
}

fn run_of(s: &str, c: char) -> usize {
    s.chars().take_while(|x| *x == c).count()
}

/// The characters a fence is made of, when the line opens one.
fn fence(s: &str) -> Option<Leaf> {
    ['`', '~'].into_iter().find_map(|c| {
        let n = run_of(s, c);
        (n >= 3 && !(c == '`' && s[n..].contains('`'))).then_some(Leaf::Fence(c, n))
    })
}

fn is_rule(s: &str) -> bool {
    let marks: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    marks.len() >= 3 && ['-', '*', '_'].iter().any(|c| marks.chars().all(|m| m == *c))
}

fn atx(s: &str) -> Option<(usize, String)> {
    let n = run_of(s, '#');
    let text = &s[n..];
    if !(1..=6).contains(&n) || !(text.is_empty() || text.starts_with([' ', '\t'])) {
        return None;
    }
    let text = text.trim();
    let open = text.trim_end_matches('#');
    // Closing signs count as such only after a space: `C#` is a name.
    Some((n, if open.is_empty() || open.ends_with([' ', '\t']) { open.trim_end() } else { text }.to_string()))
}

/// What ends the HTML block this line opens. In a paragraph a tag of no known name is only text.
fn html(s: &str, in_text: bool) -> Option<&'static str> {
    let rest = s.strip_prefix('<')?;
    let low = rest.to_ascii_lowercase();
    for (open, end) in [("!--", "-->"), ("?", "?>"), ("![cdata[", "]]>")] {
        if low.starts_with(open) {
            return Some(end);
        }
    }
    if low.strip_prefix('!').is_some_and(|r| r.starts_with(|c: char| c.is_ascii_alphabetic())) {
        return Some(">");
    }
    let (closing, body) = low.strip_prefix('/').map_or((false, low.as_str()), |r| (true, r));
    let name = body.split(|c: char| !c.is_ascii_alphanumeric() && c != '-').next().unwrap_or_default();
    let after = &body[name.len()..];
    let ends = after.is_empty() || after.starts_with([' ', '\t', '>']);
    if !closing && ends {
        if let Some(end) = [("pre", "</pre>"), ("script", "</script>"), ("style", "</style>"), ("textarea", "</textarea>")].iter().find(|t| t.0 == name).map(|t| t.1) {
            return Some(end);
        }
    }
    if !name.is_empty() && HTML.contains(&format!(" {name} ")) && (ends || after.starts_with("/>")) {
        return Some("");
    }
    // Any other tag, when it is all the line has.
    let tag = s.trim_end();
    let whole = name.starts_with(|c: char| c.is_ascii_alphabetic()) && (ends || after.starts_with("/>")) && tag.ends_with('>') && tag.matches(['<', '>']).count() == 2;
    (whole && !in_text).then_some("")
}

/// The length of a list marker, and whether it may stand in the middle of a paragraph.
fn marker(s: &str) -> Option<(usize, bool)> {
    let digits = s.chars().take_while(char::is_ascii_digit).count();
    let n = if s.starts_with(['-', '+', '*']) {
        1
    } else if (1..=9).contains(&digits) && s[digits..].starts_with(['.', ')']) {
        digits + 1
    } else {
        return None;
    };
    let rest = &s[n..];
    (rest.is_empty() || rest.starts_with([' ', '\t'])).then(|| (n, !rest.trim().is_empty() && (digits == 0 || s[..digits].parse() == Ok(1))))
}

impl Blocks {
    fn new() -> Blocks {
        Blocks { leaf: Leaf::None, inside: None, seen: false, depth: 0 }
    }

    /// Whether the innermost open block is a paragraph.
    fn in_text(&self) -> bool {
        self.inside.as_ref().map_or(matches!(self.leaf, Leaf::Text(_)), |(_, b)| b.in_text())
    }

    /// Whether the innermost open block is code or a comment, which only its own end closes.
    fn in_code(&self) -> bool {
        self.inside.as_ref().map_or(matches!(self.leaf, Leaf::Fence(..)) || matches!(self.leaf, Leaf::Html(end) if !end.is_empty()), |(_, b)| b.in_code())
    }

    /// Take one line, as this container sees it; the heading it completes, if it does.
    fn take(&mut self, line: &str, n: usize, all: &[&str]) -> Option<(usize, usize, String)> {
        let indent = run_of(line, ' ');
        let s = &line[indent..];
        let blank = s.is_empty();
        if let Some((width, b)) = &mut self.inside {
            let theirs = match width {
                None => (indent < 4 && s.starts_with('>')).then(|| quoted(s, indent)),
                // An item that opens with an empty line ends at the next one.
                Some(_) if blank => b.seen.then(String::new),
                Some(w) => (indent >= *w).then(|| line[*w..].to_string()),
            };
            if let Some(l) = theirs {
                b.take(&l, n, all);
                return None;
            }
            // A paragraph goes on where nothing else starts, whatever it stands in.
            let starts = blank || (indent < 4 && (atx(s).is_some() || is_rule(s) || fence(s).is_some() || html(s, true).is_some() || s.starts_with('>') || marker(s).is_some()));
            if !starts && b.in_text() {
                return None;
            }
            self.inside = None;
        }
        self.seen |= !blank;
        match self.leaf {
            Leaf::Fence(c, len) => {
                let run = run_of(s, c);
                if indent < 4 && run >= len && s[run..].trim().is_empty() {
                    self.leaf = Leaf::None;
                }
                return None;
            }
            Leaf::Html("") if indent < 4 && (atx(s).is_some_and(|h| h.0 <= 2) || fence(s).is_some()) => {}
            Leaf::Html(end) => {
                if if end.is_empty() { blank } else { s.to_ascii_lowercase().contains(end) } {
                    self.leaf = Leaf::None;
                }
                return None;
            }
            _ => {}
        }
        let text = match self.leaf {
            Leaf::Text(from) => Some(from),
            _ => None,
        };
        if blank {
            self.leaf = Leaf::None;
            return None;
        }
        if indent >= 4 {
            return None;
        }
        if let Some(from) = text {
            let under = s.trim_end();
            let alone = from + 1 == n && (from == 0 || all[from - 1].trim().is_empty());
            if let Some(level) = ['=', '-'].iter().position(|c| !under.is_empty() && under.chars().all(|x| x == *c)).filter(|_| alone) {
                self.leaf = Leaf::None;
                return Some((from, level + 1, all[from].trim().to_string()));
            }
        }
        let was = std::mem::replace(&mut self.leaf, Leaf::None);
        if let Some((level, name)) = atx(s) {
            return Some((n, level, name));
        }
        if is_rule(s) {
            return None;
        }
        if let Some(f) = fence(s) {
            self.leaf = f;
            return None;
        }
        if let Some(end) = html(s, text.is_some()) {
            // It may end on the line that opens it.
            if end.is_empty() || !s[1..].to_ascii_lowercase().contains(end) {
                self.leaf = Leaf::Html(end);
            }
            return None;
        }
        if s.starts_with('>') && self.depth < DEEP {
            return self.enter(None, &quoted(s, indent), n, all);
        }
        if let Some((len, _)) = marker(s).filter(|m| self.depth < DEEP && (m.1 || text.is_none())) {
            let rest = spaced(&s[len..], indent + len);
            let gap = run_of(&rest, ' ');
            // Five spaces or more: one belongs to the marker, and the rest is code.
            let gap = if gap == rest.len() || gap > 4 { 1 } else { gap };
            return self.enter(Some(indent + len + gap), rest.get(gap..).unwrap_or_default(), n, all);
        }
        self.leaf = if text.is_some() { was } else { Leaf::Text(n) };
        None
    }

    fn enter(&mut self, width: Option<usize>, line: &str, n: usize, all: &[&str]) -> Option<(usize, usize, String)> {
        let mut b = Box::new(Blocks { depth: self.depth + 1, ..Blocks::new() });
        b.take(line, n, all);
        self.inside = Some((width, b));
        None
    }
}

/// A quotation's line without its sign.
fn quoted(s: &str, indent: usize) -> String {
    let rest = spaced(&s[1..], indent + 1);
    rest.strip_prefix(' ').map(String::from).unwrap_or(rest)
}
