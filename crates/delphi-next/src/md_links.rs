//! The relative links in a Markdown text, and which of its lines are a fenced code block (CHK-21, GOV-5). Read by a plain scan: a link is
//! `[words](place "title")`, or `[label]: place` where the label is used; one written as HTML is not seen.

/// Follows the fenced code blocks of a text, line by line.
#[derive(Default)]
pub(crate) struct Fence(Option<(u8, usize)>);

impl Fence {
    /// Whether this line belongs to a fenced block, its fences included.
    pub(crate) fn holds(&mut self, line: &str) -> bool {
        let l = line.trim_start_matches([' ', '\t', '>']);
        let l = if self.0.is_some() { l } else { after_marker(l) };
        let Some(c) = l.bytes().next().filter(|c| matches!(c, b'`' | b'~')) else { return self.0.is_some() };
        let n = l.bytes().take_while(|b| *b == c).count();
        match self.0 {
            Some((open, least)) => {
                if c == open && n >= least && l[n..].trim().is_empty() {
                    self.0 = None;
                }
                true
            }
            None if n >= 3 && !(c == b'`' && l[n..].contains('`')) => {
                self.0 = Some((c, n));
                true
            }
            None => false,
        }
    }
}

/// How many bytes the marker of a list item takes, with the blanks after it.
fn marker(l: &str) -> Option<usize> {
    let digits = l.bytes().take_while(u8::is_ascii_digit).count();
    let sign = l.as_bytes().get(digits)?;
    let ok = if digits == 0 { matches!(sign, b'-' | b'*' | b'+') } else { digits < 10 && matches!(sign, b'.' | b')') };
    let rest = &l[digits..].get(1..)?;
    let blanks = rest.len() - rest.trim_start_matches([' ', '\t']).len();
    (ok && (blanks > 0 || rest.is_empty())).then_some(digits + 1 + blanks)
}

pub(crate) fn after_marker(l: &str) -> &str {
    marker(l).map_or(l, |n| &l[n..])
}

/// The text with everything shown as code, and every comment, blanked; its lines stay where they are.
fn without_code(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut fence = Fence::default();
    // Where the text of the innermost list item starts: four blanks more make a code block, after an empty line.
    let (mut content, mut after_blank, mut indented) = (0, true, false);
    for line in text.lines() {
        let l = line.trim_start();
        let indent: usize = line[..line.len() - l.len()].chars().map(|c| if c == '\t' { 4 } else { 1 }).sum();
        let code = if fence.holds(line) {
            true
        } else if l.is_empty() {
            false
        } else if (after_blank || indented) && indent >= content + 4 {
            indented = true;
            true
        } else {
            indented = false;
            match marker(l) {
                Some(n) => content = indent + n.min(l.len()),
                None if after_blank => content = content.min(indent),
                None => {}
            }
            false
        };
        after_blank = l.is_empty();
        if code {
            out.extend(std::iter::repeat_n(b' ', line.len()));
        } else {
            out.extend(line.bytes());
        }
        out.push(b'\n');
    }
    // Code inside a line: from a run of backticks to the next run as long, in the same paragraph.
    let mut i = 0;
    while i < out.len() {
        if out[i] != b'`' {
            i += if out[i] == b'\\' { 2 } else { 1 };
            continue;
        }
        let n = run(&out, i);
        let mut j = i + n;
        while j < out.len() && !paragraph_ends(&out, j) && !(out[j] == b'`' && run(&out, j) == n) {
            j += if out[j] == b'`' { run(&out, j) } else { 1 };
        }
        if out.get(j) == Some(&b'`') {
            blank(&mut out[i..j + n]);
            j += n;
        } else {
            j = i + n;
        }
        i = j;
    }
    let mut from = 0;
    while let Some(at) = find(&out, from, b"<!--") {
        let end = find(&out, at + 4, b"-->").map_or(out.len(), |e| e + 3);
        blank(&mut out[at..end]);
        from = end;
    }
    out
}

fn run(b: &[u8], at: usize) -> usize {
    b[at..].iter().take_while(|c| **c == b[at]).count()
}

fn blank(b: &mut [u8]) {
    b.iter_mut().filter(|c| **c != b'\n').for_each(|c| *c = b' ');
}

fn find(b: &[u8], from: usize, what: &[u8]) -> Option<usize> {
    b.get(from..)?.windows(what.len()).position(|w| w == what).map(|p| p + from)
}

/// Whether an empty line follows here.
fn paragraph_ends(b: &[u8], at: usize) -> bool {
    b[at] == b'\n' && b[at + 1..].iter().find(|c| !matches!(c, b' ' | b'\t' | b'\r')).is_none_or(|c| *c == b'\n')
}

fn escaped(b: &[u8], at: usize) -> bool {
    b[..at].iter().rev().take_while(|c| **c == b'\\').count() % 2 == 1
}

fn skip_blanks(b: &[u8], mut at: usize) -> usize {
    while b.get(at).is_some_and(u8::is_ascii_whitespace) && !paragraph_ends(b, at) {
        at += 1;
    }
    at
}

/// The place a link names, from `at`, and where its text ends.
fn place(b: &[u8], at: usize) -> Option<(String, usize)> {
    let (mut i, mut depth, mut out) = (at, 0, Vec::new());
    let angled = b.get(i) == Some(&b'<');
    i += usize::from(angled);
    loop {
        match b.get(i).copied() {
            Some(b'\\') if b.get(i + 1).is_some_and(u8::is_ascii_punctuation) => {
                out.push(b[i + 1]);
                i += 1;
            }
            Some(b'>') if angled => {
                i += 1;
                break;
            }
            None | Some(b'\n') if angled => return None,
            Some(b')') if !angled && depth == 0 => break,
            None => break,
            Some(c) if !angled && c.is_ascii_whitespace() => break,
            Some(c) => {
                if !angled {
                    depth += i32::from(c == b'(') - i32::from(c == b')');
                }
                out.push(c);
            }
        }
        i += 1;
    }
    Some((String::from_utf8_lossy(&out).replace("&amp;", "&"), i))
}

