//! The summary of a package for people (SHARE-13): a draft in Markdown from the pages' own words, and the web page made of it. Pure text
//! work on bytes in hand; the commands are `delphi package`.

use crate::carry;
use crate::ids::body_of;
use delphi_core::share_check::Files;
use regex::Regex;
use std::sync::LazyLock;

pub const SUMMARY: &str = "summary.md";

fn text<'a>(files: &'a Files, path: &str) -> &'a str {
    files.get(path).and_then(|b| std::str::from_utf8(b).ok()).unwrap_or("")
}

// ── the draft ────────────────────────────────────────────────────────────────

const SHOWN: [&str; 6] = ["● validated", "○ not validated", "◆ not validated", "◐ not validated", "✕ disproved", "○ vetted"];
static CLAIM_ROW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^- (c-[^\s:]+): (.*)$").unwrap());
static SOURCE_ROW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^- \[s-([^\]\s]+)\] (.*)$").unwrap());
static OWN_FILES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^- (\d+) of the author's own files, not included$").unwrap());

/// The parts of a finding as `package take` wrote it, or as a person left it.
struct Finding {
    title: String,
    /// How sure its author is, in words for a reader who does not know Delphi.
    sure: String,
    lead: Vec<String>,
    body: Vec<String>,
    ruled_out: Vec<String>,
    claims: Vec<(String, String)>,
    sources: Vec<(String, String)>,
    own_files: String,
}

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The rows of the last section called `heading`, taken out of `body`, when code wrote every one of them.
fn section(body: &mut Vec<String>, heading: &str, ours: impl Fn(&str) -> bool) -> Vec<String> {
    let Some(at) = body.iter().rposition(|l| l == heading) else { return Vec::new() };
    let rows: Vec<String> = body[at + 1..].iter().filter(|l| !l.is_empty()).cloned().collect();
    if rows.is_empty() || !rows.iter().all(|r| ours(r)) {
        return Vec::new();
    }
    body.truncate(at);
    rows
}

fn finding(page: &str) -> Finding {
    let field = |k| carry::field(page, k);
    let title = carry::title(page).unwrap_or_default();
    let sure = match field("status").as_deref() {
        Some("confirmed") => "confirmed".to_string(),
        Some("likely") => "likely, not confirmed".into(),
        Some("ruled_out") => "a dead end, ruled out".into(),
        Some("open") => "an open question, not settled".into(),
        Some(other) => other.replace('_', " "),
        None => "not stated".into(),
    } + &field("confidence").map(|c| format!(" (confidence: {c})")).unwrap_or_default();
    let mut body: Vec<String> = body_of(page).lines().map(|l| l.trim_end().to_string()).collect();
    // Last first: that is the order `take` put them in.
    let sources = section(&mut body, "## Sources", |r| SOURCE_ROW.is_match(r) || OWN_FILES.is_match(r));
    let claims = section(&mut body, "## Claims it names", |r| CLAIM_ROW.is_match(r));
    let ruled_out = section(&mut body, "## Ruled out", |r| r.starts_with("- "));
    let conclusion = field("conclusion").unwrap_or_default();
    // The title and the conclusion are given once, above.
    body.retain(|l| ![&title, &conclusion].contains(&&squash(l.trim_start_matches("# "))) || l.is_empty());
    let mut lead = Vec::new();
    if squash(&conclusion) != title && !conclusion.is_empty() {
        lead.push(conclusion);
    }
    lead.extend(field("question").map(|q| format!("The question: {q}")));
    let when = field("date").map(|d| format!(" Recorded {}.", day(&d))).unwrap_or_default();
    let who = field("author").map(|a| format!(" Found by {a}.")).unwrap_or_default();
    lead.push(format!("How sure: {sure}.{who}{when}"));
    Finding {
        title,
        sure,
        lead,
        body,
        ruled_out: ruled_out.iter().map(|r| r[2..].to_string()).collect(),
        claims: claims.iter().filter_map(|r| CLAIM_ROW.captures(r)).map(|c| (c[1].to_string(), c[2].to_string())).collect(),
        sources: sources.iter().filter_map(|r| SOURCE_ROW.captures(r)).map(|c| (c[1].to_string(), c[2].replace("(captured ", "(seen "))).collect(),
        own_files: match sources.iter().find_map(|r| OWN_FILES.captures(r)).map(|c| c[1].to_string()).as_deref() {
            None => String::new(),
            Some("1") => "one file of the author's own, not included".into(),
            Some(n) => format!("{n} files of the author's own, not included"),
        },
    }
}

/// `2026-12-26` as a person writes it.
fn day(date: &str) -> String {
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let parts: Vec<Option<usize>> = date.split('-').map(|p| p.parse().ok()).collect();
    match parts[..] {
        [Some(y), Some(m), Some(d)] if (1..=12).contains(&m) => format!("{d} {} {y}", MONTHS[m - 1]),
        _ => date.to_string(),
    }
}

