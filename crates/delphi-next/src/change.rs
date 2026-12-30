//! `check change [--base <branch>]` (CHK-17, GOV-15): the commits of the checked-out branch against the rules on local `main`.
//!
//! It catches forgetting, haste and mistakes; it does not stop an agent that means to go round it. It reads git and files only: git is
//! called as `status` calls it, with the repository's own hooks, filters and network access off, and no diff runs a program.

use crate::change_file::{self, ChangeFile, FILE};
use crate::check::{Finding, Level};
use crate::cli::{fail, Ctx, Outcome};
use crate::spec::{self, Reading, Rule};
use crate::status::{clean, Git, Opened};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const CLOSING: &str = "Code has not judged whether the rule says enough, whether the code does it or whether the tests prove it, and has not looked whether the rule was approved or read. A reader who did not write the change judges the first three (skill `fresh-read`).";

/// GOV-6's kinds, in rising order, with the reads each asks for.
const KINDS: [(&str, &str, usize); 3] = [("erratum", "1 read", 1), ("revision", "2 reads", 2), ("version", "2 reads", 2)];

const BUG_READS: &str = "plan/BUG-READS.md";
const FAMILY_LINE_LIMIT: usize = 1000;

const DIFF: [&str; 9] = ["-c", "core.quotePath=false", "diff-tree", "--root", "--no-commit-id", "-r", "--no-renames", "--no-ext-diff", "--no-textconv"];

#[derive(Default)]
pub(crate) struct Commit {
    id: String,
    subject: String,
    body: String,
    files: Vec<String>,
}

impl Commit {
    /// One that git has not made yet.
    pub(crate) fn staged(body: String, files: Vec<String>) -> Commit {
        Commit { body, files, ..Default::default() }
    }

    fn named(&self) -> String {
        format!("{} \"{}\"", short(&self.id), clean(&self.subject))
    }

    /// What follows a word at the start of a line of the message.
    fn lines<'a>(&'a self, word: &'a str) -> impl Iterator<Item = &'a str> {
        self.body.lines().filter_map(move |l| l.strip_prefix(word)).map(str::trim)
    }

    /// The rules its `Rule:` lines name, in the form of GOV-15, and the reasons of `Rule: none: <why>`.
    fn rules(&self) -> (Vec<String>, Vec<String>) {
        let (mut ids, mut none) = (Vec::new(), Vec::new());
        for l in self.lines("Rule:") {
            if let Some(why) = l.strip_prefix("none:") {
                none.extend(Some(why.trim().to_string()).filter(|w| !w.is_empty()));
                continue;
            }
            let named: Vec<&str> = l.split(',').map(str::trim).collect();
            if named.iter().all(|n| is_id(n)) {
                ids.extend(named.into_iter().map(str::to_string));
            }
        }
        (ids, none)
    }

    /// The first software it changes, and what its message lacks, when it names no rule.
    pub(crate) fn no_rule(&self, listed: &ChangeFile) -> Option<(&str, &'static str)> {
        let path = self.files.iter().find(|p| is_software(listed, p))?;
        let (ids, none) = self.rules();
        let what = if self.lines("Rule:").next().is_some() { "no `Rule:` line of the form `Rule: <id>, <id>` or `Rule: none: <why>`" } else { "no `Rule:` line" };
        (ids.is_empty() && none.is_empty()).then_some((path, what))
    }

    /// The `Rule:` lines that are in neither form.
    fn unread(&self) -> impl Iterator<Item = &str> {
        self.lines("Rule:").filter(|l| match l.strip_prefix("none:") {
            Some(why) => why.trim().is_empty(),
            None => !l.split(',').all(|n| is_id(n.trim())),
        })
    }

    /// The highest kind its `Spec-Change:` lines name, as a place in `KINDS`.
    pub(crate) fn kind(&self) -> Option<usize> {
        self.lines("Spec-Change:").filter_map(|l| KINDS.iter().position(|(k, ..)| l.split(|c: char| !c.is_alphanumeric()).next() == Some(*k))).max()
    }
}

/// The next step for a commit that names no rule, and for one that does not say what kind of change of the spec it is.
pub(crate) fn name_the_rule() -> String {
    format!("name the rule it serves in the commit's message, `Rule: <id>`, or say `Rule: none: <why>` where no rule is asked for, or ask the operator for a spec or a spec edit; a folder of documents belongs in `documents` in {FILE}, landed first in a change of its own")
}
pub(crate) const NAME_THE_KIND: &str = "say erratum, revision or version (GOV-6) in the commit's message";
pub(crate) const NO_KIND: &str = "changes the spec in more than its marks and has no `Spec-Change:` line with one of the three kinds";

fn short(id: &str) -> &str {
    id.get(..8).unwrap_or(id)
}

fn is_id(s: &str) -> bool {
    s.split_once('-').is_some_and(|(p, n)| !p.is_empty() && !n.is_empty() && p.chars().all(|c| c.is_ascii_uppercase()) && n.chars().all(|c| c.is_ascii_digit()))
}

pub(crate) fn is_markdown(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
}

fn is_software(listed: &ChangeFile, path: &str) -> bool {
    !is_markdown(path) && !change_file::holds(&listed.documents, path)
}

fn read(git: &Git, args: &[&str]) -> Result<String, String> {
    let r = git.run(args)?;
    if r.ok {
        Ok(r.out)
    } else {
        Err(format!("git could not read the branch: {}", r.err))
    }
}

/// A file at a commit, or `None` when the commit does not hold it.
fn file_at(git: &Git, commit: &str, path: &str) -> Result<Option<String>, String> {
    if read(git, &["ls-tree", "--name-only", "-z", commit, "--", path])?.is_empty() {
        return Ok(None);
    }
    read(git, &["cat-file", "blob", &format!("{commit}:{path}")]).map(Some)
}

