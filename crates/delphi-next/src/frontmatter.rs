//! The frontmatter of a library file (LIB-1): a block between `---` lines at the top. Only the subset the library uses is read:
//! `key: value` scalars, `key: [a, b]` inline lists and `key:` followed by `- item` lines. Anything else is kept as a raw string.

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Text(String),
    List(Vec<String>),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Front {
    pub fields: BTreeMap<String, Value>,
    /// The line (from 1) of the body's first line in the file.
    pub body_line: usize,
    /// What each line says after its key, without the marks around a value, and the line (from 1) it stands on.
    pub said: Vec<(usize, String)>,
}

impl Front {
    pub fn text(&self, key: &str) -> Option<&str> {
        match self.fields.get(key) {
            Some(Value::Text(s)) if !s.is_empty() => Some(s),
            _ => None,
        }
    }

    pub fn list(&self, key: &str) -> Vec<String> {
        match self.fields.get(key) {
            Some(Value::List(v)) => v.clone(),
            Some(Value::Text(s)) if !s.is_empty() => vec![s.clone()],
            _ => Vec::new(),
        }
    }
}

pub(crate) fn unquote(s: &str) -> String {
    let s = s.trim();
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        // The writer escapes `\` and `"`; read them back so a value round-trips.
        let mut out = String::new();
        let mut chars = s[1..s.len() - 1].chars();
        while let Some(c) = chars.next() {
            match (c, chars.clone().next()) {
                ('\\', Some(n @ ('\\' | '"'))) => {
                    out.push(n);
                    chars.next();
                }
                _ => out.push(c),
            }
        }
        return out;
    }
    if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
        return s[1..s.len() - 1].to_string();
    }
    s.to_string()
}

fn has_closing_quote(rest: &str, q: char) -> bool {
    let mut esc = false;
    for (i, c) in rest.char_indices() {
        if q == '"' && esc {
            esc = false;
        } else if q == '"' && c == '\\' {
            esc = true;
        } else if c == q {
            // In `'90s trade, sailors' wages` the second mark closes nothing.
            let after = rest[i + 1..].trim_start();
            return after.is_empty() || after.starts_with(',');
        }
    }
    false
}

fn split_inline_list(inner: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut at_start = true;
    let mut quote: Option<char> = None;
    let mut esc = false;
    for (i, c) in inner.char_indices() {
        if let Some(q) = quote {
            if q == '"' && esc {
                esc = false;
            } else if q == '"' && c == '\\' {
                esc = true;
            } else if c == q {
                quote = None;
            }
        } else if at_start && matches!(c, '"' | '\'') && has_closing_quote(&inner[i + c.len_utf8()..], c) {
            quote = Some(c);
            at_start = false;
        } else if c == ',' {
            out.push(&inner[start..i]);
            start = i + 1;
            at_start = true;
        } else if !c.is_whitespace() {
            at_start = false;
        }
    }
    out.push(&inner[start..]);
    out
}

fn is_inline_list(v: &str) -> bool {
    let Some(inner) = v.strip_prefix('[').and_then(|r| r.strip_suffix(']')) else {
        return false;
    };
    if inner.trim_start().starts_with("source:") && !inner.contains(']') {
        return false;
    }
    let mut at_start = true;
    let mut quote: Option<char> = None;
    let mut esc = false;
    let mut depth = 0usize;
    let last = v.len() - 1;
    for (i, c) in v.char_indices() {
        if let Some(q) = quote {
            if q == '"' && esc {
                esc = false;
            } else if q == '"' && c == '\\' {
                esc = true;
            } else if c == q {
                quote = None;
            }
        } else if depth == 1 && at_start && matches!(c, '"' | '\'') && has_closing_quote(&v[i + c.len_utf8()..last], c) {
            quote = Some(c);
            at_start = false;
        } else if c == '[' {
            depth += 1;
            at_start = depth == 1;
        } else if c == ']' {
            depth -= 1;
            if depth == 0 && i != last {
                return false;
            }
            at_start = false;
        } else if depth == 1 && c == ',' {
            at_start = true;
        } else if depth == 1 && !c.is_whitespace() {
            at_start = false;
        }
    }
    quote.is_none() && depth == 0
}

