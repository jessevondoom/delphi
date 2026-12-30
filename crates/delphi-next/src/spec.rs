//! `spec compile` and `spec show` (GOV-5, GOV-10, C17, C18): the rule index and the spec map, by code.
//!
//! A rule of `spec/CORE.md` opens `**<PREFIX>-<n> (<v0|v1|later>) <title>**` and runs to the next rule or heading. A contract test names
//! the rules it covers in its function name: `chk_3_chk_4_…`, or a range `chk_3_to_chk_7_…`. A rule is built when at least one test names
//! it; whether its mark "(not built)" is right is computed from that, and `spec compile` refuses a spec whose marks differ, whose rules
//! name a rule it does not hold, or whose "(guidance)" a test names. It notes a rule that names a host (GOV-19). The map is written to
//! `.cache/spec-map.json` beside the spec's repository root, never committed; a map older than its source is refused, and `spec show`
//! compiles the map in memory without writing when the file is missing or older than its source.

use crate::library::sha256_hex;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const SOURCE: &str = "spec/CORE.md";
pub const MAP: &str = ".cache/spec-map.json";
pub const TAG: &str = "(not built)";
/// The mark of a rule whose code or tests do not yet show all of it. It is typed, never computed.
pub const IN_BUILD: &str = "(in build)";
/// The mark of a rule for people and agents that no test of the program can show. No test names it.
pub const GUIDANCE: &str = "(guidance)";
const MARKS: [&str; 3] = [TAG, IN_BUILD, GUIDANCE];

/// The names of HOST-1's hosts and of their commands, as they are looked for in the other rules (GOV-19). "Claude Code" and "Copilot
/// CLI" open with the name of their command.
const HOSTS: [&str; 4] = ["claude", "copilot", "antigravity", "agy"];
const HOST_RULE: &str = "HOST-1";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub id: String,
    pub prefix: String,
    pub number: u32,
    pub version: String,
    pub title: String,
    /// The whole rule, verbatim: every paragraph, list and table of it.
    pub text: String,
    pub line: usize,
    pub chapter: usize,
    /// Its marks, at the end of its first paragraph and of the whole rule: more than one is an error.
    pub marks: Vec<&'static str>,
}

impl Rule {
    pub fn is(&self, mark: &str) -> bool {
        self.marks.contains(&mark)
    }

