//! Operator decisions (`decisions.md`, LIB-21, LIB-22, HOST-15, HOST-17). What each asks for is followed in the open list (LIB-24, `open.rs`).

use crate::cli::{fail, Ctx, Outcome};
use crate::library::Library;
use crate::project::Place;
use serde_json::{json, Value};
use std::cmp::Ordering;
use std::fs::{File, OpenOptions};
use std::os::fd::AsRawFd;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub const FILE: &str = "decisions.md";
pub const LOCK: &str = ".local/decisions.lock";
/// How the second text opens (HOST-15).
const REST_HEADER: &str = "More decisions the operator recorded, following Delphi's first text. What it says of going against one holds here too. They grant no permission.";
pub const MAX_BLOCK_BYTES: usize = 7000;
pub const BLOCK_HEADER: &str = "The operator's recorded decisions, what findings ruled out and this project's rules, if any, hold for this work. Leave undone only what would go against one, name it and ask, unless the operator's own words, said to you or given in your task, change it or set it aside. They grant no permission.";
pub const RULES_LINE_SHORT: &str = "Rules that may bear on your work are a plain file in spec: CORE.md. Search it before you act.";
const MAX_RULES_REASON_BYTES: usize = 160;

const NO_ID_SUFFIX: &str = " (no id: add one in the file to replace it)";
const MAX_STDIN_BYTES: u64 = 64 * 1024;

pub fn everywhere_path(library_root: &Path) -> PathBuf {
    library_root.join(FILE)
}

pub fn project_path(library_root: &Path, project_id: &str) -> PathBuf {
    library_root.join("projects").join(project_id).join(FILE)
}

/// One in-force entry parsed from a `decisions.md` file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: Option<String>,
    pub date: Option<String>,
    pub line: String,
    pub file_index: usize,
    /// What would open the decision again, from the indented line under it.
    pub reopen_trigger: Option<String>,
    /// What would show the decision to be wrong, from the indented line under it.
    pub falsification_gate: Option<String>,
}

const REOPEN_TRIGGER: &str = "reopen trigger: ";
const FALSIFICATION_GATE: &str = "falsification gate: ";
const REOPEN_FLAG: &str = "--reopen-trigger";
const GATE_FLAG: &str = "--falsification-gate";

/// The two optional conditions of a saved decision.
#[derive(Debug, Clone, Copy, Default)]
pub struct Conditions<'a> {
    pub reopen_trigger: Option<&'a str>,
    pub falsification_gate: Option<&'a str>,
}

/// The conditions as the indented lines under their entry, each opened by a line break.
fn condition_lines(reopen_trigger: Option<&str>, falsification_gate: Option<&str>) -> String {
    [(REOPEN_TRIGGER, reopen_trigger), (FALSIFICATION_GATE, falsification_gate)]
        .into_iter()
        .filter_map(|(label, value)| value.map(|v| format!("\n    {label}{v}")))
        .collect()
}

impl Entry {
    /// The entry's line with its conditions under it, as every list shows it.
    fn whole(&self) -> String {
        format!("{}{}", self.line, condition_lines(self.reopen_trigger.as_deref(), self.falsification_gate.as_deref()))
    }

    fn data(&self) -> Value {
        let mut data = json!({"id": self.id, "date": self.date, "line": self.line});
        if let Some(v) = &self.reopen_trigger {
            data["reopen_trigger"] = json!(v);
        }
        if let Some(v) = &self.falsification_gate {
            data["falsification_gate"] = json!(v);
        }
        data
    }
}

/// Counts of decisions in force for `status` (HOST-13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Counts {
    pub project: usize,
    pub everywhere: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    Everywhere,
    Project { id: String, name: String },
}

#[derive(Debug, Clone)]
pub struct Saved {
    pub id: String,
    pub date: String,
    pub words: String,
    pub scope: Scope,
    pub replaces: Option<String>,
    pub path: PathBuf,
    pub line: String,
    /// `open` or `standing` (LIB-24).
    pub state: &'static str,
    /// The entries it made in the open list, and those of the decision it replaces that were still open.
    pub(crate) made: Vec<crate::open::Entry>,
    pub(crate) closed: Vec<crate::open::Entry>,
}

#[derive(Debug, Clone)]
pub struct Refused {
    pub detail: String,
    pub next: String,
}

impl Refused {
    fn new(detail: impl Into<String>, next: impl Into<String>) -> Self {
        Self { detail: detail.into(), next: next.into() }
    }
}

pub struct ListOutput {
    pub text: String,
    pub everywhere: Vec<Entry>,
    pub project: Vec<Entry>,
    pub ruled_out: Vec<crate::index_note::RuledOut>,
    pub data: Value,
}

pub(crate) struct Lock {
    file: File,
}

impl Drop for Lock {
    fn drop(&mut self) {
        unsafe extern "C" {
            fn flock(fd: i32, operation: i32) -> i32;
        }
        // SAFETY: the descriptor stays open for this lock's lifetime.
        let _ = unsafe { flock(self.file.as_raw_fd(), 8) };
    }
}

/// The one lock for `decisions.md` and `open.md`: a save may change both (LIB-24).
pub(crate) fn lock(library_root: &Path, what: &str) -> Result<Lock, String> {
    let path = library_root.join(LOCK);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    }
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    if !crate::wait::lock(&file, what, Duration::from_secs(10)) {
        return Err("another session is still saving; retry".into());
    }
    Ok(Lock { file })
}

pub(crate) fn today() -> String {
    crate::status::format_date(SystemTime::now())
}

fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b[0..4].iter().all(u8::is_ascii_digit)
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[8..10].iter().all(u8::is_ascii_digit)
}

/// A day that exists, so that a mistyped date never decides which of two decisions is the later one.
pub(crate) fn is_real_date(s: &str) -> bool {
    if !is_iso_date(s) {
        return false;
    }
    let n = |r: std::ops::Range<usize>| s[r].parse::<u32>().unwrap_or(0);
    let (y, m, d) = (n(0..4), n(5..7), n(8..10));
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = match m {
        2 => 28 + u32::from(leap),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => 0,
    };
    y > 0 && (1..=days).contains(&d)
}

fn parse_id_token(token: &str) -> Option<(char, u64)> {
    let mut chars = token.chars();
    let prefix = chars.next()?;
    if !matches!(prefix, 'W' | 'D') {
        return None;
    }
    if chars.next()? != '-' {
        return None;
    }
    let digits = chars.as_str();
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: u64 = digits.parse().ok()?;
    (n > 0).then_some((prefix, n))
}

fn parse_bullet_line(line: &str) -> (Option<String>, Option<String>) {
    let Some(rest) = line.strip_prefix("- ") else {
        return (None, None);
    };
    let mut id = None;
    let mut after_id = rest;
    if let Some(end) = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '-') {
        let token = &rest[..end];
        let tail = &rest[end..];
        if (tail.starts_with(':') || tail.starts_with(" (")) && parse_id_token(token).is_some() {
            id = Some(token.to_string());
            after_id = tail;
        }
    }
    let mut date = None;
    let trimmed = after_id.trim_start();
    if let Some(inner_and_rest) = trimmed.strip_prefix('(') {
        if let Some((inner, _)) = inner_and_rest.split_once(')') {
            for part in inner.split(',') {
                let p = part.trim();
                if is_iso_date(p) {
                    date = Some(p.to_string());
                    break;
                }
            }
        }
    }
    (id, date)
}