/// Where a title in quotes or brackets ends, if one starts here.
fn title(b: &[u8], at: usize) -> Option<usize> {
    let close = match b.get(at) {
        Some(b'(') => b')',
        Some(q @ (b'"' | b'\'')) => *q,
        _ => return Some(at),
    };
    let end = (at + 1..b.len()).take_while(|i| !paragraph_ends(b, *i)).find(|i| b[*i] == close && !escaped(b, *i))?;
    Some(end + 1)
}

/// Whether the bracket that closes at `at` was opened in the same paragraph.
fn opened(b: &[u8], at: usize) -> bool {
    let mut depth = 1;
    for i in (0..at).rev() {
        match b[i] {
            b']' if !escaped(b, i) => depth += 1,
            b'[' if !escaped(b, i) => depth -= 1,
            b'\n' if paragraph_ends(b, i) => return false,
            _ => {}
        }
        if depth == 0 {
            return true;
        }
    }
    false
}

/// Every link of a Markdown text that is relative: its line and the place it names, as written, without what follows `#` or `?`. Web
/// addresses, links within the page, paths from a root and text shown as code are left out.
pub(crate) fn relative(text: &str) -> Vec<(usize, String)> {
    let b = without_code(text);
    let mut found = Vec::new();
    for i in (0..b.len()).filter(|i| b[*i] == b']' && b.get(i + 1) == Some(&b'(') && !escaped(&b, *i)) {
        if !opened(&b, i) {
            continue;
        }
        let Some((to, end)) = place(&b, skip_blanks(&b, i + 2)) else { continue };
        let end = title(&b, skip_blanks(&b, end)).map(|e| skip_blanks(&b, e));
        if end.is_some_and(|e| b.get(e) == Some(&b')')) {
            found.push((i, to));
        }
    }
    let whole = String::from_utf8_lossy(&b).to_lowercase();
    let mut start = 0;
    for l in b.split(|c| *c == b'\n') {
        let line = String::from_utf8_lossy(l);
        let t = line.trim_start_matches([' ', '>']);
        if let Some((label, rest)) = t.strip_prefix('[').filter(|t| !t.starts_with('^')).and_then(|t| t.split_once("]:")) {
            let rest = rest.trim();
            let used = !label.contains(']') && whole.matches(&format!("[{}]", label.to_lowercase())).count() > 1;
            if let Some((to, end)) = place(rest.as_bytes(), 0).filter(|_| used && !rest.is_empty()) {
                let after = rest.as_bytes()[end..].trim_ascii();
                if title(after, 0) == Some(after.len()) {
                    found.push((start, to));
                }
            }
        }
        start += l.len() + 1;
    }
    let line = |at: usize| b[..at].iter().filter(|c| **c == b'\n').count() + 1;
    let mut out: Vec<_> = found.into_iter().filter_map(|(at, to)| Some((line(at), to[..to.find(['#', '?']).unwrap_or(to.len())].to_string())).filter(|(_, to)| is_relative(to))).collect();
    out.sort();
    out
}

fn is_relative(to: &str) -> bool {
    let scheme = to.split_once(':').is_some_and(|(s, _)| s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.chars().all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c)));
    !to.is_empty() && !scheme && !to.starts_with(['/', '~'])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str) -> Vec<(usize, String)> {
        relative(text)
    }

    #[test]
    fn chk_21_links_are_read_as_a_page_shows_them() {
        let text = "See [a](a.md#x \"A page\"), ![p](img/p%20q.png), [b](<b c.md>) and [the\nother](d(1).md?raw=1).\n\n[r]: ../r.md 'R'\nSo [R] says, and [two][r].\n[Note]: nothing\n";
        let want = [(1, "a.md"), (1, "b c.md"), (1, "img/p%20q.png"), (2, "d(1).md"), (4, "../r.md")];
        assert_eq!(found(text), want.map(|(n, t)| (n, t.to_string())));
        assert_eq!(found("- one\n\n    [in the item](x.md)\n\n- [nested [brackets]](y.md)\n"), [(3, "x.md".to_string()), (5, "y.md".to_string())]);
    }

    #[test]
    fn chk_21_what_is_no_relative_link_is_left_out() {
        for text in [
            "[w](https://example.org/a) [m](mailto:a@example.org) [s](#part) [q](?a=1) [root](/etc/x) [home](~/x)",
            "`[a](a.md)` and ``[a](`a.md)`` and `over\n[a](a.md)`",
            "```md\n[a](a.md)\n```\n~~~\n```\n[a](a.md)\n~~~\n> ```\n> [a](a.md)\n> ```\n",
            "- ```\n  [a](a.md)\n  ```\n",
            "Words\n\n    [a](a.md)\n\n    [a](a.md)\n",
            "<!-- [a](a.md)\n[a](a.md) -->",
            "foo](a.md) and \\[a](a.md) and [a](two words) and [a]\n\n(a.md)",
            "[^1]: a.md\n\n[^1] [^1]",
        ] {
            assert!(found(text).is_empty(), "{text:?}: {:?}", found(text));
        }
        // An opened run of backticks with no end is no code, and neither is an indented line that carries a paragraph on.
        assert_eq!(found("a ` b [a](a.md)\n    [b](b.md)\n").len(), 2);
    }
}
