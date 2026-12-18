//! The closed path and content rules of `propose_spec` (`specs/126` §15 rule 6).
//!
//! Every check here refuses; none repairs. The frontmatter is split and parsed by the parser `delphi lint` uses
//! ([`crate::frontmatter::parse`]); the lexical checks run before it, on the raw text, because a parsed value cannot show an
//! anchor that was resolved, a quote that was stripped or a comment that was dropped.

use serde_yaml::{Mapping, Value};

/// The largest file the tool writes (rule 6).
pub const MAX_BYTES: usize = 512 * 1024;

/// Characters a line ending can hide behind: YAML's own line breaks and the ones libyaml also takes as breaks.
const HIDDEN_BREAKS: [char; 6] = ['\r', '\u{85}', '\u{2028}', '\u{2029}', '\u{0b}', '\u{0c}'];

/// Rule 6, first bullet: the path is relative, lower-case ASCII letters, digits, `.`, `-`, `_` and `/` only, ends in `.md`,
/// and has no `..`, no empty or dot segment and no `.git` segment. Whether a segment is a link is decided by the writer, which
/// opens every segment without following one.
pub fn check_path(path: &str) -> Result<(), String> {
    if path.is_empty() {
        return Err("the path is empty".into());
    }
    if path.starts_with('/') {
        return Err("the path must be relative".into());
    }
    if let Some(c) = path.chars().find(|c| !matches!(c, 'a'..='z' | '0'..='9' | '.' | '-' | '_' | '/')) {
        return Err(format!("the path holds `{}`: only lower-case ASCII letters, digits, `.`, `-`, `_` and `/` are allowed", c.escape_default()));
    }
    if !path.ends_with(".md") {
        return Err("the path must end in `.md`".into());
    }
    if path.contains("..") {
        return Err("the path must not contain `..`".into());
    }
    for seg in path.split('/') {
        if seg.is_empty() {
            return Err("the path has an empty segment".into());
        }
        if seg == ".git" {
            return Err("the path has a `.git` segment".into());
        }
        // `.` and every hidden name: a dot segment is never a place a spec or a note is kept.
        if seg.starts_with('.') {
            return Err(format!("the path has a dot segment `{}`", seg));
        }
    }
    Ok(())
}

/// What the status of a file of this kind must be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusRule {
    /// A new draft (a new spec, or a revision of one): `status` is present and parses to exactly `draft`.
    Draft,
    /// Any other file: a `status`, when present, parses to exactly `draft` too; it is never approved by this tool.
    DraftIfPresent,
}

/// Keys the tool itself writes into a revision's frontmatter; a caller's file may not carry them.
pub const REVISION_KEYS: [&str; 3] = ["revises", "revision", "base_sha256"];

/// Rule 6, second to fourth bullets, on the whole file.
pub fn check_content(content: &str, status: StatusRule) -> Result<(), String> {
    if content.len() > MAX_BYTES {
        return Err(format!("the file is {} bytes, over the limit of {} (512 KiB)", content.len(), MAX_BYTES));
    }
    if content.starts_with('\u{feff}') {
        return Err("the file starts with a byte-order mark; the frontmatter must start at the first byte".into());
    }
    if !content.starts_with("---\n") {
        return Err("the frontmatter must start at the first byte with `---` and a line feed".into());
    }
    let close = content[4..].find("\n---\n").ok_or("the frontmatter is not closed with `---`")?;
    let yaml = &content[4..4 + close];
    let body = &content[4 + close + 5..];
    if let Some(c) = yaml.chars().find(|c| HIDDEN_BREAKS.contains(c)) {
        return Err(format!("the frontmatter holds a line ending `{}` that can hide a key", c.escape_default()));
    }
    if body.trim_start_matches('\n').starts_with("---\n") || body.trim_start_matches('\n').trim_end() == "---" {
        return Err("the file has a second frontmatter block".into());
    }
    check_yaml_tokens(yaml)?;
    let doc = crate::frontmatter::parse(content).map_err(|e| format!("the frontmatter does not parse: {}", e))?;
    let fm = doc.frontmatter.ok_or("the file has no frontmatter")?;
    check_keys(&Value::Mapping(fm.clone()))?;
    for k in REVISION_KEYS {
        if fm.keys().any(|key| key.as_str().is_some_and(|s| normal_key(s) == normal_key(k))) {
            return Err(format!("the frontmatter has `{}`, which only the tool writes, for a revision", k));
        }
    }
    check_status(yaml, &fm, status)?;
    check_lines(content)
}

/// A key as compared: lower case, with white space, `_` and `-` removed.
fn normal_key(k: &str) -> String {
    k.chars().filter(|c| !c.is_whitespace() && *c != '_' && *c != '-').map(|c| c.to_ascii_lowercase()).collect()
}

/// No duplicate key, no two keys that differ only in case or white space, no non-string key, no tag and no `approved_by`
/// key, at any depth.
fn check_keys(v: &Value) -> Result<(), String> {
    match v {
        Value::Mapping(m) => check_mapping(m),
        Value::Sequence(s) => s.iter().try_for_each(check_keys),
        Value::Tagged(_) => Err("the frontmatter has a tag".into()),
        _ => Ok(()),
    }
}

