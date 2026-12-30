//! Step 8 of `specs/023` §10: the `[REV-SEC-05]` secret and path scan over every text file, plus the identifiers a
//! bundle should not carry.
//!
//! One scanner serves three callers, so that what `validate` fails on, what the redaction report lists and what
//! `distill` masks before a model reads a source are the same classes (`specs/027` §6.2): [`scan_text`] finds, and
//! [`mask_text`] replaces. A hit never carries the value it found; [`Hit::found`] is a masked description.

use crate::manifest::Manifest;
use crate::tree::{in_vectors, Tree};
use crate::{Host, Report};
use delphi_core::redact::Redactor;
use regex::Regex;

/// What the scan knows about the place a text is going: the one e-mail address it may carry, and the names of the
/// workspace it came from.
#[derive(Debug, Default, Clone)]
pub struct Context {
    /// `publisher.contact`, the only address that is not reported.
    pub contact: Option<String>,
    /// The workspace's `[privacy] identifiers`.
    pub identifiers: Vec<String>,
    /// Work handles of people (the roster, once it exists, and `[privacy] handles`).
    pub handles: Vec<String>,
}

/// One finding. `fail` is false for the classes `specs/027` §6.2 makes warnings (a decision record may legitimately
/// name its author by handle), and for an e-mail address: a page may say whom to ask.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub line: usize,
    /// `secret`, `token`, `private-key`, `local-path`, `e-mail`, `person-name`, `identifier` or `transcript`: the classes of
    /// `skills/org-bundle-authoring/templates/redaction-report.md`.
    pub class: &'static str,
    /// What was found, with anything secret left out: a length, a domain, a path prefix.
    pub found: String,
    pub fail: bool,
}

struct Patterns {
    redactor: Redactor,
    home: Regex,
    home_more: Regex,
    home_bare: Regex,
    email: Regex,
    key_header: Regex,
    log: Regex,
}