fn changed_files(git: &Git, what: &[&str]) -> Result<Vec<String>, String> {
    let out = read(git, &[&DIFF[..], &["--name-only", "-z"], what].concat())?;
    Ok(out.split('\0').filter(|p| !p.is_empty()).map(str::to_string).collect())
}

/// The changed places of each file: first line and number of lines on the newer side. No lines means that some were taken out there.
type Places = BTreeMap<String, Vec<(usize, usize)>>;

fn places(git: &Git, from: &str, to: &str) -> Result<Places, String> {
    let out = read(git, &[&DIFF[..], &["-p", "-U0", "--src-prefix=a/", "--dst-prefix=b/", from, to]].concat())?;
    let range = |s: &str| -> Option<(usize, usize)> {
        let (at, n) = s[1..].split_once(',').unwrap_or((&s[1..], "1"));
        Some((at.parse().ok()?, n.parse().ok()?))
    };
    let mut places = Places::new();
    let mut path = None;
    let mut lines = out.lines().peekable();
    while let Some(l) = lines.next() {
        if let Some(p) = l.strip_prefix("+++ ") {
            path = unquoted(p).strip_prefix("b/").map(str::to_string);
        } else if let Some(h) = l.strip_prefix("@@ -") {
            let mut sides = h.split(' ');
            let old = sides.next().and_then(|s| range(&format!("-{s}")));
            let (Some(old), Some(new)) = (old, sides.next().and_then(range)) else { continue };
            // The hunk's own lines are passed over: one may look like a header.
            for _ in 0..old.1 + new.1 {
                lines.next();
                lines.next_if(|l| l.starts_with('\\'));
            }
            if let Some(p) = &path {
                places.entry(p.clone()).or_default().push(new);
            }
        }
    }
    Ok(places)
}

/// A path as a diff prints it: in quotes, with C escapes, when it holds a quote, a backslash or a control character.
fn unquoted(p: &str) -> String {
    let p = p.trim_end_matches('\t');
    let Some(inner) = p.strip_prefix('"').and_then(|p| p.strip_suffix('"')) else {
        return p.to_string();
    };
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        out.push(match (c, if c == '\\' { chars.next() } else { None }) {
            (_, Some('n')) => '\n',
            (_, Some('t')) => '\t',
            (_, Some('r')) => '\r',
            (_, Some(d @ '0'..='3')) => {
                let octal: String = [Some(d), chars.next(), chars.next()].into_iter().flatten().collect();
                u8::from_str_radix(&octal, 8).map_or(' ', char::from)
            }
            (_, Some(escaped)) => escaped,
            (c, None) => c,
        });
    }
    out
}

fn pointers(path: &str, places: Option<&Vec<(usize, usize)>>, there: bool) -> Vec<String> {
    let path = clean(path);
    let one = |(at, n): &(usize, usize)| match n {
        0 => format!("{path}#L{} (lines taken out after it)", at.max(&1)),
        1 => format!("{path}#L{at}"),
        n => format!("{path}#L{at}-L{}", at + n - 1),
    };
    match places {
        _ if !there => vec![format!("{path} (deleted)")],
        None => vec![path],
        Some(p) => p.iter().map(one).collect(),
    }
}

/// The tests `spec compile` would find at a commit, each with its file.
fn tests_at(git: &Git, commit: &str) -> Result<Vec<(String, spec::Test)>, String> {
    // Every line of every Rust file, so that one call reads them all: `<commit>:<path>` NUL `<line>` NUL text.
    let r = git.run(&["grep", "-a", "-z", "-n", "--no-color", "--full-name", "-e", "", commit, "--", ":(top,glob)crates/*/src/**/*.rs", ":(top,glob)crates/*/tests/**/*.rs"])?;
    if !r.ok && !r.err.is_empty() {
        return Err(format!("git could not read the tests: {}", r.err));
    }
    let mut files: BTreeMap<&str, String> = BTreeMap::new();
    for l in r.out.lines() {
        let mut parts = l.splitn(3, '\0');
        if let (Some(name), Some(_), Some(text)) = (parts.next(), parts.next(), parts.next()) {
            let whole = files.entry(name.strip_prefix(commit).and_then(|n| n.strip_prefix(':')).unwrap_or(name)).or_default();
            whole.push_str(text);
            whole.push('\n');
        }
    }
    Ok(files.iter().filter(|(p, _)| spec::holds_tests(p)).flat_map(|(p, text)| spec::tests_in(text).into_iter().map(|t| (p.to_string(), t))).collect())
}

/// Software a merge commit changed itself: lines no parent has, or lines every parent has and it lacks. The first place in each file.
fn merged_in(git: &Git, merge: &str, parents: usize, listed: &ChangeFile) -> Result<Vec<(String, usize)>, String> {
    let (all_new, all_gone, hunk) = ("+".repeat(parents), "-".repeat(parents), format!("{} ", "@".repeat(parents + 1)));
    let mut out = Vec::new();
    for path in changed_files(git, &["-c", merge])?.into_iter().filter(|p| is_software(listed, p)) {
        let diff = read(git, &[&DIFF[..], &["--cc", "-p", merge, "--", &format!(":(top,literal){path}")]].concat())?;
        // The line of the merged file, once the first hunk is reached.
        let mut at = None;
        for l in diff.lines() {
            if let Some(h) = l.strip_prefix(&hunk) {
                at = h.split(' ').find_map(|s| s.strip_prefix('+')?.split(',').next()?.parse::<usize>().ok());
            } else if let Some(n) = at {
                if l.starts_with(&all_new) || l.starts_with(&all_gone) {
                    out.push((path.clone(), n.max(1)));
                    break;
                }
                if !l.get(..parents).unwrap_or(l).contains(['-', '\\']) {
                    at = Some(n + 1);
                }
            } else if l.starts_with("Binary files") {
                out.push((path.clone(), 1));
                break;
            }
        }
    }
    Ok(out)
}