fn findings(files: &Files) -> Vec<Finding> {
    files.keys().filter(|p| p.starts_with("knowledge/") && p.ends_with(".md") && *p != carry::INDEX).map(|p| finding(text(files, p))).collect()
}

fn all_sources(all: &[Finding]) -> Vec<(String, String)> {
    let mut sources: Vec<(String, String)> = Vec::new();
    for (id, row) in all.iter().flat_map(|f| &f.sources) {
        if !sources.iter().any(|(known, _)| known == id) {
            sources.push((id.clone(), row.clone()));
        }
    }
    sources
}

/// Parse one `[...]` bracket as a citation marker (same rules as `delphi_next::markers::marker`).
/// Returns `(is_source, id_or_bare, has_lines_or_status)` for each entry.
fn parse_marker(tok: &str) -> Option<Vec<(bool, &str, bool)>> {
    let inner = tok.strip_prefix('[')?.strip_suffix(']')?;
    let mut out = Vec::new();
    for seg in inner.split([',', ';']) {
        let seg = seg.trim();
        let (id, rest) = seg.split_once(' ').map_or((seg, ""), |(a, b)| (a, b.trim()));
        let (id, has_lines) = match id.split_once('#') {
            None => (id, false),
            Some((id, lines)) => {
                let (from, to) = lines.split_once('-').unwrap_or((lines, lines));
                let line = |l: &str| l.strip_prefix('L').filter(|n| n.bytes().all(|b| b.is_ascii_digit()))?.parse::<usize>().ok().filter(|n| *n > 0);
                let (from, to) = (line(from)?, line(to)?);
                if !(id.starts_with("s-") && from <= to) {
                    return None;
                }
                (id, true)
            }
        };
        let (source, bare) = match id.strip_prefix("s-") {
            Some(b) => (true, b),
            None if id.starts_with("c-") || id.starts_with("f-") => (false, id),
            None => return None,
        };
        let name = if source { bare } else { &bare[2..] };
        let chars = !name.is_empty() && !name.starts_with(['.', '_']) && !name.ends_with('.') && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
        if !chars || !(rest.is_empty() || SHOWN.contains(&rest)) {
            return None;
        }
        out.push((source, bare, has_lines || !rest.is_empty()));
    }
    (!out.is_empty()).then_some(out)
}

fn plain_markers(s: &str, f: &Finding, sources: &[(String, String)], keep_known: bool) -> String {
    let mut out = String::with_capacity(s.len());
    let mut at = 0;
    let mut i = 0;
    while let Some(p) = s[i..].find('[') {
        let start = i + p;
        let Some(e) = s[start + 1..].find(['[', ']']).map(|e| start + 1 + e) else { break };
        let end = e + 1;
        i = e;
        if !s[e..].starts_with(']') || s[end..].starts_with('(') {
            continue;
        }
        let tok = &s[start..end];
        let Some(cites) = parse_marker(tok) else { continue };
        let rendered: Vec<String> = cites
            .iter()
            .filter_map(|&(source, bare, _)| {
                if source {
                    sources.iter().position(|(id, _)| id == bare).map(|idx| format!("[{}]", idx + 1))
                } else {
                    f.claims.iter().position(|(id, _)| id == bare).map(|idx| format!("(claim {})", idx + 1))
                }
            })
            .collect();
        // Keep a single bare unknown bracket like `[c-ares]` or `[s-expression]` that carries no `#L` or status.
        if rendered.is_empty() && cites.len() == 1 && !cites[0].2 {
            i = end;
            continue;
        }
        out.push_str(&s[at..start]);
        if keep_known && !rendered.is_empty() {
            out.push_str(&rendered.join(", "));
        }
        at = end;
        i = end;
    }
    out.push_str(&s[at..]);
    out
}