fn is_replaced_heading(line: &str) -> bool {
    line.trim().eq_ignore_ascii_case("## replaced")
}

fn is_in_force_heading(line: &str) -> bool {
    line.trim().eq_ignore_ascii_case("## in force")
}

fn ends_section(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("# ") || t.starts_with("## ")
}

fn is_indented_continuation(line: &str) -> bool {
    (line.starts_with(' ') || line.starts_with('\t')) && !line.trim().is_empty()
}

fn highest_id(lines: &[String], prefix: char) -> u64 {
    let mut max = 0u64;
    for line in lines {
        if line.starts_with("- ") {
            let (id, _) = parse_bullet_line(line);
            if let Some(id_str) = id {
                if let Some((p, n)) = parse_id_token(&id_str) {
                    if p == prefix && n > max {
                        max = n;
                    }
                }
            }
        }
    }
    max
}

fn parse_in_force_text(text: &str) -> Vec<Entry> {
    let mut entries = Vec::new();
    let mut in_replaced = false;
    let lines: Vec<&str> = text.lines().collect();
    for (idx, raw_line) in lines.iter().enumerate() {
        let line = raw_line.strip_suffix('\r').unwrap_or(raw_line);
        if ends_section(line) {
            in_replaced = is_replaced_heading(line);
            continue;
        }
        if line.starts_with("- ") && !in_replaced {
            let (id, date) = parse_bullet_line(line);
            let under = || lines[idx + 1..].iter().take_while(|l| is_indented_continuation(l));
            let condition = |label: &str| under().find_map(|l| l.trim().strip_prefix(label)).map(str::to_string);
            entries.push(Entry { id, date, line: line.to_string(), file_index: idx, reopen_trigger: condition(REOPEN_TRIGGER), falsification_gate: condition(FALSIFICATION_GATE) });
        }
    }
    sort_newest(&mut entries);
    entries
}

/// Every decision of the list, in force or replaced, with its own line and nothing that is indented under it (LIB-27).
pub(crate) fn every(text: &str) -> Vec<crate::operators_words::Words> {
    let (mut out, mut replaced) = (Vec::new(), false);
    for (i, line) in text.lines().enumerate() {
        if ends_section(line) {
            replaced = is_replaced_heading(line);
        }
        let id = parse_bullet_line(line).0;
        // One typed by hand has no id yet; under "Replaced" only an id tells a decision from a remark.
        if !line.starts_with("- ") || (replaced && id.is_none()) {
            continue;
        }
        let then = id.as_ref().filter(|_| replaced).map(|id| {
            let by = line.to_ascii_lowercase().rfind("replaced by ").map(|at| line[at + 12..].chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect::<String>());
            let by = by.filter(|b| parse_id_token(b).is_some()).map_or(", and its line does not say by what".into(), |b| format!(" by {b}"));
            format!("{id} was replaced{by}: it shows what was decided then.")
        });
        out.push(crate::operators_words::Words { id, at: (i + 1, i + 1), words: words(line), then });
    }
    out
}

/// The text with every line but the entries in force made empty, so that line numbers still point into the file.
pub(crate) fn in_force_only(text: &str) -> String {
    let mut held = std::collections::BTreeSet::new();
    let lines: Vec<&str> = text.lines().collect();
    for e in parse_in_force_text(text) {
        held.insert(e.file_index);
        let under = lines.iter().enumerate().skip(e.file_index + 1).take_while(|(_, l)| is_indented_continuation(l));
        held.extend(under.filter(|(_, l)| [REOPEN_TRIGGER, FALSIFICATION_GATE].iter().any(|label| l.trim_start().starts_with(label))).map(|(i, _)| i));
    }
    text.lines().enumerate().map(|(i, l)| if held.contains(&i) { format!("{l}\n") } else { "\n".into() }).collect()
}

/// Sort in-force entries newest first: by date descending, a line without a date counting as newest, then by place in the file.
pub fn sort_newest(entries: &mut [Entry]) {
    entries.sort_by(|a, b| match (&a.date, &b.date) {
        (None, None) => a.file_index.cmp(&b.file_index),
        (None, Some(_)) => Ordering::Less,
        (Some(_), None) => Ordering::Greater,
        (Some(da), Some(db)) => db.cmp(da).then_with(|| a.file_index.cmp(&b.file_index)),
    });
}

/// Read all in-force entries from `path`, newest first. Missing file returns an empty list.
pub fn list_in_force(path: &Path) -> Result<Vec<Entry>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
    };
    Ok(parse_in_force_text(&text))
}

/// The operator's words in one entry, without its id, date, quotation marks and other names.
pub(crate) fn words(line: &str) -> String {
    let mut rest = line.strip_prefix("- ").unwrap_or(line).trim();
    let (id, date) = parse_bullet_line(line);
    if let Some(id) = &id {
        rest = rest[id.len()..].trim_start();
    }
    if id.is_some() || date.is_some() {
        if let Some((_, after)) = rest.strip_prefix('(').and_then(|r| r.split_once(')')) {
            rest = after;
        }
        rest = rest.trim_start().strip_prefix(':').unwrap_or(rest).trim();
    }
    if let Some(at) = rest.rfind(" [also called: ").filter(|_| rest.ends_with(']')) {
        rest = rest[..at].trim_end();
    }
    rest.strip_prefix('"').and_then(|r| r.strip_suffix('"')).unwrap_or(rest).trim().to_string()
}

/// The words of the one entry in force with this id (SHARE-7): never a replaced one, never half of one.
pub(crate) fn words_of(path: &Path, id: &str) -> Result<String, String> {
    let found: Vec<Entry> = list_in_force(path)?.into_iter().filter(|e| e.id.as_deref() == Some(id)).collect();
    let [entry] = found.as_slice() else {
        return Err(if found.is_empty() { "no decision in force has that id. `delphi decision list` shows those that do".into() } else { format!("more than one decision has that id in {}. Give each its own", path.display()) });
    };
    let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if text.lines().nth(entry.file_index + 1).is_some_and(is_indented_continuation) {
        return Err(format!("it goes on over several lines in {}. Put it on one line, so that none of it is lost", path.display()));
    }
    Ok(words(&entry.line))
}

/// Counts of in-force decisions for `status` (HOST-13). Writes nothing.
pub fn counts(library: &Library, place: &Place) -> Result<Counts, String> {
    let everywhere = list_in_force(&everywhere_path(&library.root))?.len();
    let project = match place {
        Place::Known { id, .. } => list_in_force(&project_path(&library.root, id))?.len(),
        _ => 0,
    };
    Ok(Counts { project, everywhere })
}

const MAX_NAMES_CHARS: usize = 120;

/// Other names for what was decided or learned, for a later search to find it by (LIB-5): one short line, never the operator's words.
pub(crate) fn normalize_names(raw: &str) -> Result<String, String> {
    let names = raw.split(',').map(str::trim).filter(|n| !n.is_empty()).collect::<Vec<_>>().join(", ");
    if names.is_empty() {
        return Err("`--also-called` must not be empty".into());
    }
    if names.chars().any(|c| c.is_control() || matches!(c, '[' | ']' | '\u{2028}' | '\u{2029}')) {
        return Err("`--also-called` cannot contain brackets, line breaks or control characters".into());
    }
    if names.chars().count() > MAX_NAMES_CHARS {
        return Err(format!("`--also-called` is longer than {MAX_NAMES_CHARS} characters"));
    }
    Ok(names)
}