fn left_at(git: &Git, one: &str, other: &str) -> Result<Option<String>, String> {
    let r = git.run(&["merge-base", one, other])?;
    Ok(r.out.lines().next().filter(|_| r.ok).map(str::to_string))
}

/// Every parent of a merge with every other one.
fn pairs<'a>(parents: &'a [&'a str]) -> impl Iterator<Item = (&'a str, &'a str)> {
    parents.iter().flat_map(|k| parents.iter().map(move |o| (*k, *o))).filter(|(k, o)| k != o)
}

/// Software where a merge commit kept one side's copy whole though the other side had changed it too. It compares whole files: a single
/// conflict inside a file that was settled one side's way, while the rest of the file was merged, is not seen.
fn dropped(git: &Git, merge: &str, parents: &[&str], listed: &ChangeFile) -> Result<BTreeSet<String>, String> {
    let mut out = BTreeSet::new();
    for (kept, other) in pairs(parents) {
        let Some(fork) = left_at(git, kept, other)? else { continue };
        let (its, gone, own) = (changed_files(git, &[&fork, other])?, changed_files(git, &[other, merge])?, changed_files(git, &[kept, merge])?);
        out.extend(its.into_iter().filter(|p| is_software(listed, p) && gone.contains(p) && !own.contains(p)));
    }
    Ok(out)
}

/// The rules a merge commit worded as no parent had them, and those where it kept one side's words though the other had changed them too.
fn reworded(git: &Git, merge: &str, parents: &[&str]) -> Result<(BTreeSet<String>, BTreeSet<String>), String> {
    let rules = |commit: &str| -> Result<BTreeMap<String, String>, String> {
        let text = file_at(git, commit, spec::SOURCE)?.unwrap_or_default();
        Ok(spec::parse(&text).1.into_iter().map(|r| (r.id, spec::without_marks(&r.text))).collect())
    };
    let merged = rules(merge)?;
    let sides = parents.iter().map(|p| rules(p)).collect::<Result<Vec<_>, _>>()?;
    let ids: BTreeSet<&String> = sides.iter().flat_map(BTreeMap::keys).chain(merged.keys()).collect();
    let anew = ids.iter().filter(|id| sides.iter().all(|s| s.get(**id) != merged.get(**id))).map(|id| id.to_string()).collect();
    let mut kept_one = BTreeSet::new();
    for (kept, other) in pairs(parents) {
        let Some(fork) = left_at(git, kept, other)? else { continue };
        let (before, kept, other) = (rules(&fork)?, rules(kept)?, rules(other)?);
        let lost = |id: &String| kept.get(id) == merged.get(id) && other.get(id) != merged.get(id) && other.get(id) != before.get(id);
        kept_one.extend(ids.iter().filter(|id| lost(id)).map(|id| id.to_string()));
    }
    Ok((anew, kept_one))
}

/// How two readings differ in more than their marks.
pub(crate) struct Differing {
    /// The id, the line in the newer spec or else in the older, the old words and the new.
    rules: BTreeMap<String, (usize, Option<String>, Option<String>)>,
    /// The lines around the rules that only the older has, and only the newer; both empty when the rules changed their order alone.
    outside: Option<(Vec<String>, Vec<String>)>,
}

impl Differing {
    pub(crate) fn any(&self) -> bool {
        !self.rules.is_empty() || self.outside.is_some()
    }

    /// What changed, by name: the ids, and the empty name for the text around the rules.
    fn names(&self) -> impl Iterator<Item = &str> {
        self.rules.keys().map(String::as_str).chain(self.outside.iter().map(|_| ""))
    }
}

pub(crate) fn differing(old: &str, new: &str) -> Differing {
    let (old, new) = (spec::read(old), spec::read(new));
    let texts = |r: &Reading| r.rules.iter().map(|r| (r.id.clone(), (r.line, spec::without_marks(&r.text)))).collect::<BTreeMap<_, _>>();
    let (was, now) = (texts(&old), texts(&new));
    let words = |t: &BTreeMap<String, (usize, String)>, id: &String| t.get(id).map(|(_, text)| text.clone());
    let changed = was.keys().chain(now.keys()).filter(|id| words(&was, id) != words(&now, id));
    let rules = changed.map(|id| (id.clone(), (now.get(id).or(was.get(id)).map_or(1, |r| r.0), words(&was, id), words(&now, id)))).collect();
    let order = |r: &Reading| r.rules.iter().map(|r| r.id.clone()).filter(|id| was.contains_key(id) && now.contains_key(id)).collect::<Vec<_>>();
    let only = |a: &Reading, b: &Reading| a.outside.iter().filter(|l| !b.outside.contains(l)).cloned().collect();
    let outside = (old.outside != new.outside || order(&old) != order(&new)).then(|| (only(&old, &new), only(&new, &old)));
    Differing { rules, outside }
}

fn indented<'a>(lines: impl IntoIterator<Item = &'a str>) -> String {
    lines.into_iter().map(|l| format!("    {}\n", clean(l))).collect()
}

