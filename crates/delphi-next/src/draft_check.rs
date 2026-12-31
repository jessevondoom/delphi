//! `delphi check --draft <file> [--request <file>]` (ARCH-5, SKILL-3, MEAS-4): deterministic plain command that checks a written
//! draft against `demands:` frontmatter entries from skills (`skills/*/SKILL.md`). No model, no network, no post-write hook wiring here
//! (HOST-3 / MEAS-4 gate the hook until replay + live + per-host probe pass).

use crate::check::Level;
use crate::cli::{fail, release, Ctx, Outcome};
use crate::frontmatter;
use crate::markers;
use crate::recall;
use serde_json::json;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// At most this many skills are matched by cue/word overlap (in addition to any recorded as opened).
pub const MAX_MATCHED: usize = 3;
/// Minimum shared cue words required for a skill to match (unless its exact name appears).
pub const MIN_CUE_OVERLAP: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unit {
    Lines,
    Bullets,
    Sentences,
    Chars,
}

impl Unit {
    fn as_str(self) -> &'static str {
        match self {
            Unit::Lines => "lines",
            Unit::Bullets => "bullets",
            Unit::Sentences => "sentences",
            Unit::Chars => "chars",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableSpec {
    pub headers: Vec<String>,
    /// Lowercased column header name -> allowed enum values.
    pub enums: BTreeMap<String, Vec<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumericSpec {
    pub tokens: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CitationSpec {
    pub check_sentences: bool,
    pub check_rows: bool,
    pub infobox_rows: Option<(usize, usize)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DemandKind {
    Has(String),
    AtMost { limit: usize, unit: Unit },
    Each(String),
    Judge(String),
    Table(TableSpec),
    SectionOrder(Vec<String>),
    Regex(String),
    AllOf(Vec<String>),
    NumericCheck(NumericSpec),
    CitationDensity(CitationSpec),
    InfoboxRows { min: usize, max: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Demand {
    pub skill: String,
    pub say: String,
    pub kind: DemandKind,
}

#[derive(Debug, Clone)]
pub struct SkillEntry {
    pub name: String,
    pub cues: BTreeSet<String>,
    pub demands: Vec<Demand>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftResult {
    pub skill: String,
    pub line: usize,
    pub level: Level,
    pub kind: &'static str,
    pub message: String,
}

impl DraftResult {
    fn line_text(&self, path: &str) -> String {
        format!("{}:{}: ARCH-5 {} [{} {}]: {}", path, self.line, self.level.as_str(), self.skill, self.kind, self.message)
    }

    fn to_json(&self, path: &str) -> serde_json::Value {
        json!({
            "path": path,
            "line": self.line,
            "rule": "ARCH-5",
            "level": self.level.as_str(),
            "skill": self.skill,
            "kind": self.kind,
            "message": self.message,
        })
    }
}

fn parse_at_most(spec: &str) -> Result<(usize, Unit), String> {
    let mut parts = spec.split_whitespace();
    let Some(raw_limit) = parts.next() else {
        return Err("missing count in `at-most:`".into());
    };
    let limit: usize = raw_limit
        .replace(',', "")
        .parse()
        .map_err(|_| format!("invalid count `{raw_limit}` in `at-most: {spec}`"))?;
    let unit = match parts.next().map(|u| u.to_ascii_lowercase()).as_deref() {
        None | Some("line" | "lines") => Unit::Lines,
        Some("bullet" | "bullets" | "item" | "items") => Unit::Bullets,
        Some("sentence" | "sentences") => Unit::Sentences,
        Some("char" | "chars" | "character" | "characters") => Unit::Chars,
        Some(other) => return Err(format!("unknown unit `{other}` in `at-most: {spec}`")),
    };
    if let Some(extra) = parts.next() {
        return Err(format!("unexpected trailing token `{extra}` in `at-most: {spec}`"));
    }
    Ok((limit, unit))
}

fn parse_table_spec(spec: &str) -> Result<TableSpec, String> {
    let mut rest = spec.trim();
    let mut headers: Option<Vec<String>> = None;
    let mut enums: BTreeMap<String, Vec<String>> = BTreeMap::new();

    while !rest.is_empty() {
        let Some((raw_key, after_eq)) = rest.split_once('=') else {
            return Err(format!("expected `key=value` in `table: {spec}`"));
        };
        let key = raw_key.trim();
        if key.is_empty() {
            return Err(format!("empty attribute key in `table: {spec}`"));
        }
        let after_eq = after_eq.trim_start();
        let (val, remainder) = if let Some(q) = after_eq.chars().next().filter(|c| matches!(c, '"' | '\'')) {
            let mut chars = after_eq[q.len_utf8()..].char_indices();
            let mut out = String::new();
            let mut closed_at = None;
            while let Some((idx, ch)) = chars.next() {
                if q == '"' && ch == '\\' {
                    if let Some((_, esc)) = chars.next() {
                        out.push(esc);
                        continue;
                    }
                }
                if ch == q {
                    closed_at = Some(q.len_utf8() + idx + ch.len_utf8());
                    break;
                }
                out.push(ch);
            }
            let Some(end) = closed_at else {
                return Err(format!("unclosed quote for `{key}` in `table: {spec}`"));
            };
            (out, &after_eq[end..])
        } else {
            let end = after_eq.find(char::is_whitespace).unwrap_or(after_eq.len());
            (after_eq[..end].to_string(), &after_eq[end..])
        };

        if key.eq_ignore_ascii_case("header") {
            let cols: Vec<String> = val.split('|').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
            if cols.is_empty() {
                return Err("empty `header=` in `table:`".into());
            }
            headers = Some(cols);
        } else if let Some(col_raw) = key.get(5..).filter(|_| key.len() > 5 && key[..5].eq_ignore_ascii_case("enum.")) {
            let col = col_raw.trim().trim_matches(['"', '\'']).to_ascii_lowercase();
            let allowed: Vec<String> = val.split('|').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
            if allowed.is_empty() {
                return Err(format!("empty allowed values for `{key}` in `table:`"));
            }
            enums.insert(col, allowed);
        } else {
            return Err(format!("unknown attribute `{key}` in `table:`"));
        }
        rest = remainder.trim_start();
    }

    let Some(headers) = headers else {
        return Err("missing `header=` in `table:`".into());
    };
    let lower_headers: BTreeSet<String> = headers.iter().map(|h| h.to_ascii_lowercase()).collect();
    for col in enums.keys() {
        if !lower_headers.contains(col) {
            return Err(format!("`enum.{col}` does not match any column in `header=`"));
        }
    }
    Ok(TableSpec { headers, enums })
}

fn parse_pipe_list(spec: &str, name: &str, min_items: usize) -> Result<Vec<String>, String> {
    let items: Vec<String> = spec.split('|').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    if items.len() < min_items {
        return Err(format!("`{name}:` requires at least {min_items} `|`-separated item(s)"));
    }
    Ok(items)
}

fn parse_range(spec: &str, name: &str) -> Result<(usize, usize), String> {
    let s = spec.trim();
    let Some((lo, hi)) = s.split_once("..") else {
        return Err(format!("expected `min..max` in `{name}: {spec}`"));
    };
    let min: usize = lo.trim().parse().map_err(|_| format!("invalid min `{lo}` in `{name}: {spec}`"))?;
    let max: usize = hi.trim().parse().map_err(|_| format!("invalid max `{hi}` in `{name}: {spec}`"))?;
    if min > max {
        return Err(format!("min ({min}) exceeds max ({max}) in `{name}: {spec}`"));
    }
    Ok((min, max))
}

fn parse_numeric_spec(spec: &str) -> Result<NumericSpec, String> {
    let tokens: Vec<String> = spec
        .split([',', '|'])
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if tokens.is_empty() {
        return Err("empty `numeric-check:` specification".into());
    }
    Ok(NumericSpec { tokens })
}

fn parse_citation_spec(spec: &str, infobox_rows: Option<(usize, usize)>) -> Result<CitationSpec, String> {
    let mut check_sentences = false;
    let mut check_rows = false;
    let s = spec.trim();
    if s.is_empty() {
        return Err("empty `citation-density:` scope (use sentence, row, or both)".into());
    }
    for tok in s.split([',', '|']).map(|t| t.trim().to_ascii_lowercase()).filter(|t| !t.is_empty()) {
        match tok.as_str() {
            "sentence" | "sentences" | "prose" => check_sentences = true,
            "row" | "rows" | "table" => check_rows = true,
            "both" | "all" => {
                check_sentences = true;
                check_rows = true;
            }
            other => return Err(format!("unknown scope `{other}` in `citation-density: {spec}`")),
        }
    }
    if !check_sentences && !check_rows {
        return Err(format!("no valid scope in `citation-density: {spec}`"));
    }
    Ok(CitationSpec { check_sentences, check_rows, infobox_rows })
}

fn finish_demand(skill: &str, mut fields: BTreeMap<String, String>) -> Result<Demand, String> {
    if fields.is_empty() {
        return Err("empty demand entry (bare `-`)".into());
    }
    let say = fields.remove("say").or_else(|| fields.remove("sentence"));
    let (kind, fallback) = if let Some(v) = fields.remove("has") {
        (DemandKind::Has(v.clone()), format!("must include `{v}`"))
    } else if let Some(v) = fields.remove("at-most") {
        let (limit, unit) = parse_at_most(&v)?;
        (DemandKind::AtMost { limit, unit }, format!("at most {limit} {}", unit.as_str()))
    } else if let Some(v) = fields.remove("each") {
        (DemandKind::Each(v.clone()), format!("each item must satisfy `{v}`"))
    } else if let Some(v) = fields.remove("table") {
        let spec = parse_table_spec(&v)?;
        let header_str = spec.headers.join("|");
        (DemandKind::Table(spec), format!("table matching `{header_str}`"))
    } else if let Some(v) = fields.remove("section-order") {
        let headings = parse_pipe_list(&v, "section-order", 2)?;
        let label = headings.join(" -> ");
        (DemandKind::SectionOrder(headings), format!("headings in order: {label}"))
    } else if let Some(v) = fields.remove("regex") {
        // Validate pattern immediately so malformed regexes surface as warnings.
        compile_regex(&v)?;
        (DemandKind::Regex(v.clone()), format!("matches pattern `{v}`"))
    } else if let Some(v) = fields.remove("all-of") {
        let items = parse_pipe_list(&v, "all-of", 1)?;
        let n = items.len();
        (DemandKind::AllOf(items), format!("includes all {n} required item(s)"))
    } else if let Some(v) = fields.remove("numeric-check") {
        let spec = parse_numeric_spec(&v)?;
        let label = spec.tokens.join(", ");
        (DemandKind::NumericCheck(spec), format!("numeric evidence includes {label}"))
    } else if let Some(v) = fields.remove("citation-density") {
        let infobox_rows = fields.remove("infobox-rows").map(|r| parse_range(&r, "infobox-rows")).transpose()?;
        let spec = parse_citation_spec(&v, infobox_rows)?;
        (DemandKind::CitationDensity(spec), format!("citation density ({v})"))
    } else if let Some(v) = fields.remove("infobox-rows") {
        let (min, max) = parse_range(&v, "infobox-rows")?;
        (DemandKind::InfoboxRows { min, max }, format!("infobox table has {min}..{max} data rows"))
    } else if let Some(v) = fields.remove("judge") {
        let prompt = if v.is_empty() || v.eq_ignore_ascii_case("true") {
            say.clone().unwrap_or_else(|| "needs judgement".into())
        } else {
            v
        };
        (DemandKind::Judge(prompt.clone()), prompt)
    } else {
        let keys: Vec<String> = fields.keys().cloned().collect();
        return Err(format!("unknown demand key(s): {}", keys.join(", ")));
    };
    if !fields.is_empty() {
        let keys: Vec<String> = fields.keys().cloned().collect();
        return Err(format!("unexpected demand key(s): {}", keys.join(", ")));
    }
    Ok(Demand { skill: skill.to_string(), say: say.unwrap_or(fallback), kind })
}

/// Parse the `demands:` block inside a skill's YAML frontmatter.
/// Returns `(valid_demands, malformed_warnings)`.
pub fn parse_demands(skill_name: &str, skill_text: &str) -> (Vec<Demand>, Vec<String>) {
    let stripped = skill_text.strip_prefix('\u{feff}').unwrap_or(skill_text);
    let Some(rest) = stripped.strip_prefix("---\n").or_else(|| stripped.strip_prefix("---\r\n")) else {
        return (Vec::new(), Vec::new());
    };
    let Some(end) = rest.match_indices("\n---").map(|(e, _)| e).find(|&e| {
        let after = &rest[e + 4..];
        after.is_empty() || after.starts_with('\n') || after.starts_with("\r\n")
    }) else {
        return (Vec::new(), vec![format!("malformed frontmatter in `{skill_name}`: missing closing `---`")]);
    };
    let head = &rest[..end];
    let mut in_demands = false;
    let mut demands_indent = 0usize;
    let mut current: Option<BTreeMap<String, String>> = None;
    let mut out = Vec::new();
    let mut warnings = Vec::new();

    let flush = |fields: BTreeMap<String, String>, out: &mut Vec<Demand>, warnings: &mut Vec<String>| match finish_demand(skill_name, fields) {
        Ok(d) => out.push(d),
        Err(msg) => warnings.push(format!("malformed demand in `{skill_name}`: {msg}")),
    };

    for raw in head.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = raw.len() - raw.trim_start().len();
        if !in_demands {
            if indent == 0 {
                if let Some(after_key) = trimmed.strip_prefix("demands:") {
                    let rest_val = after_key.trim();
                    if rest_val.is_empty() || rest_val.starts_with('#') {
                        in_demands = true;
                        demands_indent = indent;
                    } else {
                        warnings.push(format!("malformed demand in `{skill_name}`: expected block list under `demands:`, got `{trimmed}`"));
                    }
                }
            }
            continue;
        }
        if indent <= demands_indent && !trimmed.starts_with("- ") && trimmed != "-" {
            break;
        }
        if trimmed == "-" {
            if let Some(fields) = current.take() {
                flush(fields, &mut out, &mut warnings);
            }
            current = Some(BTreeMap::new());
        } else if let Some(after_dash) = trimmed.strip_prefix("- ") {
            if let Some(fields) = current.take() {
                flush(fields, &mut out, &mut warnings);
            }
            let mut fields = BTreeMap::new();
            if let Some((k, v)) = after_dash.split_once(':') {
                fields.insert(k.trim().to_ascii_lowercase(), frontmatter::unquote(v));
            } else {
                warnings.push(format!("malformed demand in `{skill_name}`: expected `key: value` after `- `, got `{after_dash}`"));
            }
            current = Some(fields);
        } else if let Some(fields) = current.as_mut() {
            if let Some((k, v)) = trimmed.split_once(':') {
                let key = k.trim().to_ascii_lowercase();
                match fields.entry(key) {
                    Entry::Occupied(e) => {
                        warnings.push(format!("malformed demand in `{skill_name}`: duplicate key `{}`", e.key()));
                    }
                    Entry::Vacant(e) => {
                        e.insert(frontmatter::unquote(v));
                    }
                }
            } else {
                warnings.push(format!("malformed demand in `{skill_name}`: unparseable line `{trimmed}`"));
            }
        } else {
            warnings.push(format!("malformed demand in `{skill_name}`: expected `- ` before `{trimmed}`"));
        }
    }
    if let Some(fields) = current.take() {
        flush(fields, &mut out, &mut warnings);
    }
    if in_demands && out.is_empty() && warnings.is_empty() {
        warnings.push(format!("malformed demand in `{skill_name}`: empty `demands:` block"));
    }
    (out, warnings)
}

/// Load all skills under `<release_dir>/skills/*/SKILL.md` that carry `demands:` entries or malformed demand warnings.
/// Errors if `skills/` is missing/unreadable or any `SKILL.md` cannot be read as UTF-8.
pub fn load_skills(release_dir: &Path) -> Result<(Vec<SkillEntry>, Vec<String>), String> {
    let dir = release_dir.join("skills");
    let entries = std::fs::read_dir(&dir).map_err(|e| format!("cannot read skills folder {}: {e}", dir.display()))?;
    let mut out = Vec::new();
    let mut all_warnings = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("cannot read entry in {}: {e}", dir.display()))?;
        if !entry.path().is_dir() {
            continue;
        }
        let path = entry.path().join("SKILL.md");
        match std::fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("cannot stat {}: {e}", path.display())),
            Ok(meta) if !meta.is_file() && !meta.file_type().is_symlink() => {
                return Err(format!("{} is not a regular file", path.display()));
            }
            Ok(_) => {}
        }
        let text = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let (front, body) = frontmatter::split(&text);
        let name = front
            .text("name")
            .map(String::from)
            .unwrap_or_else(|| entry.file_name().to_string_lossy().to_string());
        let (demands, warnings) = parse_demands(&name, &text);
        if demands.is_empty() && warnings.is_empty() {
            continue;
        }
        all_warnings.extend(warnings.iter().cloned());
        let mut cue_text = format!("{} {}", name.replace('-', " "), front.text("description").unwrap_or(""));
        if let Some(when) = crate::roles::section_of(body, crate::roles::WHEN_TO_USE) {
            for line in when.lines().skip(1) {
                if !line.trim_start_matches(['-', '*', ' ']).starts_with("Not ") {
                    cue_text.push(' ');
                    cue_text.push_str(line);
                }
            }
        }
        out.push(SkillEntry { name, cues: recall::words(&cue_text), demands, warnings });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok((out, all_warnings))
}

/// Skill names recorded as opened in `.local/opened.txt` (if a library root is present).
/// Returns `(opened_skill_names, record_existed)`.
pub fn opened_skills(library_root: Option<&Path>, skills: &[SkillEntry]) -> (Vec<String>, bool) {
    let Some(root) = library_root else {
        return (Vec::new(), false);
    };
    let opened_file = root.join(".local/opened.txt");
    let Ok(text) = std::fs::read_to_string(opened_file) else {
        return (Vec::new(), false);
    };
    let known: BTreeSet<&str> = skills.iter().map(|s| s.name.as_str()).collect();
    let mut out = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        let matched = known.iter().find(|&&name| t == name || t.ends_with(&format!("/skills/{name}/SKILL.md")) || t.contains(&format!("skills/{name}/")));
        if let Some(&name) = matched {
            if !out.iter().any(|s| s == name) {
                out.push(name.to_string());
            }
        }
    }
    (out, true)
}

/// Select opened skills plus up to `MAX_MATCHED` skills matched by plain word overlap against file name, draft text and request text.
/// Requires at least `MIN_CUE_OVERLAP` shared words, or an exact skill name match.
pub fn match_skills(skills: &[SkillEntry], draft_path: &Path, draft_text: &str, request_text: Option<&str>, opened: &[String]) -> Vec<SkillEntry> {
    let opened_set: BTreeSet<&str> = opened.iter().map(String::as_str).collect();
    let mut selected: Vec<SkillEntry> = skills.iter().filter(|s| opened_set.contains(s.name.as_str())).cloned().collect();

    let file_name = draft_path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let mut haystack = format!("{file_name} {draft_text}");
    if let Some(req) = request_text {
        haystack.push(' ');
        haystack.push_str(req);
    }
    let lower_haystack = haystack.to_lowercase();
    let words = recall::words(&haystack);
    let mut scored: Vec<(usize, &SkillEntry)> = skills
        .iter()
        .filter(|s| !opened_set.contains(s.name.as_str()))
        .filter_map(|s| {
            let overlap = s.cues.intersection(&words).count();
            let exact_name = lower_haystack.contains(&s.name.to_lowercase());
            (overlap >= MIN_CUE_OVERLAP || exact_name).then_some((overlap.max(if exact_name { MIN_CUE_OVERLAP } else { 0 }), s))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    for (_, s) in scored.into_iter().take(MAX_MATCHED) {
        selected.push(s.clone());
    }
    selected
}

fn is_bullet(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("- ") || t.starts_with("* ") || t.starts_with("+ ") || {
        let mut chars = t.chars().peekable();
        let mut digits = false;
        while chars.peek().is_some_and(|c| c.is_ascii_digit()) {
            digits = true;
            chars.next();
        }
        digits && matches!(chars.next(), Some('.' | ')')) && chars.next() == Some(' ')
    }
}

fn is_table_sep(line: &str) -> bool {
    let t = line.trim();
    t.contains('|') && t.contains('-') && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

/// Split a markdown table row into trimmed cell values, respecting escaped `\|`.
fn split_table_row(line: &str) -> Vec<String> {
    let mut t = line.trim();
    if let Some(s) = t.strip_prefix('|') {
        t = s;
    }
    if t.ends_with('|') && !t.ends_with("\\|") {
        t = &t[..t.len() - 1];
    }
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&'|') {
            cur.push('|');
            chars.next();
        } else if c == '|' {
            cells.push(cur.trim().to_string());
            cur.clear();
        } else {
            cur.push(c);
        }
    }
    cells.push(cur.trim().to_string());
    cells
}

struct ParsedTable {
    header_line: usize, // 1-indexed
    headers: Vec<String>,
    /// `(line_number_1_indexed, cells)`
    rows: Vec<(usize, Vec<String>)>,
}

fn is_block_boundary(line: &str) -> bool {
    let t = line.trim();
    t.is_empty()
        || t.starts_with('#')
        || t.starts_with('>')
        || is_bullet(line)
        || t.chars().all(|c| matches!(c, '-' | '*' | '_' | ' '))
}

/// Extract all markdown tables outside fenced code blocks.
fn parse_tables(lines: &[&str], in_code: impl Fn(usize) -> bool) -> Vec<ParsedTable> {
    let mut tables = Vec::new();
    let mut i = 0;
    while i + 1 < lines.len() {
        if in_code(i) || in_code(i + 1) {
            i += 1;
            continue;
        }
        let h = lines[i].trim();
        let s = lines[i + 1].trim();
        if h.contains('|') && is_table_sep(s) {
            let headers = split_table_row(h);
            let header_line = i + 1;
            let mut rows = Vec::new();
            let mut j = i + 2;
            while j < lines.len() && !in_code(j) {
                let r = lines[j].trim();
                if is_block_boundary(lines[j]) {
                    break;
                }
                rows.push((j + 1, split_table_row(r)));
                j += 1;
            }
            tables.push(ParsedTable { header_line, headers, rows });
            i = j;
        } else {
            i += 1;
        }
    }
    tables
}

/// Strip leading markdown ATX `#` markers and whitespace from a heading line.
fn heading_text(line: &str) -> Option<&str> {
    let t = line.trim();
    let hashes = t.bytes().take_while(|&b| b == b'#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let after = &t[hashes..];
    if !after.is_empty() && !after.starts_with(char::is_whitespace) {
        return None;
    }
    Some(after.trim().trim_end_matches('#').trim())
}

// ---------------------------------------------------------------------------
// Linear-time Thompson NFA regex matcher (zero new deps, zero ReDoS)
// ---------------------------------------------------------------------------

const MAX_REGEX_STATES: usize = 2048;
const MAX_REPEAT_BOUND: usize = 200;
const MAX_REGEX_DEPTH: usize = 64;

#[derive(Debug, Clone)]
enum CharPred {
    Any,
    Literal(char),
    Digit,
    NotDigit,
    Word,
    NotWord,
    Space,
    NotSpace,
    Class { negated: bool, ranges: Vec<(char, char)>, classes: Vec<CharPred> },
}

impl CharPred {
    fn matches(&self, c: char) -> bool {
        match self {
            CharPred::Any => c != '\n',
            CharPred::Literal(ch) => c == *ch,
            CharPred::Digit => c.is_ascii_digit(),
            CharPred::NotDigit => !c.is_ascii_digit(),
            CharPred::Word => c.is_ascii_alphanumeric() || c == '_',
            CharPred::NotWord => !(c.is_ascii_alphanumeric() || c == '_'),
            CharPred::Space => c.is_whitespace(),
            CharPred::NotSpace => !c.is_whitespace(),
            CharPred::Class { negated, ranges, classes } => {
                let hit = ranges.iter().any(|&(a, b)| c >= a && c <= b) || classes.iter().any(|p| p.matches(c));
                if *negated { !hit } else { hit }
            }
        }
    }
}

#[derive(Debug, Clone)]
enum NfaState {
    Match,
    Char { pred: CharPred, out: usize },
    Split { out1: usize, out2: usize },
    AnchorStart { out: usize },
    AnchorEnd { out: usize },
    AnchorWord { negated: bool, out: usize },
}

#[derive(Debug, Clone)]
struct CompiledRegex {
    states: Vec<NfaState>,
    start: usize,
}

#[derive(Debug, Clone)]
enum RegexAst {
    Empty,
    Char(CharPred),
    StartAnchor,
    EndAnchor,
    WordAnchor { negated: bool },
    Seq(Vec<RegexAst>),
    Alt(Vec<RegexAst>),
    Repeat { inner: Box<RegexAst>, min: usize, max: Option<usize> },
}

fn is_empty_ast(ast: &RegexAst) -> bool {
    match ast {
        RegexAst::Empty => true,
        RegexAst::Seq(items) => items.iter().all(is_empty_ast),
        RegexAst::Alt(branches) => branches.iter().all(is_empty_ast),
        RegexAst::Repeat { inner, .. } => is_empty_ast(inner),
        _ => false,
    }
}

struct RegexParser<'a> {
    chars: Vec<char>,
    pos: usize,
    depth: usize,
    raw: &'a str,
}

impl<'a> RegexParser<'a> {
    fn new(raw: &'a str) -> Self {
        Self { chars: raw.chars().collect(), pos: 0, depth: 0, raw }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn next_ch(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += 1;
        Some(c)
    }

    fn parse_escape(&mut self) -> Result<CharPred, String> {
        let Some(c) = self.next_ch() else {
            return Err(format!("trailing backslash in `regex: {}`", self.raw));
        };
        Ok(match c {
            'd' => CharPred::Digit,
            'D' => CharPred::NotDigit,
            'w' => CharPred::Word,
            'W' => CharPred::NotWord,
            's' => CharPred::Space,
            'S' => CharPred::NotSpace,
            'n' => CharPred::Literal('\n'),
            'r' => CharPred::Literal('\r'),
            't' => CharPred::Literal('\t'),
            'p' | 'P' => {
                return Err(format!("unsupported Unicode property escape `\\{c}` in `regex: {}`", self.raw));
            }
            other => CharPred::Literal(other),
        })
    }

    fn parse_class(&mut self) -> Result<CharPred, String> {
        let negated = if self.peek() == Some('^') {
            self.pos += 1;
            true
        } else {
            false
        };
        let mut ranges = Vec::new();
        let mut classes = Vec::new();
        let mut first = true;
        while let Some(c) = self.next_ch() {
            if c == ']' && !first {
                return Ok(CharPred::Class { negated, ranges, classes });
            }
            first = false;
            if c == '\\' {
                let pred = self.parse_escape()?;
                if let CharPred::Literal(lo) = pred {
                    if self.peek() == Some('-') && self.chars.get(self.pos + 1).is_some_and(|&n| n != ']') {
                        self.pos += 1;
                        let hi = match self.next_ch() {
                            Some('\\') => match self.parse_escape()? {
                                CharPred::Literal(h) => h,
                                _ => return Err(format!("invalid range end in `regex: {}`", self.raw)),
                            },
                            Some(h) => h,
                            None => return Err(format!("unclosed `[` in `regex: {}`", self.raw)),
                        };
                        if lo > hi {
                            return Err(format!("reversed character range `{lo}-{hi}` in `regex: {}`", self.raw));
                        }
                        ranges.push((lo, hi));
                    } else {
                        ranges.push((lo, lo));
                    }
                } else {
                    classes.push(pred);
                }
            } else if self.peek() == Some('-') && self.chars.get(self.pos + 1).is_some_and(|&n| n != ']') {
                self.pos += 1;
                let hi = match self.next_ch() {
                    Some('\\') => match self.parse_escape()? {
                        CharPred::Literal(h) => h,
                        _ => return Err(format!("invalid range end in `regex: {}`", self.raw)),
                    },
                    Some(h) => h,
                    None => return Err(format!("unclosed `[` in `regex: {}`", self.raw)),
                };
                if c > hi {
                    return Err(format!("reversed character range `{c}-{hi}` in `regex: {}`", self.raw));
                }
                ranges.push((c, hi));
            } else {
                ranges.push((c, c));
            }
        }
        Err(format!("unclosed `[` in `regex: {}`", self.raw))
    }

    fn parse_quantifier(&mut self, node: RegexAst) -> Result<RegexAst, String> {
        let (min, max) = match self.peek() {
            Some('*') => {
                self.pos += 1;
                (0, None)
            }
            Some('+') => {
                self.pos += 1;
                (1, None)
            }
            Some('?') => {
                self.pos += 1;
                (0, Some(1))
            }
            Some('{') => {
                let save = self.pos;
                self.pos += 1;
                let mut num1 = String::new();
                while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                    num1.push(self.next_ch().unwrap());
                }
                if num1.is_empty() {
                    self.pos = save;
                    return Ok(node);
                }
                let min: usize = num1.parse().map_err(|_| format!("invalid quantifier in `regex: {}`", self.raw))?;
                let max = if self.peek() == Some(',') {
                    self.pos += 1;
                    let mut num2 = String::new();
                    while self.peek().is_some_and(|c| c.is_ascii_digit()) {
                        num2.push(self.next_ch().unwrap());
                    }
                    if num2.is_empty() {
                        None
                    } else {
                        let m: usize = num2.parse().map_err(|_| format!("invalid quantifier in `regex: {}`", self.raw))?;
                        if m < min {
                            return Err(format!("quantifier min > max in `regex: {}`", self.raw));
                        }
                        Some(m)
                    }
                } else {
                    Some(min)
                };
                if self.peek() != Some('}') {
                    self.pos = save;
                    return Ok(node);
                }
                self.pos += 1;
                if min > MAX_REPEAT_BOUND || max.is_some_and(|m| m > MAX_REPEAT_BOUND) {
                    return Err(format!("quantifier bound exceeds {MAX_REPEAT_BOUND} in `regex: {}`", self.raw));
                }
                (min, max)
            }
            _ => return Ok(node),
        };
        // Consume optional lazy marker `?` (match semantics for existence check are identical).
        if self.peek() == Some('?') {
            self.pos += 1;
        }
        if is_empty_ast(&node) {
            return Ok(RegexAst::Empty);
        }
        Ok(RegexAst::Repeat { inner: Box::new(node), min, max })
    }

    fn parse_atom(&mut self) -> Result<RegexAst, String> {
        let Some(c) = self.next_ch() else {
            return Ok(RegexAst::Empty);
        };
        match c {
            '(' => {
                self.depth += 1;
                if self.depth > MAX_REGEX_DEPTH {
                    return Err(format!("regex nesting exceeds maximum depth ({MAX_REGEX_DEPTH}) in `regex: {}`", self.raw));
                }
                if self.peek() == Some('?') && self.chars.get(self.pos + 1) == Some(&':') {
                    self.pos += 2;
                }
                let inner = self.parse_alt()?;
                self.depth -= 1;
                if self.next_ch() != Some(')') {
                    return Err(format!("unclosed `(` in `regex: {}`", self.raw));
                }
                Ok(inner)
            }
            '[' => Ok(RegexAst::Char(self.parse_class()?)),
            '\\' => match self.peek() {
                Some('b') => {
                    self.pos += 1;
                    Ok(RegexAst::WordAnchor { negated: false })
                }
                Some('B') => {
                    self.pos += 1;
                    Ok(RegexAst::WordAnchor { negated: true })
                }
                _ => Ok(RegexAst::Char(self.parse_escape()?)),
            },
            '.' => Ok(RegexAst::Char(CharPred::Any)),
            '^' => Ok(RegexAst::StartAnchor),
            '$' => Ok(RegexAst::EndAnchor),
            '*' | '+' | '?' => Err(format!("dangling quantifier `{c}` in `regex: {}`", self.raw)),
            other => Ok(RegexAst::Char(CharPred::Literal(other))),
        }
    }

    fn parse_seq(&mut self) -> Result<RegexAst, String> {
        let mut items = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            let atom = self.parse_atom()?;
            let node = self.parse_quantifier(atom)?;
            items.push(node);
        }
        Ok(match items.len() {
            0 => RegexAst::Empty,
            1 => items.pop().unwrap(),
            _ => RegexAst::Seq(items),
        })
    }

    fn parse_alt(&mut self) -> Result<RegexAst, String> {
        let mut branches = vec![self.parse_seq()?];
        while self.peek() == Some('|') {
            self.pos += 1;
            branches.push(self.parse_seq()?);
        }
        Ok(if branches.len() == 1 {
            branches.pop().unwrap()
        } else {
            RegexAst::Alt(branches)
        })
    }
}

fn compile_ast(ast: &RegexAst, next: usize, states: &mut Vec<NfaState>, steps: &mut usize) -> Result<usize, String> {
    *steps += 1;
    if *steps > MAX_REGEX_STATES * 4 {
        return Err(format!("regex exceeds maximum compile steps ({})", MAX_REGEX_STATES * 4));
    }
    if states.len() >= MAX_REGEX_STATES {
        return Err(format!("regex exceeds maximum complexity ({MAX_REGEX_STATES} states)"));
    }
    match ast {
        RegexAst::Empty => Ok(next),
        RegexAst::Char(pred) => {
            let idx = states.len();
            states.push(NfaState::Char { pred: pred.clone(), out: next });
            Ok(idx)
        }
        RegexAst::StartAnchor => {
            let idx = states.len();
            states.push(NfaState::AnchorStart { out: next });
            Ok(idx)
        }
        RegexAst::EndAnchor => {
            let idx = states.len();
            states.push(NfaState::AnchorEnd { out: next });
            Ok(idx)
        }
        RegexAst::WordAnchor { negated } => {
            let idx = states.len();
            states.push(NfaState::AnchorWord { negated: *negated, out: next });
            Ok(idx)
        }
        RegexAst::Seq(items) => {
            let mut cur = next;
            for item in items.iter().rev() {
                cur = compile_ast(item, cur, states, steps)?;
            }
            Ok(cur)
        }
        RegexAst::Alt(branches) => {
            let mut cur = compile_ast(&branches[branches.len() - 1], next, states, steps)?;
            for branch in branches[..branches.len() - 1].iter().rev() {
                let b_start = compile_ast(branch, next, states, steps)?;
                let split = states.len();
                states.push(NfaState::Split { out1: b_start, out2: cur });
                cur = split;
            }
            Ok(cur)
        }
        RegexAst::Repeat { inner, min, max } => {
            if is_empty_ast(inner) {
                return Ok(next);
            }
            let mut cur = next;
            match max {
                None => {
                    let split = states.len();
                    states.push(NfaState::Split { out1: 0, out2: next });
                    let body = compile_ast(inner, split, states, steps)?;
                    states[split] = NfaState::Split { out1: body, out2: next };
                    cur = split;
                }
                Some(m) => {
                    let opt = m.saturating_sub(*min);
                    for _ in 0..opt {
                        let body = compile_ast(inner, cur, states, steps)?;
                        let split = states.len();
                        states.push(NfaState::Split { out1: body, out2: cur });
                        cur = split;
                    }
                }
            }
            for _ in 0..*min {
                cur = compile_ast(inner, cur, states, steps)?;
            }
            Ok(cur)
        }
    }
}

fn compile_regex(pattern: &str) -> Result<CompiledRegex, String> {
    if pattern.is_empty() {
        return Err("empty `regex:` pattern".into());
    }
    let mut parser = RegexParser::new(pattern);
    let ast = parser.parse_alt()?;
    if parser.pos != parser.chars.len() {
        return Err(format!("unexpected `{}` in `regex: {pattern}`", parser.chars[parser.pos]));
    }
    let mut states = vec![NfaState::Match];
    let mut steps = 0usize;
    let start = compile_ast(&ast, 0, &mut states, &mut steps)?;
    Ok(CompiledRegex { states, start })
}

impl CompiledRegex {
    fn add_epsilon(&self, state: usize, prev: Option<char>, curr: Option<char>, after_curr: Option<char>, out: &mut Vec<usize>, seen: &mut [bool]) {
        if seen[state] {
            return;
        }
        seen[state] = true;
        match &self.states[state] {
            NfaState::Split { out1, out2 } => {
                self.add_epsilon(*out1, prev, curr, after_curr, out, seen);
                self.add_epsilon(*out2, prev, curr, after_curr, out, seen);
            }
            NfaState::AnchorStart { out: next } => {
                if prev.is_none() || prev == Some('\n') {
                    self.add_epsilon(*next, prev, curr, after_curr, out, seen);
                }
            }
            NfaState::AnchorEnd { out: next } => {
                if curr.is_none() || curr == Some('\n') || (curr == Some('\r') && after_curr == Some('\n')) {
                    self.add_epsilon(*next, prev, curr, after_curr, out, seen);
                }
            }
            NfaState::AnchorWord { negated, out: next } => {
                let is_word = |c: Option<char>| c.is_some_and(|ch| ch.is_ascii_alphanumeric() || ch == '_');
                let boundary = is_word(prev) != is_word(curr);
                if boundary != *negated {
                    self.add_epsilon(*next, prev, curr, after_curr, out, seen);
                }
            }
            _ => out.push(state),
        }
    }

    fn is_match(&self, text: &str) -> bool {
        let chars: Vec<char> = text.chars().collect();
        let n = self.states.len();
        let mut active = Vec::new();
        let mut next_active = Vec::new();
        let mut seen = vec![false; n];

        for i in 0..=chars.len() {
            let prev = if i == 0 { None } else { Some(chars[i - 1]) };
            let curr = chars.get(i).copied();
            let after_curr = chars.get(i + 1).copied();

            // Unanchored search: allow a new match attempt at every position.
            seen.fill(false);
            for &s in &active {
                self.add_epsilon(s, prev, curr, after_curr, &mut next_active, &mut seen);
            }
            self.add_epsilon(self.start, prev, curr, after_curr, &mut next_active, &mut seen);
            std::mem::swap(&mut active, &mut next_active);
            next_active.clear();

            if active.iter().any(|&s| matches!(self.states[s], NfaState::Match)) {
                return true;
            }
            let Some(ch) = curr else { break };
            for &s in &active {
                if let NfaState::Char { pred, out } = &self.states[s] {
                    if pred.matches(ch) {
                        next_active.push(*out);
                    }
                }
            }
            std::mem::swap(&mut active, &mut next_active);
            next_active.clear();
        }
        false
    }
}

fn has_citation_marker(text: &str) -> bool {
    markers::scan(text).into_iter().any(|(_, _, cites)| cites.iter().any(|c| c.source || c.id.starts_with("c-")))
}

fn has_word_ci(lower_text: &str, needle: &str) -> bool {
    let n = needle.to_ascii_lowercase();
    let mut from = 0;
    while let Some(pos) = lower_text[from..].find(&n) {
        let abs = from + pos;
        let end = abs + n.len();
        let left_ok = abs == 0 || !lower_text[..abs].chars().next_back().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        let right_ok = end == lower_text.len() || !lower_text[end..].chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        if left_ok && right_ok {
            return true;
        }
        from = abs + n.len().max(1);
    }
    false
}

fn escape_regex(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '\\' | '.' | '+' | '*' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '^' | '$') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn has_numeric_label_in_line(line: &str, label: &str) -> bool {
    let clean: String = line.chars().filter(|c| !matches!(c, '*' | '_' | '`')).collect();
    let escaped = escape_regex(label);
    let direct = format!(r"\b{escaped}(?:\s*[:=]\s*|\s+(?:(?:is|was|of|at)\s+)?)[-+]?\d+");
    if compile_regex(&direct).is_ok_and(|re| re.is_match(&clean)) {
        return true;
    }
    let clause = format!(r"\b{escaped}\b[^.;,!?\n]{{0,32}}?(?:[:=|\-]\s*|\s+(?:is|was|of|at)\s+)[-+]?\d+");
    compile_regex(&clause).is_ok_and(|re| re.is_match(&clean))
}

fn has_numeric_label(lower_text: &str, label: &str) -> bool {
    lower_text.lines().any(|line| has_numeric_label_in_line(line, label))
}

fn cell_has_digit(cell: &str) -> bool {
    cell.chars().any(|c| c.is_ascii_digit())
}

fn table_has_numeric_label(tables: &[ParsedTable], label: &str) -> bool {
    for table in tables {
        // Header column match: e.g. `| metric | p95 |` with numeric cell in that column.
        for (col_idx, header) in table.headers.iter().enumerate() {
            let h_lower = header.to_ascii_lowercase();
            if has_word_ci(&h_lower, label)
                && table.rows.iter().any(|(_, cells)| cells.get(col_idx).is_some_and(|c| cell_has_digit(c)))
            {
                return true;
            }
        }
        // Row label match: e.g. `| p95 | 40ms |`.
        for (_, cells) in &table.rows {
            for (i, cell) in cells.iter().enumerate() {
                let c_clean: String = cell.to_ascii_lowercase().chars().filter(|c| !matches!(c, '*' | '_' | '`')).collect();
                if has_word_ci(&c_clean, label) && cells[i + 1..].iter().any(|c| cell_has_digit(c)) {
                    return true;
                }
            }
        }
    }
    false
}

fn table_has_numeric_delta(tables: &[ParsedTable]) -> bool {
    for table in tables {
        // Columnar Before/After table: e.g. `| Metric | Before | After |`.
        let before_col = table.headers.iter().position(|h| has_word_ci(&h.to_ascii_lowercase(), "before"));
        let after_col = table.headers.iter().position(|h| has_word_ci(&h.to_ascii_lowercase(), "after"));
        if let (Some(bc), Some(ac)) = (before_col, after_col) {
            if table.rows.iter().any(|(_, cells)| {
                cells.get(bc).is_some_and(|c| cell_has_digit(c))
                    && cells.get(ac).is_some_and(|c| cell_has_digit(c))
            }) {
                return true;
            }
        }
        // Row-wise Before/After table: e.g. `| Before | 40ms |` and `| After | 18ms |`.
        let mut has_before = false;
        let mut has_after = false;
        for (_, cells) in &table.rows {
            for (i, cell) in cells.iter().enumerate() {
                let c_clean: String = cell.to_ascii_lowercase().chars().filter(|c| !matches!(c, '*' | '_' | '`')).collect();
                let other_has_digit = cells.iter().enumerate().any(|(j, c)| j != i && cell_has_digit(c));
                if other_has_digit {
                    if has_word_ci(&c_clean, "before") {
                        has_before = true;
                    }
                    if has_word_ci(&c_clean, "after") {
                        has_after = true;
                    }
                }
            }
        }
        if has_before && has_after {
            return true;
        }
    }
    false
}

fn has_numeric_count(lower_text: &str) -> bool {
    let re_patterns = [
        r"\bn\s*[:=]\s*\d+",
        r"\bcount\s*[:=]\s*\d+",
        r"\bsample(?:\s+size)?\s*[:=]\s*\d+",
        r"\b\d[\d,]*\s+(?:samples?|runs?|trials?|requests?|items?|rows?|observations?|measurements?|cases?)\b",
    ];
    re_patterns.iter().any(|p| compile_regex(p).is_ok_and(|re| re.is_match(lower_text)))
}

fn has_numeric_delta(lower_text: &str, tables: &[ParsedTable]) -> bool {
    let re_patterns = [
        r"\d+(?:\.\d+)?\s*(?:ms|s|us|ns|%|px|kb|mb|gb|x)?\s*(?:->|→)\s*\d+",
        r"\bfrom\s+\d+(?:\.\d+)?\s+\S*\s*to\s+\d+",
        r"\bbefore\s*[:=]?\s*[-+]?\d+(?:\.\d+)?.{0,40}\bafter\s*[:=]?\s*[-+]?\d+",
        r"(?:\+|-)\d+(?:\.\d+)?%",
        r"\bdelta\s*[:=]\s*[-+]?\d+",
        r"[δΔ]\s*[:=]?\s*[-+]?\d+",
    ];
    re_patterns.iter().any(|p| compile_regex(p).is_ok_and(|re| re.is_match(lower_text))) || table_has_numeric_delta(tables)
}

fn has_numeric_spread_or_percentile(lower_text: &str, tables: &[ParsedTable]) -> bool {
    ["p50", "p75", "p90", "p95", "p99", "p99.9", "median", "iqr", "stddev", "std dev", "variance", "min", "max"]
        .iter()
        .any(|tok| has_numeric_label(lower_text, tok) || table_has_numeric_label(tables, tok))
}

fn strip_list_prefix(s: &str) -> Option<&str> {
    if let Some(rest) = s.strip_prefix("- ").or_else(|| s.strip_prefix("* ")).or_else(|| s.strip_prefix("+ ")) {
        return Some(rest);
    }
    let bytes = s.as_bytes();
    let mut k = 0;
    while k < bytes.len() && bytes[k].is_ascii_digit() {
        k += 1;
    }
    if k > 0 && k + 1 < bytes.len() && matches!(bytes[k], b'.' | b')') && bytes[k + 1] == b' ' {
        return Some(&s[k + 2..]);
    }
    None
}

fn strip_prose_prefix(line: &str) -> (&str, bool) {
    let mut s = line.trim_start();
    while let Some(after) = s.strip_prefix('>') {
        s = after.trim_start();
    }
    if let Some(rest) = strip_list_prefix(s) {
        (rest.trim_start(), true)
    } else {
        (s, false)
    }
}

fn check_infobox_rows(demand: &Demand, lines: &[&str], in_code: impl Fn(usize) -> bool, min: usize, max: usize) -> DraftResult {
    let tables = parse_tables(lines, in_code);
    let Some(table) = tables.first() else {
        return DraftResult {
            skill: demand.skill.clone(),
            line: 1,
            level: Level::Failed,
            kind: "infobox-rows",
            message: format!("missing infobox table (expected {min}..{max} data rows)"),
        };
    };
    let count = table.rows.len();
    if count >= min && count <= max {
        DraftResult {
            skill: demand.skill.clone(),
            line: table.header_line,
            level: Level::Checked,
            kind: "infobox-rows",
            message: format!("infobox table has {count} data rows (expected {min}..{max})"),
        }
    } else {
        DraftResult {
            skill: demand.skill.clone(),
            line: table.header_line,
            level: Level::Failed,
            kind: "infobox-rows",
            message: format!("infobox table has {count} data rows (expected {min}..{max})"),
        }
    }
}

/// Count sentences ending with `.`, `!`, or `?` followed by whitespace or end-of-line (so `3.14` / `v1.2` stay one sentence).
fn count_sentences_in_line(line: &str) -> usize {
    let chars: Vec<char> = line.trim().chars().collect();
    if chars.is_empty() || chars[0] == '#' {
        return 0;
    }
    let mut count = 0usize;
    let mut has_alnum = false;
    for i in 0..chars.len() {
        let c = chars[i];
        if c.is_alphanumeric() {
            has_alnum = true;
        }
        if matches!(c, '.' | '!' | '?') {
            let at_end = i + 1 == chars.len();
            let before_space = chars.get(i + 1).is_some_and(|n| n.is_whitespace());
            if has_alnum && (at_end || before_space) {
                count += 1;
                has_alnum = false;
            }
        }
    }
    if has_alnum {
        count += 1;
    }
    count
}

fn count_unit(text: &str, unit: Unit) -> (usize, usize) {
    let lines: Vec<&str> = text.lines().collect();
    match unit {
        Unit::Lines => (lines.len(), lines.len().max(1)),
        Unit::Bullets => {
            let mut count = 0usize;
            let mut last_line = 1usize;
            for (i, l) in lines.iter().enumerate() {
                if is_bullet(l) {
                    count += 1;
                    last_line = i + 1;
                }
            }
            (count, last_line)
        }
        Unit::Sentences => {
            let mut count = 0usize;
            let mut last_line = 1usize;
            for (i, l) in lines.iter().enumerate() {
                let n = count_sentences_in_line(l);
                if n > 0 {
                    count += n;
                    last_line = i + 1;
                }
            }
            (count, last_line)
        }
        Unit::Chars => (text.chars().count(), lines.len().max(1)),
    }
}

/// Evaluate one demand against the draft text.
pub fn evaluate_demand(demand: &Demand, draft_text: &str) -> Vec<DraftResult> {
    let lines: Vec<&str> = draft_text.lines().collect();
    let code_blocks = markers::code_blocks(draft_text);
    let in_code = |idx: usize| code_blocks.iter().any(|b| (b.first..=b.last).contains(&idx));
    let lower_draft = draft_text.to_lowercase();
    match &demand.kind {
        DemandKind::Has(spec) => {
            let alts: Vec<&str> = spec.split('|').map(str::trim).filter(|s| !s.is_empty()).collect();
            let found = alts.iter().any(|alt| {
                if alt.starts_with('#') {
                    let want = alt.to_lowercase();
                    lines.iter().enumerate().any(|(i, l)| !in_code(i) && l.trim().to_lowercase().starts_with(&want))
                } else {
                    lower_draft.contains(&alt.to_lowercase())
                }
            });
            if found {
                vec![DraftResult { skill: demand.skill.clone(), line: 1, level: Level::Checked, kind: "has", message: demand.say.clone() }]
            } else {
                vec![DraftResult { skill: demand.skill.clone(), line: 1, level: Level::Failed, kind: "has", message: format!("missing: {} (expected `{}`)", demand.say, spec) }]
            }
        }
        DemandKind::AtMost { limit, unit } => {
            let (count, line) = count_unit(draft_text, *unit);
            if count <= *limit {
                vec![DraftResult { skill: demand.skill.clone(), line, level: Level::Checked, kind: "at-most", message: format!("{} ({} of {} {})", demand.say, count, limit, unit.as_str()) }]
            } else {
                vec![DraftResult { skill: demand.skill.clone(), line, level: Level::Failed, kind: "at-most", message: format!("{} ({} {}, limit {})", demand.say, count, unit.as_str(), limit) }]
            }
        }
        DemandKind::Each(spec) => {
            let (scope, needle) = if let Some(rest) = spec.strip_prefix("row:") {
                ("row", rest.trim())
            } else if let Some(rest) = spec.strip_prefix("bullet:") {
                ("bullet", rest.trim())
            } else if let Some(rest) = spec.strip_prefix("line:") {
                ("line", rest.trim())
            } else {
                ("prompt", spec.trim())
            };
            if scope == "prompt" || needle.is_empty() {
                return vec![DraftResult { skill: demand.skill.clone(), line: 1, level: Level::Noted, kind: "each", message: format!("check each item: {}", demand.say) }];
            }
            let needle_lower = needle.to_lowercase();
            let mut fails = Vec::new();
            let mut checked = 0usize;
            for (i, line) in lines.iter().enumerate() {
                if in_code(i) {
                    continue;
                }
                let t = line.trim();
                let in_scope = match scope {
                    "row" => {
                        t.starts_with('|')
                            && t.ends_with('|')
                            && !is_table_sep(t)
                            && !lines.get(i + 1).is_some_and(|next| is_table_sep(next))
                    }
                    "bullet" => is_bullet(line),
                    _ => !t.is_empty(),
                };
                if !in_scope {
                    continue;
                }
                checked += 1;
                if !t.to_lowercase().contains(&needle_lower) {
                    fails.push(DraftResult {
                        skill: demand.skill.clone(),
                        line: i + 1,
                        level: Level::Failed,
                        kind: "each",
                        message: format!("{} (missing `{needle}` in {scope})", demand.say),
                    });
                }
            }
            if !fails.is_empty() {
                fails
            } else if checked == 0 {
                vec![DraftResult { skill: demand.skill.clone(), line: 1, level: Level::Noted, kind: "each", message: format!("no {scope} items found to check: {}", demand.say) }]
            } else {
                vec![DraftResult { skill: demand.skill.clone(), line: 1, level: Level::Checked, kind: "each", message: format!("{} ({checked} {scope} items ok)", demand.say) }]
            }
        }
        DemandKind::Judge(prompt) => vec![DraftResult {
            skill: demand.skill.clone(),
            line: 1,
            level: Level::Noted,
            kind: "judge",
            message: format!("needs explicit line pointer or \"not met\": {prompt}"),
        }],
        DemandKind::Table(spec) => {
            let tables = parse_tables(&lines, in_code);
            let want_lower: Vec<String> = spec.headers.iter().map(|h| h.to_ascii_lowercase()).collect();
            let matched_tables: Vec<&ParsedTable> = tables
                .iter()
                .filter(|t| {
                    t.headers.len() == want_lower.len()
                        && t.headers.iter().zip(&want_lower).all(|(got, want)| got.to_ascii_lowercase() == *want)
                })
                .collect();
            if matched_tables.is_empty() {
                return vec![DraftResult {
                    skill: demand.skill.clone(),
                    line: 1,
                    level: Level::Failed,
                    kind: "table",
                    message: format!("missing table with header `{}`", spec.headers.join("|")),
                }];
            }
            let mut fails = Vec::new();
            let mut row_count = 0usize;
            for table in &matched_tables {
                for (line_no, cells) in &table.rows {
                    row_count += 1;
                    if cells.len() != spec.headers.len() {
                        fails.push(DraftResult {
                            skill: demand.skill.clone(),
                            line: *line_no,
                            level: Level::Failed,
                            kind: "table",
                            message: format!("row has {} column(s), expected {}", cells.len(), spec.headers.len()),
                        });
                        continue;
                    }
                    for (col_idx, col_name) in spec.headers.iter().enumerate() {
                        if let Some(allowed) = spec.enums.get(&col_name.to_ascii_lowercase()) {
                            let val = cells[col_idx].trim();
                            let ok = allowed.iter().any(|a| a.eq_ignore_ascii_case(val));
                            if !ok {
                                fails.push(DraftResult {
                                    skill: demand.skill.clone(),
                                    line: *line_no,
                                    level: Level::Failed,
                                    kind: "table",
                                    message: format!(
                                        "invalid value `{val}` for column `{col_name}`; expected one of: {}",
                                        allowed.join(" | ")
                                    ),
                                });
                            }
                        }
                    }
                }
            }
            if !fails.is_empty() {
                fails
            } else if row_count == 0 {
                vec![DraftResult {
                    skill: demand.skill.clone(),
                    line: matched_tables[0].header_line,
                    level: Level::Failed,
                    kind: "table",
                    message: format!("table with header `{}` has no data rows", spec.headers.join("|")),
                }]
            } else {
                vec![DraftResult {
                    skill: demand.skill.clone(),
                    line: 1,
                    level: Level::Checked,
                    kind: "table",
                    message: format!("{} ({row_count} row(s) valid)", demand.say),
                }]
            }
        }
        DemandKind::SectionOrder(expected) => {
            let headings: Vec<(usize, String)> = lines
                .iter()
                .enumerate()
                .filter(|(i, _)| !in_code(*i))
                .filter_map(|(i, l)| heading_text(l).map(|h| (i + 1, h.to_ascii_lowercase())))
                .collect();
            let mut fails = Vec::new();
            let mut prev_line = 0usize;
            let mut prev_name = String::new();
            for raw_want in expected {
                let want = heading_text(raw_want).unwrap_or(raw_want.trim()).to_ascii_lowercase();
                if let Some((line_no, _)) = headings.iter().find(|(ln, h)| *ln > prev_line && *h == want) {
                    prev_line = *line_no;
                    prev_name = raw_want.clone();
                } else if let Some((early_line, _)) = headings.iter().find(|(_, h)| *h == want) {
                    fails.push(DraftResult {
                        skill: demand.skill.clone(),
                        line: *early_line,
                        level: Level::Failed,
                        kind: "section-order",
                        message: format!("heading `{raw_want}` appears out of order (expected after `{prev_name}` on line {prev_line})"),
                    });
                } else {
                    fails.push(DraftResult {
                        skill: demand.skill.clone(),
                        line: 1,
                        level: Level::Failed,
                        kind: "section-order",
                        message: format!("missing heading `{raw_want}`"),
                    });
                }
            }
            if fails.is_empty() {
                vec![DraftResult {
                    skill: demand.skill.clone(),
                    line: 1,
                    level: Level::Checked,
                    kind: "section-order",
                    message: demand.say.clone(),
                }]
            } else {
                fails
            }
        }
        DemandKind::Regex(pattern) => match compile_regex(pattern) {
            Ok(re) if re.is_match(draft_text) => vec![DraftResult {
                skill: demand.skill.clone(),
                line: 1,
                level: Level::Checked,
                kind: "regex",
                message: demand.say.clone(),
            }],
            Ok(_) => vec![DraftResult {
                skill: demand.skill.clone(),
                line: 1,
                level: Level::Failed,
                kind: "regex",
                message: format!("pattern not matched: `{pattern}` ({})", demand.say),
            }],
            Err(err) => vec![DraftResult {
                skill: demand.skill.clone(),
                line: 1,
                level: Level::Noted,
                kind: "regex",
                message: err,
            }],
        },
        DemandKind::AllOf(items) => {
            let mut fails = Vec::new();
            for item in items {
                let found = if item.starts_with('#') {
                    let want = item.to_lowercase();
                    lines.iter().enumerate().any(|(i, l)| !in_code(i) && l.trim().to_lowercase().starts_with(&want))
                } else {
                    lower_draft.contains(&item.to_lowercase())
                };
                if !found {
                    fails.push(DraftResult {
                        skill: demand.skill.clone(),
                        line: 1,
                        level: Level::Failed,
                        kind: "all-of",
                        message: format!("missing required item `{item}` ({})", demand.say),
                    });
                }
            }
            if fails.is_empty() {
                vec![DraftResult {
                    skill: demand.skill.clone(),
                    line: 1,
                    level: Level::Checked,
                    kind: "all-of",
                    message: format!("{} ({} of {} present)", demand.say, items.len(), items.len()),
                }]
            } else {
                fails
            }
        }
        DemandKind::NumericCheck(spec) => {
            let prose: String = lines
                .iter()
                .enumerate()
                .filter(|(i, _)| !in_code(*i))
                .map(|(_, l)| *l)
                .collect::<Vec<_>>()
                .join("\n")
                .to_ascii_lowercase();
            let tables = parse_tables(&lines, in_code);
            let mut fails = Vec::new();
            for tok in &spec.tokens {
                let lower_tok = tok.to_ascii_lowercase();
                let ok = match lower_tok.as_str() {
                    "count" | "n" | "sample" | "samples" => has_numeric_count(&prose),
                    "delta" | "before-after" => has_numeric_delta(&prose, &tables),
                    _ => has_numeric_label(&prose, &lower_tok) || table_has_numeric_label(&tables, &lower_tok),
                };
                if !ok {
                    fails.push(DraftResult {
                        skill: demand.skill.clone(),
                        line: 1,
                        level: Level::Failed,
                        kind: "numeric-check",
                        message: format!("missing numeric evidence `{tok}` ({})", demand.say),
                    });
                }
            }
            let mentions_mean = has_word_ci(&prose, "mean") || has_word_ci(&prose, "average");
            if mentions_mean && !has_numeric_spread_or_percentile(&prose, &tables) && !has_numeric_count(&prose) && !has_numeric_delta(&prose, &tables) {
                fails.push(DraftResult {
                    skill: demand.skill.clone(),
                    line: 1,
                    level: Level::Failed,
                    kind: "numeric-check",
                    message: "bare mean/average reported without percentiles, spread, delta, or sample count".into(),
                });
            }
            if fails.is_empty() {
                vec![DraftResult {
                    skill: demand.skill.clone(),
                    line: 1,
                    level: Level::Checked,
                    kind: "numeric-check",
                    message: demand.say.clone(),
                }]
            } else {
                fails
            }
        }
        DemandKind::CitationDensity(spec) => {
            let mut out = Vec::new();
            let mut checked = 0usize;
            if spec.check_sentences {
                let mut para_lines: Vec<&str> = Vec::new();
                let mut para_start = 1usize;
                let flush_para = |para_lines: &mut Vec<&str>, para_start: usize, checked: &mut usize, out: &mut Vec<DraftResult>| {
                    if para_lines.is_empty() {
                        return;
                    }
                    let joined = para_lines.join(" ");
                    para_lines.clear();
                    for sent in crate::units::sentences(&joined) {
                        *checked += 1;
                        if !has_citation_marker(&sent) {
                            out.push(DraftResult {
                                skill: demand.skill.clone(),
                                line: para_start,
                                level: Level::Failed,
                                kind: "citation-density",
                                message: format!("uncited sentence: {}", markers::short(&sent)),
                            });
                        }
                    }
                };
                let mut in_table = false;
                for (i, line) in lines.iter().enumerate() {
                    if in_code(i) {
                        flush_para(&mut para_lines, para_start, &mut checked, &mut out);
                        in_table = false;
                        continue;
                    }
                    let raw_t = line.trim();
                    let (t, is_item) = strip_prose_prefix(raw_t);
                    if t.is_empty()
                        || t.starts_with('#')
                        || t.chars().all(|c| matches!(c, '-' | '*' | '_' | ' '))
                    {
                        flush_para(&mut para_lines, para_start, &mut checked, &mut out);
                        in_table = false;
                        continue;
                    }
                    if is_table_sep(t) || (in_table && t.contains('|')) || lines.get(i + 1).is_some_and(|next| is_table_sep(next)) && t.contains('|') {
                        flush_para(&mut para_lines, para_start, &mut checked, &mut out);
                        in_table = true;
                        continue;
                    }
                    in_table = false;
                    if is_item {
                        flush_para(&mut para_lines, para_start, &mut checked, &mut out);
                        para_start = i + 1;
                        para_lines.push(t);
                    } else {
                        if para_lines.is_empty() {
                            para_start = i + 1;
                        }
                        para_lines.push(t);
                    }
                }
                flush_para(&mut para_lines, para_start, &mut checked, &mut out);
            }
            if spec.check_rows {
                for table in parse_tables(&lines, in_code) {
                    for (line_no, cells) in table.rows {
                        checked += 1;
                        let row_text = cells.join(" | ");
                        if !has_citation_marker(&row_text) {
                            out.push(DraftResult {
                                skill: demand.skill.clone(),
                                line: line_no,
                                level: Level::Failed,
                                kind: "citation-density",
                                message: format!("uncited table row: {}", markers::short(&row_text)),
                            });
                        }
                    }
                }
            }
            if let Some((min, max)) = spec.infobox_rows {
                let res = check_infobox_rows(demand, &lines, in_code, min, max);
                if res.level == Level::Failed {
                    out.push(res);
                }
            }
            if out.is_empty() {
                if checked == 0 && spec.infobox_rows.is_none() {
                    vec![DraftResult {
                        skill: demand.skill.clone(),
                        line: 1,
                        level: Level::Noted,
                        kind: "citation-density",
                        message: format!("no prose sentences or table rows found to check: {}", demand.say),
                    }]
                } else {
                    vec![DraftResult {
                        skill: demand.skill.clone(),
                        line: 1,
                        level: Level::Checked,
                        kind: "citation-density",
                        message: format!("{} ({checked} item(s) cited)", demand.say),
                    }]
                }
            } else {
                out
            }
        }
        DemandKind::InfoboxRows { min, max } => vec![check_infobox_rows(demand, &lines, in_code, *min, *max)],
    }
}

/// Run `delphi check --draft <file> [--request <file>]`.
pub fn run(ctx: &Ctx) -> Outcome {
    let Some(draft_path) = ctx.draft.as_ref() else {
        return fail(2, "no draft file given", "run `delphi check --draft <file>`");
    };
    let draft_text = match std::fs::read_to_string(draft_path) {
        Ok(t) => t.trim_start_matches('\u{feff}').to_string(),
        Err(e) => return fail(2, format!("cannot read draft {}: {}", draft_path.display(), e), "give a readable draft file"),
    };
    let request_text = match ctx.request.as_ref() {
        Some(req_path) => match std::fs::read_to_string(req_path) {
            Ok(t) => Some(t.trim_start_matches('\u{feff}').to_string()),
            Err(e) => return fail(2, format!("cannot read request {}: {}", req_path.display(), e), "give a readable request file"),
        },
        None => None,
    };
    let rel = match release(ctx) {
        Ok(r) => r,
        Err(e) => return fail(2, e, "pass --release-dir <dir>"),
    };
    let (skills, load_warnings) = match load_skills(&rel.dir) {
        Ok(pair) => pair,
        Err(e) => return fail(2, e, "fix the release directory's skills/ folder"),
    };
    let lib_root = crate::cli::library(ctx).ok().map(|l| l.root);
    let (opened, has_opened_record) = opened_skills(lib_root.as_deref(), &skills);
    let matched = match_skills(&skills, draft_path, &draft_text, request_text.as_deref(), &opened);

    let mut results = Vec::new();
    for w in &load_warnings {
        results.push(DraftResult { skill: "skills".into(), line: 1, level: Level::Noted, kind: "demands", message: w.clone() });
    }
    for s in &matched {
        for d in &s.demands {
            results.extend(evaluate_demand(d, &draft_text));
        }
    }
    for (line, badge) in crate::names::invalid_badges(&draft_text) {
        results.push(DraftResult {
            skill: "roles".into(),
            line,
            level: Level::Failed,
            kind: "badge",
            message: crate::names::invalid_badge_message(&badge),
        });
    }

    let path_str = draft_path.display().to_string();
    let failed = results.iter().filter(|r| r.level == Level::Failed).count();
    let noted = results.iter().filter(|r| r.level == Level::Noted).count();
    let checked = results.iter().filter(|r| r.level == Level::Checked).count();

    let mut text = String::new();
    if !has_opened_record {
        text.push_str("note: no opened-texts record (.local/opened.txt) found; matched by cue only\n");
    }
    for r in &results {
        if r.level != Level::Checked {
            text.push_str(&r.line_text(&path_str));
            text.push('\n');
        }
    }

    let (word, code, verdict, next) = if failed > 0 {
        (
            "failed",
            1,
            format!("{failed} draft demand(s) failed, {noted} noted, {checked} ok"),
            format!("fix each failed demand, then run `delphi check --draft {path_str}`"),
        )
    } else if noted > 0 {
        (
            "noted",
            0,
            format!("{noted} draft demand(s) noted (0 failed, {checked} ok)"),
            format!("answer each judge/prompt item with a line pointer or \"not met\", then run `delphi check --draft {path_str}`"),
        )
    } else if checked == 0 {
        (
            "noted",
            0,
            if skills.is_empty() {
                "no draft demands found (0 skills carry demands:)".to_string()
            } else {
                format!("no draft demands matched (0 of {} skills with demands matched)", skills.len())
            },
            "add `demands:` to matching skills or pass --request <file>".to_string(),
        )
    } else {
        (
            "ok",
            0,
            "no draft demands failed".to_string(),
            "draft demands checked; run `delphi check` for citations, quotes and numbers".to_string(),
        )
    };

    let data = json!({
        "draft": path_str,
        "skills": matched.iter().map(|s| &s.name).collect::<Vec<_>>(),
        "opened_record": has_opened_record,
        "failed": failed,
        "noted": noted,
        "ok": checked,
        "results": results.iter().map(|r| r.to_json(&path_str)).collect::<Vec<_>>(),
    });
    Outcome { code, text, verdict, next, data, word: Some(word), exact: false }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::run as cli_run;
    use tempfile::tempdir;

    fn write_skill(dir: &Path, name: &str, description: &str, demands_yaml: &str) {
        let skill_dir = dir.join("skills").join(name);
        std::fs::create_dir_all(&skill_dir).unwrap();
        let body = format!(
            "---\nname: {name}\ndescription: {description}\ndemands:\n{demands_yaml}---\n\n# {name}\n\n## When to use\n\nUse for {description}.\n"
        );
        std::fs::write(skill_dir.join("SKILL.md"), body).unwrap();
    }

    #[test]
    fn clean_draft_exits_zero_with_ok_verdict() {
        let tmp = tempdir().unwrap();
        write_skill(
            tmp.path(),
            "brief-writer",
            "executive briefing summary",
            "  - say: Include a Summary heading\n    has: \"## Summary\"\n  - say: Keep draft short\n    at-most: 10 lines\n",
        );
        let draft = tmp.path().join("brief.md");
        std::fs::write(&draft, "## Summary\n\nConcise executive briefing.\n").unwrap();

        let args = vec!["check".into(), "--draft".into(), draft.display().to_string(), "--release-dir".into(), tmp.path().display().to_string()];
        let (stdout, _stderr, code) = cli_run(&args);
        assert_eq!(code, 0, "stdout: {stdout}");
        assert!(stdout.contains("verdict: ok: no draft demands failed"), "stdout: {stdout}");
        assert!(stdout.contains("no opened-texts record"), "stdout: {stdout}");
    }

    #[test]
    fn has_demand_failure_exits_one() {
        let tmp = tempdir().unwrap();
        write_skill(
            tmp.path(),
            "risk-review",
            "migration risk memo",
            "  - say: Include a Risks heading\n    has: \"## Risks\"\n",
        );
        let draft = tmp.path().join("memo.md");
        std::fs::write(&draft, "# Migration Memo\n\nAll good.\n").unwrap();

        let args = vec!["check".into(), "--draft".into(), draft.display().to_string(), "--release-dir".into(), tmp.path().display().to_string()];
        let (stdout, _stderr, code) = cli_run(&args);
        assert_eq!(code, 1, "stdout: {stdout}");
        assert!(stdout.contains("verdict: failed:"), "stdout: {stdout}");
        assert!(stdout.contains("missing: Include a Risks heading"), "stdout: {stdout}");
    }

    #[test]
    fn has_heading_ignores_fenced_code_blocks() {
        let tmp = tempdir().unwrap();
        write_skill(
            tmp.path(),
            "risk-review",
            "migration risk memo",
            "  - say: Include a Risks heading\n    has: \"## Risks\"\n",
        );
        let draft = tmp.path().join("memo.md");
        std::fs::write(&draft, "# Migration Memo\n\n```md\n## Risks\n```\n").unwrap();

        let args = vec!["check".into(), "--draft".into(), draft.display().to_string(), "--release-dir".into(), tmp.path().display().to_string()];
        let (stdout, _stderr, code) = cli_run(&args);
        assert_eq!(code, 1, "stdout: {stdout}");
        assert!(stdout.contains("missing: Include a Risks heading"), "stdout: {stdout}");
    }

    #[test]
    fn at_most_ceiling_failure_reports_exact_count_and_limit() {
        let tmp = tempdir().unwrap();
        write_skill(
            tmp.path(),
            "short-note",
            "concise status note",
            "  - say: Stay within 3 lines\n    at-most: 3 lines\n",
        );
        let draft = tmp.path().join("status.md");
        std::fs::write(&draft, "line 1 concise\nline 2 status\nline 3\nline 4\nline 5\n").unwrap();

        let args = vec!["check".into(), "--draft".into(), draft.display().to_string(), "--release-dir".into(), tmp.path().display().to_string()];
        let (stdout, _stderr, code) = cli_run(&args);
        assert_eq!(code, 1, "stdout: {stdout}");
        assert!(stdout.contains("5 lines, limit 3"), "stdout: {stdout}");
        assert!(stdout.contains(":5: ARCH-5 failed"), "stdout: {stdout}");
    }

    #[test]
    fn sentence_count_does_not_split_decimal_numbers() {
        assert_eq!(count_sentences_in_line("Version 3.14 works well. Next sentence."), 2);
        assert_eq!(count_sentences_in_line("Only v1.2 is used here"), 1);
    }

    #[test]
    fn judge_demand_prompts_for_pointer_or_not_met() {
        let tmp = tempdir().unwrap();
        write_skill(
            tmp.path(),
            "claim-tone",
            "policy briefing tone",
            "  - say: Proportionate claims\n    judge: \"Do claims match the strength of their source?\"\n",
        );
        let draft = tmp.path().join("policy.md");
        std::fs::write(&draft, "# Policy Briefing\n\nSome text.\n").unwrap();

        let args = vec!["check".into(), "--draft".into(), draft.display().to_string(), "--release-dir".into(), tmp.path().display().to_string()];
        let (stdout, _stderr, code) = cli_run(&args);
        assert_eq!(code, 0, "stdout: {stdout}");
        assert!(stdout.contains("verdict: noted:"), "stdout: {stdout}");
        assert!(stdout.contains("needs explicit line pointer or \"not met\""), "stdout: {stdout}");
    }

    #[test]
    fn each_row_skips_markdown_table_header_and_separator() {
        let demand = Demand {
            skill: "cite-table".into(),
            say: "Each row cites a source".into(),
            kind: DemandKind::Each("row: [source:".into()),
        };
        let draft = "| Claim | Source |\n| --- | --- |\n| Fast | [source: bench.md#L1] |\n| Slow | missing |\n";
        let results = evaluate_demand(&demand, draft);
        assert_eq!(results.len(), 1, "results: {results:?}");
        assert_eq!(results[0].line, 4);
        assert_eq!(results[0].level, Level::Failed);
    }

    #[test]
    fn malformed_demands_are_noted_never_dropped() {
        let tmp = tempdir().unwrap();
        write_skill(
            tmp.path(),
            "bad-skill",
            "broken demand sample",
            "  - hass: \"## Oops\"\n  - at-most: ten lines\n  - at-most: 5 bullets per section\n  -\n",
        );
        let draft = tmp.path().join("sample.md");
        std::fs::write(&draft, "broken demand sample\n").unwrap();

        let args = vec!["check".into(), "--draft".into(), draft.display().to_string(), "--release-dir".into(), tmp.path().display().to_string()];
        let (stdout, _stderr, code) = cli_run(&args);
        assert_eq!(code, 0, "stdout: {stdout}");
        assert!(stdout.contains("verdict: noted:"), "stdout: {stdout}");
        assert!(stdout.contains("unknown demand key(s): hass"), "stdout: {stdout}");
        assert!(stdout.contains("invalid count `ten`"), "stdout: {stdout}");
        assert!(stdout.contains("unexpected trailing token `per`"), "stdout: {stdout}");
        assert!(stdout.contains("empty demand entry (bare `-`)"), "stdout: {stdout}");
    }

    #[test]
    fn missing_skills_dir_exits_two() {
        let tmp = tempdir().unwrap();
        let draft = tmp.path().join("draft.md");
        std::fs::write(&draft, "hello\n").unwrap();

        let args = vec!["check".into(), "--draft".into(), draft.display().to_string(), "--release-dir".into(), tmp.path().display().to_string()];
        let (stdout, _stderr, code) = cli_run(&args);
        assert_eq!(code, 2, "stdout: {stdout}");
        assert!(stdout.contains("cannot read skills folder"), "stdout: {stdout}");
    }

    #[test]
    fn non_utf8_skill_file_exits_two() {
        let tmp = tempdir().unwrap();
        let skill_dir = tmp.path().join("skills").join("corrupt");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::fs::write(skill_dir.join("SKILL.md"), [0xff, 0xfe, 0xfd]).unwrap();
        let draft = tmp.path().join("draft.md");
        std::fs::write(&draft, "hello\n").unwrap();

        let args = vec!["check".into(), "--draft".into(), draft.display().to_string(), "--release-dir".into(), tmp.path().display().to_string()];
        let (stdout, _stderr, code) = cli_run(&args);
        assert_eq!(code, 2, "stdout: {stdout}");
        assert!(stdout.contains("verdict: error:"), "stdout: {stdout}");
    }

    #[test]
    fn triggers_toml_file_in_skills_dir_is_skipped() {
        let tmp = tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("skills")).unwrap();
        std::fs::write(tmp.path().join("skills").join("TRIGGERS.toml"), "# triggers\n").unwrap();
        write_skill(
            tmp.path(),
            "brief-writer",
            "executive briefing summary",
            "  - say: Include Summary\n    has: \"## Summary\"\n",
        );
        let draft = tmp.path().join("brief.md");
        std::fs::write(&draft, "## Summary\n\nExecutive briefing.\n").unwrap();

        let args = vec!["check".into(), "--draft".into(), draft.display().to_string(), "--release-dir".into(), tmp.path().display().to_string()];
        let (stdout, _stderr, code) = cli_run(&args);
        assert_eq!(code, 0, "stdout: {stdout}");
        assert!(stdout.contains("verdict: ok: no draft demands failed"), "stdout: {stdout}");
    }

    #[test]
    fn zero_skills_with_demands_reports_noted_honestly() {
        let tmp = tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("skills")).unwrap();
        let draft = tmp.path().join("draft.md");
        std::fs::write(&draft, "hello\n").unwrap();

        let args = vec!["check".into(), "--draft".into(), draft.display().to_string(), "--release-dir".into(), tmp.path().display().to_string()];
        let (stdout, _stderr, code) = cli_run(&args);
        assert_eq!(code, 0, "stdout: {stdout}");
        assert!(stdout.contains("verdict: noted: no draft demands found (0 skills carry demands:)"), "stdout: {stdout}");
    }

    #[test]
    fn cue_matching_requires_two_words_or_exact_name_and_caps_at_three() {
        let tmp = tempdir().unwrap();
        for (name, desc) in [
            ("alpha-skill", "harbour tide anchor memo"),
            ("beta-skill", "harbour tide beacon"),
            ("gamma-skill", "harbour tide buoy"),
            ("delta-skill", "harbour tide chart"),
            ("unrelated-skill", "memo quarterly finance"),
        ] {
            write_skill(tmp.path(), name, desc, "  - say: Has title\n    has: \"# \"\n");
        }
        let (skills, _) = load_skills(tmp.path()).unwrap();
        let matched = match_skills(&skills, Path::new("/tmp/harbour/memo.md"), "harbour tide", None, &[]);
        // Parent dir `harbour` is ignored, single word `memo` is below threshold -> unrelated-skill excluded.
        assert_eq!(matched.len(), 3);
        assert!(!matched.iter().any(|s| s.name == "unrelated-skill"));

        let exact = match_skills(&skills, Path::new("notes.md"), "unrelated-skill", None, &[]);
        assert_eq!(exact.len(), 1);
        assert_eq!(exact[0].name, "unrelated-skill");
    }

    #[test]
    fn request_file_cue_matching_pulls_in_skill_demands() {
        let tmp = tempdir().unwrap();
        write_skill(
            tmp.path(),
            "harbour-audit",
            "lighthouse tide inspection",
            "  - say: Include tide table\n    has: \"## Tide\"\n",
        );
        let draft = tmp.path().join("draft.md");
        std::fs::write(&draft, "# Notes\n\nPlain text.\n").unwrap();
        let req = tmp.path().join("request.md");
        std::fs::write(&req, "Please prepare a lighthouse tide inspection.\n").unwrap();

        let args = vec![
            "check".into(),
            "--draft".into(),
            draft.display().to_string(),
            "--request".into(),
            req.display().to_string(),
            "--release-dir".into(),
            tmp.path().display().to_string(),
        ];
        let (stdout, _stderr, code) = cli_run(&args);
        assert_eq!(code, 1, "stdout: {stdout}");
        assert!(stdout.contains("harbour-audit"), "stdout: {stdout}");
        assert!(stdout.contains("missing: Include tide table"), "stdout: {stdout}");
    }

    #[test]
    fn json_output_includes_expected_fields() {
        let tmp = tempdir().unwrap();
        write_skill(
            tmp.path(),
            "brief-writer",
            "executive briefing summary",
            "  - say: Include Summary\n    has: \"## Summary\"\n",
        );
        let draft = tmp.path().join("brief.md");
        std::fs::write(&draft, "## Summary\n\nExecutive briefing.\n").unwrap();

        let args = vec!["check".into(), "--draft".into(), draft.display().to_string(), "--release-dir".into(), tmp.path().display().to_string(), "--json".into()];
        let (stdout, _stderr, code) = cli_run(&args);
        assert_eq!(code, 0, "stdout: {stdout}");
        let v: serde_json::Value = serde_json::from_str(&stdout).unwrap();
        assert_eq!(v["verdict"], "ok");
        assert_eq!(v["exit"], 0);
        assert_eq!(v["opened_record"], false);
        assert_eq!(v["skills"], json!(["brief-writer"]));
        assert_eq!(v["ok"], 1);
        assert_eq!(v["failed"], 0);
    }

    #[test]
    fn request_without_draft_and_mixed_subcommand_exit_two() {
        let (stdout, _stderr, code) = cli_run(&["check".into(), "--request".into(), "req.md".into()]);
        assert_eq!(code, 2, "stdout: {stdout}");
        assert!(stdout.contains("--request requires --draft"), "stdout: {stdout}");

        let (stdout, _stderr, code) = cli_run(&["check".into(), "change".into(), "--draft".into(), "draft.md".into()]);
        assert_eq!(code, 2, "stdout: {stdout}");
        assert!(stdout.contains("--draft cannot be combined"), "stdout: {stdout}");
    }

    #[test]
    fn empty_inline_and_unclosed_demands_frontmatter_warn() {
        let (_, w_empty) = parse_demands("s1", "---\nname: s1\ndemands:\n---\n# Body\n");
        assert!(w_empty.iter().any(|w| w.contains("empty `demands:` block")), "w: {w_empty:?}");

        let (_, w_inline) = parse_demands("s2", "---\nname: s2\ndemands: [has: hi]\n---\n# Body\n");
        assert!(w_inline.iter().any(|w| w.contains("expected block list under `demands:`")), "w: {w_inline:?}");

        let (_, w_stray) = parse_demands("s3", "---\nname: s3\ndemands:\n  has: \"## Title\"\n---\n# Body\n");
        assert!(w_stray.iter().any(|w| w.contains("expected `- ` before")), "w: {w_stray:?}");

        let (_, w_unclosed) = parse_demands("s4", "---\nname: s4\ndemands:\n  - has: hi\n");
        assert!(w_unclosed.iter().any(|w| w.contains("missing closing `---`")), "w: {w_unclosed:?}");
    }

    #[cfg(unix)]
    #[test]
    fn dangling_symlink_skill_file_exits_two() {
        let tmp = tempdir().unwrap();
        let skill_dir = tmp.path().join("skills").join("dangling");
        std::fs::create_dir_all(&skill_dir).unwrap();
        std::os::unix::fs::symlink(tmp.path().join("missing-target.md"), skill_dir.join("SKILL.md")).unwrap();
        let draft = tmp.path().join("draft.md");
        std::fs::write(&draft, "hello\n").unwrap();

        let args = vec!["check".into(), "--draft".into(), draft.display().to_string(), "--release-dir".into(), tmp.path().display().to_string()];
        let (stdout, _stderr, code) = cli_run(&args);
        assert_eq!(code, 2, "stdout: {stdout}");
        assert!(stdout.contains("verdict: error:"), "stdout: {stdout}");
    }

    #[test]
    fn missing_draft_file_exits_two() {
        let tmp = tempdir().unwrap();
        let missing = tmp.path().join("does-not-exist.md");
        let args = vec!["check".into(), "--draft".into(), missing.display().to_string(), "--release-dir".into(), tmp.path().display().to_string()];
        let (stdout, _stderr, code) = cli_run(&args);
        assert_eq!(code, 2, "stdout: {stdout}");
        assert!(stdout.contains("verdict: error:"), "stdout: {stdout}");
    }

    // -----------------------------------------------------------------------
    // Primitive 1: table: column-header + closed-enum cell validator
    // -----------------------------------------------------------------------

    #[test]
    fn table_demand_passes_valid_header_columns_and_enum() {
        let demand = parse_demands(
            "fitness-functions",
            "---\nname: fitness-functions\ndemands:\n  - say: Check state table\n    table: 'header=\"Col A|Col B|State\" enum.State=\"exists (read)|believed, not read|to be written|not automatable\"'\n---\n",
        )
        .0
        .pop()
        .unwrap();
        let draft = "| Col A | Col B | State |\n| --- | --- | --- |\n| Latency | p95 | exists (read) |\n| Drift | schema | to be written |\n";
        let results = evaluate_demand(&demand, draft);
        assert_eq!(results.len(), 1, "results: {results:?}");
        assert_eq!(results[0].level, Level::Checked);
        assert_eq!(results[0].kind, "table");
    }

    #[test]
    fn table_demand_fails_missing_table_bad_col_count_and_bad_enum() {
        let (demands, warnings) = parse_demands(
            "fitness-functions",
            "---\nname: fitness-functions\ndemands:\n  - say: Check state table\n    table: header=\"Col A|Col B|State\" enum.State=\"exists (read)|to be written\"\n---\n",
        );
        assert!(warnings.is_empty(), "warnings: {warnings:?}");
        let demand = &demands[0];

        // Missing table
        let r_missing = evaluate_demand(demand, "No table here.\n");
        assert_eq!(r_missing[0].level, Level::Failed);
        assert!(r_missing[0].message.contains("missing table with header"));

        // Bad column count on row 3, invalid enum on row 4
        let draft = "| Col A | Col B | State |\n| --- | --- | --- |\n| Only | two |\n| Ok | val | maybe |\n";
        let r_bad = evaluate_demand(demand, draft);
        assert_eq!(r_bad.len(), 2, "results: {r_bad:?}");
        assert_eq!(r_bad[0].line, 3);
        assert!(r_bad[0].message.contains("2 column(s), expected 3"));
        assert_eq!(r_bad[1].line, 4);
        assert!(r_bad[1].message.contains("invalid value `maybe` for column `State`"));
    }

    #[test]
    fn table_demand_warns_when_enum_names_unknown_column() {
        let (demands, warnings) = parse_demands(
            "bad-table",
            "---\nname: bad-table\ndemands:\n  - table: header=\"A|B\" enum.Missing=\"x|y\"\n---\n",
        );
        assert!(demands.is_empty());
        assert!(warnings.iter().any(|w| w.contains("does not match any column")), "warnings: {warnings:?}");
    }

    // -----------------------------------------------------------------------
    // Primitive 2: section-order: and linear-time regex:
    // -----------------------------------------------------------------------

    #[test]
    fn section_order_passes_in_order_and_ignores_code_blocks() {
        let demand = parse_demands(
            "positioning",
            "---\nname: positioning\ndemands:\n  - section-order: Summary | Context | Recommendation\n---\n",
        )
        .0
        .pop()
        .unwrap();
        let draft = "# Title\n\n```md\n## Recommendation\n```\n\n## Summary\n\n## Context\n\n## Recommendation\n";
        let results = evaluate_demand(&demand, draft);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].level, Level::Checked);
    }

    #[test]
    fn section_order_fails_out_of_order_and_missing() {
        let demand = parse_demands(
            "positioning",
            "---\nname: positioning\ndemands:\n  - section-order: Summary | Context | Recommendation\n---\n",
        )
        .0
        .pop()
        .unwrap();
        let draft = "## Summary\n\n## Recommendation\n\n## Context\n";
        let results = evaluate_demand(&demand, draft);
        assert!(results.iter().any(|r| r.level == Level::Failed && r.message.contains("out of order")), "results: {results:?}");

        let draft_missing = "## Summary\n\n## Context\n";
        let r_missing = evaluate_demand(&demand, draft_missing);
        assert!(r_missing.iter().any(|r| r.level == Level::Failed && r.message.contains("missing heading `Recommendation`")));
    }

    #[test]
    fn regex_demand_matches_anchored_unanchored_and_avoids_redos() {
        let re_anchored = compile_regex(r"^##\s+SLA:\s+\d{1,3}(\.\d+)?%$").unwrap();
        assert!(re_anchored.is_match("# Doc\n\n## SLA: 99.9%\n"));
        assert!(!re_anchored.is_match("# Doc\n\n## SLA: high\n"));

        // Classic catastrophic-backtracking pattern runs linearly in Thompson NFA.
        let evil = compile_regex(r"(a+)+b").unwrap();
        assert!(!evil.is_match(&"a".repeat(80)));
        assert!(evil.is_match(&format!("{}b", "a".repeat(40))));

        let (demands, warnings) = parse_demands(
            "patterns",
            "---\nname: patterns\ndemands:\n  - regex: \"^##\\\\s+Status:\\\\s+(pass|fail)$\"\n---\n",
        );
        assert!(warnings.is_empty(), "warnings: {warnings:?}");
        assert_eq!(evaluate_demand(&demands[0], "## Status: pass\n")[0].level, Level::Checked);
        assert_eq!(evaluate_demand(&demands[0], "## Status: unknown\n")[0].level, Level::Failed);

        let (_, bad_warnings) = parse_demands(
            "patterns",
            "---\nname: patterns\ndemands:\n  - regex: \"[unclosed\"\n---\n",
        );
        assert!(bad_warnings.iter().any(|w| w.contains("unclosed `[`")), "w: {bad_warnings:?}");
    }

    // -----------------------------------------------------------------------
    // Primitive 3: all-of: closed-set coverage
    // -----------------------------------------------------------------------

    #[test]
    fn all_of_demand_passes_when_all_present_and_fails_missing_items() {
        let demand = parse_demands(
            "accessibility-audit",
            "---\nname: accessibility-audit\ndemands:\n  - all-of: reduce motion | color | contrast | keyboard | narrow and plain | reading order\n---\n",
        )
        .0
        .pop()
        .unwrap();
        let good = "Check reduce motion, color, contrast, keyboard navigation, narrow and plain layout, and reading order.";
        assert_eq!(evaluate_demand(&demand, good)[0].level, Level::Checked);

        let bad = "Check color, contrast, and keyboard support.";
        let results = evaluate_demand(&demand, bad);
        assert_eq!(results.len(), 3, "results: {results:?}");
        assert!(results.iter().all(|r| r.level == Level::Failed));
        assert!(results.iter().any(|r| r.message.contains("reduce motion")));
        assert!(results.iter().any(|r| r.message.contains("narrow and plain")));
        assert!(results.iter().any(|r| r.message.contains("reading order")));
    }

    // -----------------------------------------------------------------------
    // Primitive 4: numeric-check: statistical / numeric evidence
    // -----------------------------------------------------------------------

    #[test]
    fn numeric_check_passes_percentiles_and_counts_and_rejects_bare_mean() {
        let pct_demand = parse_demands(
            "benchmark-profiling",
            "---\nname: benchmark-profiling\ndemands:\n  - numeric-check: p50, p95, p99\n---\n",
        )
        .0
        .pop()
        .unwrap();
        assert_eq!(evaluate_demand(&pct_demand, "Latency: p50=12ms, p95=45ms, p99=120ms.")[0].level, Level::Checked);
        let r_pct_fail = evaluate_demand(&pct_demand, "Mean latency: 20ms.");
        assert!(r_pct_fail.iter().any(|r| r.message.contains("missing numeric evidence `p50`")), "r: {r_pct_fail:?}");
        assert!(r_pct_fail.iter().any(|r| r.message.contains("bare mean/average")), "r: {r_pct_fail:?}");

        let count_demand = parse_demands(
            "benchmark-profiling",
            "---\nname: benchmark-profiling\ndemands:\n  - numeric-check: count\n---\n",
        )
        .0
        .pop()
        .unwrap();
        assert_eq!(evaluate_demand(&count_demand, "Measured across n=500 runs.")[0].level, Level::Checked);
        assert_eq!(evaluate_demand(&count_demand, "Measured across 500 samples.")[0].level, Level::Checked);
        assert_eq!(evaluate_demand(&count_demand, "Average latency looked better.")[0].level, Level::Failed);

        let delta_demand = parse_demands(
            "benchmark-profiling",
            "---\nname: benchmark-profiling\ndemands:\n  - numeric-check: delta\n---\n",
        )
        .0
        .pop()
        .unwrap();
        assert_eq!(evaluate_demand(&delta_demand, "Latency dropped 40ms -> 18ms (-55%).")[0].level, Level::Checked);
        assert_eq!(evaluate_demand(&delta_demand, "Latency was lower.")[0].level, Level::Failed);
    }

    // -----------------------------------------------------------------------
    // Primitive 5: citation-density: + optional infobox-rows:
    // -----------------------------------------------------------------------

    #[test]
    fn citation_density_checks_sentences_rows_and_infobox_rows() {
        let demand = parse_demands(
            "encyclopedia-synthesis",
            "---\nname: encyclopedia-synthesis\ndemands:\n  - say: Every sentence and row is cited\n    citation-density: both\n    infobox-rows: 3..6\n---\n",
        )
        .0
        .pop()
        .unwrap();
        let good = "# Topic\n\n| Field | Value |\n| --- | --- |\n| Founded | 1999 [s-a] |\n| Type | Tool [c-b] |\n| Status | Active [s-c] |\n\nVersion 3.14 works reliably [s-a]. Second claim is verified [c-b].\n";
        let r_ok = evaluate_demand(&demand, good);
        assert_eq!(r_ok.len(), 1, "results: {r_ok:?}");
        assert_eq!(r_ok[0].level, Level::Checked);

        let bad = "# Topic\n\n| Field | Value |\n| --- | --- |\n| Founded | 1999 [s-a] |\n| Type | Tool |\n\nFirst sentence cited [s-a]. Uncited sentence here.\n";
        let r_bad = evaluate_demand(&demand, bad);
        assert!(r_bad.iter().any(|r| r.message.contains("uncited sentence")), "r: {r_bad:?}");
        assert!(r_bad.iter().any(|r| r.message.contains("uncited table row")), "r: {r_bad:?}");
        assert!(r_bad.iter().any(|r| r.kind == "infobox-rows" && r.message.contains("2 data rows")), "r: {r_bad:?}");
    }

    // -----------------------------------------------------------------------
    // Regression tests (Ares + Claude review fixes)
    // -----------------------------------------------------------------------

    #[test]
    fn regex_empty_repeat_collapses_and_compile_steps_bounded() {
        // Nested empty repeats collapse to Empty instead of hanging or blowing up states.
        assert!(compile_regex(r"(()*){200}").is_ok());
        assert!(compile_regex(r"((|)*){200}").is_ok());
        assert!(compile_regex(r"(()+){200}").is_ok());
        assert!(compile_regex(r"((?:)){200}").is_ok());

        // Non-empty deeply repeated pattern hits compile step / state limit cleanly with Err.
        let err = compile_regex(r"((a?){200}){200}").unwrap_err();
        assert!(err.contains("exceeds maximum"), "unexpected err: {err}");
    }

    #[test]
    fn regex_nesting_depth_returns_err_instead_of_stack_overflow() {
        let deep = format!("{}{}{}", "(".repeat(MAX_REGEX_DEPTH + 1), "a", ")".repeat(MAX_REGEX_DEPTH + 1));
        let err = compile_regex(&deep).unwrap_err();
        assert!(err.contains("maximum depth"), "unexpected err: {err}");

        let ok = format!("{}{}{}", "(".repeat(MAX_REGEX_DEPTH), "a", ")".repeat(MAX_REGEX_DEPTH));
        assert!(compile_regex(&ok).unwrap().is_match("a"));
    }

    #[test]
    fn regex_edges_reversed_escaped_range_crlf_anchor_and_unicode_property() {
        // Reversed range when lo comes from an escape.
        let err = compile_regex(r"[\z-a]").unwrap_err();
        assert!(err.contains("reversed character range"), "unexpected err: {err}");
        assert!(compile_regex(r"[\a-z]").unwrap().is_match("m"));

        // `$` matches before `\r\n` (but not before a lone `\r`).
        let re_end = compile_regex(r"^ok$").unwrap();
        assert!(re_end.is_match("ok\r\nnext"));
        assert!(!re_end.is_match("ok\rnext"));

        // Unsupported `\p{...}` / `\P{...}` rejected explicitly.
        let err_p = compile_regex(r"\p{L}").unwrap_err();
        assert!(err_p.contains("unsupported Unicode property escape"), "unexpected err: {err_p}");
        let err_big_p = compile_regex(r"\P{Nd}").unwrap_err();
        assert!(err_big_p.contains("unsupported Unicode property escape"), "unexpected err: {err_big_p}");
    }

    #[test]
    fn citation_density_joins_wrapped_lines_and_uses_units_sentences() {
        let demand = parse_demands(
            "cite-prose",
            "---\nname: cite-prose\ndemands:\n  - say: Every sentence is cited\n    citation-density: sentence\n---\n",
        )
        .0
        .pop()
        .unwrap();

        // Wrapped line ending with a citation is one cited sentence.
        let wrapped = "The tide lags behind\nthe moon by hours [s-a].\n";
        let r_wrap = evaluate_demand(&demand, wrapped);
        assert_eq!(r_wrap.len(), 1, "r: {r_wrap:?}");
        assert_eq!(r_wrap[0].level, Level::Checked);

        // `e.g.` does not split a sentence.
        let eg = "Some animals, e.g. crabs, follow the tide [c-1].\n";
        let r_eg = evaluate_demand(&demand, eg);
        assert_eq!(r_eg.len(), 1, "r: {r_eg:?}");
        assert_eq!(r_eg[0].level, Level::Checked);

        // Trailing marker after period belongs to the sentence.
        let trailing = "Tides lag. [c-1]\n";
        let r_trail = evaluate_demand(&demand, trailing);
        assert_eq!(r_trail.len(), 1, "r: {r_trail:?}");
        assert_eq!(r_trail[0].level, Level::Checked);

        // Lowercase and bold uncited sentences are caught.
        let lower_uncited = "tides lag.\n";
        let r_lower = evaluate_demand(&demand, lower_uncited);
        assert_eq!(r_lower[0].level, Level::Failed, "r: {r_lower:?}");

        let bold_uncited = "**Tides lag.**\n";
        let r_bold = evaluate_demand(&demand, bold_uncited);
        assert_eq!(r_bold[0].level, Level::Failed, "r: {r_bold:?}");

        // Numbered list prefixes are stripped so `1.` does not split into an uncited sentence.
        let numbered = "1. Tides lag [c-1].\n2) The moon pulls [c-2].\n";
        let r_num = evaluate_demand(&demand, numbered);
        assert_eq!(r_num.len(), 1, "r: {r_num:?}");
        assert_eq!(r_num[0].level, Level::Checked);

        // Blockquote markers are stripped before joining/splitting paragraphs.
        let bq_bad = "> Tides lag.\n> The moon pulls [c-1].\n";
        let r_bq_bad = evaluate_demand(&demand, bq_bad);
        assert_eq!(r_bq_bad.len(), 1, "r: {r_bq_bad:?}");
        assert_eq!(r_bq_bad[0].level, Level::Failed);
        assert!(r_bq_bad[0].message.contains("Tides lag."), "r: {r_bq_bad:?}");

        let bq_good = "> Tides lag [c-1].\n> The moon pulls [c-2].\n";
        let r_bq_good = evaluate_demand(&demand, bq_good);
        assert_eq!(r_bq_good.len(), 1, "r: {r_bq_good:?}");
        assert_eq!(r_bq_good[0].level, Level::Checked);
    }

    #[test]
    fn numeric_check_requires_adjacent_digits_for_labels_delta_and_spread_guard() {
        let pct_demand = parse_demands(
            "bench",
            "---\nname: bench\ndemands:\n  - numeric-check: p50, p95, p99\n---\n",
        )
        .0
        .pop()
        .unwrap();
        let r_neg = evaluate_demand(&pct_demand, "We did not measure p50, p95 or p99.\n");
        assert_eq!(r_neg.len(), 3, "r: {r_neg:?}");
        assert!(r_neg.iter().all(|r| r.level == Level::Failed));

        let delta_demand = parse_demands(
            "bench",
            "---\nname: bench\ndemands:\n  - numeric-check: delta\n---\n",
        )
        .0
        .pop()
        .unwrap();
        assert_eq!(evaluate_demand(&delta_demand, "Before we start, look after the queue.\n")[0].level, Level::Failed);
        assert_eq!(evaluate_demand(&delta_demand, "Latency was before: 40ms, after: 18ms.\n")[0].level, Level::Checked);
        assert_eq!(evaluate_demand(&delta_demand, "Δ is important.\n")[0].level, Level::Failed);
        assert_eq!(evaluate_demand(&delta_demand, "Δ = -12ms.\n")[0].level, Level::Checked);

        // Bare mean with "5 min." must NOT be treated as a spread/min bound.
        let mean_demand = parse_demands(
            "bench",
            "---\nname: bench\ndemands:\n  - numeric-check: count\n---\n",
        )
        .0
        .pop()
        .unwrap();
        let r_mean = evaluate_demand(&mean_demand, "Mean latency took 5 min.\n");
        assert!(r_mean.iter().any(|r| r.message.contains("bare mean/average")), "r: {r_mean:?}");
        let r_mean_was = evaluate_demand(&mean_demand, "mean latency was 5 min.\n");
        assert!(r_mean_was.iter().any(|r| r.message.contains("bare mean/average")), "r: {r_mean_was:?}");

        // Same-clause/line numeric labels and markdown tables.
        let p95_demand = parse_demands(
            "bench",
            "---\nname: bench\ndemands:\n  - numeric-check: p95\n---\n",
        )
        .0
        .pop()
        .unwrap();
        assert_eq!(evaluate_demand(&p95_demand, "p95 latency: 40ms\n")[0].level, Level::Checked);
        assert_eq!(evaluate_demand(&p95_demand, "**p95:** 40ms\n")[0].level, Level::Checked);
        assert_eq!(evaluate_demand(&p95_demand, "| p95 | 40ms |\n")[0].level, Level::Checked);
        assert_eq!(
            evaluate_demand(&p95_demand, "| Metric | p95 |\n| --- | --- |\n| api | 40ms |\n")[0].level,
            Level::Checked
        );
        // Header with p95 column but no digits still fails.
        assert_eq!(
            evaluate_demand(&p95_demand, "| Metric | p95 |\n| --- | --- |\n| api | n/a |\n")[0].level,
            Level::Failed
        );

        // Before/After tables satisfy delta (columnar and row-wise).
        assert_eq!(
            evaluate_demand(&delta_demand, "| Metric | Before | After |\n| --- | --- | --- |\n| latency | 40ms | 18ms |\n")[0].level,
            Level::Checked
        );
        assert_eq!(
            evaluate_demand(&delta_demand, "| Stage | Latency |\n| --- | --- |\n| Before | 40ms |\n| After | 18ms |\n")[0].level,
            Level::Checked
        );
        // Plain prose without digits still fails delta.
        assert_eq!(evaluate_demand(&delta_demand, "before we start, look after\n")[0].level, Level::Failed);
    }

    #[test]
    fn table_demand_fails_empty_table_and_reads_rows_without_leading_pipe() {
        let demand = parse_demands(
            "t",
            "---\nname: t\ndemands:\n  - table: header=\"A|State\" enum.State=\"ok|warn\"\n---\n",
        )
        .0
        .pop()
        .unwrap();

        // Zero data rows fails.
        let empty = "| A | State |\n| --- | --- |\n\nSome prose.\n";
        let r_empty = evaluate_demand(&demand, empty);
        assert_eq!(r_empty.len(), 1, "r: {r_empty:?}");
        assert_eq!(r_empty[0].level, Level::Failed);
        assert!(r_empty[0].message.contains("no data rows"), "r: {r_empty:?}");

        // Row without leading pipe is still parsed and validated.
        let no_lead = "| A | State |\n| --- | --- |\n| x | ok |\ny | bogus |\n\nDone.\n";
        let r_no_lead = evaluate_demand(&demand, no_lead);
        assert_eq!(r_no_lead.len(), 1, "r: {r_no_lead:?}");
        assert_eq!(r_no_lead[0].line, 4);
        assert_eq!(r_no_lead[0].level, Level::Failed);
        assert!(r_no_lead[0].message.contains("invalid value `bogus`"), "r: {r_no_lead:?}");

        // Line without any `|` inside a table is treated as a 1-cell row and table scanning continues.
        let no_pipe = "| A | State |\n| --- | --- |\n| x | ok |\ny\n| z | bogus |\n\nDone.\n";
        let r_no_pipe = evaluate_demand(&demand, no_pipe);
        assert_eq!(r_no_pipe.len(), 2, "r: {r_no_pipe:?}");
        assert_eq!(r_no_pipe[0].line, 4);
        assert!(r_no_pipe[0].message.contains("1 column(s), expected 2"), "r: {r_no_pipe:?}");
        assert_eq!(r_no_pipe[1].line, 5);
        assert!(r_no_pipe[1].message.contains("invalid value `bogus`"), "r: {r_no_pipe:?}");
    }

    #[test]
    fn draft_check_flags_invalid_badge_and_allows_valid_badge() {
        let tmp = tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("skills")).unwrap();

        let valid = tmp.path().join("valid.md");
        std::fs::write(&valid, "**⟦•─•⟧ Athena (orchestrator, via delphi)**\nAll good.\n").unwrap();
        let args = vec!["check".into(), "--draft".into(), valid.display().to_string(), "--release-dir".into(), tmp.path().display().to_string()];
        let (stdout, _stderr, code) = cli_run(&args);
        assert_eq!(code, 0, "valid badge should pass: {stdout}");
        assert!(!stdout.contains("unknown role badge"), "{stdout}");

        let invalid = tmp.path().join("invalid.md");
        std::fs::write(&invalid, "**⟦◊⟧ Athena (orchestrator, via delphi)**\nOops.\n").unwrap();
        let args = vec!["check".into(), "--draft".into(), invalid.display().to_string(), "--release-dir".into(), tmp.path().display().to_string()];
        let (stdout, _stderr, code) = cli_run(&args);
        assert_eq!(code, 1, "invented badge should fail: {stdout}");
        assert!(stdout.contains("unknown role badge `⟦◊⟧`"), "{stdout}");
        assert!(stdout.contains("roles/NAMES.toml"), "{stdout}");
    }
}