/// Normalize decision words: line breaks become one space; any other control character is refused.
pub fn normalize_words(raw: &str) -> Result<String, String> {
    one_line(raw, "decision words")
}

/// A text of the operator or the agent on one line; `what` names it when it is refused.
pub(crate) fn one_line(raw: &str, what: &str) -> Result<String, String> {
    let mut trimmed = raw;
    while let Some(rest) = trimmed.strip_suffix("\r\n").or_else(|| trimmed.strip_suffix('\n')) {
        trimmed = rest;
    }
    let mut out = String::with_capacity(trimmed.len());
    let mut chars = trimmed.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\r' && chars.peek() == Some(&'\n') {
            chars.next();
            out.push(' ');
        } else if c == '\n' {
            out.push(' ');
        } else if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') {
            return Err(format!("{what} cannot contain control characters"));
        } else {
            out.push(c);
        }
    }
    if out.trim().is_empty() {
        return Err(format!("{what} must not be empty"));
    }
    Ok(out)
}

pub(crate) fn read_stdin_bounded(what: &str) -> Result<String, String> {
    let bytes = crate::wait::input(MAX_STDIN_BYTES + 1)
        .map_err(|e| format!("cannot read standard input: {e}"))?;
    if bytes.len() as u64 > MAX_STDIN_BYTES {
        return Err(format!("standard input is too large for one {what}"));
    }
    String::from_utf8(bytes).map_err(|_| "standard input is not valid UTF-8".to_string())
}

fn read_words_from_stdin() -> Result<String, String> {
    read_stdin_bounded("decision")
}

fn validate_replaces_prefix(prefix: char, replaces: &str) -> Result<(), Refused> {
    match parse_id_token(replaces) {
        Some(('W', _)) if prefix == 'D' => Err(Refused::new(
            format!("a W- id (`{replaces}`) is replaced only with --everywhere"),
            format!("run `delphi decision save '<words>' --everywhere --replaces {replaces}`"),
        )),
        Some(('D', _)) if prefix == 'W' => Err(Refused::new(
            format!("a D- id (`{replaces}`) is replaced without --everywhere"),
            format!("run `delphi decision save '<words>' --replaces {replaces}`"),
        )),
        Some((p, _)) if p == prefix => Ok(()),
        _ => Err(Refused::new(
            format!("decision `{replaces}` is not a valid id"),
            "run `delphi decision list`",
        )),
    }
}

fn find_in_force_index(lines: &[String], target_id: &str) -> Option<usize> {
    let mut in_replaced = false;
    for (idx, line) in lines.iter().enumerate() {
        if ends_section(line) {
            in_replaced = is_replaced_heading(line);
            continue;
        }
        if line.starts_with("- ") && !in_replaced && parse_bullet_line(line).0.as_deref() == Some(target_id) {
            return Some(idx);
        }
    }
    None
}

fn mark_replaced_by(line: &str, new_id: &str) -> String {
    if let Some(rest) = line.strip_prefix("- ") {
        if let Some(end) = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '-') {
            let id_part = &rest[..end];
            let tail = &rest[end..];
            if let Some(after_open) = tail.strip_prefix(" (") {
                if let Some(close) = after_open.find(')') {
                    let meta = &after_open[..close];
                    let after_close = &after_open[close..];
                    return format!("- {id_part} ({meta}, replaced by {new_id}{after_close}");
                }
            }
            if tail.starts_with(':') {
                return format!("- {id_part} (replaced by {new_id}){tail}");
            }
        }
    }
    format!("{line} (replaced by {new_id})")
}

fn format_hand_typed(line: &str, assigned_id: &str, date: Option<&str>, today: &str) -> String {
    let raw_body = line.strip_prefix("- ").unwrap_or(line).trim();
    let d = date.unwrap_or(today);
    let body = if let Some(existing_date) = date {
        let prefix_colon = format!("({existing_date}):");
        raw_body
            .strip_prefix(&prefix_colon)
            .map(str::trim)
            .unwrap_or(raw_body)
    } else {
        raw_body
    };
    let quoted = if body.len() >= 2 && body.starts_with('"') && body.ends_with('"') {
        body.to_string()
    } else {
        format!("\"{body}\"")
    };
    format!("- {assigned_id} ({d}): {quoted}")
}

fn format_saved_line(id: &str, words: &str, scope: &Scope, replaces: Option<&str>) -> String {
    let mut line = match scope {
        Scope::Everywhere => format!("Saved {id} for every project: \"{words}\""),
        Scope::Project { name, .. } => {
            format!("Saved {id} for this project ({}): \"{words}\"", crate::status::clean(name))
        }
    };
    if let Some(old) = replaces {
        line.push_str(&format!(" Replaces {old}."));
    }
    line
}

/// Write the decision and what it changes in the list, or neither (LIB-24). The list comes second: a program that is stopped between the
/// two leaves a decision with no state, which `open list` names, and never an entry of a decision that is not there.
fn write_both(path: &Path, content: &str, before: Option<&str>, list: Option<&crate::open::List>) -> Result<(), String> {
    let _whole = crate::wait::hold();
    crate::project::atomic_write(path, content.as_bytes())?;
    let Some(Err(e)) = list.map(crate::open::List::save) else { return Ok(()) };
    let back = match before {
        Some(text) => crate::project::atomic_write(path, text.as_bytes()),
        None => std::fs::remove_file(path).map_err(|e| e.to_string()),
    };
    Err(match back {
        Ok(()) => e,
        Err(undo) => format!("{e}; and {} could not be put back as it was ({undo}): take the new line out by hand", path.display()),
    })
}

/// Save one decision to `<library>/decisions.md` (`Scope::Everywhere`) or `<library>/projects/<id>/decisions.md` (`Scope::Project`), and
/// what it asks for to the project's open list.
#[allow(clippy::too_many_arguments)]
pub fn save(library_root: &Path, scope: Scope, raw_words: &str, replaces: Option<&str>, also_called: Option<&str>, decided: Option<&str>, work: &crate::open::Work) -> Result<Saved, Refused> {
    save_with(library_root, scope, raw_words, replaces, also_called, decided, work, Conditions::default())
}

