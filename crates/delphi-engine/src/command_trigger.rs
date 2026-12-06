//! Skills and lessons delivered when a matching command is about to run (spec 106 §15, amendment 106-A7, C2).
//!
//! The host's `PreToolUse` hook for its shell tool hands Delphi the command line it is about to run. This module cuts that line into
//! simple commands with a small tokenizer (single quotes, double quotes, backslashes, `$(…)`, backticks and heredocs), takes the first
//! words of each after a closed list of normalisations, and compares them, by equality, with the command triggers of the ratified
//! skills (`load_when.commands`) and of the adopted role's ratified lessons (`Commands:` lines). Only the command line is read: never the
//! prompt, the model's text or a file. A heredoc body, a part that starts with `$(`, a backtick, `(` or `{`, a part with an unbalanced
//! quote and a line over 16 KiB match nothing; in doubt nothing is delivered.
//!
//! What is delivered is ratified text, printed plain under a fixed line that names the skill and the section and says it grants
//! nothing. The trigger table is cached at `$DELPHI_HOME/cache/command-triggers.json`, keyed by the hashes of the lock files the skills
//! and lessons are checked against; the cache holds triggers only, never text, so a changed cache can at most pick another ratified
//! section. Nothing here can allow, deny, ask, rewrite or stop a command (§15.4 item 5): the hook's output is context only.

use crate::mcp_packs::Packs;
use crate::skill_index::{CommandTrigger, COMMAND_PROGRAMS};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// A command line longer than this matches nothing (§15.3 item 3).
pub const MAX_LINE: usize = 16 * 1024;
/// The most the hook prints, in bytes (§15.4 item 2).
pub const MAX_OUTPUT: usize = 10 * 1024;
/// The most one delivered section may be, in bytes (J5's bound, §14.6); a longer one is not delivered.
pub const MAX_SECTION: usize = 8 * 1024;
/// At most this many skills per command (§15.4 item 2).
pub const MAX_SKILLS: usize = 2;
/// At most this many lessons per command.
pub const MAX_LESSONS: usize = 4;
/// The section delivered for a trigger that names none.
pub const WHEN_TO_USE: &str = "When to use";
/// The role whose lessons are delivered when the session has adopted none: the shipped command triggers are all the builder's (OD-A7-5).
pub const DEFAULT_ROLE: &str = "builder";
/// Wrappers taken off before the program (§15.3 item 2).
const WRAPPERS: [&str; 5] = ["env", "nice", "time", "command", "nohup"];

// ---- The tokenizer ----

/// Index just past the closing `"` of a double-quoted string whose content starts at `i`.
fn close_dquote(c: &[char], mut i: usize) -> Option<usize> {
    while i < c.len() {
        match c[i] {
            '\\' => i += 2,
            '"' => return Some(i + 1),
            '$' if c.get(i + 1) == Some(&'(') => i = close_subst(c, i + 2)?,
            '`' => i = close_backtick(c, i + 1)?,
            _ => i += 1,
        }
    }
    None
}

/// Index just past the closing backtick of a substitution whose content starts at `i`.
fn close_backtick(c: &[char], mut i: usize) -> Option<usize> {
    while i < c.len() {
        match c[i] {
            '\\' => i += 2,
            '`' => return Some(i + 1),
            _ => i += 1,
        }
    }
    None
}

/// Index just past the closing `'` of a single-quoted string whose content starts at `i`.
fn close_squote(c: &[char], i: usize) -> Option<usize> {
    c.get(i..)?.iter().position(|&x| x == '\'').map(|p| i + p + 1)
}

/// Is a heredoc operator (`<<`, `<<-`, never the here-string `<<<`) at `i`?
fn heredoc_at(c: &[char], i: usize) -> bool {
    c.get(i) == Some(&'<') && c.get(i + 1) == Some(&'<') && c.get(i + 2) != Some(&'<') && (i == 0 || c[i - 1] != '<')
}