fn check_mapping(m: &Mapping) -> Result<(), String> {
    let mut seen = std::collections::BTreeSet::new();
    for (k, v) in m {
        let k = k.as_str().ok_or("the frontmatter has a key that is not a string")?;
        let n = normal_key(k);
        if n == "approvedby" {
            return Err("the frontmatter has an `approved_by` key; only the session that holds the operator's words writes one".into());
        }
        if n == "status" && k != "status" {
            return Err(format!("the frontmatter has `{}`; the status key is spelled exactly `status`", k));
        }
        if !seen.insert(n) {
            return Err(format!("the frontmatter has the key `{}` twice, or two keys that differ only in case or white space", k));
        }
        check_keys(v)?;
    }
    Ok(())
}

/// Refuse any anchor (`&`), alias (`*`) or tag (`!`) where a YAML node can start, outside quotes and comments. A plain
/// scalar that merely contains one of those characters later in its text is not a node start and passes.
fn check_yaml_tokens(yaml: &str) -> Result<(), String> {
    let mut quote: Option<char> = None;
    let mut block_indent: Option<usize> = None;
    for line in yaml.split('\n') {
        let indent = line.len() - line.trim_start_matches(' ').len();
        if let Some(b) = block_indent {
            if line.trim().is_empty() || indent > b {
                continue; // a literal or folded block's content is text, not nodes
            }
            block_indent = None;
        }
        let bytes: Vec<char> = line.chars().collect();
        let mut at_start = quote.is_none();
        let mut i = 0;
        while i < bytes.len() {
            let c = bytes[i];
            match quote {
                Some('\'') => {
                    if c == '\'' {
                        if bytes.get(i + 1) == Some(&'\'') {
                            i += 1;
                        } else {
                            quote = None;
                        }
                    }
                }
                Some(_) => {
                    if c == '\\' {
                        i += 1;
                    } else if c == '"' {
                        quote = None;
                    }
                }
                None => {
                    if c == ' ' || c == '\t' {
                        i += 1;
                        continue;
                    }
                    if c == '#' && (i == 0 || bytes[i - 1] == ' ' || bytes[i - 1] == '\t') {
                        break;
                    }
                    if at_start {
                        if matches!(c, '&' | '*' | '!') {
                            return Err("the frontmatter has an anchor, an alias or a tag".into());
                        }
                        if matches!(c, '|' | '>') {
                            block_indent = Some(indent);
                        }
                        if c == '\'' || c == '"' {
                            quote = Some(c);
                        }
                    }
                    at_start = matches!(c, '[' | '{' | ',')
                        || (matches!(c, ':' | '-' | '?') && bytes.get(i + 1).is_none_or(|n| *n == ' ' || *n == '\t'));
                }
            }
            i += 1;
        }
    }
    Ok(())
}

/// The status of a draft parses to exactly `draft`, and its line says only that: a comment, other words, a different case
/// or quotes that change the value are refused (rule 6, AC-A2-4).
fn check_status(yaml: &str, fm: &Mapping, rule: StatusRule) -> Result<(), String> {
    let parsed = fm.get(Value::String("status".into()));
    let raw = yaml.split('\n').find_map(|l| l.strip_prefix("status").and_then(|r| r.trim_start_matches([' ', '\t']).strip_prefix(':')));
    match (parsed, raw) {
        (None, None) if rule == StatusRule::DraftIfPresent => Ok(()),
        (None, _) | (_, None) => Err("a new draft must have a `status: draft` line".into()),
        (Some(v), Some(raw)) => {
            let raw = raw.trim_matches([' ', '\t']);
            if v.as_str() == Some("draft") && matches!(raw, "draft" | "\"draft\"" | "'draft'") {
                Ok(())
            } else {
                Err(format!("`status` must be exactly `draft`, not `{}`", raw))
            }
        }
    }
}

/// Rule 6, last bullet: no line that, ignoring indentation, quote, list, heading and table markers, `*`/`_`/`` ` `` emphasis,
/// `-`, spaces and case, begins with `approved_by:`, `status: approved` or `status: ratified`. A table cell's `|` reads as `:`.
/// Lines are split at every character that can end one.
fn check_lines(content: &str) -> Result<(), String> {
    for line in content.split(|c| c == '\n' || HIDDEN_BREAKS.contains(&c)) {
        let plain: String = line.to_lowercase().chars().filter(|c| !matches!(c, '*' | '_' | '`' | '-') && !c.is_whitespace()).collect();
        let plain = plain.trim_start_matches(|c: char| matches!(c, '>' | '#' | '|' | '+' | '.' | ')') || c.is_ascii_digit()).replace('|', ":");
        if ["approvedby:", "status:approved", "status:ratified"].iter().any(|bad| plain.starts_with(bad)) {
            return Err("the file has a line that reads as an approval (`approved_by:`, `status: approved` or `status: ratified`); only the session that holds the operator's words writes one".into());
        }
    }
    Ok(())
}