fn patterns() -> Patterns {
    Patterns {
        redactor: Redactor::new(),
        home: Regex::new(r"(/Users/[A-Za-z0-9._-]+/|/home/[A-Za-z0-9._-]+/|[A-Za-z]:\\Users\\[A-Za-z0-9._-]+)").unwrap(),
        home_more: Regex::new(r"(?:/(?:Users|home)/[\p{L}\p{N}_][\p{L}\p{N}._-]*/|(?i:[A-Za-z]:(?:\\\\|[\\/])Users(?:\\\\|[\\/]))[\p{L}\p{N}_][\p{L}\p{N}._-]*(?:\\\\|[\\/])?|-Users-[\p{L}\p{N}_][\p{L}\p{N}._-]*-)").unwrap(),
        home_bare: Regex::new(r"/(?:Users|home)/[\p{L}\p{N}_][\p{L}\p{N}._-]*").unwrap(),
        email: Regex::new(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+").unwrap(),
        key_header: Regex::new(r"-----BEGIN [A-Z ]*PRIVATE KEY-----").unwrap(),
        // What a mission's own record looks like. A knowledge file points to a mission by file and commit and never carries
        // its log or transcript (`specs/027` §6.4); the event log is unreadable to every role.
        log: Regex::new(r#"events\.jsonl|local/(?:missions|sessions)/|/workspaces/[A-Za-z0-9._-]+/local/|"type"\s*:\s*"(?:task|tool|handoff|approval)\.[a-z_]+""#).unwrap(),
    }
}

/// True when `before` ends with an escaped JSON separator (`\n`, `\r`, `\t`) rather than a plain letter.
fn ends_with_json_escape(before: &str) -> bool {
    let Some(rest) = before.strip_suffix(['n', 'r', 't']) else { return false };
    let slashes = rest.bytes().rev().take_while(|&b| b == b'\\').count();
    slashes % 2 == 1
}

/// Contexts where a `/home/<word>` or `/Users/<word>` with no trailing slash is clearly a web address,
/// Markdown/HTML link target, relative path or HTTP route rather than a local home folder.
fn quiet_bare_home(before: &str) -> bool {
    if before.ends_with(|c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-')) && !ends_with_json_escape(before) {
        return true;
    }
    let token = before.rsplit(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '(' | '<' | '`')).next().unwrap_or("");
    if token.contains("http://") || token.contains("https://") {
        return true;
    }
    // Markdown inline or reference link target: `[Home](/home/index.html)` or `[home]: /home/index.html`.
    if before.ends_with("](") || before.ends_with("](<") {
        return true;
    }
    let trimmed = before.trim_end();
    if trimmed.ends_with("]:") && before.trim_start().starts_with('[') {
        return true;
    }
    // HTML link attribute: `href="/home/about"`, `src='/home/...'`, `action="/home/..."`.
    if let Some(attr) = before.strip_suffix(['"', '\'']).map(str::trim_end).and_then(|s| s.strip_suffix('=')).map(str::trim_end) {
        let name = attr.rsplit(|c: char| !c.is_ascii_alphanumeric() && c != '-').next().unwrap_or("");
        if name.eq_ignore_ascii_case("href") || name.eq_ignore_ascii_case("src") || name.eq_ignore_ascii_case("action") {
            return true;
        }
    }
    // After an HTTP method: `GET /Users/2819c223`, `POST /home/feed`.
    if before.ends_with([' ', '\t']) {
        let method = trimmed.rsplit(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or("");
        if matches!(method, "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS") {
            return true;
        }
    }
    false
}

/// Every local-path span `(start, end)` on `line`, merged so overlapping patterns report and mask once.
fn home_spans(line: &str, p: &Patterns) -> Vec<(usize, usize)> {
    let mut spans: Vec<(usize, usize)> = p.home.find_iter(line).map(|m| (m.start(), m.end())).collect();
    for m in p.home_more.find_iter(line) {
        if m.as_str().starts_with("-Users-") && line[..m.start()].ends_with(|c: char| c.is_alphanumeric()) {
            continue;
        }
        spans.push((m.start(), m.end()));
    }
    for m in p.home_bare.find_iter(line) {
        if !line[m.end()..].starts_with('/') && !quiet_bare_home(&line[..m.start()]) {
            spans.push((m.start(), m.end()));
        }
    }
    spans.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (s, e) in spans {
        if let Some(last) = merged.last_mut().filter(|(_, le)| s <= *le) {
            last.1 = last.1.max(e);
        } else {
            merged.push((s, e));
        }
    }
    merged
}

/// Replace every local-path span found by [`home_spans`] across all lines, preserving line endings.
fn mask_homes(text: &str, p: &Patterns) -> String {
    let mut out = String::with_capacity(text.len());
    for chunk in text.split_inclusive('\n') {
        let (line, nl) = match chunk.strip_suffix("\r\n") {
            Some(l) => (l, "\r\n"),
            None => match chunk.strip_suffix('\n') {
                Some(l) => (l, "\n"),
                None => (chunk, ""),
            },
        };
        let mut at = 0;
        for (s, e) in home_spans(line, p) {
            out.push_str(&line[at..s]);
            let matched = &line[s..e];
            let repl = if matched.starts_with("-Users-") {
                "<local-path>-"
            } else if matched.ends_with(['/', '\\']) {
                "<local-path>/"
            } else {
                "<local-path>"
            };
            out.push_str(repl);
            at = e;
        }
        out.push_str(&line[at..]);
        out.push_str(nl);
    }
    out
}

/// Every finding in `text`, in line order.
pub fn scan_text(text: &str, ctx: &Context) -> Vec<Hit> {
    let p = patterns();
    let mut hits = Vec::new();
    let mut key_lines: Vec<usize> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let n = i + 1;
        if p.key_header.is_match(line) {
            key_lines.push(n);
            hits.push(Hit { line: n, class: "private-key", found: "a private key block".into(), fail: true });
        } else {
            let (masked, changed) = p.redactor.redact_str(line);
            if changed {
                let class = if line.contains("PRIVATE KEY") {
                    "private-key"
                } else if ["token", "TOKEN", "ghp_", "gho_", "ghu_", "ghs_", "ghr_", "github_pat_", "xox"].iter().any(|k| line.contains(k)) {
                    "token"
                } else {
                    "secret"
                };
                hits.push(Hit { line: n, class, found: format!("a {} ({} characters changed by redaction)", class, line.chars().count().abs_diff(masked.chars().count()).max(1)), fail: true });
            }
        }
        for (s, e) in home_spans(line, &p) {
            // The user name is personal; the prefix is what makes it a path worth reporting.
            let matched = &line[s..e];
            let root = if matched.starts_with("-Users-") {
                "Users"
            } else {
                matched.trim_start_matches('/').split(['/', '\\']).next().unwrap_or("")
            };
            hits.push(Hit { line: n, class: "local-path", found: format!("a path under /{}/…", root), fail: true });
        }
        for m in p.email.find_iter(line) {
            if ctx.contact.as_deref() != Some(m.as_str()) {
                let domain = m.as_str().rsplit_once('@').map(|(_, d)| d).unwrap_or("");
                hits.push(Hit { line: n, class: "e-mail", found: format!("an address at {}", domain), fail: false });
            }
        }
        if p.log.is_match(line) {
            hits.push(Hit { line: n, class: "transcript", found: "a reference to a mission's event log or record".into(), fail: false });
        }
        for id in ctx.identifiers.iter().filter(|i| !i.is_empty()) {
            if line.contains(id.as_str()) {
                hits.push(Hit { line: n, class: "identifier", found: format!("the workspace identifier `{}`", id), fail: false });
            }
        }
        for h in ctx.handles.iter().filter(|h| !h.is_empty()) {
            if line.contains(h.as_str()) {
                hits.push(Hit { line: n, class: "person-name", found: format!("the handle `{}`", h), fail: false });
            }
        }
    }
    // A key spread over lines is redacted as one block, which a line-by-line pass cannot see; the whole text decides.
    if key_lines.is_empty() && p.redactor.redact_str(text).1 && hits.iter().all(|h| !h.fail) {
        hits.push(Hit { line: 1, class: "secret", found: "a secret spread over several lines".into(), fail: true });
    }
    hits
}

/// `text` with every failing finding replaced by a marker, for a source a model is about to read. Identifiers and
/// handles are masked too: a distilled draft should not carry the workspace's own names forward.
pub fn mask_text(text: &str, ctx: &Context) -> String {
    let p = patterns();
    let (mut out, _) = p.redactor.redact_str(text);
    out = mask_homes(&out, &p);
    let contact = ctx.contact.clone();
    out = p.email.replace_all(&out, |c: &regex::Captures| if contact.as_deref() == Some(&c[0]) { c[0].to_string() } else { "<e-mail>".to_string() }).into_owned();
    for id in ctx.identifiers.iter().filter(|i| !i.is_empty()) {
        out = out.replace(id.as_str(), "<identifier>");
    }
    for h in ctx.handles.iter().filter(|h| !h.is_empty()) {
        out = out.replace(h.as_str(), "<handle>");
    }
    out
}

/// A scanned bundle file: every hit with its path, for [`report`].
#[derive(Debug, Clone)]
pub struct FileHit {
    pub path: String,
    pub hit: Hit,
}

/// The files step 8 looks at: every text file outside `vectors/` and the machine-written `.delphi-bundle/`.
fn scanned<'a>(tree: &'a Tree) -> impl Iterator<Item = &'a crate::tree::Entry> + 'a {
    tree.entries.iter().filter(|e| !in_vectors(&e.path) && !e.path.starts_with(".delphi-bundle/"))
}