/// The summary in the findings' own words.
pub fn draft(title: &str, files: &Files) -> String {
    let all = findings(files);
    let sources = all_sources(&all);
    let number = |id: &str| sources.iter().position(|(known, _)| known == id).map(|i| format!("[{}]", i + 1));
    let mut out = format!("# {}\n\n## In short\n\n", squash(title));
    for f in &all {
        out.push_str(&format!("- {} ({})\n", f.title.trim_end_matches('.'), f.sure));
    }
    // Code cannot see that two findings disagree, only that they answer one question.
    let mut asked: Vec<(&str, usize)> = Vec::new();
    for q in all.iter().filter_map(|f| f.lead.iter().find_map(|l| l.strip_prefix("The question: "))) {
        match asked.iter_mut().find(|(known, _)| known.eq_ignore_ascii_case(q)) {
            Some((_, n)) => *n += 1,
            None => asked.push((q, 1)),
        }
    }
    for (q, n) in asked.iter().filter(|(_, n)| *n > 1) {
        out.push_str(&format!("\n{n} of these answer the same question, so read them together: {q}\n"));
    }
    for f in &all {
        let plain = |s: &str| plain_markers(s, f, &sources, true);
        out.push_str(&format!("\n## {}\n\n", f.title));
        for l in &f.lead {
            out.push_str(&format!("{}\n\n", plain(l)));
        }
        let mut blank = true;
        for l in &f.body {
            // A heading of the finding's own stands below the finding's title.
            let l = if l.starts_with('#') { format!("### {}", l.trim_start_matches('#').trim()) } else { plain(l) };
            if !(blank && l.is_empty()) {
                out.push_str(&format!("{l}\n"));
            }
            blank = l.is_empty();
        }
        if !blank {
            out.push('\n');
        }
        let claims: Vec<String> = f.claims.iter().enumerate().map(|(i, (_, c))| format!("Claim {}: {}", i + 1, plain(c))).collect();
        let ruled: Vec<String> = f.ruled_out.iter().map(|r| plain(r)).collect();
        for (heading, rows) in [("It rests on these claims:", claims), ("Ruled out:", ruled)] {
            if !rows.is_empty() {
                out.push_str(&format!("{heading}\n\n{}\n", rows.iter().map(|r| format!("- {r}\n")).collect::<String>()));
            }
        }
        let mut rests: Vec<String> = f.sources.iter().filter_map(|(id, _)| number(id)).collect();
        rests.extend((!f.own_files.is_empty()).then(|| f.own_files.clone()));
        out.push_str(&format!("Sources: {}\n", if rests.is_empty() { "none named".into() } else { rests.join(", ") }));
    }
    if !sources.is_empty() {
        out.push_str(&format!("\n## Sources\n\n{}", sources.iter().enumerate().map(|(i, (_, row))| format!("{}. {row}\n", i + 1)).collect::<String>()));
    }
    out
}

/// What a reader needs to weigh a finding and the summary does not say, word for word: the person may have meant that, or not.
pub fn missing(words: &str, files: &Files) -> Vec<String> {
    let (words, mut out) = (squash(words), Vec::new());
    let mut sure = std::collections::BTreeMap::<String, usize>::new();
    let all = findings(files);
    let sources = all_sources(&all);
    for f in &all {
        if !words.contains(&f.title) {
            out.push(format!("the finding \"{}\"", f.title));
        }
        *sure.entry(format!("How sure: {}", f.sure)).or_default() += 1;
        for r in &f.ruled_out {
            let rendered = plain_markers(r, f, &sources, true);
            let stripped = plain_markers(r, f, &sources, false);
            if !words.contains(&squash(&rendered)) && !words.contains(&squash(&stripped)) {
                out.push(format!("ruled out: {rendered}"));
            }
        }
        for (_, row) in &f.sources {
            let address = row.split_whitespace().find(|w| w.starts_with("http://") || w.starts_with("https://")).unwrap_or(row);
            if !words.contains(address) {
                out.push(format!("the source {row}"));
            }
        }
    }
    out.extend(sure.into_iter().filter(|(s, n)| words.matches(s.as_str()).count() < *n).map(|(s, _)| format!("\"{s}\"")));
    out.sort();
    out.dedup();
    out
}

// ── the page ─────────────────────────────────────────────────────────────────

static INLINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\[([^\]\n]+)\]\((https?://[^\s()<>"]+)\)|(https?://[^\s<>"'`|\\^{}]+)|\*\*([^*\n]+)\*\*|\[(\d{1,3})\]"#).unwrap());
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d{1,3})\. (.+)$").unwrap());

fn plain(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#39;")
}

/// One line of the summary. Whatever is not one of the four forms above stays the text it is; an address is always shown in full.
fn inline(line: &str) -> String {
    let link = |a: &str| format!("<a href=\"{0}\">{0}</a>", plain(a));
    let (mut out, mut at) = (String::new(), 0);
    for c in INLINE.captures_iter(line) {
        let whole = c.get(0).unwrap();
        out.push_str(&plain(&line[at..whole.start()]));
        at = whole.end();
        if let Some(address) = c.get(2) {
            out.push_str(&format!("{} ({})", plain(&c[1]), link(address.as_str())));
        } else if let Some(address) = c.get(3).map(|m| m.as_str()) {
            let mut end = address.trim_end_matches(['.', ',', ';', ':', '!', '?']);
            if end.matches(')').count() > end.matches('(').count() {
                end = end.strip_suffix(')').unwrap_or(end);
            }
            out.push_str(&link(end));
            at = whole.start() + end.len();
        } else if let Some(strong) = c.get(4) {
            out.push_str(&format!("<strong>{}</strong>", plain(strong.as_str())));
        } else {
            out.push_str(&format!("<a href=\"#source-{0}\">[{0}]</a>", &c[5]));
        }
    }
    out + &plain(&line[at..])
}

const STYLE: &str = "body{font:1.05rem/1.6 Georgia,serif;max-width:42rem;margin:2.5rem auto;padding:0 1.2rem;color:#1c1c1c;background:#fff;overflow-wrap:anywhere}h1,h2,h3{line-height:1.25}h2{margin-top:2.2rem}pre{white-space:pre-wrap}footer{margin-top:3rem;padding-top:1rem;border-top:1px solid #999;font-size:.95rem}";

/// What code says under every summary, whatever its text says.
pub fn closing(maker: &str, version: u64, file: &str, today: &str) -> [String; 2] {
    [
        format!("Made by \"{}\" on {}, version {version}. These are one person's findings. Nobody else has checked them, and \"how sure\" is the author's own judgement. The addresses are given so that you can look for yourself.", squash(maker), day(today)),
        format!("For somebody who uses Delphi, the same findings are in the file {file}."),
    ]
}

/// The page for people: one file, no script, nothing loaded from elsewhere, all text escaped. `told`, what the sender says of the final
/// check, stands above the summary, so that no edit of it takes that out.
pub fn html(told: &str, words: &str, title: &str, closing: &[String; 2]) -> String {
    let mut out = if told.is_empty() { String::new() } else { format!("<p>{}</p>\n", plain(told)) };
    // What is open: a paragraph, a list or a table's text.
    let mut open: Option<&str> = None;
    let mut go = |out: &mut String, tag: Option<&'static str>| {
        if open != tag || tag.is_none() {
            out.push_str(&open.map(|t| format!("</{t}>\n")).unwrap_or_default());
            out.push_str(&tag.map(|t| format!("<{t}>")).unwrap_or_default());
            open = tag;
            return true;
        }
        false
    };
    let is_sources_heading = |h: &str| {
        let low = h.trim().trim_end_matches(':').to_ascii_lowercase();
        low == "sources" || low.starts_with("sources ")
    };
    let mut has_sources_heading = false;
    let mut last_ol_start: Option<usize> = None;
    let mut prev_numbered = false;
    for (idx, line) in words.lines().enumerate() {
        let l = line.trim();
        let level = l.bytes().take_while(|b| *b == b'#').count();
        if (1..=6).contains(&level) && l[level..].starts_with(' ') {
            if is_sources_heading(&l[level..]) {
                has_sources_heading = true;
            }
            prev_numbered = false;
        } else if NUMBERED.is_match(l) {
            if !prev_numbered {
                last_ol_start = Some(idx);
            }
            prev_numbered = true;
        } else {
            prev_numbered = false;
        }
    }
    let mut in_sources = false;
    let mut cur_ol_start: Option<usize> = None;
    for (idx, line) in words.lines().enumerate() {
        let l = line.trim();
        let level = l.bytes().take_while(|b| *b == b'#').count();
        if l.is_empty() {
            go(&mut out, None);
            cur_ol_start = None;
        } else if (1..=6).contains(&level) && l[level..].starts_with(' ') {
            go(&mut out, None);
            cur_ol_start = None;
            let heading = l[level..].trim();
            in_sources = is_sources_heading(heading);
            let n = level.min(3);
            out.push_str(&format!("<h{n}>{}</h{n}>\n", inline(heading)));
        } else if let Some(item) = l.strip_prefix("- ").or_else(|| l.strip_prefix("* ")) {
            go(&mut out, Some("ul"));
            cur_ol_start = None;
            out.push_str(&format!("<li>{}</li>\n", inline(item)));
        } else if let Some(c) = NUMBERED.captures(l) {
            if go(&mut out, Some("ol")) {
                cur_ol_start = Some(idx);
            }
            let assign_id = if has_sources_heading { in_sources } else { cur_ol_start == last_ol_start };
            if assign_id {
                out.push_str(&format!("<li id=\"source-{0}\" value=\"{0}\">{1}</li>\n", &c[1], inline(&c[2])));
            } else {
                out.push_str(&format!("<li value=\"{0}\">{1}</li>\n", &c[1], inline(&c[2])));
            }
        } else {
            cur_ol_start = None;
            let tag = if l.starts_with('|') { "pre" } else { "p" };
            if !go(&mut out, Some(tag)) {
                out.push('\n');
            }
            out.push_str(&inline(l));
        }
    }
    go(&mut out, None);
    let title = plain(&squash(title));
    format!(
        "<!DOCTYPE html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; style-src 'unsafe-inline'\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n<style>{STYLE}</style>\n</head>\n<body>\n{out}<footer>\n<p>{}</p>\n<p>{}</p>\n</footer>\n</body>\n</html>\n",
        plain(&closing[0]),
        plain(&closing[1])
    )
}