    /// Its title, or where it has none its first sentence, verbatim.
    pub fn summary(&self) -> &str {
        if !self.title.is_empty() {
            return &self.title;
        }
        let first = self.text.lines().next().unwrap_or_default();
        let body = first.strip_prefix("**").and_then(|l| l.split_once("**")).map_or(first, |(_, rest)| rest).trim();
        body.find(". ").map_or(body, |i| &body[..=i])
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    pub n: usize,
    pub title: String,
}

/// The opening of a rule, `**PREFIX-n (version) title**` at the start of a line: its id, prefix, number, version and title.
pub fn opening(line: &str) -> Option<(&str, &str, u32, &str, &str)> {
    let (head, _) = line.strip_prefix("**")?.split_once("**")?;
    let mut words = head.splitn(3, ' ');
    let id = words.next()?;
    let version = words.next()?.trim_matches(['(', ')']);
    let title = words.next().unwrap_or("").trim();
    let (prefix, num) = id.split_once('-')?;
    let named = !prefix.is_empty() && prefix.chars().all(|c| c.is_ascii_uppercase()) && !num.is_empty() && num.chars().all(|c| c.is_ascii_digit());
    (named && version.starts_with(['v', 'l'])).then(|| (id, prefix, num.parse().unwrap_or(0), version, title))
}

/// A spec as GOV-5 reads it: a rule runs from its opening to the next rule or `#` heading, blank lines, lists and tables included, and
/// neither counts inside a fenced code block.
pub struct Reading {
    pub chapters: Vec<Chapter>,
    pub rules: Vec<Rule>,
    /// The lines that belong to no rule, blank ones left out.
    pub outside: Vec<String>,
}

pub fn read(source: &str) -> Reading {
    let mut r = Reading { chapters: Vec::new(), rules: Vec::new(), outside: Vec::new() };
    let (mut inside, mut chapter, mut fence) = (false, 0, crate::md_links::Fence::default());
    for (i, l) in source.lines().enumerate() {
        if !fence.holds(l) {
            if let Some((id, prefix, number, version, title)) = opening(l) {
                r.rules.push(Rule { id: id.into(), prefix: prefix.into(), number, version: version.into(), title: title.into(), text: String::new(), line: i + 1, chapter, marks: Vec::new() });
                inside = true;
            } else if l.starts_with('#') && l.trim_start_matches('#').starts_with(' ') {
                inside = false;
                if let Some(h) = l.strip_prefix("## ") {
                    chapter = h.split('.').next().and_then(|d| d.trim().parse().ok()).unwrap_or(0);
                    r.chapters.push(Chapter { n: chapter, title: h.trim().to_string() });
                }
            }
        }
        match r.rules.last_mut().filter(|_| inside) {
            Some(rule) => {
                rule.text.push_str(l);
                rule.text.push('\n');
            }
            None if !l.trim().is_empty() => r.outside.push(l.trim_end().to_string()),
            None => {}
        }
    }
    for rule in &mut r.rules {
        rule.text.truncate(rule.text.trim_end().len());
        rule.marks = marks(&rule.text);
    }
    r
}

/// The spec's chapters and rules.
pub fn parse(text: &str) -> (Vec<Chapter>, Vec<Rule>) {
    let r = read(text);
    (r.chapters, r.rules)
}

/// The two lines that can end with a rule's mark: the last of its first paragraph, which a list, a table or a code block ends as an empty
/// line does, and the last of the whole rule.
fn ends(lines: &[&str]) -> BTreeSet<usize> {
    let starts_other = |l: &str| {
        let l = l.trim_start();
        l.is_empty() || crate::md_links::after_marker(l).len() < l.len() || ["|", ">", "```", "~~~"].iter().any(|m| l.starts_with(m))
    };
    let first = lines.iter().skip(1).position(|l| starts_other(l)).map_or(lines.len(), |i| i + 1);
    [first, lines.len()].into_iter().filter_map(|n| n.checked_sub(1)).collect()
}

fn marks(text: &str) -> Vec<&'static str> {
    let lines: Vec<&str> = text.trim_end().lines().map(str::trim_end).collect();
    let mut out = Vec::new();
    for i in ends(&lines) {
        let mut l = lines[i];
        while let Some((rest, mark)) = MARKS.iter().find_map(|m| Some((l.strip_suffix(m)?, *m))) {
            out.push(mark);
            l = rest.trim_end();
        }
    }
    out
}

/// A rule's text without "(not built)" and "(in build)", which end its first paragraph or the whole rule: putting one on or taking one
/// off is not a spec change. "(guidance)" stays, since putting that on or taking it off is one (GOV-6).
pub fn without_marks(text: &str) -> String {
    let mut lines: Vec<&str> = text.trim_end().lines().map(str::trim_end).collect();
    for i in ends(&lines) {
        while let Some(rest) = lines[i].strip_suffix(TAG).or_else(|| lines[i].strip_suffix(IN_BUILD)) {
            lines[i] = rest.trim_end();
        }
    }
    lines.join("\n").trim_end().to_string()
}

/// The rules a rule's text names, whole words of the form `CHK-9` with one of these prefixes.
fn names(text: &str, prefixes: &BTreeSet<String>) -> BTreeSet<String> {
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut out = BTreeSet::new();
    for (at, _) in text.match_indices('-') {
        let before = &text[..at];
        let prefix = &before[before.rfind(|c: char| !word(c) && c != '-').map_or(0, |i| i + before[i..].chars().next().map_or(1, char::len_utf8))..];
        let digits: String = text[at + 1..].chars().take_while(char::is_ascii_digit).collect();
        let whole = !text[at + 1 + digits.len()..].starts_with(word);
        if !digits.is_empty() && whole && prefixes.contains(prefix) {
            out.insert(format!("{prefix}-{digits}"));
        }
    }
    out
}