/// The delimiter of the heredoc operator at `i` (quotes and backslashes removed), whether its body's lines lose leading tabs, and the
/// index after the delimiter word.
fn heredoc_delim(c: &[char], i: usize) -> Option<(String, bool, usize)> {
    let mut j = i + 2;
    let strip = c.get(j) == Some(&'-');
    if strip {
        j += 1;
    }
    while matches!(c.get(j), Some(' ' | '\t')) {
        j += 1;
    }
    let mut d = String::new();
    while let Some(&x) = c.get(j) {
        if x.is_whitespace() || ";|&<>()".contains(x) {
            break;
        }
        if x != '\'' && x != '"' && x != '\\' {
            d.push(x);
        }
        j += 1;
    }
    (!d.is_empty()).then_some((d, strip, j))
}

/// Skip a heredoc body that starts at the line beginning at `i`: the index after its delimiter line, or `None` when it never ends.
fn skip_body(c: &[char], mut i: usize, delim: &str, strip: bool) -> Option<usize> {
    while i < c.len() {
        let end = c[i..].iter().position(|&x| x == '\n').map_or(c.len(), |p| i + p);
        let line: String = c[i..end].iter().collect();
        let line = if strip { line.trim_start_matches('\t') } else { line.as_str() };
        if line == delim {
            return Some((end + 1).min(c.len()));
        }
        i = end + 1;
    }
    None
}

/// Index just past the `)` that closes a `$(` whose content starts at `i`: quotes, nested substitutions and heredocs inside it are
/// honoured, so a heredoc body in a substitution is never cut.
fn close_subst(c: &[char], mut i: usize) -> Option<usize> {
    let mut depth = 1usize;
    let mut pending: Vec<(String, bool)> = Vec::new();
    while i < c.len() {
        match c[i] {
            '\\' => i += 2,
            '\'' => i = close_squote(c, i + 1)?,
            '"' => i = close_dquote(c, i + 1)?,
            '`' => i = close_backtick(c, i + 1)?,
            '$' if c.get(i + 1) == Some(&'(') => i = close_subst(c, i + 2)?,
            '(' => {
                depth += 1;
                i += 1;
            }
            ')' => {
                depth -= 1;
                i += 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            '<' if heredoc_at(c, i) => {
                let (d, s, j) = heredoc_delim(c, i)?;
                pending.push((d, s));
                i = j;
            }
            '\n' => {
                i += 1;
                for (d, s) in std::mem::take(&mut pending) {
                    i = skip_body(c, i, &d, s)?;
                }
            }
            _ => i += 1,
        }
    }
    None
}

/// The text of a double-quoted string's content, with the backslash escapes the shell honours there removed.
fn unquote_double(s: &[char]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < s.len() {
        if s[i] == '\\' && matches!(s.get(i + 1), Some('$' | '`' | '"' | '\\' | '\n')) {
            if s[i + 1] != '\n' {
                out.push(s[i + 1]);
            }
            i += 2;
        } else {
            out.push(s[i]);
            i += 1;
        }
    }
    out
}

#[derive(Default)]
struct Tok {
    out: Vec<Vec<String>>,
    words: Vec<String>,
    word: String,
    started: bool,
    poisoned: bool,
}

impl Tok {
    fn end_word(&mut self) {
        if self.started {
            self.words.push(std::mem::take(&mut self.word));
            self.started = false;
        }
    }
    fn end_part(&mut self) {
        self.end_word();
        let words = std::mem::take(&mut self.words);
        if !self.poisoned && !words.is_empty() {
            self.out.push(words);
        }
        self.poisoned = false;
    }
    /// A part whose first word starts with `$(`, a backtick, `(` or `{` matches nothing (§15.3 item 3).
    fn first(&mut self, ch: char, next: Option<char>) {
        if self.words.is_empty() && !self.started && (matches!(ch, '(' | '{' | '`') || (ch == '$' && next == Some('('))) {
            self.poisoned = true;
        }
    }
    fn push(&mut self, s: &str) {
        self.word.push_str(s);
        self.started = true;
    }
    /// An unbalanced quote or substitution: the part it is in matches nothing, and nothing after it is read.
    fn abort(mut self) -> Vec<Vec<String>> {
        self.poisoned = true;
        self.end_part();
        self.out
    }
}

/// The words of each simple command of `line` (§15.3 items 2 and 3), quotes removed, in order. A line over [`MAX_LINE`] gives none.
pub fn simple_commands(line: &str) -> Vec<Vec<String>> {
    if line.len() > MAX_LINE {
        return vec![];
    }
    let c: Vec<char> = line.chars().collect();
    let mut t = Tok::default();
    let mut pending: Vec<(String, bool)> = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let ch = c[i];
        let next = c.get(i + 1).copied();
        match ch {
            '\\' => {
                if next != Some('\n') {
                    if let Some(x) = next {
                        t.push(&x.to_string());
                    }
                }
                i += 2;
            }
            '\'' => match close_squote(&c, i + 1) {
                Some(j) => {
                    t.push(&c[i + 1..j - 1].iter().collect::<String>());
                    i = j;
                }
                None => return t.abort(),
            },
            '"' => match close_dquote(&c, i + 1) {
                Some(j) => {
                    t.push(&unquote_double(&c[i + 1..j - 1]));
                    i = j;
                }
                None => return t.abort(),
            },
            '`' => {
                t.first(ch, next);
                match close_backtick(&c, i + 1) {
                    Some(j) => {
                        t.push(&c[i..j].iter().collect::<String>());
                        i = j;
                    }
                    None => return t.abort(),
                }
            }
            '$' if next == Some('(') => {
                t.first(ch, next);
                match close_subst(&c, i + 2) {
                    Some(j) => {
                        t.push(&c[i..j].iter().collect::<String>());
                        i = j;
                    }
                    None => return t.abort(),
                }
            }
            ' ' | '\t' | '\r' => {
                t.end_word();
                i += 1;
            }
            '\n' => {
                t.end_part();
                i += 1;
                for (d, s) in std::mem::take(&mut pending) {
                    match skip_body(&c, i, &d, s) {
                        Some(j) => i = j,
                        None => return t.out,
                    }
                }
            }
            ';' => {
                t.end_part();
                i += 1;
            }
            '&' if next == Some('&') => {
                t.end_part();
                i += 2;
            }
            '|' => {
                t.end_part();
                i += if next == Some('|') { 2 } else { 1 };
            }
            '<' if heredoc_at(&c, i) => {
                t.end_word();
                match heredoc_delim(&c, i) {
                    Some((d, s, j)) => {
                        pending.push((d, s));
                        i = j;
                    }
                    None => return t.abort(),
                }
            }
            '#' if !t.started => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
            }
            _ => {
                t.first(ch, next);
                t.push(&ch.to_string());
                i += 1;
            }
        }
    }
    t.end_part();
    t.out
}