/// Splits an approved rule's text into distinct sentences so a fresh reader can check each one.
fn rule_sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_fence = false;
    let push_clean = |out: &mut Vec<String>, s: &str| {
        let mut t = s.trim();
        for mark in ["(in build)", "(not built)"] {
            if let Some(rest) = t.strip_suffix(mark) {
                t = rest.trim();
            }
        }
        if !t.is_empty() {
            out.push(t.to_string());
        }
    };
    for (i, raw_line) in text.lines().enumerate() {
        let mut line = raw_line.trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || line.is_empty() || is_table_separator(line) {
            continue;
        }
        if i == 0 && line.starts_with("**") {
            if let Some(end) = line.find(".**") {
                line = line[end + 3..].trim();
            }
        }
        if line.is_empty() {
            continue;
        }
        let body = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")).unwrap_or(line).trim();
        let mut start = 0;
        let bytes = body.as_bytes();
        let mut idx = 0;
        while idx < bytes.len() {
            let b = bytes[idx];
            if (b == b'.' || b == b'!' || b == b'?') && idx + 2 < bytes.len() && bytes[idx + 1] == b' ' {
                let next = bytes[idx + 2];
                // Keep numbered list markers like `1. First item.` attached to their sentence.
                let is_list_marker = b == b'.' && {
                    let prefix = body[start..idx].trim();
                    !prefix.is_empty() && prefix.bytes().all(|c| c.is_ascii_digit())
                };
                if !is_list_marker && (next.is_ascii_uppercase() || next == b'`' || next == b'"' || next == b'(') {
                    push_clean(&mut out, &body[start..=idx]);
                    start = idx + 2;
                    idx += 2;
                    continue;
                }
            }
            idx += 1;
        }
        push_clean(&mut out, &body[start..]);
    }
    out
}

fn is_table_separator(line: &str) -> bool {
    let Some(inner) = line.strip_prefix('|').and_then(|s| s.strip_suffix('|')) else {
        return false;
    };
    let cells: Vec<&str> = inner.split('|').map(str::trim).collect();
    !cells.is_empty() && cells.iter().all(|c| !c.is_empty() && c.contains('-') && c.bytes().all(|b| matches!(b, b'-' | b':' | b' ')))
}

fn is_full_hash(s: &str) -> bool {
    (s.len() == 40 || s.len() == 64) && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Data rows of `plan/BUG-READS.md` in file order, skipping the table header and separator rows.
/// After the separator row, any non-empty line is kept as a candidate row so non-`|` lines are flagged `bad-row`.
fn bug_read_rows(text: &str) -> Vec<&str> {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let mut rows = Vec::new();
    let mut in_table = false;
    for (i, line) in lines.iter().enumerate() {
        if is_table_separator(line) {
            in_table = true;
            continue;
        }
        if !in_table {
            if !line.starts_with('|') {
                continue;
            }
            if lines.get(i + 1).is_some_and(|next| is_table_separator(next)) {
                continue;
            }
        }
        rows.push(*line);
    }
    rows
}

#[derive(Debug)]
struct BugRead {
    commit: String,
    reader: String,
    other_family: String,
    serious_open: usize,
}

impl BugRead {
    fn is_worker(&self) -> bool {
        self.reader == "worker" || self.reader == "operator for worker"
    }

    fn is_family(&self) -> bool {
        self.reader == "family" || self.reader == "operator for family"
    }
}

fn parse_bug_read(line: &str) -> Option<BugRead> {
    let inner = line.strip_prefix('|')?.strip_suffix('|')?;
    let cells: Vec<&str> = inner.split('|').map(str::trim).collect();
    let [day, commit, reader, other_family, serious, summary] = cells.as_slice() else { return None };
    if !crate::numbers::is_iso_date(day) || !is_full_hash(commit) || summary.is_empty() {
        return None;
    }
    let is_operator = *reader == "operator for worker" || *reader == "operator for family";
    match *reader {
        "worker" => {
            if !matches!(*other_family, "yes" | "no") {
                return None;
            }
        }
        "family" | "operator for worker" | "operator for family" => {
            if *other_family != "-" {
                return None;
            }
        }
        _ => return None,
    }
    let serious_open = if is_operator {
        if *serious != "-" && !( !serious.is_empty() && serious.bytes().all(|b| b.is_ascii_digit()) && serious.parse::<usize>().is_ok() ) {
            return None;
        }
        // Code takes an operator line as that read, with no serious bug open (GOV-20).
        0
    } else if !serious.is_empty() && serious.bytes().all(|b| b.is_ascii_digit()) {
        serious.parse::<usize>().ok()?
    } else {
        return None;
    };
    Some(BugRead {
        commit: (*commit).to_string(),
        reader: (*reader).to_string(),
        other_family: (*other_family).to_string(),
        serious_open,
    })
}

fn is_ancestor(git: &Git, earlier: &str, later: &str) -> bool {
    git.run(&["merge-base", "--is-ancestor", earlier, later]).is_ok_and(|r| r.ok)
}

/// Whether a merge commit's software differs from git's own merge of its parents (GOV-20).
fn merge_differs_in_software(git: &Git, merge: &str, parents: &[&str], listed: &ChangeFile) -> Result<bool, String> {
    if parents.len() != 2 {
        return Ok(!merged_in(git, merge, parents.len(), listed)?.is_empty());
    }
    let r = git.run(&["merge-tree", "--write-tree", parents[0], parents[1]])?;
    if !r.ok && r.err.contains("unknown option") {
        return Ok(!merged_in(git, merge, parents.len(), listed)?.is_empty());
    }
    let Some(auto_tree) = r.out.lines().next().map(str::trim).filter(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_hexdigit())) else {
        return Err(format!("git merge-tree failed: {}", r.err));
    };
    if !r.ok {
        for line in r.out.lines().skip(1) {
            if line.is_empty() {
                break;
            }
            if let Some((_, path)) = line.split_once('\t') {
                if is_software(listed, &unquoted(path)) {
                    return Ok(true);
                }
            }
        }
    }
    let diff = changed_files(git, &[auto_tree, merge])?;
    Ok(diff.iter().any(|p| is_software(listed, p)))
}