/// [`save`], with the conditions written as indented lines under the entry.
#[allow(clippy::too_many_arguments)]
pub fn save_with(library_root: &Path, scope: Scope, raw_words: &str, replaces: Option<&str>, also_called: Option<&str>, decided: Option<&str>, work: &crate::open::Work, conditions: Conditions) -> Result<Saved, Refused> {
    let also = match also_called.map(normalize_names).transpose() {
        Ok(names) => names.map(|n| format!(" [also called: {n}]")).unwrap_or_default(),
        Err(e) => return Err(Refused::new(e, "pass a few short names, such as `--also-called 'live socket, WebSocket'`")),
    };
    let words = normalize_words(raw_words).map_err(|e| {
        Refused::new(e, "run `delphi decision save '<words>'` or pass `-` on standard input")
    })?;
    let condition = |value: Option<&str>, flag: &str| {
        let line = value.map(|v| one_line(v, &format!("`{flag}`"))).transpose();
        line.map(|v| v.map(|v| v.trim().to_string())).map_err(|e| Refused::new(e, format!("pass one line of text after `{flag}`, or leave it out")))
    };
    let trigger = condition(conditions.reopen_trigger, REOPEN_FLAG)?;
    let gate = condition(conditions.falsification_gate, GATE_FLAG)?;
    let under = condition_lines(trigger.as_deref(), gate.as_deref());
    let today = today();
    let decided = match decided {
        None => today.clone(),
        Some(d) if is_real_date(d) && d <= today.as_str() => d.to_string(),
        Some(_) => return Err(Refused::new("`--decided` takes the day it was decided, as YYYY-MM-DD, no later than today", "leave it out for something decided today")),
    };
    let parts = work.check(matches!(scope, Scope::Everywhere)).map_err(|e| Refused::new(e, "run `delphi decision save '<words>' [--standing | --do '<part>' ...] [--gone '<old words>']`"))?;
    // From here on the operator's words would be lost with the refusal, so it repeats them.
    let lost = |e: String, next: &str| Refused::new(format!("nothing was saved: {e}. The operator's words, to be saved again: \"{words}\""), next);
    let (prefix, target_path) = match &scope {
        Scope::Everywhere => ('W', everywhere_path(library_root)),
        Scope::Project { id, .. } => ('D', project_path(library_root, id)),
    };
    if let Some(rep) = replaces {
        validate_replaces_prefix(prefix, rep)?;
        // Pre-check before touching the library or creating any lock file so an unknown id writes nothing at all.
        let existing = list_in_force(&target_path)
            .map_err(|e| Refused::new(e, "fix or restore `decisions.md`"))?;
        if !existing.iter().any(|e| e.id.as_deref() == Some(rep)) {
            return Err(Refused::new(
                format!("decision `{rep}` is not in force"),
                "run `delphi decision list`",
            ));
        }
    }

    crate::library_ignore::ensure(library_root)
        .map_err(|e| lost(format!("cannot prepare library {}: {e}", library_root.display()), "check the library folder's permissions"))?;
    let _lock = lock(library_root, "waiting for another session to finish saving a decision").map_err(|e| lost(e, "retry `delphi decision save`"))?;

    let existing_text = match std::fs::read_to_string(&target_path) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(lost(format!("cannot read {}: {e}", target_path.display()), "check the file's permissions")),
    };

    let mut lines: Vec<String> = existing_text
        .as_deref()
        .map(|t| t.lines().map(|l| l.strip_suffix('\r').unwrap_or(l).to_string()).collect())
        .unwrap_or_default();

    let (new_id, content) = if lines.is_empty() {
        if let Some(rep) = replaces {
            return Err(Refused::new(
                format!("decision `{rep}` is not in force"),
                "run `delphi decision list`",
            ));
        }
        let id = format!("{prefix}-1");
        let entry = format!("- {id} ({decided}): \"{words}\"{also}{under}");
        (id, format!("# Decisions\n\n## In force\n{entry}\n"))
    } else {
        if let Some(rep) = replaces {
            if find_in_force_index(&lines, rep).is_none() {
                return Err(Refused::new(
                    format!("decision `{rep}` is not in force"),
                    "run `delphi decision list`",
                ));
            }
        }
        let mut next_num = highest_id(&lines, prefix) + 1;

        // First give every in-force line without an id its id and today's date, in place.
        let mut in_replaced = false;
        for line in &mut lines {
            if ends_section(line) {
                in_replaced = is_replaced_heading(line);
                continue;
            }
            if line.starts_with("- ") && !in_replaced {
                let (id, date) = parse_bullet_line(line);
                if id.is_none() {
                    let assigned = format!("{prefix}-{next_num}");
                    next_num += 1;
                    *line = format_hand_typed(line, &assigned, date.as_deref(), &today);
                }
            }
        }

        let new_id = format!("{prefix}-{next_num}");
        let new_line = match replaces {
            Some(rep) => format!("- {new_id} ({decided}, replaces {rep}): \"{words}\"{also}{under}"),
            None => format!("- {new_id} ({decided}): \"{words}\"{also}{under}"),
        };

        if let Some(rep) = replaces {
            if let Some(rep_idx) = find_in_force_index(&lines, rep) {
                let mut end = rep_idx + 1;
                while end < lines.len() && is_indented_continuation(&lines[end]) {
                    end += 1;
                }
                let mut moved: Vec<String> = lines.drain(rep_idx..end).collect();
                moved[0] = mark_replaced_by(&moved[0], &new_id);
                if let Some(r_idx) = lines.iter().position(|l| is_replaced_heading(l)) {
                    for (offset, moved_line) in moved.into_iter().enumerate() {
                        lines.insert(r_idx + 1 + offset, moved_line);
                    }
                } else {
                    if lines.last().is_some_and(|l| !l.is_empty()) {
                        lines.push(String::new());
                    }
                    lines.push("## Replaced".to_string());
                    lines.extend(moved);
                }
            }
        }

        if let Some(f_idx) = lines.iter().position(|l| is_in_force_heading(l)) {
            lines.insert(f_idx + 1, new_line);
        } else if let Some(h_idx) = lines.iter().position(|l| l.trim_start().starts_with("# ")) {
            let mut insert_at = h_idx + 1;
            if lines.get(insert_at).is_some_and(|l| l.is_empty()) {
                insert_at += 1;
            } else {
                lines.insert(insert_at, String::new());
                insert_at += 1;
            }
            lines.insert(insert_at, "## In force".to_string());
            lines.insert(insert_at + 1, new_line);
        } else {
            lines.insert(0, "# Decisions".to_string());
            lines.insert(1, String::new());
            lines.insert(2, "## In force".to_string());
            lines.insert(3, new_line);
        }

        let mut content = lines.join("\n");
        content.push('\n');
        (new_id, content)
    };

    if let Some(parent) = target_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| lost(format!("cannot create {}: {e}", parent.display()), "check the library folder's permissions"))?;
    }
    let mend = "check the library folder and `open.md` in the project's section, then save it again";
    let followed = match &scope {
        Scope::Project { id, .. } => Some(crate::open::follow(library_root, id, &new_id, &decided, &words, replaces, work, &parts).map_err(|e| lost(e, mend))?),
        Scope::Everywhere => None,
    };
    write_both(&target_path, &content, existing_text.as_deref(), followed.as_ref().map(|f| &f.list)).map_err(|e| lost(e, mend))?;
    let state = if work.standing || followed.is_none() { "standing" } else { "open" };

    let mut line = format_saved_line(&new_id, &words, &scope, replaces);
    line.push_str(&also);
    line.push_str(&format!(" State: {state}."));
    let (made, closed) = followed.map(|f| (f.made, f.closed)).unwrap_or_default();
    Ok(Saved {
        id: new_id,
        date: decided,
        words,
        scope,
        replaces: replaces.map(String::from),
        path: target_path,
        line,
        state,
        made,
        closed,
    })
}

fn display_list_entry(entry: &Entry) -> String {
    if entry.id.is_none() {
        let under = condition_lines(entry.reopen_trigger.as_deref(), entry.falsification_gate.as_deref());
        format!("{}{NO_ID_SUFFIX}{under}", entry.line)
    } else {
        entry.whole()
    }
}