/// Where a rule's text holds the name of a host or of its command, as a whole word in any capitals: each time with the words around it.
fn host_names(text: &str) -> Vec<String> {
    let flat = text.replace('\n', " ");
    let low = flat.to_ascii_lowercase();
    let word = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let mut at: Vec<usize> = HOSTS.iter().flat_map(|h| low.match_indices(h).filter(|(i, _)| !word(low[..*i].chars().next_back()) && !word(low[i + h.len()..].chars().next())).map(|(i, _)| i).collect::<Vec<_>>()).collect();
    at.sort_unstable();
    let around = |i: usize| {
        let start = flat[..i].char_indices().rev().filter(|(_, c)| *c == ' ').nth(4).map_or(0, |(n, _)| n + 1);
        let end = flat[i..].char_indices().filter(|(_, c)| *c == ' ').nth(4).map_or(flat.len(), |(n, _)| i + n);
        flat[start..end].to_string()
    };
    at.into_iter().map(around).collect()
}

/// The rule ids a test's name covers, given the known prefixes (lowercase in names).
pub fn ids_in_name(name: &str, prefixes: &BTreeSet<String>) -> Vec<String> {
    let toks: Vec<&str> = name.split('_').collect();
    let mut out: Vec<String> = Vec::new();
    let mut k = 0;
    while k + 1 < toks.len() {
        let p = toks[k].to_uppercase();
        if prefixes.contains(&p) {
            if let Ok(n) = toks[k + 1].parse::<u32>() {
                // A range: `chk_3_to_chk_7`.
                if toks.get(k + 2) == Some(&"to") && toks.get(k + 3).map(|t| t.to_uppercase()) == Some(p.clone()) {
                    if let Some(m) = toks.get(k + 4).and_then(|t| t.parse::<u32>().ok()) {
                        for x in n..=m {
                            out.push(format!("{}-{}", p, x));
                        }
                        k += 5;
                        continue;
                    }
                }
                out.push(format!("{}-{}", p, n));
                k += 2;
                continue;
            }
        }
        k += 1;
    }
    out.dedup();
    out
}

/// A `#[test]` function in a Rust file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Test {
    pub name: String,
    pub line: usize,
    pub ignored: bool,
}

fn attr_bracket_delta(line: &str, in_str: &mut bool) -> isize {
    let mut delta: isize = 0;
    let mut esc = false;
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if *in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                *in_str = false;
            }
        } else if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            break;
        } else if b == b'"' {
            *in_str = true;
        } else if b == b'\'' {
            if bytes.get(i + 1) == Some(&b'\\')
                && let Some(rel) = bytes.get(i + 3..).and_then(|rest| rest.iter().position(|&c| c == b'\''))
            {
                i += 3 + rel + 1;
                continue;
            } else if bytes.get(i + 1) != Some(&b'\\')
                && let Some(ch) = line[i + 1..].chars().next().filter(|&c| c != '\'' && c != '\\')
            {
                let next = i + 1 + ch.len_utf8();
                if bytes.get(next) == Some(&b'\'') {
                    i = next + 1;
                    continue;
                }
            }
        } else if b == b'[' {
            delta += 1;
        } else if b == b']' {
            delta -= 1;
        }
        i += 1;
    }
    delta
}

fn strip_fn_prefix(mut s: &str) -> Option<&str> {
    loop {
        if let Some(rest) = s.strip_prefix("pub(") {
            let close = rest.find(')')?;
            s = rest[close + 1..].trim_start();
        } else if let Some(rest) = s.strip_prefix("pub").filter(|r| r.starts_with(char::is_whitespace)) {
            s = rest.trim_start();
        } else if let Some(rest) = s.strip_prefix("async").filter(|r| r.starts_with(char::is_whitespace)) {
            s = rest.trim_start();
        } else if let Some(rest) = s.strip_prefix("unsafe").filter(|r| r.starts_with(char::is_whitespace)) {
            s = rest.trim_start();
        } else {
            break;
        }
    }
    s.strip_prefix("fn ")
}