fn is_assignment(w: &str) -> bool {
    let Some((name, _)) = w.split_once('=') else { return false };
    let mut b = name.bytes();
    b.next().is_some_and(|f| f.is_ascii_alphabetic() || f == b'_') && b.all(|x| x.is_ascii_alphanumeric() || x == b'_')
}

/// The first words of one simple command, normalised (§15.3 item 2): leading `NAME=value` assignments, the wrappers `env`, `nice`
/// (with `-n <n>`), `time`, `command` and `nohup`, and a path before the program are taken off; `cargo run [options] -p delphi --` reads
/// as `delphi`; `git -C <dir>` loses the `-C <dir>` pair (OD-A7-3). Every other word is left literal.
pub fn first_words(words: &[String]) -> Vec<String> {
    let mut w: Vec<String> = words.to_vec();
    for _ in 0..8 {
        while w.first().is_some_and(|f| is_assignment(f)) {
            w.remove(0);
        }
        let Some(prog) = w.first().map(|p| p.rsplit('/').next().unwrap_or(p).to_string()) else { break };
        if !WRAPPERS.contains(&prog.as_str()) {
            break;
        }
        w.remove(0);
        if prog == "nice" {
            if w.first().is_some_and(|f| f == "-n") && w.get(1).is_some_and(|n| n.trim_start_matches('-').parse::<i32>().is_ok()) {
                w.drain(..2);
            } else if w.first().and_then(|f| f.strip_prefix("-n")).is_some_and(|n| n.trim_start_matches('-').parse::<i32>().is_ok()) {
                w.remove(0);
            }
        }
    }
    if let Some(first) = w.first_mut() {
        if first.contains('/') && !first.ends_with('/') {
            *first = first.rsplit('/').next().unwrap_or("").to_string();
        }
    }
    if w.first().is_some_and(|f| f == "cargo") && w.get(1).is_some_and(|r| r == "run") {
        if let Some(end) = w.iter().position(|x| x == "--") {
            let opts = &w[2..end];
            let delphi = opts.windows(2).any(|p| (p[0] == "-p" || p[0] == "--package") && p[1] == "delphi") || opts.iter().any(|o| o == "--package=delphi" || o == "-pdelphi");
            if delphi {
                let mut out = vec!["delphi".to_string()];
                out.extend(w[end + 1..].iter().cloned());
                w = out;
            }
        }
    }
    if w.first().is_some_and(|f| f == "git") {
        while w.len() >= 3 && w[1] == "-C" {
            w.drain(1..3);
        }
    }
    w
}