/// Format `decision list` output: opens with `BLOCK_HEADER`, has no size limit, omits empty parts, and prints nothing when all are empty.
pub fn format_list(library: &Library, place: &Place) -> Result<ListOutput, String> {
    let ev_path = everywhere_path(&library.root);
    let everywhere = list_in_force(&ev_path)?;
    let (project_info, project, ruled_out) = match place {
        Place::Known { id, name, .. } => {
            let p_path = project_path(&library.root, id);
            let entries = list_in_force(&p_path)?;
            let ruled = crate::index_note::ruled_out(library);
            (Some((crate::status::clean(name), p_path)), entries, ruled)
        }
        _ => (None, Vec::new(), Vec::new()),
    };

    let mut text = String::new();
    if !everywhere.is_empty() || !project.is_empty() || !ruled_out.is_empty() {
        text.push_str(BLOCK_HEADER);
        text.push('\n');
        if !everywhere.is_empty() {
            text.push_str(&format!("Every project ({}):\n", ev_path.display()));
            for e in &everywhere {
                text.push_str(&display_list_entry(e));
                text.push('\n');
            }
        }
        if !project.is_empty() {
            if let Some((name, p_path)) = &project_info {
                text.push_str(&format!("This project, {name} ({}):\n", p_path.display()));
                for e in &project {
                    text.push_str(&display_list_entry(e));
                    text.push('\n');
                }
            }
        }
        if !ruled_out.is_empty() {
            text.push_str("Ruled out here (from findings):\n");
            for item in &ruled_out {
                text.push_str(&format!("- {} ({})\n", item.text, item.path));
            }
        }
    }

    let data = json!({
        "everywhere_path": ev_path,
        "everywhere": everywhere.iter().map(Entry::data).collect::<Vec<_>>(),
        "project_path": project_info.as_ref().map(|(_, p)| p),
        "project": project.iter().map(Entry::data).collect::<Vec<_>>(),
        "ruled_out": ruled_out.iter().map(|r| json!({"text": r.text, "path": r.path})).collect::<Vec<_>>(),
    });
    Ok(ListOutput { text, everywhere, project, ruled_out, data })
}

struct BlockList {
    heading: &'static str,
    entries: Vec<String>,
    more_path: String,
}

impl BlockList {
    fn first(&self, n: usize) -> &[String] {
        &self.entries[..n]
    }
}

/// The lists under `header`, `taken` entries of each after skipping `skip`, and one line for what is left.
fn render_block(header: &str, lists: &[BlockList; 3], skip: [usize; 3], taken: [usize; 3], left_line: impl Fn(usize, &str) -> String) -> String {
    let mut out = String::from(header);
    let (mut left, mut paths) = (0usize, Vec::new());
    for (i, list) in lists.iter().enumerate() {
        if taken[i] > 0 {
            out.push('\n');
            out.push_str(list.heading);
        }
        for entry in &list.first(skip[i] + taken[i])[skip[i]..] {
            out.push('\n');
            out.push_str(entry);
        }
        let more = list.entries.len() - skip[i] - taken[i];
        if more > 0 {
            left += more;
            paths.push(list.more_path.as_str());
        }
    }
    if left > 0 {
        out.push('\n');
        out.push_str(&left_line(left, &paths.join(", ")));
    }
    out
}

fn not_shown(n: usize, paths: &str) -> String {
    format!("{n} more, not shown: run `delphi decision list` before you start work. Files: {paths}")
}

fn follows(n: usize, paths: &str) -> String {
    format!("{n} more follow in Delphi's next text. Files: {paths}")
}

/// What a text opens with when some decisions are in no text. A small model passed over the same words at the end of the block
/// (`plan/compare/round6`).
pub fn unseen_line(n: usize) -> String {
    format!("Before any work, run `delphi decision list` and read it: {n} of the operator's recorded decisions are not in this text, and one of them may govern what you are asked.\n\n")
}

fn block_lists(library: &Library, place: &Place) -> [BlockList; 3] {
    let ev_path = everywhere_path(&library.root);
    // A list that cannot be read is said to be so: silence would read as "nothing decided".
    let entries = |path: &Path| match list_in_force(path) {
        Ok(found) => found.iter().map(Entry::whole).collect(),
        Err(e) => vec![format!("- these decisions could not be read ({}); tell the operator before you go on", crate::status::clean(&e))],
    };
    let (project, project_more_path, ruled_out, ruled_more_path) = match place {
        Place::Known { id, .. } => {
            let p_path = project_path(&library.root, id);
            let proj = entries(&p_path);
            let ruled = crate::index_note::ruled_out(library).into_iter().map(|r| format!("- {} ({})", r.text, r.path)).collect();
            let findings_dir = format!("{}/", library.root.join("projects").join(id).join("findings").display());
            (proj, p_path.display().to_string(), ruled, findings_dir)
        }
        _ => (Vec::new(), String::new(), Vec::new(), String::new()),
    };
    [
        BlockList { heading: "Every project:", entries: entries(&ev_path), more_path: ev_path.display().to_string() },
        BlockList { heading: "This project:", entries: project, more_path: project_more_path },
        BlockList { heading: "Ruled out here (from findings):", entries: ruled_out, more_path: ruled_more_path },
    ]
}

/// How many entries of each list fit, taken in turn, newest first, whole. The line for what is left is in every candidate.
fn fit(lists: &[BlockList; 3], skip: [usize; 3], render: impl Fn([usize; 3]) -> usize, max: usize) -> [usize; 3] {
    fit_and_next(lists, skip, render, max).0
}

/// [`fit`], and the smallest `max` above this one at which the answer may differ.
fn fit_and_next(lists: &[BlockList; 3], skip: [usize; 3], render: impl Fn([usize; 3]) -> usize, max: usize) -> ([usize; 3], usize) {
    let left = [0, 1, 2].map(|i| lists[i].entries.len() - skip[i]);
    let mut next = render(left);
    if next <= max {
        return (left, usize::MAX);
    }
    let mut taken = [0usize; 3];
    let mut stopped = left.map(|n| n == 0);
    while !stopped.iter().all(|&s| s) {
        for i in 0..3 {
            if stopped[i] {
                continue;
            }
            let mut candidate = taken;
            candidate[i] += 1;
            let size = render(candidate);
            if size <= max {
                taken = candidate;
                stopped[i] = taken[i] >= left[i];
            } else {
                next = next.min(size);
                stopped[i] = true;
            }
        }
    }
    (taken, next)
}

/// Build the session-start decisions/ruled-out block, at most 7,000 bytes and no more than `room`, so the whole text stays under the 10,000 characters Claude Code passes on uncut (HOST-15, LIB-21, LIB-22),
/// and how many entries the session is not given. With a `second` text to come ([`session_rest`]) that is none: what is left is said there.
/// Returns `None` when there is nothing to show.
pub fn session_block(library: &Library, place: &Place, room: usize, second: bool) -> Option<(String, usize)> {
    let lists = block_lists(library, place);
    if lists.iter().all(|l| l.entries.is_empty()) {
        return None;
    }
    let line = if second { follows } else { not_shown };
    let render = |taken| render_block(BLOCK_HEADER, &lists, [0; 3], taken, line);
    let taken = fit(&lists, [0; 3], |t| render(t).len(), MAX_BLOCK_BYTES.min(room));
    let left = lists.iter().map(|l| l.entries.len()).sum::<usize>() - taken.iter().sum::<usize>();
    Some((render(taken), if second { 0 } else { left }))
}