/// The tests in the text of one Rust file.
pub fn tests_in(text: &str) -> Vec<Test> {
    let mut out = Vec::new();
    let (mut armed, mut ignored) = (false, false);
    let mut attr_depth: usize = 0;
    let mut attr_in_str = false;
    let mut in_cfg_attr = false;
    for (i, l) in text.lines().enumerate() {
        let t = l.trim();
        if attr_depth > 0 {
            if t.starts_with("#[") {
                attr_depth = 0;
                attr_in_str = false;
                in_cfg_attr = false;
                (armed, ignored) = (false, false);
            } else if strip_fn_prefix(t).is_some() {
                attr_depth = 0;
                attr_in_str = false;
                in_cfg_attr = false;
            } else {
                if in_cfg_attr && t.contains("ignore") {
                    ignored = true;
                }
                attr_depth = attr_depth.saturating_add_signed(attr_bracket_delta(t, &mut attr_in_str));
                if attr_depth == 0 {
                    attr_in_str = false;
                    in_cfg_attr = false;
                }
                continue;
            }
        }
        if t.starts_with("#[") {
            let code = t.split("//").next().unwrap_or(t).trim_end();
            armed |= code == "#[test]";
            let is_cfg = t.starts_with("#[cfg_attr(");
            ignored |= t.starts_with("#[ignore") || (is_cfg && t.contains("ignore"));
            if armed || ignored || is_cfg {
                let mut in_str = false;
                attr_depth = 0usize.saturating_add_signed(attr_bracket_delta(t, &mut in_str));
                attr_in_str = attr_depth > 0 && in_str;
                in_cfg_attr = attr_depth > 0 && is_cfg;
            }
            continue;
        }
        if (armed || ignored) && (t.is_empty() || t.starts_with("//")) {
            continue;
        }
        if let Some(rest) = strip_fn_prefix(t).filter(|_| armed) {
            let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            out.push(Test { name, line: i + 1, ignored });
        }
        (armed, ignored) = (false, false);
    }
    out
}

/// Every `#[test]` function name in the Rust files under `dirs`, with its file. One marked `#[ignore]` is left out: no run shows that it
/// passes.
pub fn test_names(dirs: &[PathBuf]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for d in dirs {
        for e in walkdir::WalkDir::new(d).into_iter().flatten() {
            if !e.file_type().is_file() || e.path().extension().is_none_or(|x| x != "rs") {
                continue;
            }
            crate::wait::file_read();
            let Ok(text) = std::fs::read_to_string(e.path()) else {
                continue;
            };
            out.extend(tests_in(&text).into_iter().filter(|t| !t.ignored).map(|t| (t.name, e.path().display().to_string())));
        }
    }
    out
}

#[derive(Debug, Clone, Default)]
pub struct Index {
    pub source_sha: String,
    pub chapters: Vec<Chapter>,
    pub rules: Vec<Rule>,
    /// Rule id to the tests naming it.
    pub tests: BTreeMap<String, Vec<String>>,
    /// Tests naming an id the spec does not hold (retired or never written).
    pub unknown: Vec<(String, String)>,
    /// Rules whose mark differs from what the tests show: (id, marked "(not built)", named by a test).
    pub mismatched: Vec<(String, bool, bool)>,
    /// Rules with more than one mark, in one place or in two.
    pub twice: Vec<String>,
    /// Tests that name a rule marked "(guidance)": (test, id).
    pub guided: Vec<(String, String)>,
    /// Rules that name an id the spec does not hold: (rule, id).
    pub gone: Vec<(String, String)>,
    /// Rules that hold a host's name, each time with the words around it (GOV-19). A note, never a fault.
    pub hosts: Vec<(String, Vec<String>)>,
}