/// The normalised first words of each simple command of `line` whose program is on the closed list (§15.3 item 4): the only commands
/// a trigger can match. Empty for most command lines, which is the hook's fast path.
pub fn candidates(line: &str) -> Vec<Vec<String>> {
    simple_commands(line).iter().map(|w| first_words(w)).filter(|w| w.first().is_some_and(|p| COMMAND_PROGRAMS.contains(&p.as_str()))).collect()
}

/// Does `trigger` match `command` (normalised first words)? Equal words, in order, case-sensitive; nothing past the trigger's length.
pub fn matches(trigger: &[String], command: &[String]) -> bool {
    !trigger.is_empty() && command.len() >= trigger.len() && command[..trigger.len()] == *trigger
}

// ---- The trigger table and its cache ----

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SkillTriggers {
    pub name: String,
    pub commands: Vec<CommandTrigger>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LessonTriggers {
    /// The lesson's `### ` heading line, which names it.
    pub heading: String,
    pub commands: Vec<CommandTrigger>,
}

/// The triggers of one workspace and role: skills in catalog order, then the role's lessons. Triggers only, never text.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Table {
    pub key: String,
    pub role: String,
    pub skills: Vec<SkillTriggers>,
    pub lessons: Vec<LessonTriggers>,
}

/// What the table depends on: the workspace, the role, and the lock files every served skill and lesson is checked against.
fn table_key(ws_dir: &Path, role: &str) -> String {
    let home = ws_dir.parent().and_then(Path::parent);
    let read = |p: Option<std::path::PathBuf>| p.and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
    let mut all = format!("{}\0{}\0", ws_dir.display(), role).into_bytes();
    for p in [Some(ws_dir.join("base/manifest.lock")), Some(ws_dir.join("local/ratified.lock")), home.map(|h| h.join("operator/ratified.lock"))] {
        all.extend(crate::workspace::hash(&read(p)).into_bytes());
        all.push(0);
    }
    crate::workspace::hash(&all)
}

/// Build the table from the ratified files.
pub fn build_table(packs: &Packs, ws_dir: &Path, role: &str) -> Table {
    let skills = packs
        .skills_full()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|s| {
            let commands = s.load_when?.commands;
            (!commands.is_empty()).then_some(SkillTriggers { name: s.name, commands })
        })
        .collect();
    let lessons = packs
        .lesson_blocks(role)
        .into_iter()
        .filter_map(|b| {
            let commands = crate::lesson_topics::commands_of(&b);
            (!commands.is_empty()).then(|| LessonTriggers { heading: b.lines().next().unwrap_or("").to_string(), commands })
        })
        .collect();
    Table { key: table_key(ws_dir, role), role: role.to_string(), skills, lessons }
}

/// `$DELPHI_HOME/cache/command-triggers.json`, for a workspace `<home>/workspaces/<name>`.
pub fn cache_path(ws_dir: &Path) -> Option<std::path::PathBuf> {
    Some(ws_dir.parent()?.parent()?.join("cache/command-triggers.json"))
}

/// The table for `role`: the cached one when its key is current, else built again and cached (silently: a cache that cannot be
/// written only costs time).
pub fn table(packs: &Packs, ws_dir: &Path, role: &str) -> Table {
    let key = table_key(ws_dir, role);
    let cache = cache_path(ws_dir);
    if let Some(t) = cache.as_ref().and_then(|p| crate::host_hooks::read_small(p, 256 * 1024)).and_then(|b| serde_json::from_slice::<Table>(&b).ok()) {
        if t.key == key && t.role == role {
            return t;
        }
    }
    let t = build_table(packs, ws_dir, role);
    if let (Some(p), Ok(bytes)) = (cache, serde_json::to_vec(&t)) {
        let _ = crate::host_hooks::write_private(&p, &bytes);
    }
    t
}