fn software_lines_changed(git: &Git, fork: &str, head: &str, listed: &ChangeFile) -> Result<usize, String> {
    let out = read(git, &["-c", "core.quotePath=false", "diff", "--numstat", "--no-renames", "--no-ext-diff", "--no-textconv", fork, head])?;
    let mut total = 0usize;
    for line in out.lines() {
        let mut parts = line.splitn(3, '\t');
        let (Some(add), Some(del), Some(path)) = (parts.next(), parts.next(), parts.next()) else { continue };
        let path = unquoted(path);
        if !is_software(listed, &path) {
            continue;
        }
        if let (Ok(a), Ok(d)) = (add.parse::<usize>(), del.parse::<usize>()) {
            total = total.saturating_add(a.saturating_add(d));
        }
    }
    Ok(total)
}

type BugReadResult = (Vec<Finding>, Vec<String>, usize);

/// Evaluates GOV-20 when `base` holds `plan/BUG-READS.md`. Returns findings (all `Level::Noted`), the branch's added rows, and software line count.
fn check_bug_reads(
    git: &Git,
    tip: &str,
    fork: &str,
    head: &str,
    listed: &ChangeFile,
    commits: &[Commit],
) -> Result<Option<BugReadResult>, String> {
    let Some(base_text) = file_at(git, tip, BUG_READS)? else {
        return Ok(None);
    };
    let head_text = file_at(git, head, BUG_READS)?.unwrap_or_default();
    let base_set: BTreeSet<&str> = bug_read_rows(&base_text).into_iter().collect();
    let added_rows: Vec<String> = bug_read_rows(&head_text).into_iter().filter(|r| !base_set.contains(r)).map(str::to_string).collect();

    let mut notes = Vec::new();
    let note = |code: &str, what: String, next: &str| Finding {
        path: BUG_READS.to_string(),
        line: 1,
        rule: "GOV-20",
        level: Level::Noted,
        reason: format!("{code}: {what}; next: {next}"),
    };

    // Note 4: malformed rows.
    let mut parsed: Vec<(usize, BugRead)> = Vec::new();
    for (idx, row) in added_rows.iter().enumerate() {
        match parse_bug_read(row) {
            Some(entry) => parsed.push((idx, entry)),
            None => notes.push(note(
                "bad-row",
                format!("line in {BUG_READS} is not in the GOV-20 form: {}", clean(row)),
                "use six pipe cells: day | full hash | worker/family/operator for worker/operator for family | yes/no/- | count/- | summary",
            )),
        }
    }

    // All branch commits (`tip..head`) with their parents.
    let range = format!("{tip}..{head}");
    let mut branch_commits: BTreeSet<String> = BTreeSet::new();
    let mut software_commits: Vec<(String, String)> = Vec::new();
    let by_id: BTreeMap<&str, &Commit> = commits.iter().map(|c| (c.id.as_str(), c)).collect();
    for line in read(git, &["rev-list", "--parents", "--reverse", &range])?.lines() {
        let mut parts = line.split(' ');
        let Some(id) = parts.next().filter(|s| !s.is_empty()) else { continue };
        let parents: Vec<&str> = parts.collect();
        branch_commits.insert(id.to_string());
        if parents.len() >= 2 {
            if merge_differs_in_software(git, id, &parents, listed)? {
                software_commits.push((id.to_string(), "merge commit".to_string()));
            }
        } else if let Some(c) = by_id.get(id) {
            if c.files.iter().any(|p| is_software(listed, p)) {
                software_commits.push((id.to_string(), clean(&c.subject)));
            }
        } else if changed_files(git, &[id])?.iter().any(|p| is_software(listed, p)) {
            software_commits.push((id.to_string(), String::new()));
        }
    }

    // Note 1: software commit not at or before a worker (or operator for worker) row's commit on this branch.
    let worker_rows: Vec<&(usize, BugRead)> = parsed.iter().filter(|(_, r)| r.is_worker() && branch_commits.contains(&r.commit)).collect();
    for (id, subject) in &software_commits {
        let covered = worker_rows.iter().any(|(_, r)| is_ancestor(git, id, &r.commit));
        if !covered {
            let label = if subject.is_empty() {
                short(id).to_string()
            } else {
                format!("{} \"{}\"", short(id), subject)
            };
            notes.push(note(
                "unread-commit",
                format!("software commit {label} has no worker bug read at or after it"),
                "run a fresh worker bug read and add a row to plan/BUG-READS.md",
            ));
        }
    }

    // Note 2: branch row naming one of the branch's commits with serious bugs > 0, until a worker row below it
    // naming that commit or one after it on this branch says 0.
    for (idx, r) in &parsed {
        if r.serious_open > 0 && branch_commits.contains(&r.commit) {
            let cleared = parsed.iter().any(|(j, later)| *j > *idx && later.is_worker() && later.serious_open == 0 && branch_commits.contains(&later.commit) && is_ancestor(git, &r.commit, &later.commit));
            if !cleared {
                let word = if r.serious_open == 1 { "bug" } else { "bugs" };
                notes.push(note(
                    "open-bug",
                    format!("row for {} leaves {} serious {word} open", short(&r.commit), r.serious_open),
                    "mend the serious bugs, re-read with a fresh worker, and add a worker row below it with 0",
                ));
            }
        }
    }

    // Note 3: a worker's `yes`, or >1,000 software lines added+deleted, and no family (or operator for family) row on this branch.
    let software_lines = software_lines_changed(git, fork, head, listed)?;
    let worker_yes = parsed.iter().any(|(_, r)| r.reader == "worker" && r.other_family == "yes");
    let too_large = software_lines > FAMILY_LINE_LIMIT;
    let has_family = parsed.iter().any(|(_, r)| r.is_family() && branch_commits.contains(&r.commit));
    if (worker_yes || too_large) && !has_family {
        let why = match (worker_yes, too_large) {
            (true, true) => format!("a worker said yes to another family and the branch changes {software_lines} lines of software (>{FAMILY_LINE_LIMIT})"),
            (true, false) => "a worker said yes to another family".to_string(),
            (false, true) => format!("the branch changes {software_lines} lines of software (>{FAMILY_LINE_LIMIT})"),
            (false, false) => unreachable!(),
        };
        notes.push(note(
            "needs-family",
            format!("{why}, and no family line is in {BUG_READS}"),
            "run a reader of another model family through `ask` (READ-1) and add a family row to plan/BUG-READS.md",
        ));
    }

    Ok(Some((notes, added_rows, software_lines)))
}