pub fn compile(source_text: &str, test_dirs: &[PathBuf]) -> Index {
    let (chapters, rules) = parse(source_text);
    let prefixes: BTreeSet<String> = rules.iter().map(|r| r.prefix.clone()).collect();
    let known: BTreeSet<String> = rules.iter().map(|r| r.id.clone()).collect();
    let mut tests: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut unknown = Vec::new();
    for (name, file) in test_names(test_dirs) {
        for id in ids_in_name(&name, &prefixes) {
            if known.contains(&id) {
                tests.entry(id).or_default().push(name.clone());
            } else {
                unknown.push((name.clone(), id));
            }
            let _ = &file;
        }
    }
    let mismatched = rules
        .iter()
        .filter(|r| !r.is(IN_BUILD) && !r.is(GUIDANCE))
        .filter_map(|r| {
            let built = tests.contains_key(&r.id);
            (r.is(TAG) == built).then(|| (r.id.clone(), r.is(TAG), built))
        })
        .collect();
    let twice = rules.iter().filter(|r| r.marks.len() > 1).map(|r| r.id.clone()).collect();
    let guided = rules.iter().filter(|r| r.is(GUIDANCE)).flat_map(|r| tests.get(&r.id).into_iter().flatten().map(|t| (t.clone(), r.id.clone()))).collect();
    let gone = rules.iter().flat_map(|r| names(&r.text, &prefixes).into_iter().filter(|id| !known.contains(id)).map(|id| (r.id.clone(), id))).collect();
    let hosts = rules.iter().filter(|r| r.id != HOST_RULE).map(|r| (r.id.clone(), host_names(&r.text))).filter(|(_, at)| !at.is_empty()).collect();
    Index { source_sha: sha256_hex(source_text.as_bytes()), chapters, rules, tests, unknown, mismatched, twice, guided, gone, hosts }
}