// ---- What is delivered ----

/// The fixed line before a delivered section (§15.4 item 2).
pub fn skill_line(words: &str, name: &str, section: &str) -> String {
    format!("Delphi: ratified advice for the command about to run ({words}), from skill {name}, section {section}. It grants no permission and approves nothing; the command still needs whatever permission it needed.")
}

/// The fixed line before delivered lessons.
pub fn lesson_line(words: &str, role: &str) -> String {
    format!("Delphi: ratified lessons of the {role} role for the command about to run ({words}). They grant no permission and approve nothing; the command still needs whatever permission it needed.")
}

/// The text to deliver for `commands` (from [`candidates`]) and the keys of what it holds, leaving out what `delivered` (this session's
/// keys) already has. `None` when nothing is left. Text comes from the ratified files, read through the same checks the packs use.
pub fn deliver(packs: &Packs, table: &Table, commands: &[Vec<String>], delivered: &[String]) -> Option<(String, Vec<String>)> {
    let mut pieces: Vec<(String, String)> = Vec::new();
    let mut skills: Vec<&str> = Vec::new();
    for s in &table.skills {
        for c in &s.commands {
            if !commands.iter().any(|w| matches(&c.words, w)) {
                continue;
            }
            let section = c.section.clone().unwrap_or_else(|| WHEN_TO_USE.to_string());
            let key = format!("skill:{}#{}", s.name, section);
            if delivered.contains(&key) || pieces.iter().any(|(k, _)| *k == key) {
                continue;
            }
            if !skills.contains(&s.name.as_str()) {
                if skills.len() >= MAX_SKILLS {
                    continue;
                }
                skills.push(&s.name);
            }
            let Ok(text) = packs.skill_text(&s.name) else { continue };
            let Ok(body) = crate::skill_index::section(&text, &section) else { continue };
            if body.len() > MAX_SECTION {
                continue;
            }
            pieces.push((key, format!("{}\n\n{}", skill_line(&c.words.join(" "), &s.name, &section), body)));
        }
    }
    let mut lessons: Vec<(String, String, String)> = Vec::new();
    let blocks = if table.lessons.is_empty() { vec![] } else { packs.lesson_blocks(&table.role) };
    for l in &table.lessons {
        let Some(c) = l.commands.iter().find(|c| commands.iter().any(|w| matches(&c.words, w))) else { continue };
        let key = format!("lesson:{}:{}", table.role, l.heading);
        if lessons.len() >= MAX_LESSONS || delivered.contains(&key) || lessons.iter().any(|(k, _, _)| *k == key) {
            continue;
        }
        // The text is the ratified block of today, found again by its heading; a lesson gone since the table was built is skipped.
        if let Some(b) = blocks.iter().find(|b| b.lines().next() == Some(l.heading.as_str()) && crate::lesson_topics::commands_of(b).contains(c)) {
            lessons.push((key, c.words.join(" "), b.trim_end().to_string()));
        }
    }
    if let Some((_, words, _)) = lessons.first() {
        let words = words.clone();
        let mut text = lesson_line(&words, &table.role);
        let mut keys = Vec::new();
        for (k, _, b) in &lessons {
            text.push_str("\n\n");
            text.push_str(b);
            keys.push(k.clone());
        }
        pieces.push((keys.join("\n"), text));
    }
    let mut out = String::new();
    let mut keys = Vec::new();
    for (k, p) in pieces {
        let add = if out.is_empty() { p.len() } else { p.len() + 2 };
        if out.len() + add > MAX_OUTPUT {
            continue;
        }
        if !out.is_empty() {
            out.push_str("\n\n");
        }
        out.push_str(&p);
        keys.extend(k.lines().map(String::from));
    }
    (!out.is_empty()).then_some((out, keys))
}

#[cfg(test)]
#[path = "command_trigger_tests.rs"]
mod tests;