struct Report {
    findings: Vec<Finding>,
    text: String,
    data: Value,
    commits: usize,
}

fn look(git: &Git, base: &str) -> Result<Report, String> {
    let commit = |name: &str| git.run(&["rev-parse", "--quiet", "--verify", "--end-of-options", &format!("{name}^{{commit}}")]);
    let tip = Some(commit(&format!("refs/heads/{base}"))?).filter(|r| r.ok).ok_or_else(|| format!("there is no local branch `{}`", clean(base)))?;
    let head = Some(commit("HEAD")?).filter(|r| r.ok).ok_or("nothing is committed here yet")?;
    let (tip, head) = (tip.out.trim(), head.out.trim());
    let r = git.run(&["merge-base", tip, head])?;
    let fork = r.out.lines().next().filter(|_| r.ok).ok_or_else(|| format!("the branch shares no commit with `{base}`"))?;
    let source = file_at(git, tip, spec::SOURCE)?.ok_or_else(|| format!("`{base}` holds no {}", spec::SOURCE))?;
    let on_main: Vec<Rule> = spec::parse(&source).1;
    let listed = file_at(git, tip, FILE)?.map_or(Ok(ChangeFile::default()), |t| change_file::parse(&t)).map_err(|e| format!("{FILE} on `{base}` cannot be read: {e}"))?;
    let (was, now) = (file_at(git, fork, spec::SOURCE)?.unwrap_or_default(), file_at(git, head, spec::SOURCE)?.unwrap_or_default());

    let changed = changed_files(git, &[fork, head])?;
    let places = places(git, fork, head)?;
    let there = read(git, &["ls-tree", "-r", "--name-only", "-z", head])?;
    let there: BTreeSet<&str> = there.split('\0').collect();
    let line_of = |path: &str| places.get(path).and_then(|p| p.first()).map_or(1, |p| p.0.max(1));

    let range = format!("{tip}..{head}");
    let mut commits = Vec::new();
    for entry in read(git, &["log", "--no-merges", "--reverse", "-z", "--format=%H%n%s%n%B", &range])?.split('\0').filter(|e| !e.trim().is_empty()) {
        let mut parts = entry.splitn(3, '\n').map(str::to_string);
        let mut next = || parts.next().unwrap_or_default();
        let (id, subject, body) = (next(), next(), next());
        commits.push(Commit { files: changed_files(git, &[&id])?, id, subject, body });
    }

    let finding = |path: &str, line: usize, level: Level, reason: String| Finding { path: clean(path), line, rule: "CHK-17", level, reason };
    let mut stops = Vec::new();
    let mut stop = |path: &str, code: &str, what: String, next: &str| stops.push(finding(path, line_of(path), Level::Failed, format!("{code}: {what}; next: {next}")));

    // The three stops.
    let held: BTreeSet<&str> = on_main.iter().map(|r| r.id.as_str()).collect();
    let mut serving: BTreeMap<String, Vec<&Commit>> = BTreeMap::new();
    // The kind said for each changed rule; the empty name stands for the text around the rules.
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    let mut unsaid: BTreeSet<String> = BTreeSet::new();
    let branch_spec = spec::read(&now);
    let mut unruled = Vec::new();
    for c in &commits {
        let (ids, none) = c.rules();
        if let Some(path) = c.files.iter().find(|p| is_software(&listed, p)) {
            if let Some((_, what)) = c.no_rule(&listed) {
                stop(path, "no-rule", format!("commit {} changes software and has {what}", c.named()), &name_the_rule());
            }
            for id in ids.iter().filter(|id| !held.contains(id.as_str())) {
                stop(path, "rule-late", format!("commit {} names {id}, which `{base}` does not hold", c.named()), "land the rule first, in a change of its own");
            }
            unruled.extend(none.iter().map(|why| finding(path, line_of(path), Level::Noted, format!("commit {} names no rule: {}", c.named(), clean(why)))));
        } else {
            let unknown = ids.iter().filter(|id| !held.contains(id.as_str()) && !branch_spec.rules.iter().any(|r| r.id == **id));
            let path = c.files.first().map_or(spec::SOURCE, String::as_str);
            unruled.extend(unknown.map(|id| finding(path, line_of(path), Level::Noted, format!("commit {} names {id}, which neither `{base}` nor the branch's spec holds", c.named()))));
        }
        let path = c.files.first().map_or(spec::SOURCE, String::as_str);
        unruled.extend(c.unread().map(|l| finding(path, line_of(path), Level::Noted, format!("commit {} has a line that could not be read: `Rule: {}`", c.named(), clean(l)))));
        for id in ids {
            serving.entry(id).or_default().push(c);
        }
        if c.files.iter().any(|p| p == spec::SOURCE) {
            let parent = format!("{}^", c.id);
            let before = if commit(&parent)?.ok { file_at(git, &parent, spec::SOURCE)?.unwrap_or_default() } else { String::new() };
            let after = file_at(git, &c.id, spec::SOURCE)?.unwrap_or_default();
            let edit = differing(&before, &after);
            if !edit.any() {
                continue;
            }
            match c.kind() {
                Some(k) => edit.names().for_each(|id| {
                    let most = kinds.entry(id.to_string()).or_insert(k);
                    *most = k.max(*most);
                }),
                None => {
                    unsaid.extend(edit.names().map(str::to_string));
                    stop(spec::SOURCE, "no-kind", format!("commit {} {NO_KIND}", c.named()), NAME_THE_KIND);
                }
            }
        }
    }
    let spec_changes = differing(&was, &now);
    let spec_changed = spec_changes.any();
    if let Some(path) = changed.iter().find(|p| spec_changed && is_software(&listed, p)) {
        stop(spec::SOURCE, "rule-late", format!("the branch changes software ({}) and also the spec in more than its marks", clean(path)), "land the rule first, in a change of its own");
    }

    // What is easily missed.
    let mut noted = Vec::new();
    for merge in read(git, &["rev-list", "--merges", "--parents", "--reverse", &range])?.lines() {
        let ids: Vec<&str> = merge.split(' ').collect();
        for (path, line) in merged_in(git, ids[0], ids.len() - 1, &listed)? {
            noted.push(finding(&path, line, Level::Noted, format!("the merge commit {} changed this itself: neither side brought it", short(ids[0]))));
        }
        for path in dropped(git, ids[0], &ids[1..], &listed)? {
            noted.push(finding(&path, line_of(&path), Level::Noted, format!("the merge commit {} kept one side's whole copy; what the other side had changed is not in it", short(ids[0]))));
        }
        let (anew, kept_one) = reworded(git, ids[0], &ids[1..])?;
        for id in anew.union(&kept_one) {
            let what = match (anew.contains(id), kept_one.contains(id)) {
                (true, _) => format!("words {id} as neither side had it"),
                (_, true) => format!("kept one side's words of {id}; what the other side had changed is not in it"),
                _ => continue,
            };
            let line = spec_changes
                .rules
                .get(id)
                .map(|r| r.0)
                .or_else(|| branch_spec.rules.iter().find(|r| &r.id == id).map(|r| r.line))
                .or_else(|| on_main.iter().find(|r| &r.id == id).map(|r| r.line))
                .unwrap_or(1);
            noted.push(finding(spec::SOURCE, line, Level::Noted, format!("the merge commit {} {what}", short(ids[0]))));
        }
    }
    for path in changed.iter().filter(|p| is_software(&listed, p) && !commits.iter().any(|c| c.files.contains(p))) {
        if !noted.iter().any(|f| f.path == clean(path)) {
            noted.push(finding(path, line_of(path), Level::Noted, format!("this differs from where the branch left `{base}`, and only a merge commit changed it")));
        }
    }
    for id in spec_changes.names().filter(|id| !kinds.contains_key(*id) && !unsaid.contains(*id)) {
        let line = spec_changes.rules.get(id).map_or(line_of(spec::SOURCE), |r| r.0);
        let what = if id.is_empty() { "text outside the rules".to_string() } else { format!("the words of {id}") };
        noted.push(finding(spec::SOURCE, line, Level::Noted, format!("{what} changed and no commit says of what kind: it came in a merge commit")));
    }
    for path in &changed {
        if path == FILE {
            noted.push(finding(path, line_of(path), Level::Noted, format!("the branch changes what counts as documents and as checks; the copy on `{base}` was used")));
        } else if change_file::holds(&listed.checks, path) {
            noted.push(finding(path, line_of(path), Level::Noted, "the branch changes one of the files that decide whether work passes".into()));
        }
    }
    let (then, tests) = (tests_at(git, fork)?, tests_at(git, head)?);
    let mut left: BTreeMap<&str, usize> = BTreeMap::new();
    for (_, t) in tests.iter().filter(|(_, t)| !t.ignored) {
        *left.entry(&t.name).or_default() += 1;
    }
    for (path, t) in then.iter().filter(|(_, t)| !t.ignored) {
        if let Some(n) = left.get_mut(t.name.as_str()).filter(|n| **n > 0) {
            *n -= 1;
            continue;
        }
        let how = if tests.iter().any(|(_, n)| n.name == t.name && n.ignored) { "ignored" } else { "gone" };
        noted.push(finding(path, t.line, Level::Noted, format!("the test `{}` stood where the branch left `{base}` and is {how} on the branch", t.name)));
    }
    noted.append(&mut unruled);
    let bug_reads = check_bug_reads(git, tip, fork, head, &listed, &commits)?;
    if let Some((mut br_notes, _, _)) = bug_reads.as_ref().map(|(n, r, l)| (n.clone(), r, l)) {
        noted.append(&mut br_notes);
    }
    let findings: Vec<Finding> = stops.into_iter().chain(noted).collect();

    // For a reader.
    let mut text: String = findings.iter().map(|f| f.line_text() + "\n").collect();
    if let Some((_, added_rows, _)) = &bug_reads {
        if !added_rows.is_empty() {
            text.push_str(&format!("\n{BUG_READS} lines added on this branch\n{}", indented(added_rows.iter().map(String::as_str))));
        }
    }
    if commits.is_empty() && changed.is_empty() {
        text.push_str(&format!("the branch holds nothing that `{base}` lacks\n"));
    }
    let compared = !(then.is_empty() && tests.is_empty());
    if !compared {
        text.push_str(&format!("no tests were compared: there are none that `spec compile` finds, on the branch or where it left `{base}`\n"));
    }
    let uncommitted: Vec<String> = git.state()?.uncommitted.iter().map(|(_, p)| clean(p)).collect();
    if !uncommitted.is_empty() {
        text.push_str(&format!("not looked at, since not committed: {}\n", uncommitted.join(", ")));
    }
    let prefixes: BTreeSet<String> = on_main.iter().map(|r| r.prefix.clone()).collect();
    let mut rules = Vec::new();
    for rule in on_main.iter().filter(|r| serving.contains_key(&r.id)) {
        let files: BTreeSet<&String> = serving[&rule.id].iter().flat_map(|c| &c.files).filter(|p| *p != spec::SOURCE && changed.contains(p)).collect();
        let at: Vec<String> = files.iter().flat_map(|p| pointers(p, places.get(*p), there.contains(p.as_str()))).collect();
        let named: BTreeSet<&str> = tests.iter().filter(|(_, t)| !t.ignored && spec::ids_in_name(&t.name, &prefixes).contains(&rule.id)).map(|(_, t)| t.name.as_str()).collect();
        let sentences = rule_sentences(&rule.text);
        text.push_str(&format!("\n{}, its words on `{base}`\n{}", rule.id, indented(rule.text.lines())));
        if !sentences.is_empty() {
            text.push_str("  sentences to check\n");
            for (i, s) in sentences.iter().enumerate() {
                text.push_str(&format!("    {}. {}\n", i + 1, clean(s)));
            }
        }
        text.push_str("  changed places\n");
        text.push_str(&if at.is_empty() { "    none left on the branch\n".to_string() } else { indented(at.iter().map(String::as_str)) });
        text.push_str(&if named.is_empty() { "  no test names it\n".to_string() } else { format!("  tests that name it\n{}", indented(named.iter().copied())) });
        rules.push(json!({"id": rule.id, "words": rule.text, "sentences": sentences, "places": at, "tests": named}));
    }
    let kind = |id: &str| kinds.get(id).map_or("its kind is not said".to_string(), |k| format!("{}; GOV-6 asks for {}", KINDS[*k].0, KINDS[*k].1));
    let words = |w: &Option<String>, none: &str| w.as_ref().map_or(format!("    {none}\n"), |w| indented(w.lines()));
    let mut changed_rules = Vec::new();
    for (id, (_, old, new)) in &spec_changes.rules {
        text.push_str(&format!("\n{id} changed ({})\n  old words\n{}  new words\n{}", kind(id), words(old, "none: the rule is new"), words(new, "none: the rule is taken out")));
        let said = kinds.get(id).map(|k| KINDS[*k]);
        changed_rules.push(json!({"id": id, "old": old, "new": new, "kind": said.map(|k| k.0), "reads": said.map(|k| k.2)}));
    }
    if let Some((old, new)) = &spec_changes.outside {
        let lines = |l: &[String], none: &str| if l.is_empty() { format!("    {none}\n") } else { indented(l.iter().map(String::as_str)) };
        text.push_str(&format!("\n{} changed outside its rules ({})\n  old lines\n{}  new lines\n{}", spec::SOURCE, kind(""), lines(old, "none"), lines(new, "none; if there are no old lines either, the order changed")));
    }
    let bug_reads_json = bug_reads.as_ref().map(|(_, added_rows, software_lines)| {
        json!({"added_lines": added_rows, "software_lines": software_lines})
    });
    let data = json!({"base": base, "findings": findings.iter().map(Finding::to_json).collect::<Vec<_>>(), "tests_compared": compared, "not_looked_at": uncommitted, "rules": rules, "changed_rules": changed_rules, "changed_outside": spec_changes.outside.as_ref().map(|(old, new)| json!({"old": old, "new": new})), "bug_reads": bug_reads_json, "closing": CLOSING});
    Ok(Report { findings, text, data, commits: commits.len() })
}