/// The second session-start text: the entries the block left out, at most `max` bytes. The block had one of `rooms`, and with more room it
/// may take a long entry and then fewer short ones; so only what it holds in every room is left out here. What both then hold is said
/// twice, never lost. `None` when the block held everything.
pub fn session_rest(library: &Library, place: &Place, rooms: std::ops::RangeInclusive<usize>, max: usize) -> Option<String> {
    let lists = block_lists(library, place);
    let block = |taken| render_block(BLOCK_HEADER, &lists, [0; 3], taken, follows).len();
    let (mut room, most) = (MAX_BLOCK_BYTES.min(*rooms.start()), MAX_BLOCK_BYTES.min(*rooms.end()));
    let mut skip = [usize::MAX; 3];
    while room <= most {
        let (taken, next) = fit_and_next(&lists, [0; 3], block, room);
        skip = [0, 1, 2].map(|i| skip[i].min(taken[i]));
        room = next;
    }
    let rest = lists.iter().map(|l| l.entries.len()).sum::<usize>() - skip.iter().sum::<usize>();
    if rest == 0 {
        return None;
    }
    let render = |taken| render_block(REST_HEADER, &lists, skip, taken, not_shown);
    let taken = fit(&lists, skip, |t| render(t).len(), max.saturating_sub(unseen_line(rest).len()));
    let unseen = rest - taken.iter().sum::<usize>();
    Some(format!("{}{}", if unseen > 0 { unseen_line(unseen) } else { String::new() }, render(taken)))
}

/// CLI handler for `delphi decision save|list`.
pub fn run(ctx: &Ctx) -> Outcome {
    match ctx.args.first().map(String::as_str) {
        Some("save") => run_save(ctx),
        Some("list") => run_list(ctx),
        _ => fail(
            2,
            "unknown decision command",
            "run `delphi decision save '<words>'` or `delphi decision list`",
        ),
    }
}

fn run_save(ctx: &Ctx) -> Outcome {
    let mut args = Vec::new();
    let mut conditions = Conditions::default();
    let mut given = ctx.args.iter();
    while let Some(arg) = given.next() {
        let slot = match arg.as_str() {
            REOPEN_FLAG => &mut conditions.reopen_trigger,
            GATE_FLAG => &mut conditions.falsification_gate,
            _ => {
                args.push(arg);
                continue;
            }
        };
        let Some(value) = given.next() else {
            return fail(2, format!("{arg} needs a value"), "run `delphi decision save '<words>'`");
        };
        *slot = Some(value.as_str());
    }
    if args.len() < 2 {
        return fail(
            2,
            "no decision words given",
            "run `delphi decision save '<words>'` or pass `-` on standard input",
        );
    }
    if args.len() > 2 {
        return fail(
            2,
            "decision save takes one text argument or `-` for standard input",
            "run `delphi decision save '<words>'` or pass `-` on standard input",
        );
    }
    let raw_words = if args[1] == "-" {
        match read_words_from_stdin() {
            Ok(w) => w,
            Err(e) => return fail(2, e, "pass UTF-8 decision words on standard input"),
        }
    } else {
        args[1].clone()
    };

    let folder = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let (lib, place) = match crate::cli::library_and_place(ctx, &folder) {
        Ok(pair) => pair,
        Err(e) => return fail(2, e, "configure the library or fix `.local/projects.toml`"),
    };
    if place.is_unsettled() {
        return fail(2, place.status_line(), place.next());
    }
    let scope = if ctx.everywhere {
        Scope::Everywhere
    } else {
        match &place {
            Place::Known { id, name, .. } => Scope::Project { id: id.clone(), name: name.clone() },
            // Kept in `unfiled` it would be shown to no session, so it is not taken and lost.
            _ => return fail(2, "nothing saved: this folder has no project for a decision to belong to", "run `delphi project start` here and save it again, or add `--everywhere` if it holds for all the operator's work"),
        }
    };

    // Before the save: an error after it would have an agent save the same words twice.
    if let Err(e) = crate::project::settle(&lib.root, &place) {
        return fail(2, format!("nothing was saved: {e}. The operator's words, to be saved again: \"{}\"", raw_words.trim_end()), crate::open::SETTLE);
    }
    match save_with(&lib.root, scope, &raw_words, ctx.replaces.as_deref(), ctx.also_called.as_deref(), ctx.decided.as_deref(), &crate::open::Work { standing: ctx.standing, parts: &ctx.parts, gone: &ctx.gone }, conditions) {
        Ok(saved) => {
            let mut text = format!("{}\n", saved.line);
            text.push_str(&crate::open::saved_text(&saved, ctx.parts.is_empty()));
            if let Some(note) = crate::index_note::refresh_note(&lib, &place) {
                text.push_str(&note);
                text.push('\n');
            }
            // The dashboard shows the list, which this save may have changed. It is a copy: the next `open list` makes one that is behind.
            let _ = crate::review::refresh(ctx, &lib, &place, false);
            text.push_str(&skill_offer(&lib.root, &saved.path, &saved.words));
            let (proj_id, proj_name) = match &saved.scope {
                Scope::Everywhere => (None, None),
                Scope::Project { id, name } => (Some(id.as_str()), Some(name.as_str())),
            };
            Outcome {
                code: 0,
                text,
                verdict: format!("saved {}", saved.id),
                next: "tell the operator that line".into(),
                data: json!({
                    "id": saved.id,
                    "date": saved.date,
                    "words": saved.words,
                    "everywhere": matches!(saved.scope, Scope::Everywhere),
                    "project": proj_id,
                    "project_name": proj_name,
                    "replaces": saved.replaces,
                    "path": saved.path,
                    "line": saved.line,
                    "state": saved.state,
                    "entries": saved.made.iter().map(|e| &e.id).collect::<Vec<_>>(),
                    "closed_as_replaced": saved.closed.iter().map(|e| json!({"id": e.id, "request": e.request})).collect::<Vec<_>>(),
                }),
                word: None,
                exact: false,
            }
        }
        Err(r) => fail(2, r.detail, r.next),
    }
}

/// What a decision may be about: the neighbouring pairs among its first five words that carry meaning, lower case.
fn subjects(words: &str) -> Vec<String> {
    const PLAIN: &[&str] = &["a", "all", "always", "an", "and", "any", "at", "before", "do", "each", "every", "for", "from", "i", "if", "in", "is", "it", "keep", "make", "must", "my", "never", "no", "not", "now", "on", "only", "our", "please", "should", "that", "the", "their", "this", "to", "use", "we", "when", "with", "you", "your"];
    // A word with an apostrophe is one word; a short form such as "don't", "we've" or "that's" says nothing of the subject.
    let plain = |w: &str| {
        let common = |w: &str| PLAIN.contains(&w) || crate::skill_find::SENTENCE_WORDS.split_whitespace().any(|c| c == w);
        PLAIN.contains(&w) || w.strip_suffix("'s").is_some_and(common) || ["n't", "'m", "'re", "'ve", "'ll", "'d"].iter().any(|end| w.ends_with(end))
    };
    let lower = words.to_lowercase().replace('\u{2019}', "'");
    let split = lower.split(|c: char| !c.is_alphanumeric() && c != '\'').map(|w| w.trim_matches('\''));
    let found: Vec<&str> = split.filter(|w| !w.is_empty() && !plain(w)).take(5).collect();
    found.windows(2).map(|pair| pair.join(" ")).collect()
}