/// Every hit in the tree, for `validate --report`.
pub fn report(tree: &Tree, m: Option<&Manifest>, host: &dyn Host) -> (usize, Vec<FileHit>) {
    let ctx = Context { contact: m.and_then(|m| m.publisher_contact.clone()), identifiers: host.identifiers(), handles: host.roster_handles() };
    let mut files = 0;
    let mut out = Vec::new();
    for e in scanned(tree) {
        let Some(text) = tree.text(&e.path) else {
            continue;
        };
        files += 1;
        out.extend(scan_text(&text, &ctx).into_iter().map(|hit| FileHit { path: e.path.clone(), hit }));
    }
    (files, out)
}

pub fn check(tree: &Tree, m: Option<&Manifest>, host: &dyn Host, r: &mut Report) {
    let ctx = Context { contact: m.and_then(|m| m.publisher_contact.clone()), identifiers: host.identifiers(), handles: host.roster_handles() };
    for e in scanned(tree) {
        // A staging directory holds drafts and a redaction report that have not been reviewed; it must never be packaged.
        if e.path.split('/').any(|s| s == ".distill") {
            r.fail(8, &e.path, "is a distill staging file; drafts and reports stay outside the bundle");
        }
        let Some(text) = tree.text(&e.path) else {
            continue;
        };
        let hits = scan_text(&text, &ctx);
        // One finding per file and class, as before; the report lists every line.
        let mut seen: Vec<&'static str> = Vec::new();
        for h in &hits {
            if seen.contains(&h.class) {
                continue;
            }
            seen.push(h.class);
            let msg = match h.class {
                "secret" | "token" | "private-key" => "contains a secret (an API key, token or private key)".to_string(),
                "local-path" => format!("contains a local user path (`{}`)", h.found),
                "e-mail" => "contains an e-mail address other than publisher.contact".to_string(),
                "identifier" => format!("contains {}", h.found),
                "transcript" => format!("contains {}", h.found),
                _ => format!("names {}", h.found),
            };
            if h.fail {
                r.fail(8, &e.path, msg);
            } else {
                r.warn(8, &e.path, msg);
            }
        }
    }
}