pub fn map_json(ix: &Index) -> Value {
    json!({
        "source": SOURCE,
        "source_sha256": ix.source_sha,
        "chapters": ix.chapters.iter().map(|c| json!({
            "n": c.n,
            "title": c.title,
            "rules": ix.rules.iter().filter(|r| r.chapter == c.n).map(|r| json!({
                "id": r.id, "version": r.version, "title": r.title, "summary": r.summary(), "line": r.line,
                "state": if ix.tests.contains_key(&r.id) { "built" } else { "not built" },
                "mark": r.marks.first().map(|m| m.trim_matches(['(', ')'])),
                "tests": ix.tests.get(&r.id).cloned().unwrap_or_default(),
            })).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
    })
}

/// The source and test directories of every crate: a rule's test can sit in any of them.
pub fn test_dirs(root: &Path) -> Vec<PathBuf> {
    let mut crates: Vec<PathBuf> = std::fs::read_dir(root.join("crates")).into_iter().flatten().flatten().map(|e| e.path()).collect();
    crates.sort();
    crates
        .iter()
        .flat_map(|c| [c.join("src"), c.join("tests")])
        .filter(|d| d.is_dir())
        .collect()
}

/// Whether a path of the repository lies in one of `test_dirs`, for a commit that is not checked out.
pub fn holds_tests(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    parts.len() > 3 && parts[0] == "crates" && matches!(parts[2], "src" | "tests") && path.ends_with(".rs")
}

fn cached_map(root: &Path, source: &str) -> Result<Value, String> {
    let map: Value = std::fs::read_to_string(root.join(MAP)).ok().and_then(|s| serde_json::from_str(&s).ok()).ok_or_else(|| "no spec map: it has not been compiled".to_string())?;
    if map["source_sha256"].as_str() != Some(sha256_hex(source.as_bytes()).as_str()) {
        return Err("the spec map is older than its source".into());
    }
    Ok(map)
}

/// Load the map, refusing one older than its source (GOV-10).
pub fn load_map(root: &Path) -> Result<Value, String> {
    let source = std::fs::read_to_string(root.join(SOURCE)).map_err(|e| format!("cannot read {}: {}", SOURCE, e))?;
    cached_map(root, &source)
}

/// Load the map when it matches its source, or compile it in memory without writing when the file is missing or older than its source (GOV-10).
pub fn load_or_compile_map(root: &Path) -> Result<Value, String> {
    let source = std::fs::read_to_string(root.join(SOURCE)).map_err(|e| format!("cannot read {}: {}", SOURCE, e))?;
    match cached_map(root, &source) {
        Ok(map) => Ok(map),
        Err(_) => Ok(map_json(&compile(&source, &test_dirs(root)))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC: &str =
        "# Core\n\n## 7. Checkers (CHK)\n\n**CHK-1 (v0) Deterministic.** No model.\nSecond line. (not built)\n\n**CHK-2 (v0) Marks.** Computed.\n\n## 13. Governance (GOV)\n\n**GOV-5 (v0) One spec.** Tags computed. (not built)\n";

    #[test]
    fn gov_5_rules_and_tags_parse() {
        let (chapters, rules) = parse(SPEC);
        assert_eq!(chapters.len(), 2);
        assert_eq!(rules.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), vec!["CHK-1", "CHK-2", "GOV-5"]);
        assert!(rules[0].is(TAG) && !rules[1].is(TAG));
        assert_eq!(rules[0].text, "**CHK-1 (v0) Deterministic.** No model.\nSecond line. (not built)");
        assert_eq!((rules[2].chapter, rules[0].line), (13, 5));
    }

    #[test]
    fn gov_5_ids_in_test_names_with_ranges() {
        let p: BTreeSet<String> = ["CHK", "GOV", "LIB"].iter().map(|s| s.to_string()).collect();
        assert_eq!(ids_in_name("chk_3_chk_4_an_answer", &p), vec!["CHK-3", "CHK-4"]);
        assert_eq!(ids_in_name("c4_chk_3_to_chk_5_set", &p), vec!["CHK-3", "CHK-4", "CHK-5"]);
        assert_eq!(ids_in_name("lib_5_guard_4_origin", &p), vec!["LIB-5"]);
        assert!(ids_in_name("sentences_end_at_a_stop", &p).is_empty());
    }

    #[test]
    fn gov_5_an_ignored_test_does_not_build_a_rule() {
        let t = tempfile::tempdir().unwrap();
        let text = "#[test]\n#[ignore]\nfn chk_1_a() {}\n#[ignore = \"slow\"]\n#[test]\nfn chk_2_b() {}\n#[test]\n#[cfg(unix)]\nfn gov_5_c() {}\n#[ignore]\nfn helper() {}\n#[test]\nfn chk_3_d() {}\n";
        std::fs::write(t.path().join("a.rs"), text).unwrap();
        let names: Vec<String> = test_names(&[t.path().to_path_buf()]).into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, vec!["gov_5_c", "chk_3_d"]);
    }

    #[test]
    fn gov_5_every_crate_of_the_workspace_is_scanned() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let dirs = test_dirs(&root);
        for e in std::fs::read_dir(root.join("crates")).unwrap().flatten().filter(|e| e.path().join("Cargo.toml").is_file()) {
            assert!(dirs.contains(&e.path().join("src")), "{:?} is not scanned", e.file_name());
        }
    }

    #[test]
    fn gov_5_compile_computes_states_and_mismatched_tags() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("a.rs"), "#[test]\nfn chk_1_x() {}\n#[test]\nfn chk_9_retired() {}\n").unwrap();
        let ix = compile(SPEC, &[t.path().to_path_buf()]);
        assert_eq!(ix.tests.keys().collect::<Vec<_>>(), vec!["CHK-1"]);
        assert_eq!(ix.unknown, vec![("chk_9_retired".to_string(), "CHK-9".to_string())]);
        // CHK-1 is tagged but tested; CHK-2 is untagged but untested; GOV-5 is tagged and untested: consistent.
        assert_eq!(ix.mismatched, vec![("CHK-1".to_string(), true, true), ("CHK-2".to_string(), false, false)]);
    }
}