/// When a third decision (then a sixth, a ninth) opens on one subject, a way of working is written down in pieces, and the session
/// is told to offer a skill (SKILL-17). Told only at a session's start, no session offered one (`plan/compare/round7`).
fn skill_offer(library: &Path, list: &Path, words: &str) -> String {
    let entries: Vec<(Option<String>, Vec<String>)> = list_in_force(list).unwrap_or_default().into_iter().map(|e| (e.id, e.line.split_once('"').map(|(_, w)| subjects(w)).unwrap_or_default())).collect();
    let on = |about: &String| entries.iter().filter(|(_, s)| s.contains(about)).filter_map(|(id, _)| id.clone()).collect::<Vec<_>>();
    let Some((about, ids)) = subjects(words).into_iter().map(|about| { let ids = on(&about); (about, ids) }).find(|(_, ids)| !ids.is_empty() && ids.len() % 3 == 0) else { return String::new() };
    let place = library.join(".local/user/skills");
    format!("{} decisions are now about \"{about}\": {}. If they describe one way of working, offer the operator to draft one skill from them, for {}/<name>/SKILL.md. Write nothing before their yes.\n", ids.len(), ids.join(", "), place.display())
}

/// Claude Code cuts a command's output at 30,000 characters and tells the session nothing; a small model then works from a list
/// it takes for whole (`plan/compare/round6`).
pub(crate) const PART_CHARS: usize = 24_000;

const MAX_RULES_BYTES: u64 = 20 * 1024 * 1024;

fn has_gov5_rule(text: &str) -> bool {
    let mut fence = crate::md_links::Fence::default();
    text.trim_start_matches('\u{feff}').lines().any(|line| !fence.holds(line) && crate::spec::opening(line).is_some())
}

fn unreadable_rules_line(path: &Path, reason: &str) -> String {
    let path_clean = crate::status::clean(&path.display().to_string());
    let reason_clean = crate::status::cut(&crate::status::clean(reason), MAX_RULES_REASON_BYTES);
    format!("This project's rules cannot be read ({path_clean}: {reason_clean}); tell the operator before you go on.")
}

/// The one line on where a project's `spec/CORE.md` rules file is, or that it cannot be read (HOST-15, LIB-21).
/// Looks at `spec/CORE.md` only: in the project's folder; in a git worktree borrowing its main checkout's project file,
/// in the worktree's own root; in a repository inside the project's folder, in its root first, then in the project's folder;
/// with no project, in the git root, else in `cwd`.
pub fn rules_line(cwd: &Path, place: Option<&Place>) -> Option<String> {
    let cwd_real = cwd.canonicalize().unwrap_or_else(|_| cwd.to_path_buf());
    let roots = match place.and_then(Place::folder) {
        Some(proj_folder) => {
            let proj_real = proj_folder.canonicalize().unwrap_or_else(|_| proj_folder.to_path_buf());
            match crate::project::git_info(&cwd_real) {
                Ok(g) if g.main_root.as_deref().is_some_and(|m| crate::project::same_path(m, &proj_real)) => vec![g.root],
                Ok(g) if g.root != proj_real && g.root.starts_with(&proj_real) => vec![g.root, proj_real],
                _ => vec![proj_real],
            }
        }
        None => vec![crate::project::git_root(&cwd_real).unwrap_or_else(|| cwd_real.clone())],
    };
    roots.iter().find_map(|root| rules_line_of(root, &cwd_real))
}

/// The line for the file in this one folder; nothing when it is not there or holds no rule, so that the next folder is asked.
fn rules_line_of(root: &Path, cwd_real: &Path) -> Option<String> {
    if std::fs::symlink_metadata(root.join("spec")).is_ok_and(|m| !m.is_dir() && !m.file_type().is_symlink()) {
        return None;
    }
    let path = root.join(crate::spec::SOURCE);
    // Reading a pipe or a device would hold up the start of every session here, and so would a huge file.
    let ordinary = |m: std::fs::Metadata| match m {
        m if !m.is_file() => Err(std::io::Error::other("it is not an ordinary file")),
        m if m.len() > MAX_RULES_BYTES => Err(std::io::Error::other("it is over 20 MB")),
        _ => std::fs::read_to_string(&path),
    };
    let text = match std::fs::metadata(&path).and_then(ordinary) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && std::fs::symlink_metadata(&path).is_err() => return None,
        Err(e) => return Some(unreadable_rules_line(&path, &e.to_string())),
    };
    if !has_gov5_rule(&text) {
        return None;
    }
    if cwd_real == root {
        Some(RULES_LINE_SHORT.to_string())
    } else {
        Some(format!(
            "Rules that may bear on your work are a plain file: {}. Search it before you act.",
            crate::status::clean(&path.display().to_string())
        ))
    }
}

/// `text` in parts of whole lines, each headed by the list's own heading that it continues.
fn parts(text: &str) -> Vec<String> {
    let condition = |line: &str| {
        line.starts_with([' ', '\t']) && [REOPEN_TRIGGER, FALSIFICATION_GATE].iter().any(|label| line.trim_start().starts_with(label))
    };
    let mut parts = vec![String::new()];
    let mut heading = "";
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        // A line and the conditions under it go into one part.
        let mut whole = format!("{line}\n");
        while let Some(under) = lines.next_if(|l| condition(l)) {
            whole.push_str(under);
            whole.push('\n');
        }
        if parts.last().is_some_and(|p| !p.is_empty() && p.chars().count() + whole.chars().count() > PART_CHARS) {
            parts.push(if line.starts_with("- ") && !heading.is_empty() { format!("{heading}\n") } else { String::new() });
        }
        if !line.starts_with("- ") && !line.starts_with(' ') {
            heading = line;
        }
        parts.last_mut().unwrap().push_str(&whole);
    }
    parts
}