pub fn run(ctx: &Ctx) -> Outcome {
    if ctx.staged || ctx.args.get(1).is_some_and(|a| a == crate::commit_look::HOOK) {
        return crate::commit_look::run(ctx);
    }
    let refuse = |why: String, next: &str| Outcome { text: format!("{CLOSING}\n"), ..fail(2, why, next) };
    if let Some(extra) = ctx.args.get(1) {
        return refuse(format!("`check change` takes no `{}`", clean(extra)), "run `delphi check change [--base <branch>]`");
    }
    let git = match Git::open(ctx.repo.as_deref().unwrap_or_else(|| Path::new("."))) {
        Opened::Repo(g) => g,
        Opened::None => return refuse("this folder is in no git repository".into(), "run it in the branch's folder, or pass --repo <dir>"),
        Opened::Unknown(e) => return refuse(e, "make git work in this folder, then run it again"),
    };
    let base = ctx.base.as_deref().unwrap_or("main");
    let r = match look(&git, base) {
        Ok(r) => r,
        Err(e) => return refuse(e, "mend that, or name the local branch that holds the rules with --base <branch>"),
    };
    let count = |l: Level| r.findings.iter().filter(|f| f.level == l).count();
    let (stops, noted) = (count(Level::Failed), count(Level::Noted));
    let (word, next) = match (stops, noted) {
        (0, 0) => ("ok", "give the change to a reader who did not write it (`delphi skill show fresh-read`)"),
        (0, _) => ("noted", "tell the operator what is noted before asking for the yes to land it"),
        _ => ("failed", "do the next step on each failed line, then run `delphi check change` again"),
    };
    Outcome {
        code: i32::from(stops > 0),
        text: format!("{}\n{CLOSING}\n", r.text),
        verdict: format!("{stops} failed, {noted} noted, in {} commits against `{base}`", r.commits),
        next: next.into(),
        data: r.data,
        word: Some(word),
        exact: false,
    }
}