/// The values on one line of a head. `[s-a, s-b]` may be meant as a list or as a marker: it names records either way.
fn said(line: &str) -> Vec<String> {
    let t = line.trim();
    let v = if let Some(item) = t.strip_prefix("- ") {
        item.trim()
    } else {
        t.split_once(':').filter(|(k, _)| !k.contains([' ', '[', '"', '\''])).map_or(t, |(_, v)| v.trim())
    };
    match v.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
        Some(inner) if crate::markers::marker(v).is_none() && is_inline_list(v) => split_inline_list(inner).into_iter().map(unquote).collect(),
        _ => vec![unquote(v)],
    }
}

/// Split a file into its frontmatter and its body. A file with no frontmatter has empty fields and the whole text as body.
pub fn split(text: &str) -> (Front, &str) {
    let mut front = Front { body_line: 1, ..Default::default() };
    let stripped = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Some(rest) = stripped.strip_prefix("---\n").or_else(|| stripped.strip_prefix("---\r\n")) else {
        return (front, text);
    };
    let is_fence_end = |a: &str| a.is_empty() || a.starts_with('\n') || a.starts_with("\r\n");
    let (head, after) = if let Some(after) = rest.strip_prefix("---").filter(|a| is_fence_end(a)) {
        ("", after)
    } else if let Some(end) = rest.match_indices("\n---").map(|(e, _)| e).find(|&e| is_fence_end(&rest[e + 4..])) {
        (&rest[..end], &rest[end + 4..])
    } else {
        return (front, text);
    };
    let body = after.strip_prefix("\r\n").or_else(|| after.strip_prefix('\n')).unwrap_or(after);
    let prefix_len = text.len() - body.len();
    front.body_line = text.as_bytes()[..prefix_len].iter().filter(|&&b| b == b'\n').count() + 1 + usize::from(after.is_empty());
    let mut current: Option<String> = None;
    for (i, line) in head.lines().enumerate() {
        let t = line.trim_end();
        front.said.extend(said(t).into_iter().map(|s| (i + 2, s)));
        if let Some(item) = t.trim_start().strip_prefix("- ").filter(|_| line.starts_with([' ', '-'])) {
            if let Some(k) = &current {
                let entry = front.fields.entry(k.clone()).or_insert_with(|| Value::List(Vec::new()));
                if let Value::Text(s) = entry {
                    if s.is_empty() {
                        *entry = Value::List(Vec::new());
                    }
                }
                if let Value::List(v) = entry {
                    v.push(unquote(item));
                }
            }
            continue;
        }
        let Some((k, v)) = t.split_once(':') else {
            continue;
        };
        if k.starts_with([' ', '\t']) {
            continue;
        }
        let k = k.trim().to_string();
        let v = v.trim();
        let value = if is_inline_list(v) {
            Value::List(split_inline_list(&v[1..v.len() - 1]).into_iter().map(unquote).filter(|s| !s.is_empty()).collect())
        } else {
            Value::Text(unquote(v))
        };
        front.fields.insert(k.clone(), value);
        current = Some(k);
    }
    (front, body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lib_1_frontmatter_scalars_and_lists() {
        let (f, body) = split("---\ntitle: \"Tides\"\nsources: [a, b]\ntopics:\n  - t1\n  - t2\n---\nBody\n");
        assert_eq!(f.text("title"), Some("Tides"));
        assert_eq!(f.list("sources"), vec!["a", "b"]);
        assert_eq!(f.list("topics"), vec!["t1", "t2"]);
        assert_eq!(body, "Body\n");
        assert_eq!(f.body_line, 8);
        let (none, all) = split("# No frontmatter\n");
        assert!(none.fields.is_empty());
        assert_eq!(all, "# No frontmatter\n");
    }

    #[test]
    fn lib_1_a_quoted_value_round_trips() {
        let (f, _) = split("---\ntitle: \"He said \\\"hi\\\" in C:\\\\x\"\nplain: \"C:\\x\"\n---\n");
        assert_eq!(f.text("title"), Some("He said \"hi\" in C:\\x"));
        assert_eq!(f.text("plain"), Some("C:\\x"));
    }
}