fn run_list(ctx: &Ctx) -> Outcome {
    let part = match ctx.args.get(1).map(|n| n.parse::<usize>()) {
        None => 1,
        Some(Ok(n)) if n > 0 && ctx.args.len() == 2 => n,
        _ => return fail(2, "decision list takes only the number of a part", "run `delphi decision list`"),
    };
    let folder = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let lib_place = match crate::cli::library_and_place(ctx, &folder) {
        Ok(pair) => Some(pair),
        Err(e) if e == crate::cli::NO_LIBRARY => None,
        Err(e) => return fail(2, e, "configure the library or fix `.local/projects.toml`"),
    };
    let Some((lib, place)) = lib_place else {
        if part > 1 {
            return fail(2, "the list has 1 part(s)", "run `delphi decision list`");
        }
        let rules = rules_line(&folder, None);
        let (text, next) = match &rules {
            Some(line) => (format!("{BLOCK_HEADER}\n{line}\n"), "paste stdout into any worker's prompt".into()),
            None => (String::new(), "run `delphi decision save '<words>'` when the operator decides something".into()),
        };
        let data = json!({
            "everywhere_path": Value::Null,
            "everywhere": [],
            "project_path": Value::Null,
            "project": [],
            "ruled_out": [],
            "organisation": Value::Null,
            "rules": rules,
        });
        return Outcome {
            code: 0,
            text,
            verdict: "0 for every project, 0 for this project, 0 ruled out".into(),
            next,
            data,
            word: None,
            exact: true,
        };
    };
    match format_list(&lib, &place) {
        Ok(mut list) => {
            let organisation = crate::organisation::applying(&lib.root, crate::cli::release(ctx).ok().map(|r| r.dir), &place);
            let theirs = organisation.list_text();
            let rules = rules_line(&folder, Some(&place));
            if list.text.is_empty() && rules.is_some() {
                list.text.push_str(BLOCK_HEADER);
                list.text.push('\n');
            }
            if !theirs.is_empty() {
                if !list.text.is_empty() {
                    list.text.push('\n');
                }
                list.text.push_str(&theirs);
            }
            if let Some(line) = &rules {
                list.text.push_str(line);
                list.text.push('\n');
            }
            list.data["organisation"] = organisation.data();
            list.data["rules"] = json!(rules);
            let whole = parts(&list.text);
            if part > whole.len() {
                return fail(2, format!("the list has {} part(s)", whole.len()), "run `delphi decision list`");
            }
            let next = if list.text.is_empty() {
                "run `delphi decision save '<words>'` when the operator decides something".into()
            } else if part < whole.len() {
                format!("run `delphi decision list {}`", part + 1)
            } else {
                "paste stdout into any worker's prompt".into()
            };
            if whole.len() > 1 {
                let more = if part < whole.len() { format!(" Not all of them: run `delphi decision list {}` as well, before any work.", part + 1) } else { String::new() };
                let line = format!("Part {part} of {} of the decisions.{more}", whole.len());
                list.text = format!("{line}\n{}{line}\n", whole[part - 1]);
            }
            Outcome {
                code: 0,
                text: list.text,
                verdict: format!(
                    "{} for every project, {} for this project, {} ruled out{}",
                    list.everywhere.len(),
                    list.project.len(),
                    list.ruled_out.len(),
                    organisation.count().map(|n| format!(", {n} of an organisation's")).unwrap_or_default()
                ),
                next,
                data: list.data,
                word: None,
                exact: true,
            }
        }
        Err(e) => fail(2, e, "fix or restore `decisions.md`"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lib_21_normalize_words_turns_line_breaks_to_space_and_refuses_other_controls() {
        assert_eq!(normalize_words("Lead with bullets.\n").unwrap(), "Lead with bullets.");
        assert_eq!(normalize_words("Line one\nLine two\r\nLine three\r\n").unwrap(), "Line one Line two Line three");
        assert_eq!(
            normalize_words("Say \"hi\", don't pay $500, run `ls`.\n").unwrap(),
            "Say \"hi\", don't pay $500, run `ls`."
        );
        assert!(normalize_words("bad\ttab").is_err());
        assert!(normalize_words("bad\x07bell").is_err());
        assert!(normalize_words("bad\rcarriage").is_err());
        assert!(normalize_words("   \n").is_err());
    }

    // What only a disk that fails between the two files can show.
    #[test]
    fn lib_24_a_list_that_cannot_be_written_takes_the_decision_back() {
        let t = tempfile::tempdir().unwrap();
        let path = t.path().join(FILE);
        // The list's folder cannot be made where a file stands.
        std::fs::write(t.path().join("projects"), "").unwrap();
        let whole = tempfile::tempdir().unwrap();
        let mut list = crate::open::List::read(whole.path(), "p").unwrap();
        list.move_to(t.path().join("projects/p/open.md"));
        assert!(write_both(&path, "new", None, Some(&list)).is_err());
        assert!(!path.exists());
        std::fs::write(&path, "old").unwrap();
        assert!(write_both(&path, "new", Some("old"), Some(&list)).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");
    }

    #[test]
    fn lib_21_sort_newest_puts_undated_first_then_date_desc_then_file_order() {
        let text = "# Decisions\n\n## In force\n\
            - D-3 (2026-12-20): \"Older top\"\n\
            - D-2 (2026-12-25): \"Newer middle\"\n\
            - Hand-typed without date\n\
            - D-1 (2026-12-25): \"Newer bottom\"\n\
            \n## Replaced\n\
            - D-0 (2026-12-26, replaced by D-2): \"Must not appear\"\n";
        let entries = parse_in_force_text(text);
        let lines: Vec<&str> = entries.iter().map(|e| e.line.as_str()).collect();
        assert_eq!(
            lines,
            vec![
                "- Hand-typed without date",
                "- D-2 (2026-12-25): \"Newer middle\"",
                "- D-1 (2026-12-25): \"Newer bottom\"",
                "- D-3 (2026-12-20): \"Older top\"",
            ]
        );
    }

    #[test]
    fn lib_21_mark_replaced_by_handles_existing_metadata_and_plain_id() {
        assert_eq!(
            mark_replaced_by("- W-1 (2026-12-20): \"Old\"", "W-3"),
            "- W-1 (2026-12-20, replaced by W-3): \"Old\""
        );
        assert_eq!(
            mark_replaced_by("- W-2 (2026-12-22, replaces W-1): \"Mid\"", "W-3"),
            "- W-2 (2026-12-22, replaces W-1, replaced by W-3): \"Mid\""
        );
        assert_eq!(
            mark_replaced_by("- W-1: Hand id", "W-2"),
            "- W-1 (replaced by W-2): Hand id"
        );
    }

    fn saved_and_read_back(conditions: Conditions) -> (String, Entry) {
        let t = tempfile::tempdir().unwrap();
        let work = crate::open::Work { standing: false, parts: &[], gone: &[] };
        let saved = save_with(t.path(), Scope::Everywhere, "Ship weekly.", None, None, None, &work, conditions).unwrap();
        // A later save rewrites the file and must leave the first entry's lines as they are.
        save(t.path(), Scope::Everywhere, "Keep notes.", None, None, None, &work).unwrap();
        let entry = list_in_force(&saved.path).unwrap().into_iter().find(|e| e.id.as_deref() == Some("W-1")).unwrap();
        (std::fs::read_to_string(&saved.path).unwrap(), entry)
    }

    #[test]
    fn d_130_conditions_are_saved_under_the_entry_and_read_back() {
        let (text, entry) = saved_and_read_back(Conditions { reopen_trigger: Some("a second team joins"), falsification_gate: Some("two releases slip") });
        let under = "\n    reopen trigger: a second team joins\n    falsification gate: two releases slip";
        assert!(text.contains(&format!("{}{under}\n", entry.line)), "{text}");
        assert_eq!(entry.reopen_trigger.as_deref(), Some("a second team joins"));
        assert_eq!(entry.falsification_gate.as_deref(), Some("two releases slip"));
        assert_eq!(display_list_entry(&entry), format!("{}{under}", entry.line));
        assert_eq!(words(&entry.line), "Ship weekly.");
        assert!(in_force_only(&text).contains(under));
    }

    #[test]
    fn d_130_a_decision_without_conditions_stays_one_line() {
        let (text, entry) = saved_and_read_back(Conditions::default());
        assert!(!text.contains(REOPEN_TRIGGER) && !text.contains(FALSIFICATION_GATE), "{text}");
        assert_eq!((entry.reopen_trigger.as_deref(), entry.falsification_gate.as_deref()), (None, None));
        assert_eq!(display_list_entry(&entry), entry.line);
    }

    #[test]
    fn a_part_never_parts_a_decision_from_its_conditions() {
        let entry = "- D-1 (2026-01-01): x\n    reopen trigger: a\n    falsification gate: b\n";
        let filler = "y".repeat(PART_CHARS - 40);
        let whole = parts(&format!("Heading\n- {filler}\n{entry}"));
        assert_eq!(whole.len(), 2);
        assert_eq!(whole[1], format!("Heading\n{entry}"));
    }
}
