//! `delphi lint`: deterministic file-level checks (`specs/001` §7 test 1, §6.4; `specs/006` §5 checks 3–5).
//!
//! Every check works on a [`Tree`]: logical path → physical file. In `--repo` mode the logical path is
//! the repo-relative path. In workspace mode `doctor` builds an overlay of `base/`, `core/`, `team/`
//! and `local/` (`specs/006` §3.1).

use crate::frontmatter::{self, get_str, ROLES};
pub use delphi_engine::checks::{cap_errors, envelope_errors};
use crate::report::{Level, Report};
use crate::theme;
use regex::Regex;
use serde_yaml::{Mapping, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Repo,
    Workspace,
}

pub struct Tree {
    pub mode: Mode,
    pub files: BTreeMap<String, PathBuf>,
    /// Workspace mode: logical paths still byte-identical to the release seed.
    pub seeded: BTreeSet<String>,
    /// Workspace mode: the built-in (`base/`) files, before `core/` overrides are layered on.
    /// Narrow-only checks always compare against these (`specs/001` §2.3).
    pub builtin: BTreeMap<String, PathBuf>,
}

/// Directories never walked in a source repo.
const SKIP_DIRS: [&str; 5] = [".git", "target", "node_modules", ".delphi", ".claude"];
/// Markdown under these logical prefixes (or at these exact paths) must carry §5 provenance
/// frontmatter. Manifests, skills and theme packs have their own schemas (§2.1, §3.1, §6.2).
const GOVERNED: [&str; 8] = ["context/", "missions/", "specs/", "memory/agents/", "operator/memory/", "operator/profile.md", "operator/heuristics.md", "heuristics.md"];
/// Design records that are never seeded into a workspace; links *from seeded release files* to them
/// are `skipped` there. Links from the workspace's own files must resolve.
const UNSEEDED: [&str; 5] = ["specs/", "missions/", "OVERVIEW.md", "README.md", "crates/"];
/// Text files scanned for absolute home paths (REV-SEC-05).
const TEXT_EXTS: [&str; 11] = [".md", ".toml", ".rs", ".sh", ".py", ".json", ".yaml", ".yml", ".txt", ".js", ".ts"];
const COGNITIVE: [&str; 4] = ["deep-reasoning", "code-craft", "high-context-discovery", "fast-triage"];
/// The values of the optional `locus` field of a role or skill manifest (`specs/098` §3.2). Absent means `either`.
const LOCI: [&str; 3] = ["host", "inside", "either"];

/// `locus`, when a manifest has it, is one of [`LOCI`]. A value that is not (a number, a list, a word we do not know) fails, so
/// a typo cannot quietly leave a role or skill running where its author meant it not to.
fn locus_errors(fm: &Mapping) -> Option<String> {
    let v = fm.get(Value::String("locus".into()))?;
    if v.as_str().is_some_and(|s| LOCI.contains(&s)) {
        None
    } else {
        Some(format!("locus must be one of {} (specs/098 §3.2)", LOCI.join(", ")))
    }
}
pub const BODY_LINE_CAP: usize = 500;

impl Tree {
    pub fn from_repo(root: &Path) -> std::io::Result<Tree> {
        let mut files = BTreeMap::new();
        // `.git` is skipped at any depth; build and tooling directories only at the repo root, so a
        // governed directory such as `context/target/` is still linted.
        let walker = walkdir::WalkDir::new(root).into_iter().filter_entry(|e| {
            let name = e.file_name().to_string_lossy();
            !(e.file_type().is_dir() && (name == ".git" || name == "node_modules" || (e.depth() == 1 && SKIP_DIRS.contains(&name.as_ref()))))
        });
        for entry in walker {
            let entry = entry?;
            if !entry.file_type().is_dir() {
                let rel = entry.path().strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
                files.insert(rel, entry.path().to_path_buf());
            }
        }
        Ok(Tree { mode: Mode::Repo, files, seeded: BTreeSet::new(), builtin: BTreeMap::new() })
    }

    fn read(&self, logical: &str) -> Option<String> {
        self.files.get(logical).and_then(|p| fs::read_to_string(p).ok())
    }

    fn exists(&self, logical: &str) -> bool {
        let dir = format!("{}/", logical.trim_end_matches('/'));
        self.files.contains_key(logical) || self.files.keys().any(|k| k.starts_with(&dir))
    }

    fn with_ext<'a>(&'a self, exts: &'a [&'a str]) -> impl Iterator<Item = &'a String> + 'a {
        self.files.keys().filter(move |k| exts.iter().any(|e| k.ends_with(e)))
    }
}

pub fn run(tree: &Tree) -> Report {
    let mut r = Report::default();
    let names = theme_names(tree, &mut r);
    check_frontmatter(tree, &mut r);
    check_manifests(tree, &mut r);
    check_skills(tree, &mut r);
    check_envelopes(tree, &mut r);
    check_names(tree, &names, &mut r);
    check_caps(tree, &mut r);
    check_links(tree, &mut r);
    check_abs_paths(tree, &mut r);
    check_councils(tree, &mut r);
    check_memory_writes(tree, &mut r);
    check_spec_numbers(tree, &mut r);
    check_spec_group_lines(tree, &mut r);
    check_reviewed_by(tree, &mut r);
    check_options_considered(tree, &mut r);
    check_skill_roles(tree, &mut r);
    check_done_when(tree, &mut r);
    check_tracker_slices(tree, &mut r);
    check_changelog_fragments(tree, &mut r);
    check_parity_ledger(tree, &mut r);
    check_slice_tables(tree, &mut r);
    check_prototype_hash(tree, &mut r);
    r
}

// ── the parity ledger of spec 146 (§12.3; AC-18 to AC-21) ───────────────────

/// The ledger of the retirement's gate (`specs/146` §12.3 item 4).
pub const PARITY_LEDGER: &str = "missions/2026-12-03-app-control-plane-138a/146-parity-ledger.md";
const PARITY_SPEC: &str = "specs/146-";

/// What may close a row: the status words of `specs/146` §5 (`gap` is a row nothing covers yet; it closes only by the 138b slice
/// that owns it).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Kind {
    App,
    Terminal,
    Chat,
    A138,
    B138,
    Dropped,
    Gap,
}

impl Kind {
    fn word(self) -> &'static str {
        match self {
            Kind::App => "app",
            Kind::Terminal => "terminal",
            Kind::Chat => "chat",
            Kind::A138 => "138a",
            Kind::B138 => "138b",
            Kind::Dropped => "dropped",
            Kind::Gap => "gap",
        }
    }

    fn parse(w: &str) -> Option<Kind> {
        [Kind::App, Kind::Terminal, Kind::Chat, Kind::A138, Kind::B138, Kind::Dropped, Kind::Gap].into_iter().find(|k| k.word() == w)
    }
}

/// The status words a status cell of the spec names. A row marked `**gap**` anywhere is a gap: whatever else its cell says is a
/// fallback, not a status (§5.3). "terminal meanwhile" and "terminal fallback" name a fallback too.
fn kinds_in(cell: &str) -> BTreeSet<Kind> {
    let c = cell.to_ascii_lowercase();
    if c.contains("**gap**") {
        return [Kind::Gap, Kind::B138].into();
    }
    let word = |w: &str| Regex::new(&format!(r"(^|[^a-z0-9]){}([^a-z0-9]|$)", regex::escape(w))).unwrap();
    let mut k = BTreeSet::new();
    if c.contains("app (main)") {
        k.insert(Kind::App);
    }
    for (w, kind) in [("138a", Kind::A138), ("138b", Kind::B138), ("chat", Kind::Chat), ("dropped", Kind::Dropped)] {
        if word(w).is_match(&c) {
            k.insert(kind);
        }
    }
    if c.match_indices("terminal").any(|(i, _)| {
        let after = &c[i + "terminal".len()..];
        let before = c[..i].chars().next_back();
        !before.is_some_and(|ch| ch.is_ascii_alphanumeric()) && !after.starts_with(" meanwhile") && !after.starts_with(" fallback") && !after.starts_with(|ch: char| ch.is_ascii_alphanumeric())
    }) {
        k.insert(Kind::Terminal);
    }
    k
}

/// What `specs/146` says of the parity rows, read from its text (AC-21): the statuses each row may take, the rows that need a
/// rehearsal pass (§12.3 item 2), the 138a rows that need H6's live check (item 3), and the rows a halt keeps open (§12.4).
#[derive(Default, Debug)]
struct ParitySpec {
    allowed: BTreeMap<u32, BTreeSet<Kind>>,
    rehearsal: BTreeSet<u32>,
    live: BTreeSet<u32>,
    halt: BTreeSet<u32>,
}

fn numbers(s: &str) -> BTreeSet<u32> {
    Regex::new(r"\d+").unwrap().find_iter(s).filter_map(|m| m.as_str().parse().ok()).collect()
}

/// The lines of the section whose heading starts with `start`, up to the next heading of the same or a higher level.
fn section<'a>(text: &'a str, start: &str) -> Vec<&'a str> {
    let level = start.chars().take_while(|c| *c == '#').count();
    let mut out = Vec::new();
    let mut inside = false;
    for line in text.lines() {
        let hashes = line.chars().take_while(|c| *c == '#').count();
        if inside && hashes > 0 && hashes <= level && line[hashes..].starts_with(' ') {
            break;
        }
        if line.starts_with(start) {
            inside = true;
            continue;
        }
        if inside {
            out.push(line);
        }
    }
    out
}

/// A table line's cells, outer pipes removed. A cell may hold a pipe inside backticks, so callers read cells from the ends only.
fn cells(line: &str) -> Vec<&str> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = t.strip_suffix('|').unwrap_or(t);
    t.split('|').map(str::trim).collect()
}

fn row_number(cell: &str) -> Option<u32> {
    cell.split_whitespace().next()?.parse().ok()
}

/// Is this `## ` section an amendment the operator approved? Its heading says `(APPROVED)`, or its own text, before its first
/// subsection, has a `**Status: approved` line. A draft, or an amendment that states no status, is not.
fn amendment_approved(heading: &str, body: &[&str]) -> bool {
    heading.contains("(APPROVED)") || body.iter().take_while(|l| !l.starts_with("### ")).any(|l| l.trim_start().to_ascii_lowercase().starts_with("**status: approved"))
}

/// The spec's text without the amendments that are not approved (`specs/146` §12, §13: a draft amendment is a proposal and binds
/// nothing). Sections that are not amendments are kept whole.
fn approved_text(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if line.starts_with("## ") && line.contains("Amendment") {
            let end = lines[i + 1..].iter().position(|l| l.starts_with("## ") || l.starts_with("# ")).map(|j| i + 1 + j).unwrap_or(lines.len());
            if amendment_approved(line, &lines[i + 1..end]) {
                out.extend(&lines[i..end]);
            }
            i = end;
            continue;
        }
        out.push(line);
        i += 1;
    }
    out.join("\n")
}

fn parity_spec(text: &str) -> Result<ParitySpec, String> {
    let text = &approved_text(text);
    let mut p = ParitySpec::default();
    // Section 5.1: the status column is the last.
    for line in section(text, "### 5.1 ").into_iter().filter(|l| l.trim_start().starts_with('|')) {
        let c = cells(line);
        if let (Some(n), Some(status)) = (c.first().and_then(|f| row_number(f)), c.last()) {
            p.allowed.insert(n, kinds_in(status));
        }
    }
    if p.allowed.is_empty() {
        return Err("no row of section 5.1's checklist could be read".into());
    }
    // §12.2 (146-A1): "Now: closed by" (the cell before the last) replaces the status of the rows it names, and adds row 66.
    for line in section(text, "### 12.2 ").into_iter().filter(|l| l.trim_start().starts_with('|')) {
        let c = cells(line);
        if let (Some(n), true) = (c.first().and_then(|f| row_number(f)), c.len() >= 3) {
            p.allowed.insert(n, kinds_in(c[c.len() - 2]));
        }
    }
    // A later amendment's correction, in document order, in either form an approved amendment uses:
    // - a line `1. **Row 7** (...): `terminal`, ...` (146-A2), or `... is reclassed from `gap` (...) to `terminal`, ...` (146-A4), whose
    //   status is what follows "to";
    // - a table whose header has a `` `terminal` command `` column (146-A3 §14.2): each row it lists is `terminal`, plus whatever
    //   that row's command cell names (chat).
    let reclass = Regex::new(r"^\s*\d+\.\s+\*\*Row (\d+)\*\*(.*)$").unwrap();
    let mut command_col: Option<usize> = None; // counted from the row's end: a cell may hold a pipe inside backticks
    for line in text.lines() {
        if line.trim_start().starts_with('|') {
            let c = cells(line);
            if c.first().is_some_and(|f| f.eq_ignore_ascii_case("row")) {
                command_col = c.iter().position(|h| h.to_ascii_lowercase().contains("`terminal` command")).map(|i| c.len() - 1 - i);
            } else if let (Some(k), Some(n)) = (command_col, c.first().and_then(|f| row_number(f))) {
                if let Some(cell) = c.len().checked_sub(1 + k).filter(|i| *i > 0).map(|i| c[i]) {
                    let mut kinds = kinds_in(cell);
                    kinds.insert(Kind::Terminal);
                    p.allowed.insert(n, kinds);
                }
            }
            continue;
        }
        command_col = None;
        if let Some(m) = reclass.captures(line) {
            let rest = &m[2];
            let rest = rest.find("reclassed from").and_then(|i| rest[i..].find(" to ").map(|j| &rest[i + j + " to ".len()..])).unwrap_or(rest);
            p.allowed.insert(m[1].parse().unwrap_or(0), kinds_in(rest));
        }
    }
    let listed = |marker: &str, paren: bool| -> BTreeSet<u32> {
        let Some(line) = text.lines().find(|l| l.contains(marker)) else { return BTreeSet::new() };
        let rest = &line[line.find(marker).unwrap() + marker.len()..];
        match paren {
            true => rest.find('(').zip(rest.find(')')).map(|(a, b)| numbers(&rest[a..b])).unwrap_or_default(),
            false => numbers(rest),
        }
    };
    p.rehearsal = listed("**The six no-fallback rows**", true);
    p.live = listed("**The 138a rows**", true);
    p.halt = listed("The rows the remaining slices would close stay open:", false);
    for (what, set) in [("the no-fallback rows (§12.3 item 2)", &p.rehearsal), ("the 138a rows (§12.3 item 3)", &p.live), ("the rows a halt keeps open (§12.4)", &p.halt)] {
        if set.is_empty() {
            return Err(format!("{what} could not be read"));
        }
    }
    Ok(p)
}

/// Every test function under `crates/`: its name, and whether it is a test that is not ignored.
fn rust_tests(tree: &Tree) -> BTreeMap<String, bool> {
    let f = Regex::new(r"^\s*(?:pub(?:\([a-z]+\))?\s+)?(?:async\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)\s*[<(]").unwrap();
    let mut out: BTreeMap<String, bool> = BTreeMap::new();
    for path in tree.files.keys().filter(|p| p.starts_with("crates/") && p.ends_with(".rs")) {
        let Some(text) = tree.read(path) else { continue };
        let mut attrs: Vec<String> = Vec::new();
        for line in text.lines() {
            let t = line.trim_start();
            if t.starts_with("#[") {
                attrs.push(t.to_string());
                continue;
            }
            if t.starts_with("//") {
                continue;
            }
            if let Some(m) = f.captures(line) {
                let test = attrs.iter().any(|a| a.starts_with("#[test") || a.starts_with("#[tokio::test"));
                let ignored = attrs.iter().any(|a| a.starts_with("#[ignore") || (a.starts_with("#[cfg_attr") && a.contains("ignore")));
                let ok = out.entry(m[1].to_string()).or_insert(false);
                *ok |= test && !ignored;
            }
            attrs.clear();
        }
    }
    out
}

/// Why a named test does not count, or `None`. A Rust test is named by its function (a module or file prefix before `::` is
/// allowed); a TypeScript test by `app/test/<file>::<title>` or `ui/test/<file>::<title>`.
fn test_problem(tree: &Tree, rust: &BTreeMap<String, bool>, token: &str) -> Option<String> {
    if let Some((file, title)) = token.split_once("::").filter(|(f, _)| f.ends_with(".ts") || f.ends_with(".tsx")) {
        if !(file.starts_with("app/test/") || file.starts_with("ui/test/")) {
            return Some(format!("`{token}`: a TypeScript test is named under app/test or ui/test"));
        }
        let Some(text) = tree.read(file) else { return Some(format!("`{token}`: {file} does not exist")) };
        let calls: Vec<&str> = text.lines().filter(|l| l.contains(title) && (l.contains("test(") || l.contains("it(") || l.contains("test.") || l.contains("it."))).collect();
        return match calls.first() {
            None => Some(format!("`{token}`: no test of that title in {file}")),
            Some(l) if l.contains(".skip(") || l.contains(".todo(") || l.contains(".fixme(") => Some(format!("`{token}` is skipped")),
            Some(_) => None,
        };
    }
    let name = token.rsplit("::").next().unwrap_or(token);
    match rust.get(name) {
        None => Some(format!("`{token}`: no function of that name under crates/")),
        Some(false) => Some(format!("`{token}` is not a test that runs (no #[test], or #[ignore]d)")),
        Some(true) => None,
    }
}

fn backticked(cell: &str) -> Vec<&str> {
    cell.split('`').skip(1).step_by(2).filter(|t| !t.is_empty()).collect()
}

fn has_date(s: &str) -> bool {
    Regex::new(r"\b\d{4}-\d{2}-\d{2}\b").unwrap().is_match(s)
}

/// The value after `key:` in a `; `-separated cell, `operator-said:` taking the rest of the cell.
fn field<'a>(cell: &'a str, key: &str) -> Option<&'a str> {
    let pat = format!("{key}:");
    let (at, _) = cell.match_indices(&pat).find(|(i, _)| cell[..*i].chars().next_back().is_none_or(|c| c == ' ' || c == ';'))?;
    let rest = cell[at + key.len() + 1..].trim_start();
    Some(if key == "operator-said" { rest.trim() } else { rest.split(';').next().unwrap_or("").trim() })
}

/// `specs/146` §12.3: the parity ledger has a line for every row of section 5.1 (as amended), each line's status is one the spec
/// allows, a closed line carries evidence of its kind, every named test exists and runs, a closed slice row's tracker files say
/// built or merged, and T1's AC-11 table is there. Once `ui/` is gone (R1), an open row, a missing table or a day trial that is
/// absent, not a pass or without the operator's words fails too (AC-20). Source repo only, and only where spec 146 is.
fn check_parity_ledger(tree: &Tree, r: &mut Report) {
    const CHECK: &str = "parity-ledger";
    if tree.mode != Mode::Repo {
        return;
    }
    let Some(spec_text) = tree.files.keys().find(|k| k.starts_with(PARITY_SPEC) && k.ends_with(".md")).and_then(|k| tree.read(k)) else { return };
    let spec = match parity_spec(&spec_text) {
        Ok(s) => s,
        Err(e) => return r.fail(CHECK, PARITY_SPEC, format!("{e}: the ledger is checked against the spec's own text")),
    };
    let Some(ledger) = tree.read(PARITY_LEDGER) else {
        return r.fail(CHECK, PARITY_LEDGER, "the parity ledger is missing (specs/146 §12.3 item 4)");
    };
    let ui_gone = !tree.files.keys().any(|k| k.starts_with("ui/"));
    let rust = rust_tests(tree);
    let mut fail = |msg: String| r.fail(CHECK, PARITY_LEDGER, msg);
    if !ledger.to_ascii_lowercase().contains("an agent never writes an `operator-said:` field") {
        fail("the head must say that an agent never writes an `operator-said:` field (§12.3 item 4)".into());
    }
    let halt = ledger.lines().any(|l| l.trim_start().starts_with("halt:"));
    let pr = Regex::new(r"#\d+").unwrap();
    let tracker_ref = Regex::new(r"\b(\d\d\d[a-z]?)/([A-Za-z0-9][A-Za-z0-9.-]*)").unwrap();
    let version = Regex::new(r"\b\d+\.\d+\.\d+\b").unwrap();
    let mut seen: BTreeSet<u32> = BTreeSet::new();
    for line in section(&ledger, "## Rows").into_iter().filter(|l| l.trim_start().starts_with('|')) {
        let c = cells(line);
        let Some(n) = c.first().and_then(|f| row_number(f)) else { continue };
        if c.len() != 9 {
            fail(format!("row {n}: a line has 9 cells (#, status, kind, closed by, evidence, tracker, rehearsal, live check, note); it has {}", c.len()));
            continue;
        }
        let (status, kind_cell, closed_by, evidence, tracker, rehearsal, live) = (c[1], c[2], c[3], c[4], c[5], c[6], c[7]);
        let Some(allowed) = spec.allowed.get(&n) else {
            fail(format!("row {n} is not a row of specs/146 section 5.1"));
            continue;
        };
        if !seen.insert(n) {
            fail(format!("row {n} has more than one line"));
        }
        let mut kinds = BTreeSet::new();
        for w in kind_cell.split('+').map(str::trim) {
            match Kind::parse(w) {
                Some(k) if allowed.contains(&k) => {
                    kinds.insert(k);
                }
                Some(k) => fail(format!("row {n}: `{}` is not a status specs/146 gives this row (it allows {})", k.word(), allowed.iter().map(|k| k.word()).collect::<Vec<_>>().join(", "))),
                None => fail(format!("row {n}: `{w}` is not a status word (app, terminal, chat, 138a, 138b, dropped, gap)")),
            }
        }
        for t in backticked(evidence) {
            if let Some(why) = test_problem(tree, &rust, t) {
                fail(format!("row {n}: {why}"));
            }
        }
        let tests = backticked(evidence).len();
        let check = evidence.contains("check:") && has_date(evidence) && version.is_match(evidence);
        match status {
            "open" => {
                if ui_gone {
                    fail(format!("row {n} is open and ui/ is gone: R1 needs every row closed (AC-20)"));
                }
                continue;
            }
            "closed" => {}
            other => {
                fail(format!("row {n}: status `{other}` is neither `closed` nor `open`"));
                continue;
            }
        }
        if kinds.is_empty() || kinds.contains(&Kind::Gap) {
            fail(format!("row {n}: a gap is closed only by the slice that owns it (status 138b), with its evidence"));
        }
        if halt && spec.halt.contains(&n) && kinds.iter().any(|k| !matches!(k, Kind::Terminal | Kind::Dropped)) {
            fail(format!("row {n}: a halt keeps this row open unless an amendment reclasses it as terminal or dropped (§12.4)"));
        }
        if kinds.contains(&Kind::A138) || kinds.contains(&Kind::B138) {
            if !pr.is_match(closed_by) {
                fail(format!("row {n}: a slice's row names its merged pull request (#N) in `closed by`"));
            }
            if tests == 0 {
                fail(format!("row {n}: a slice's row names a test that exercises the row's act"));
            }
            let refs: Vec<_> = tracker_ref.captures_iter(tracker).collect();
            if refs.is_empty() {
                fail(format!("row {n}: a slice's row names its tracker row (for example 138a/A1)"));
            }
            for m in refs {
                let path = format!("{}/{}/{}.md", crate::tracker::DIR, &m[1], &m[2]);
                match tree.read(&path).map(|t| crate::tracker::parse_slice_file(&path, &t)) {
                    Some(Ok(f)) if f.state == "built" || f.state == "merged" => {}
                    Some(Ok(f)) => fail(format!("row {n}: tracker row {}/{} is `{}`, not built or merged", &m[1], &m[2], f.state)),
                    _ => fail(format!("row {n}: tracker row {}/{} is missing or unreadable", &m[1], &m[2])),
                }
            }
        }
        if (kinds.contains(&Kind::App) || kinds.contains(&Kind::Terminal) || kinds.contains(&Kind::Chat)) && tests == 0 && !check {
            fail(format!("row {n}: an app (main), terminal or chat row names a test, or a recorded check with its date and `delphi --version` (`check: ...`)"));
        }
        if kinds.contains(&Kind::Dropped) && !(evidence.contains("OD-5") || evidence.contains("146-A") || closed_by.contains("OD-5") || closed_by.contains("146-A")) {
            fail(format!("row {n}: a dropped row names the decision that dropped it (OD-5 or an amendment, 146-A…)"));
        }
        if spec.rehearsal.contains(&n) {
            let said = field(rehearsal, "operator-said").is_some_and(|s| !s.is_empty());
            let private = field(rehearsal, "private").is_some_and(|s| s.starts_with("yes") && s.len() > "yes".len());
            let ok = field(rehearsal, "outcome") == Some("pass") && field(rehearsal, "date").is_some_and(has_date) && field(rehearsal, "delphi").is_some_and(|v| version.is_match(v)) && field(rehearsal, "app").is_some_and(|v| version.is_match(v)) && private && said;
            if !ok {
                fail(format!("row {n} closes only on a rehearsal pass: outcome: pass; date; delphi; app; private: yes (and how); operator-said (§12.3 item 2, AC-19)"));
            }
            let extra: &[&str] = match n {
                19 => &["raised", "digest_answer", "digest_review", "review"],
                33 => &["choose"],
                _ => &[],
            };
            for k in extra {
                if field(rehearsal, k).is_none_or(str::is_empty) {
                    fail(format!("row {n}: the rehearsal records `{k}:` (§12.3 item 2)"));
                }
            }
        }
        if spec.live.contains(&n) && !(live.contains("pass") && has_date(live)) {
            fail(format!("row {n}: a 138a row needs 138b H6's live check recorded as passed, with its date (§12.3 item 3)"));
        }
    }
    for n in spec.allowed.keys().filter(|n| !seen.contains(n)) {
        fail(format!("row {n} of specs/146 section 5.1 has no line in the ledger"));
    }
    let ac11: Vec<&str> = section(&ledger, "## AC-11").into_iter().filter(|l| l.trim_start().starts_with('|')).skip(2).collect();
    if ac11.is_empty() {
        fail("T1's AC-11 table (`## AC-11`, each console-only test with its replacement and result) is missing".into());
    }
    for line in ac11 {
        let c = cells(line);
        for t in c.get(2).map(|r| backticked(r)).unwrap_or_default() {
            if let Some(why) = test_problem(tree, &rust, t) {
                fail(format!("AC-11 table: {why}"));
            }
        }
    }
    let day = ledger.lines().find_map(|l| l.trim_start().strip_prefix("day-trial:"));
    match day {
        None => fail("the `day-trial:` line is missing (§12.3 item 6)".into()),
        Some(d) if ui_gone && !(d.contains("pass") && has_date(d) && field(d, "operator-said").is_some_and(|s| !s.is_empty())) => {
            fail("ui/ is gone and the day trial is not a recorded pass with its date and the operator's words (AC-20)".into())
        }
        Some(_) => {}
    }
}

// ── per-slice tracker files (specs/135 §14.10) ─────────────────────────────

/// Is this path a per-slice tracker file of the source repository? Those carry the slice format, not provenance.
fn is_tracker_slice(tree: &Tree, path: &str) -> bool {
    tree.mode == Mode::Repo && path.strip_prefix(crate::tracker::DIR).is_some_and(|r| r.starts_with('/'))
}

/// Every file under the tracker directory is a per-slice file whose path, frontmatter and state are right and whose spec
/// number names a spec. Source repo only.
fn check_tracker_slices(tree: &Tree, r: &mut Report) {
    if tree.mode != Mode::Repo {
        return;
    }
    let numbers: BTreeSet<String> = tree.files.keys().filter_map(|p| p.strip_prefix("specs/").and_then(delphi_core::specdoc::spec_number)).collect();
    for path in tree.files.keys().filter(|p| is_tracker_slice(tree, p)) {
        match crate::tracker::parse_slice_file(path, &tree.read(path).unwrap_or_default()) {
            Err(errs) => errs.into_iter().for_each(|e| r.fail("tracker-slice", path.clone(), e)),
            Ok(f) if !numbers.contains(&f.spec) => r.fail("tracker-slice", path.clone(), format!("no spec is numbered {}", f.spec)),
            Ok(_) => {}
        }
    }
}

// ── the prototype of spec 151 (§14.2 rule 3, §14.4, §15.4; AC-A6-13) ─────────

/// Spec 151, its conformance ledger and the prototype both name by its SHA-256.
const PROTOTYPE_SPEC: &str = "specs/151-app-control-evolution.md";
const PROTOTYPE_LEDGER: &str = "specs/assets/151-app-control-evolution/conformance.md";
const PROTOTYPE_FILE: &str = "specs/assets/151-app-control-evolution/app-evolution-prototype-v2.html";

/// The one match of `re`'s first group in `text`; an error that says how many there are otherwise.
fn one_hash(text: &str, re: &str) -> Result<String, String> {
    let found: Vec<String> = Regex::new(re).unwrap().captures_iter(text).map(|c| c[1].to_string()).collect();
    match found.as_slice() {
        [one] => Ok(one.clone()),
        _ => Err(format!("expected one prototype hash, found {}", found.len())),
    }
}

/// The hash in rule 3 of §14.2, the line that adopts a version of the prototype. Only §14.2 is read.
fn hash_of_rule_3(spec: &str) -> Result<String, String> {
    let rules: Vec<&str> = spec.lines().skip_while(|l| !l.starts_with("### 14.2 ")).skip(1).take_while(|l| !l.starts_with("## ") && !l.starts_with("### ")).collect();
    one_hash(&rules.join("\n"), r"The version this section adopts is the file with SHA-256 `([0-9a-f]{64})`")
}

/// The prototype's own hash, the ledger's and rule 3's are one. The app has the same test (`app/test/conformance.test.ts`), but a pull
/// request of Markdown alone skips the app's tests, and this runs on every one. Silent only where none of the three files exists.
/// Source repo only: a workspace has no design records.
fn check_prototype_hash(tree: &Tree, r: &mut Report) {
    const CHECK: &str = "prototype-hash";
    let files = [PROTOTYPE_FILE, PROTOTYPE_LEDGER, PROTOTYPE_SPEC];
    if tree.mode != Mode::Repo || !files.iter().any(|f| tree.files.contains_key(*f)) {
        return;
    }
    let mut hashes = Vec::new();
    for f in files {
        let read = match tree.files.get(f) {
            None => Err("is missing, and the prototype, the ledger and the spec name one version together".to_string()),
            // The bytes of the file: a prototype that is not UTF-8 has a hash too.
            Some(p) => fs::read(p).map_err(|e| format!("cannot be read: {e}")).and_then(|bytes| match f {
                PROTOTYPE_FILE => Ok(delphi_engine::note_record::sha256(&bytes)),
                PROTOTYPE_LEDGER => one_hash(&String::from_utf8_lossy(&bytes), r"(?m)^- SHA-256: `([0-9a-f]{64})`\r?$"),
                _ => hash_of_rule_3(&String::from_utf8_lossy(&bytes)).map_err(|e| format!("§14.2 rule 3: {e}")),
            }),
        };
        match read {
            Ok(h) => hashes.push(h),
            Err(e) => r.fail(CHECK, f, format!("{e} (specs/151 §14.4, §15.4)")),
        }
    }
    if let [file, ledger, spec] = hashes.as_slice() {
        if file != ledger || file != spec {
            r.fail(CHECK, PROTOTYPE_LEDGER, format!(
                "the prototype, the ledger and the spec do not name one version: the file {file}, {PROTOTYPE_LEDGER} {ledger}, {PROTOTYPE_SPEC} §14.2 rule 3 {spec}. \
                 First add a row to the ledger for each visible change of the prototype. Then put the file's hash in both places. The operator approves the change, as an amendment of the spec."
            ));
        }
    }
}

// ── release-note fragments (specs/036 section 9) ─────────────────────────────

/// Every file under `changelog.d/` but its README is a well-formed fragment: a lowercase slug, a frontmatter block with one
/// `section:` line naming one of the five sections, a Markdown list item, no heading and no relative link. A malformed fragment
/// would stop the release pull request's `delphi release changelog --write`, so it fails here, in the pull request that adds it.
/// Source repo only.
fn check_changelog_fragments(tree: &Tree, r: &mut Report) {
    if tree.mode != Mode::Repo {
        return;
    }
    let prefix = format!("{}/", crate::release_notes::DIR);
    let mut files: Vec<(String, Option<String>)> = Vec::new();
    for path in tree.files.keys().filter(|p| p.starts_with(&prefix)) {
        let rest = &path[prefix.len()..];
        match rest.split_once('/') {
            // A file in a subdirectory: the directory is reported once, as the command reports it.
            Some((dir, _)) => {
                if !files.iter().any(|(n, _)| n == dir) {
                    files.push((dir.to_string(), None));
                }
            }
            None => files.push((rest.to_string(), tree.read(path))),
        }
    }
    for (name, why) in crate::release_notes::problems(&files) {
        r.fail("changelog-fragment", format!("{prefix}{name}"), format!("{why} (specs/036 section 9; see changelog.d/README.md)"));
    }
}

// ── "Options considered" in a new spec (specs/124 section 7) ───────────────────

/// The last spec number exempt from the "Options considered" rule: spec 124 made the rule, so it and every older spec predate it.
const OPTIONS_CONSIDERED_EXEMPT_THROUGH: u32 = 124;
/// What a missing section costs. Spec 124 OD-4: a warning for one release, then an error. The rule first ships in the release
/// after 0.6.4. The release after that one changes this constant to `Level::Fail`, in a change that also updates the test
/// `the_options_rule_starts_as_a_warning_and_the_repo_has_no_finding` and first confirms that `delphi lint --repo .` prints no
/// `spec-options` line on main. Nothing else needs to change: the check and its other test read this constant.
const OPTIONS_CONSIDERED_LEVEL: Level = Level::Warn;

/// A spec numbered above [`OPTIONS_CONSIDERED_EXEMPT_THROUGH`] carries a heading that says "Options considered" (any case, any
/// heading depth, a section number allowed), the section the `divergent-options` skill fills: at least three designs, not one.
/// A spec whose status is `superseded` is exempt, as is every older spec. The check reads the heading only: whether the options
/// are real is for review, not for a lint. Source repo only (a workspace's own `specs/` is the operator's).
fn check_options_considered(tree: &Tree, r: &mut Report) {
    if tree.mode != Mode::Repo {
        return;
    }
    for path in tree.files.keys() {
        let Some(number) = path.strip_prefix("specs/").and_then(delphi_core::specdoc::spec_number) else { continue };
        // "125a" is spec 125: the letter names a sibling, not a different age.
        let Ok(n) = number.trim_end_matches(|c: char| c.is_ascii_lowercase()).parse::<u32>() else { continue };
        if n <= OPTIONS_CONSIDERED_EXEMPT_THROUGH {
            continue;
        }
        let text = tree.read(path).unwrap_or_default();
        // No frontmatter is the frontmatter check's finding; without a status this check has nothing to go on.
        let Ok(doc) = frontmatter::parse(&text) else { continue };
        let Some(fm) = doc.frontmatter else { continue };
        if get_str(&fm, "status").is_some_and(|s| s.trim().eq_ignore_ascii_case("superseded")) {
            continue;
        }
        if !strip_fences(&doc.body).lines().any(|l| l.starts_with('#') && l.to_lowercase().contains("options considered")) {
            r.push(OPTIONS_CONSIDERED_LEVEL, "spec-options", path.clone(), format!("a spec numbered above {OPTIONS_CONSIDERED_EXEMPT_THROUGH} needs an \"Options considered\" section: at least three designs, one conventional, one that removes a named constraint and one by a named method, each with how it would be tested (spec 124 section 7; the `divergent-options` skill)"));
        }
    }
}

// ── slice tables a merge quote can read (specs/153 §12.2 item 7) ─────────────

/// What `slice-table` found wrong in an approved spec.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SliceTableKind {
    /// A heading whose title, after its number, starts with `Slices` has no `Slice` table before the next heading of its level.
    NoTable,
    /// An id is the first cell of two rows of the spec's `Slice` tables (spec 094 §22.2 refusal 4).
    Duplicate,
}

impl SliceTableKind {
    fn word(self) -> &'static str {
        match self {
            SliceTableKind::NoTable => "no-table",
            SliceTableKind::Duplicate => "duplicate",
        }
    }
}

/// The approved specs that failed `slice-table` when it was added, one entry per **violation**: the spec, the subject (the
/// heading's text for `no-table`, the id in lower case for `duplicate`) and the kind. A listed violation warns; any other
/// violation fails, even in a spec with a listed one, and a renamed heading is a new violation. The list only shrinks:
/// `every_slice_table_baseline_entry_still_fails` fails when an entry passes, so fix the spec and delete its line together
/// (specs/153 §12.2 item 7).
const SLICE_TABLE_BASELINE: &[(&str, &str, &str)] = &[
    ("specs/020-harness-tool-bridge.md", "10. Slices", "no-table"),
    ("specs/040-validator-role-and-fact-ratification.md", "19.5 Slices", "no-table"),
    ("specs/056-discovered-model-assignment.md", "m5", "duplicate"),
    ("specs/056-discovered-model-assignment.md", "m7", "duplicate"),
    ("specs/062-delphi-as-host-agent-mcp-server.md", "11. Slices (one per pull request; none starts before approval)", "no-table"),
    ("specs/068-research-capture-and-summary-pages.md", "9. Slices (one per pull request)", "no-table"),
    ("specs/071-host-plugin-marketplace-and-durable-mcp-enablement.md", "10. Slices (one per pull request; none starts before approval)", "no-table"),
    ("specs/080-kb-read-count-report.md", "1. Slices", "no-table"),
    ("specs/083-learning-signals-and-host-diagnostics.md", "s1", "duplicate"),
    ("specs/083-learning-signals-and-host-diagnostics.md", "s2", "duplicate"),
    ("specs/083-learning-signals-and-host-diagnostics.md", "s3", "duplicate"),
    ("specs/083-learning-signals-and-host-diagnostics.md", "s4", "duplicate"),
    ("specs/084-outcome-flip-question-resume-recap-learn-history.md", "s1", "duplicate"),
    ("specs/084-outcome-flip-question-resume-recap-learn-history.md", "s2", "duplicate"),
    ("specs/084-outcome-flip-question-resume-recap-learn-history.md", "s3", "duplicate"),
    ("specs/084-outcome-flip-question-resume-recap-learn-history.md", "s4", "duplicate"),
    ("specs/098-where-agents-run-host-first-locus-and-the-inside-exceptions.md", "13. Slices (one pull request each; none starts before approval)", "no-table"),
    ("specs/123-the-council-and-panel-from-a-host-who-sat-what-it-cost-a-tail-and-the-loop.md", "13. Slices and pull requests", "no-table"),
    ("specs/136-one-daemon-per-workspace-one-console-and-a-workspace-switcher-in-the-app.md", "s0", "duplicate"),
    ("specs/136-one-daemon-per-workspace-one-console-and-a-workspace-switcher-in-the-app.md", "s1", "duplicate"),
    ("specs/136-one-daemon-per-workspace-one-console-and-a-workspace-switcher-in-the-app.md", "s2", "duplicate"),
    ("specs/136-one-daemon-per-workspace-one-console-and-a-workspace-switcher-in-the-app.md", "s3", "duplicate"),
    ("specs/136-one-daemon-per-workspace-one-console-and-a-workspace-switcher-in-the-app.md", "s4", "duplicate"),
    ("specs/136-one-daemon-per-workspace-one-console-and-a-workspace-switcher-in-the-app.md", "s5", "duplicate"),
    ("specs/136-one-daemon-per-workspace-one-console-and-a-workspace-switcher-in-the-app.md", "s6a", "duplicate"),
];

/// The slice tables of a spec as `delphi merge --by-slice` reads them (spec 094 §22.2): every table whose header's first cell is
/// `Slice` (any case), a separator row right under it, and each row's first cell, backticks trimmed, as an id, in document order.
/// The reading is the merge parser's own, kept here because `crates/delphi/src/merge/**` is a gate path this check does not touch;
/// `slice_table_reading_matches_the_merge_parser` holds the two together on shared fixtures. Like the parser, it does not skip
/// fenced blocks.
pub(crate) struct SliceTables {
    /// Slice ids in document order.
    pub ids: Vec<String>,
    /// Ids (lower case) that are the first cell of two rows.
    pub dups: BTreeSet<String>,
    /// The line index of each `Slice` header row.
    pub headers: Vec<usize>,
}

pub(crate) fn slice_tables(text: &str) -> SliceTables {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = SliceTables { ids: Vec::new(), dups: BTreeSet::new(), headers: Vec::new() };
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let row_cells = |l: &str| -> Vec<String> { l.trim_matches('|').split('|').map(|c| c.trim().to_string()).collect() };
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim();
        if line.starts_with('|') {
            let header = row_cells(line).first().is_some_and(|c| c.eq_ignore_ascii_case("slice"));
            // The separator test, exactly as the parser writes it: `|` and `---`, or `:--` or `--:` anywhere.
            let sep = lines.get(i + 1).is_some_and(|l| {
                let t = l.trim();
                (t.starts_with('|') && t.contains("---")) || t.contains(":--") || t.contains("--:")
            });
            if header && sep {
                out.headers.push(i);
                i += 2;
                while i < lines.len() && lines[i].trim().starts_with('|') {
                    if let Some(first) = row_cells(lines[i].trim()).first() {
                        let id = first.trim_matches('`').trim();
                        if !id.is_empty() && !id.chars().all(|c| c == '-' || c == ':' || c == ' ') {
                            let lower = id.to_ascii_lowercase();
                            if !seen.insert(lower.clone()) {
                                out.dups.insert(lower);
                            }
                            out.ids.push(id.to_string());
                        }
                    }
                    i += 1;
                }
                continue;
            }
        }
        i += 1;
    }
    out
}

/// The headings outside fenced blocks, by the one spec parser (`delphi_core::specdoc::outline`, spec 088 section 2):
/// `(line index, level, text after the hashes, whether its title after its number starts with `Slices`)`.
fn slices_headings(text: &str) -> Vec<(usize, usize, String, bool)> {
    let lines: Vec<&str> = text.lines().collect();
    delphi_core::specdoc::outline(text)
        .into_iter()
        .map(|h| {
            let i = h.line - 1;
            let raw = lines.get(i).map(|l| l.trim_start_matches('#').trim().to_string()).unwrap_or_default();
            let slices = h.title.strip_prefix("Slices").is_some_and(|after| !after.starts_with(|c: char| c.is_alphanumeric()));
            (i, h.level as usize, raw, slices)
        })
        .collect()
}

/// The `slice-table` violations of a spec's text, or `None` for a spec that is not approved (drafts are not judged). Headings are
/// read in the approved text only (a draft amendment binds nothing); duplicates over the whole file, since the merge parser
/// reads every table in it.
pub(crate) fn slice_table_violations(text: &str) -> Option<Vec<(String, SliceTableKind)>> {
    let fm = frontmatter_of(text)?;
    if !get_str(&fm, "status").is_some_and(|s| s.trim().eq_ignore_ascii_case("approved")) {
        return None;
    }
    let mut out = Vec::new();
    let approved = approved_text(text);
    let tables = slice_tables(&approved);
    let heads = slices_headings(&approved);
    let total = approved.lines().count();
    for (k, (start, level, title, slices)) in heads.iter().enumerate() {
        if !slices {
            continue;
        }
        let end = heads[k + 1..].iter().find(|(_, l, _, _)| l <= level).map(|(i, _, _, _)| *i).unwrap_or(total);
        if !tables.headers.iter().any(|h| h > start && *h < end) {
            out.push((title.clone(), SliceTableKind::NoTable));
        }
    }
    for id in slice_tables(text).dups {
        out.push((id, SliceTableKind::Duplicate));
    }
    Some(out)
}

/// Every approved spec names its slices in a table whose header's first cell is `Slice`, under each heading that says `Slices`,
/// and no id is the first cell of two rows, so that a slice quote (`delphi merge --by-slice`, spec 094 §22.2) can read it. A
/// violation in [`SLICE_TABLE_BASELINE`] warns; any other fails. Source repo only (a workspace's own `specs/` is the operator's).
fn check_slice_tables(tree: &Tree, r: &mut Report) {
    check_slice_tables_against(tree, r, SLICE_TABLE_BASELINE);
}

fn check_slice_tables_against(tree: &Tree, r: &mut Report, baseline: &[(&str, &str, &str)]) {
    if tree.mode != Mode::Repo {
        return;
    }
    for path in tree.files.keys().filter(|p| p.strip_prefix("specs/").is_some_and(|n| !n.contains('/') && n.ends_with(".md"))) {
        let Some(found) = tree.read(path).as_deref().and_then(slice_table_violations) else { continue };
        for (subject, kind) in found {
            let listed = baseline.iter().any(|(p, s, k)| p == path && *s == subject && *k == kind.word());
            let level = if listed { Level::Warn } else { Level::Fail };
            let msg = match kind {
                SliceTableKind::NoTable => format!("heading `{subject}` names slices but has no table whose header's first cell is `Slice` before the next heading of its level, so a slice quote cannot read them (`delphi merge --by-slice`, spec 094 §22.2; specs/153 §12.2 item 7)"),
                SliceTableKind::Duplicate => format!("slice id `{subject}` is the first cell of two rows of this spec's `Slice` tables, so a slice quote naming it is refused (spec 094 §22.2 refusal 4; specs/153 §12.2 item 7)"),
            };
            let msg = if listed { format!("{msg} [baseline: fix it and delete its line from `SLICE_TABLE_BASELINE` in crates/delphi/src/lint.rs]") } else { msg };
            r.push(level, "slice-table", path.clone(), msg);
        }
    }
}

// ── a skill's roles agree with the manifests (specs/124 O-8) ─────────────────

/// Skills that authorize roles and that no manifest lists, on purpose: a role's `authorized_skills` is what puts a skill in its
/// skill index and in the text a task is routed by, and these are read on demand instead (`get_skill`). A skill must name at
/// least one role, so its list cannot be empty; this list is the other way to say "in no manifest".
/// - `reading-labels` authorizes every role: each search answer points at it (`specs/109` section 12). Listing it in thirteen
///   manifests would widen every role's skill list and routing text for a skill that is about results, not about a role's job.
/// - `work-breakdown-structures` and `critical-path-sequencing` lost their only listing role when spec 124 S2 narrowed the
///   administrator. Giving them to the orchestrator or the strategist would widen that role, which is the operator's call.
///
/// - `load-aware-scheduling` (`specs/135` §25.5) authorizes the orchestrator, the builder and the investigator (§23.2.7), but no
///   manifest lists it yet: listing it grows the orchestrator's compact pack past its `specs/106` A9 bound and the builder's past
///   its pre-A9 pin (`pack_size_tests.rs`), and shifts the investigator's routing text. Slice A9-L3 takes it off this list.
///
/// To take a name off: add the skill to the manifests of the roles it authorizes (or retire it), then delete the entry. The
/// check fails an entry that a manifest does list, so the two cannot be mixed.
const ON_DEMAND_SKILLS: [&str; 4] = ["reading-labels", "work-breakdown-structures", "critical-path-sequencing", "load-aware-scheduling"];

/// The built-in roles a built-in skill authorizes each list it in `authorized_skills`. The other direction (a manifest lists a
/// skill that does not authorize it) is a `manifest` failure already. Source repo only: in a workspace an override may narrow a
/// role's list, and a custom skill is attached by the operator, so disagreement there is not an error.
fn check_skill_roles(tree: &Tree, r: &mut Report) {
    if tree.mode != Mode::Repo {
        return;
    }
    let listed = |role: &str, skill: &str| load_fm(tree, &format!("agents/{role}/AGENT.md")).is_some_and(|m| str_list(&m, "authorized_skills").iter().any(|s| s == skill));
    for (path, name) in builtin_skills(tree) {
        let Some(fm) = load_fm(tree, &path) else { continue };
        let roles = str_list(&fm, "authorized_agents");
        if ON_DEMAND_SKILLS.contains(&name.as_str()) {
            let by: Vec<&str> = roles.iter().filter(|role| listed(role, &name)).map(String::as_str).collect();
            if !by.is_empty() {
                r.fail("skill-roles", path.clone(), format!("`{name}` is an on-demand skill (in no manifest) and is listed by {}: remove it from `ON_DEMAND_SKILLS` in crates/delphi/src/lint.rs, or from the manifest (specs/124 O-8)", by.join(", ")));
            }
            continue;
        }
        // A role with no manifest here is not this check's finding (the `skill` check names an unknown role).
        for role in roles.iter().filter(|role| tree.files.contains_key(&format!("agents/{role}/AGENT.md"))) {
            if !listed(role, &name) {
                r.fail("skill-roles", path.clone(), format!("authorizes `{role}`, whose manifest does not list `{name}` in authorized_skills: remove the role here, or add the skill to agents/{role}/AGENT.md, which widens that role's skill list (specs/124 O-8)"));
            }
        }
    }
}

/// The built-in skill packages of the source repo: (path, name) for `skills/<name>/SKILL.md`.
fn builtin_skills(tree: &Tree) -> Vec<(String, String)> {
    tree.files.keys().filter_map(|k| k.strip_prefix("skills/").and_then(|x| x.strip_suffix("/SKILL.md")).filter(|n| !n.contains('/')).map(|n| (k.clone(), n.to_string()))).collect()
}

// ── "Done when" in a new skill (specs/124 O-8) ───────────────────────────────

/// The skills that predate the rule and have no "Done when" section. Spec 124 asks the section of new skills only (those made
/// from spec 124 onward); the old ones are not retrofitted here. A lint cannot ask the history how old a directory is, so the
/// old ones are named. Give one a "Done when" section and delete its entry in the same change: a test fails on an entry that
/// no longer needs to be here, so this list only shrinks.
const DONE_WHEN_EXEMPT: [&str; 16] = [
    "critical-path-sequencing",
    "delphi-attribution",
    "dual-horizon-search",
    "encyclopedia-synthesis",
    "hypothesis-flipping",
    "oblique-strategies",
    "reading-labels",
    "socratic-interrogation",
    "spec-driven-build",
    "strategic-pattern-matching",
    "systems-pattern-catalog",
    "tonal-calibration",
    "tui-design",
    "user-joy-heuristics",
    "work-breakdown-structures",
    "workspace-administration",
];
/// What a missing section costs: a warning, as the "Options considered" rule started (see [`OPTIONS_CONSIDERED_LEVEL`]). Spec 124
/// sets no date for making it an error. Changing this to `Level::Fail` is one line, in a change that also updates the test
/// `the_done_when_rule_is_a_warning_and_the_repo_has_no_finding` and first confirms `delphi lint --repo .` prints no
/// `skill-done-when` line on main.
const DONE_WHEN_LEVEL: Level = Level::Warn;

/// Whether a skill body has a heading that says "Done when" (any case, any depth). A line in a fenced block does not count.
fn has_done_when(body: &str) -> bool {
    strip_fences(body).lines().any(|l| l.starts_with('#') && l.to_lowercase().contains("done when"))
}

/// A built-in skill not in [`DONE_WHEN_EXEMPT`] has a "Done when" section: what finished looks like, checkable by someone who
/// was not there. The check reads the heading only; whether the conditions are good is for review. Source repo only.
fn check_done_when(tree: &Tree, r: &mut Report) {
    if tree.mode != Mode::Repo {
        return;
    }
    for (path, name) in builtin_skills(tree) {
        if DONE_WHEN_EXEMPT.contains(&name.as_str()) {
            continue;
        }
        let text = tree.read(&path).unwrap_or_default();
        // A skill with no parseable frontmatter is the `skill` check's finding.
        let Ok(doc) = frontmatter::parse(&text) else { continue };
        if !has_done_when(&doc.body) {
            r.push(DONE_WHEN_LEVEL, "skill-done-when", path.clone(), "a skill made from spec 124 onward needs a \"Done when\" section: what finished looks like, checkable by someone who was not there (specs/124 O-8)");
        }
    }
}

// ── a review a spec cites (specs/104 section 13 G5) ──────────────────────────

/// A spec may cite the review it rests on: `reviewed_by: [panel:<council id>, council:<council id>]`. Each id must resolve to a
/// Council or Panel record under `missions/*/councils/` in this repo (the record's `council_id:` line), and a cited Panel whose record
/// says `counts_as_independent_review: false` fails, naming the record's reasons (`not_independent_because`: the moderator did not
/// witness that its seats ran apart, or only one model family gave stances; specs/104 section 12 A8). A spec with no
/// `reviewed_by` is not touched, and nothing here requires a review. Source repo only.
fn check_reviewed_by(tree: &Tree, r: &mut Report) {
    if tree.mode != Mode::Repo {
        return;
    }
    let mut cited: Vec<(String, Vec<Value>)> = Vec::new();
    for path in tree.files.keys().filter(|p| p.strip_prefix("specs/").is_some_and(|n| !n.contains('/') && n.ends_with(".md"))) {
        let Some(fm) = tree.read(path).as_deref().and_then(frontmatter_of) else { continue };
        match fm.get(Value::String("reviewed_by".into())) {
            None => {}
            Some(Value::Sequence(s)) => cited.push((path.clone(), s.clone())),
            Some(_) => r.fail("reviewed-by", path.clone(), "`reviewed_by` must be a list such as `[panel:<council id>, council:<council id>]`"),
        }
    }
    if cited.is_empty() {
        return;
    }
    // council id -> (venue, counts as an independent review, why not), from the records under missions/. A record written before
    // `not_independent_because` was kept (specs/104 section 12 A8, amended 2026-11-21) did not count only for its witness.
    let record = Regex::new(r"^missions/[^/]+/councils/\d{3}-[^/]+\.md$").unwrap();
    let mut records: BTreeMap<String, (String, bool, Vec<String>)> = BTreeMap::new();
    for path in tree.with_ext(&[".md"]).filter(|p| record.is_match(p)) {
        let Some(fm) = tree.read(path).as_deref().and_then(frontmatter_of) else { continue };
        let Some(id) = get_str(&fm, "council_id") else { continue };
        let counts = fm.get(Value::String("counts_as_independent_review".into())) != Some(&Value::Bool(false));
        let because: Vec<String> = get_str(&fm, "not_independent_because").map(|b| b.split(',').map(|r| r.trim().to_string()).filter(|r| !r.is_empty()).collect()).unwrap_or_default();
        records.insert(id.to_string(), (get_str(&fm, "venue").unwrap_or("").to_string(), counts, because));
    }
    for (path, items) in cited {
        for item in items {
            let Some((kind, id)) = item.as_str().and_then(|s| s.split_once(':')).filter(|(k, id)| matches!(*k, "panel" | "council") && !id.trim().is_empty() && !id.contains(char::is_whitespace)) else {
                r.fail("reviewed-by", path.clone(), format!("`reviewed_by` entry {item:?} is malformed: write `panel:<council id>` or `council:<council id>`"));
                continue;
            };
            match records.get(id) {
                None => r.fail("reviewed-by", path.clone(), format!("`reviewed_by` cites `{kind}:{id}`, which resolves to no Council or Panel record under missions/")),
                Some((venue, false, because)) if venue == "panel" => {
                    let why = if because.is_empty() { vec![delphi_engine::council_panel::NOT_WITNESSED.to_string()] } else { because.clone() };
                    let why = why.iter().map(|b| delphi_engine::council_panel::not_independent_clause(b)).collect::<Vec<_>>().join("; and ");
                    r.fail("reviewed-by", path.clone(), format!("`reviewed_by` cites `{kind}:{id}`, a Panel whose record says it does not count as an independent review ({why})"))
                }
                Some(_) => {}
            }
        }
    }
}

// ── a group named in a spec (specs/088 section 4.1) ───────────────────────────

/// A spec's group is declared in one place, the hand-written groups file the spec compile reads, and a `group:` line in a spec's
/// own frontmatter is ignored. The warning stops the line from being believed: a reader would take it for the truth when it is
/// dead text, and adding it to an approved spec would change that spec's hash. Source repo only.
fn check_spec_group_lines(tree: &Tree, r: &mut Report) {
    if tree.mode != Mode::Repo {
        return;
    }
    for path in tree.files.keys().filter(|p| p.strip_prefix("specs/").is_some_and(|n| !n.contains('/') && n.ends_with(".md"))) {
        let Some(fm) = tree.read(path).as_deref().and_then(frontmatter_of) else { continue };
        if fm.contains_key("group") {
            r.warn("spec-group-line", path.clone(), "a `group:` line in a spec's frontmatter is ignored; a spec's group is declared in the groups file (spec 088 section 4.1)");
        }
    }
}

// ── spec numbers (specs/090) ────────────────────────────────────────────────

/// A spec number (three digits and an optional letter, as in `005a`) names exactly one file directly under `specs/`. Two
/// sessions taking the next number at once produced the clashes that spec 090 removed, so this check has no allowlist: the
/// pull request that adds a second file with a taken number fails, and its author gives the new, unmerged spec the next free
/// number. Source repo only (a workspace's own `specs/` is the operator's).
fn check_spec_numbers(tree: &Tree, r: &mut Report) {
    if tree.mode != Mode::Repo {
        return;
    }
    let mut by_number: BTreeMap<String, Vec<&String>> = BTreeMap::new();
    for path in tree.files.keys() {
        // Directly under `specs/` only: a path below it has a `/` in the name and is not a spec file name.
        if let Some(number) = path.strip_prefix("specs/").and_then(delphi_core::specdoc::spec_number) {
            by_number.entry(number).or_default().push(path);
        }
    }
    for (number, paths) in by_number.into_iter().filter(|(_, p)| p.len() > 1) {
        let list = paths.iter().map(|p| p.as_str()).collect::<Vec<_>>().join(", ");
        for p in &paths {
            r.fail("spec-number", p.to_string(), format!("spec number {} is used by {} files ({}); a number names one spec, so give the newer one the next free number", number, paths.len(), list));
        }
    }
}

// ── memory write paths (specs/050 ML-6) ─────────────────────────────────────

/// Every path that writes memory must be listed, with its proof, in `delphi_engine::memory_audit`. Source repo only.
fn check_memory_writes(tree: &Tree, r: &mut Report) {
    if tree.mode != Mode::Repo || !tree.files.contains_key("crates/delphi-engine/src/memory_audit.rs") {
        return;
    }
    let sources: Vec<(String, String)> = tree.with_ext(&[".rs"]).filter(|k| k.starts_with("crates/")).filter_map(|k| Some((k.clone(), tree.read(k)?))).collect();
    for (path, msg) in delphi_engine::memory_audit::audit(&sources) {
        r.fail("memory-write-sites", path, msg);
    }
}

// ── Council artifacts (specs/003 §4.1) ──────────────────────────────────────

/// A Council record written by the runtime (`council_format: 1` in its frontmatter) must carry a Minority
/// Report that matches its own structured Round 2 output: nothing dropped, nothing invented as unanimity.
fn check_councils(tree: &Tree, r: &mut Report) {
    let council = Regex::new(r"^missions/[^/]+/councils/\d{3}-[^/]+\.md$").unwrap();
    for path in tree.with_ext(&[".md"]).filter(|p| council.is_match(p)) {
        let text = tree.read(path).unwrap_or_default();
        let head = text.split("\n---").next().unwrap_or("");
        if !head.contains("council_format: 1") {
            continue;
        }
        for problem in delphi_engine::council::lint_artifact(&text) {
            r.fail("council", path.clone(), problem);
        }
    }
}

// ── theme packs ─────────────────────────────────────────────────────────────

fn theme_names(tree: &Tree, r: &mut Report) -> Vec<String> {
    let mut names = Vec::new();
    let packs: Vec<&String> = tree.files.keys().filter(|k| k.starts_with("themes/") && k.ends_with("/theme.md")).collect();
    for p in packs {
        match theme::parse(&tree.read(p).unwrap_or_default()) {
            Ok(t) => names.extend(t.display_names()),
            Err(errs) => {
                for e in errs {
                    r.fail("theme", p.clone(), e);
                }
            }
        }
    }
    names.sort();
    names.dedup();
    names
}

// ── provenance frontmatter (specs/001 §5) ───────────────────────────────────

fn check_frontmatter(tree: &Tree, r: &mut Report) {
    for path in tree.with_ext(&[".md"]) {
        if !GOVERNED.iter().any(|g| if g.ends_with('/') { path.starts_with(g) } else { path == g }) || is_tracker_slice(tree, path) {
            continue;
        }
        let text = tree.read(path).unwrap_or_default();
        match frontmatter::parse(&text) {
            Err(e) => r.fail("frontmatter", path.clone(), e),
            Ok(doc) => match doc.frontmatter {
                None => r.fail("frontmatter", path.clone(), "missing provenance frontmatter (specs/001 §5)"),
                Some(fm) => {
                    let errs = if delphi_engine::finding_record::is_finding_path(path) { frontmatter::check_finding_provenance(&fm) } else { frontmatter::check_provenance(&fm) };
                    for e in errs {
                        r.fail("frontmatter", path.clone(), e);
                    }
                }
            },
        }
    }
}

// ── agent manifests (specs/001 §2) ──────────────────────────────────────────

pub fn catalog_skills(tree: &Tree) -> BTreeSet<String> {
    let re = Regex::new(r"(?m)^\| `([a-z0-9-]+)` \|").unwrap();
    let text = tree.read("skills/CATALOG.md").unwrap_or_default();
    re.captures_iter(&text).map(|c| c[1].to_string()).collect()
}

fn check_manifests(tree: &Tree, r: &mut Report) {
    let manifests: Vec<String> = tree
        .files
        .keys()
        .filter(|k| k.starts_with("agents/") && k.ends_with("/AGENT.md"))
        .cloned()
        .collect();
    for path in manifests {
        let dir = path.trim_start_matches("agents/").trim_end_matches("/AGENT.md").to_string();
        let text = tree.read(&path).unwrap_or_default();
        let builtin = dir.strip_prefix("custom/").map(|id| builtin_fm(tree, id));
        let (fails, warns) = manifest_findings(tree, &text, &dir, builtin);
        for e in fails {
            r.fail("manifest", path.clone(), e);
        }
        for w in warns {
            r.warn("manifest", path.clone(), w);
        }
    }
}

/// The built-in manifest for `id`, from `base/` in workspace mode.
pub fn builtin_fm(tree: &Tree, id: &str) -> Option<Mapping> {
    let key = format!("agents/{}/AGENT.md", id);
    let path = tree.builtin.get(&key).or_else(|| tree.files.get(&key))?;
    fs::read_to_string(path).ok().and_then(|t| frontmatter::parse(&t).ok()).and_then(|d| d.frontmatter)
}

/// All checks for one manifest. `dir` is `<id>` or `custom/<id>`. `builtin` is `Some` for an override
/// (`custom/`, `core/`, `operator/core/`); its inner `None` means there is no built-in to narrow.
/// Returns (failures, warnings).
pub fn manifest_findings(tree: &Tree, text: &str, dir: &str, builtin: Option<Option<Mapping>>) -> (Vec<String>, Vec<String>) {
    let mut fails = Vec::new();
    let mut warns = Vec::new();
    let doc = match frontmatter::parse(text) {
        Ok(d) => d,
        Err(e) => return (vec![e], warns),
    };
    let fm = match doc.frontmatter {
        Some(m) => m,
        None => return (vec!["missing frontmatter".into()], warns),
    };
    fails.extend(manifest_errors(&fm, dir));
    let lines = doc.body.lines().count();
    if lines > BODY_LINE_CAP {
        fails.push(format!("body is {} lines (cap {})", lines, BODY_LINE_CAP));
    }
    let id = get_str(&fm, "id").unwrap_or("").to_string();
    let catalog = catalog_skills(tree);
    let mut planned = 0;
    for s in str_list(&fm, "authorized_skills") {
        if let Some(pkg) = skill_package(tree, &s) {
            let agents = load_fm(tree, &pkg).map(|m| str_list(&m, "authorized_agents")).unwrap_or_default();
            if !agents.contains(&id) {
                fails.push(format!("skill `{}` does not list `{}` in authorized_agents (specs/001 §2.3)", s, id));
            }
        } else if catalog.contains(&s) {
            planned += 1;
        } else {
            fails.push(format!("authorized skill `{}` is neither packaged nor in skills/CATALOG.md", s));
        }
    }
    if planned > 0 {
        warns.push(format!("{} authorized skill(s) are `planned` (catalog only, no SKILL.md yet)", planned));
    }
    match builtin {
        None => {}
        Some(None) => fails.push(format!("override of `{}` has no built-in manifest", id)),
        Some(Some(b)) => fails.extend(override_widening(&b, &fm, &|s| attachable_skill(tree, &b, s))),
    }
    (fails, warns)
}

/// Package path for a skill, by precedence: operator, team custom, built-in.
fn skill_package(tree: &Tree, skill: &str) -> Option<String> {
    [format!("operator/skills/{}/SKILL.md", skill), format!("skills/custom/{}/SKILL.md", skill), format!("skills/{}/SKILL.md", skill)]
        .into_iter()
        .find(|k| tree.files.contains_key(k))
}

/// Frontmatter of a document's text, when it has a parseable one.
pub fn frontmatter_of(text: &str) -> Option<Mapping> {
    frontmatter::parse(text).ok().and_then(|d| d.frontmatter)
}

pub fn load_fm(tree: &Tree, logical: &str) -> Option<Mapping> {
    tree.read(logical).and_then(|t| frontmatter::parse(&t).ok()).and_then(|d| d.frontmatter)
}

/// D-21: a ratified custom/operator skill may be attached when each of its `required_permissions`
/// is already granted in full by the built-in role's scope. (Ratification is checked by `doctor`.)
pub fn attachable_skill(tree: &Tree, builtin: &Mapping, skill: &str) -> bool {
    let pkg = ["operator/skills/", "skills/custom/"].iter().map(|p| format!("{}{}/SKILL.md", p, skill)).find(|k| tree.files.contains_key(k));
    let skill_fm = match pkg.and_then(|k| load_fm(tree, &k)) {
        Some(m) => m,
        None => return false,
    };
    let perms = match string_seq(skill_fm.get(Value::String("required_permissions".into()))) {
        Some(p) => p,
        None => return false,
    };
    let scope = builtin.get(Value::String("default_access_scope".into())).and_then(|v| v.as_mapping());
    let has = |k: &str, want: &str| scope.map(|s| seq_strs(s.get(Value::String(k.into()))).iter().any(|g| g == want)).unwrap_or(false);
    perms.iter().all(|p| match p.as_str() {
        "read:all" => has("read", "*"),
        "write:worktree" => has("write", "@worktree/**"),
        "write:missions" => has("write", "missions/**"),
        "shell:scoped_scripts" => has("execute", "shell-worktree-scoped"),
        _ => false,
    })
}

/// `Some(list)` when `v` is a sequence of strings; `None` when it is missing, not a list, or holds
/// anything other than strings.
fn string_seq(v: Option<&Value>) -> Option<Vec<String>> {
    v?.as_sequence()?.iter().map(|x| x.as_str().map(String::from)).collect()
}

// ── skill packages (specs/001 §3.1) ─────────────────────────────────────────

const SKILL_PERMISSIONS: [&str; 5] = ["read:all", "write:worktree", "write:missions", "shell:scoped_scripts", "network:gated"];
const SANDBOX_MODES: [&str; 3] = ["readonly", "worktree-isolated", "outbound-gated"];

fn check_skills(tree: &Tree, r: &mut Report) {
    let pkgs: Vec<String> = tree.files.keys().filter(|k| (k.starts_with("skills/") || k.starts_with("operator/skills/")) && k.ends_with("/SKILL.md")).cloned().collect();
    for path in pkgs {
        let text = tree.read(&path).unwrap_or_default();
        let doc = match frontmatter::parse(&text) {
            Ok(d) => d,
            Err(e) => {
                r.fail("skill", path.clone(), e);
                continue;
            }
        };
        let fm = match doc.frontmatter {
            Some(m) => m,
            None => {
                r.fail("skill", path.clone(), "missing frontmatter");
                continue;
            }
        };
        let custom = path.starts_with("skills/custom/") || path.starts_with("operator/skills/");
        let dir = path.trim_end_matches("/SKILL.md").rsplit('/').next().unwrap_or("").to_string();
        for e in skill_errors(&fm, &dir, custom) {
            r.fail("skill", path.clone(), e);
        }
        let lines = doc.body.lines().count();
        if lines > BODY_LINE_CAP {
            r.fail("skill", path.clone(), format!("body is {} lines (cap {})", lines, BODY_LINE_CAP));
        }
        let pkg = path.trim_end_matches("SKILL.md");
        for e in skill_package_errors(&doc.body, &fm, &|rel| tree.files.contains_key(&format!("{}{}", pkg, rel))) {
            r.fail("skill", path.clone(), e);
        }
    }
}

/// What a `SKILL.md` promises about its own package: every `templates/` or `assets/` file (the Agent Skills spelling) and declared script it names exists, and
/// every `delphi check <kind>` it tells an agent to run is a kind the binary has. `has` probes the package directory.
pub fn skill_package_errors(body: &str, fm: &Mapping, has: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut errs = Vec::new();
    let template = Regex::new(r"\b(?:templates|assets)/[A-Za-z0-9_.-]+").unwrap();
    for m in template.find_iter(body) {
        if !has(m.as_str()) {
            errs.push(format!("names `{}`, which is not in the package", m.as_str()));
        }
    }
    // Spec 106 §15.2 item 1: a command trigger names a section the skill has.
    if let Ok(t) = fm.get(Value::String("load_when".into())).map(delphi_engine::skill_index::LoadWhen::parse).transpose() {
        errs.extend(t.map(|t| t.command_section_errors(body)).unwrap_or_default());
    }
    let check = Regex::new(r"delphi check ([a-z][a-z-]*)").unwrap();
    for c in check.captures_iter(body) {
        if !crate::check::KINDS.contains(&&c[1]) {
            errs.push(format!("runs `delphi check {}`, which is not a check kind ({})", &c[1], crate::check::KINDS.join(", ")));
        }
    }
    for sc in fm.get(Value::String("deterministic_scripts".into())).and_then(|v| v.as_sequence()).into_iter().flatten() {
        if let Some(p) = sc.as_mapping().and_then(|m| get_str(m, "path")) {
            if !has(p) {
                errs.push(format!("declares script `{}`, which is not in the package", p));
            }
        }
    }
    errs
}

pub fn skill_errors(fm: &Mapping, dir: &str, custom: bool) -> Vec<String> {
    let mut errs = Vec::new();
    let kebab = Regex::new(r"^[a-z0-9]+(-[a-z0-9]+)*$").unwrap();
    match get_str(fm, "name") {
        Some(n) if n == dir && kebab.is_match(n) => {}
        n => errs.push(format!("name `{}` must be kebab-case and match directory `{}`", n.unwrap_or(""), dir)),
    }
    match get_str(fm, "description") {
        Some(d) if !d.trim().is_empty() && d.chars().count() <= 200 => {}
        _ => errs.push("description must be 1–200 characters".into()),
    }
    errs.extend(locus_errors(fm));
    // Spec 106 §14.2 item 1: an optional trigger, checked by the same code that reads it for the index.
    if let Some(v) = fm.get(Value::String("load_when".into())) {
        if let Err(e) = delphi_engine::skill_index::LoadWhen::parse(v) {
            errs.extend(e);
        }
    }
    let agents = str_list(fm, "authorized_agents");
    if agents.is_empty() {
        errs.push("authorized_agents must list at least one role".into());
    }
    for a in &agents {
        if !ROLES.contains(&a.as_str()) || a == "operator" {
            errs.push(format!("authorized_agents: `{}` is not an agent role", a));
        }
    }
    for k in ["input_schema", "output_schema"] {
        let ok = fm.get(Value::String(k.into())).and_then(|v| v.as_mapping()).map(|m| get_str(m, "type").is_some()).unwrap_or(false);
        if !ok {
            errs.push(format!("{} must be a JSON Schema object with a `type`", k));
        }
    }
    match string_seq(fm.get(Value::String("required_permissions".into()))) {
        None => errs.push("required_permissions must be a list of strings".into()),
        Some(perms) => {
            for p in perms {
                if !SKILL_PERMISSIONS.contains(&p.as_str()) {
                    errs.push(format!("unknown required_permission `{}`", p));
                }
            }
        }
    }
    if string_seq(fm.get(Value::String("authorized_agents".into()))).is_none() {
        errs.push("authorized_agents must be a list of strings".into());
    }
    let scripts_v = fm.get(Value::String("deterministic_scripts".into()));
    if scripts_v.map(|v| !v.is_sequence() && !v.is_null()).unwrap_or(false) {
        errs.push("deterministic_scripts must be a list".into());
    }
    if let Some(scripts) = scripts_v.and_then(|v| v.as_sequence()) {
        if !custom && !scripts.is_empty() {
            errs.push("deterministic_scripts are allowed only in custom skills (built-in checks are compiled in, D-02)".into());
        }
        for sc in scripts {
            let m = match sc.as_mapping() {
                Some(m) => m,
                None => {
                    errs.push("deterministic_scripts entries must be mappings".into());
                    continue;
                }
            };
            let path = get_str(m, "path").unwrap_or("");
            if !path.starts_with("scripts/") || path.split('/').any(|s| s == "..") {
                errs.push(format!("script path `{}` must be under scripts/", path));
            }
            if !m.get(Value::String("timeout_ms".into())).and_then(|v| v.as_u64()).map(|n| n > 0 && n <= 600_000).unwrap_or(false) {
                errs.push(format!("script `{}`: timeout_ms must be 1–600000", path));
            }
            if !get_str(m, "sandbox_mode").map(|x| SANDBOX_MODES.contains(&x)).unwrap_or(false) {
                errs.push(format!("script `{}`: sandbox_mode must be one of {:?}", path, SANDBOX_MODES));
            }
        }
    }
    errs
}

// ── handoff envelopes (specs/001 §4) ────────────────────────────────────────


fn check_envelopes(tree: &Tree, r: &mut Report) {
    let files: Vec<String> = tree.files.keys().filter(|k| k.starts_with("missions/") && k.contains("/handoffs/") && (k.ends_with(".yaml") || k.ends_with(".yml"))).cloned().collect();
    for path in files {
        let text = tree.read(&path).unwrap_or_default();
        for e in envelope_errors(&text) {
            r.fail("envelope", path.clone(), e);
        }
    }
}


/// Schema checks for one manifest. `dir` is `<id>` for built-ins or `custom/<id>` for overrides.
pub fn manifest_errors(fm: &Mapping, dir: &str) -> Vec<String> {
    let mut errs = Vec::new();
    let id = get_str(fm, "id").unwrap_or("");
    let expected = dir.rsplit('/').next().unwrap_or(dir);
    if !ROLES.contains(&id) {
        errs.push(format!("id `{}` is not a canonical role", id));
    } else if id != expected {
        errs.push(format!("id `{}` does not match directory `{}`", id, dir));
    }
    for k in ["title", "role", "cognitive_profile", "memory_scope"] {
        if get_str(fm, k).is_none() {
            errs.push(format!("missing `{}`", k));
        }
    }
    if let Some(c) = get_str(fm, "cognitive_profile") {
        if !COGNITIVE.contains(&c) {
            errs.push(format!("cognitive_profile `{}` is not one of {:?}", c, COGNITIVE));
        }
    }
    // `default_tier` (`specs/035` D-14): a known tier, and no built-in role starts at the top one.
    if let Some(t) = get_str(fm, "default_tier") {
        if !["fast", "workhorse", "frontier"].contains(&t) {
            errs.push(format!("default_tier `{}` is not one of fast, workhorse, frontier", t));
        } else if t == "frontier" && !dir.starts_with("custom/") {
            errs.push("default_tier `frontier`: no built-in role starts on the top tier; the orchestrator raises a role for a task that needs it (specs/035 D-14)".into());
        }
    }
    errs.extend(locus_errors(fm));
    if ROLES.contains(&id) && get_str(fm, "memory_scope") != Some(format!("memory/agents/{}/", id).as_str()) {
        errs.push(format!("memory_scope must be `memory/agents/{}/`", id));
    }
    match fm.get(Value::String("max_turn_budget".into())).and_then(|v| v.as_u64()) {
        Some(n) if n > 0 => {}
        _ => errs.push("max_turn_budget must be a positive integer".into()),
    }
    let scope = fm.get(Value::String("default_access_scope".into())).and_then(|v| v.as_mapping());
    match scope {
        None => errs.push("missing default_access_scope".into()),
        Some(s) => {
            for k in ["read", "write", "execute"] {
                if string_seq(s.get(Value::String(k.into()))).is_none() {
                    errs.push(format!("default_access_scope.{} must be a list of strings", k));
                }
            }
            for g in seq_strs(s.get(Value::String("read".into()))) {
                if let Some(e) = read_glob_error(&g) {
                    errs.push(e);
                }
            }
            for g in seq_strs(s.get(Value::String("write".into()))) {
                if let Some(e) = write_glob_error(id, &g) {
                    errs.push(e);
                }
            }
            // Spec 124 §3 item 3: a name is real only when the one list beside the host capability map knows it. The check can
            // only refuse: it grants nothing, and a name enters the list in the same change as the tool that grants it.
            for name in seq_strs(s.get(Value::String("execute".into()))) {
                if delphi_engine::mcp_packs::execute_name(&name).is_none() {
                    errs.push(format!("default_access_scope.execute names `{}`, which nothing grants: remove it, or add the tool and its entry in EXECUTE_NAMES (crates/delphi-engine/src/mcp_packs.rs) in the same change (specs/124 §3)", name));
                }
            }
        }
    }
    if string_seq(fm.get(Value::String("authorized_skills".into()))).is_none() {
        errs.push("authorized_skills must be a list of strings".into());
    }
    // `persona_core` (`specs/001` §6G.1 item 1): the role's one working clause for the persona slot. The shipped roles carry one
    // (`tests/persona_core.rs`); a manifest without one leaves that role's slot empty.
    match fm.get(Value::String("persona_core".into())) {
        None => {}
        Some(v) => match v.as_str() {
            None => errs.push("persona_core must be a string".into()),
            Some(c) => errs.extend(delphi_engine::persona::core_errors(c).into_iter().map(|e| format!("persona_core {e}"))),
        },
    }
    errs
}

/// True when some non-trivial segment of `glob` (anything but `*`/`**`) could match `name`. Bare
/// `*`/`**` segments are left to the runtime guard, which denies these names on every access.
fn names_segment(glob: &str, name: &str) -> bool {
    glob.split('/').any(|s| s != "**" && s != "*" && delphi_core::pathguard::glob_match(s, name))
}

fn logical_glob_error(glob: &str) -> Option<&'static str> {
    let lower = glob.to_lowercase();
    if glob.is_empty() || glob.starts_with('/') || glob.starts_with('~') || glob.contains('$') || glob.contains('\\') || glob.split('/').any(|s| s == "..") {
        return Some("must be a logical path (no absolute, home, variable or `..` paths)");
    }
    if lower.starts_with(".delphi") || lower.split('/').any(|s| s == ".delphi") {
        return Some("physical `.delphi/` paths never appear in manifests");
    }
    if names_segment(&lower, ".git") {
        return Some("may never match a `.git` file or directory");
    }
    if ["operator/", "run/", "local/", "proposals/"].iter().any(|p| lower.starts_with(p))
        || ["state.db", "config.toml", "ratified", "ratified.lock", "provenance", "provenance.db"].iter().any(|n| names_segment(&lower, n) || lower.split('/').next() == Some(*n))
    {
        return Some("operator home, daemon state, proposals, ratification and provenance state are never agent-accessible (§2.2, 001-A1)");
    }
    if names_segment(&lower, "events.jsonl") || names_segment(&lower, "events") || names_segment(&lower, ".barrier") {
        return Some("the event log and Council barrier are never agent-accessible");
    }
    None
}

/// Read globs are `*` or logical paths (`specs/001` §2.1).
pub fn read_glob_error(glob: &str) -> Option<String> {
    if glob == "*" {
        return None;
    }
    if let Some(m) = prefix_glob_error(glob) {
        return Some(format!("read glob `{}`: {}", glob, m));
    }
    logical_glob_error(glob).map(|m| format!("read glob `{}`: {}", glob, m))
}

/// Wildcards in the leading segments may still reach a never-readable zone (`l*/**` → `local/`).
fn prefix_glob_error(glob: &str) -> Option<&'static str> {
    let lower = glob.to_lowercase();
    let segs: Vec<&str> = lower.split('/').skip_while(|s| *s == "**").collect();
    let first = *segs.first()?;
    if first == "*" {
        return None;
    }
    let m = |seg: &str, name: &str| delphi_core::pathguard::glob_match(seg, name);
    let hits = ["operator", "local", "run", "proposals"].iter().any(|d| m(first, d))
        || (m(first, "memory") && segs.get(1).map(|s| m(s, "operator")).unwrap_or(false));
    if hits {
        Some("may reach operator home, workspace-local state, proposals or daemon state (§2.2, 001-A1)")
    } else {
        None
    }
}

/// `[REV-SEC-02]` and `specs/001` §2.2: write globs are logical, zone-scoped, never reach `.git`, and
/// each zone is writable only by the roles whose duties need it.
pub fn write_glob_error(role: &str, glob: &str) -> Option<String> {
    let bad = |m: &str| Some(format!("write glob `{}`: {}", glob, m));
    if let Some(m) = logical_glob_error(glob) {
        return bad(m);
    }
    let lower = glob.to_lowercase();
    let segs: Vec<&str> = lower.split('/').collect();
    if segs.iter().any(|s| *s != "**" && *s != "*" && delphi_core::pathguard::glob_match(s, ".github")) {
        return bad("CI configuration (`.github/**`) is never agent-writable");
    }
    if lower == "**" || lower == "*" || lower.starts_with("**/") || lower.starts_with("*/") {
        return bad("unscoped glob");
    }
    let protected_name = ["heuristics.md", "team-heuristics.md", "lessons.md", "governance.md", "review.md"].iter().any(|n| names_segment(&lower, n) && !lower.starts_with("@worktree/"));
    if protected_name || lower.starts_with("memory/") || lower.starts_with("agents/") || lower.starts_with("themes/") {
        return bad("heuristics, lessons, memory and manifests change only through ratified proposals");
    }
    let only = |roles: &[&str], zone: &str| if roles.contains(&role) { None } else { bad(&format!("only {} may write {}", roles.join(", "), zone)) };
    if let Some(rest) = lower.strip_prefix("@worktree/") {
        return match role {
            "builder" => None,
            // `specs/107` §12.6 item 3: the writer also writes release-note fragments, `changelog.d/**`, and nothing else new.
            "writer" if rest == "readme.md" || rest.starts_with("docs/") || rest.starts_with("changelog.d/") => None,
            _ => bad("only builder (and writer, for README.md, docs/** and changelog.d/**) may write `@worktree/**`"),
        };
    }
    if lower.starts_with("@project/") {
        return bad("project repos are read-only (001-A2)");
    }
    if lower.starts_with("skills/custom/") {
        let at = segs.iter().position(|s| *s == "scripts");
        if !at.map(|i| i >= 3 && i + 1 < segs.len()).unwrap_or(false) || names_segment(&lower, "skill.md") {
            return bad("only `skills/custom/**/scripts/**` is writable; SKILL.md changes through ratified proposals");
        }
        return only(&["builder"], "`skills/custom/**/scripts/**`");
    }
    if lower.starts_with("skills/") {
        return bad("built-in skills are never agent-writable");
    }
    if lower.starts_with("specs/") {
        return only(&["architect"], "`specs/**`");
    }
    if lower == "context/index.md" || lower.starts_with("context/domains/") {
        return only(&["orchestrator", "scout", "writer"], "`context/index.md` and `context/domains/**`");
    }
    if lower.starts_with("missions/") {
        return None;
    }
    bad("not under a writable logical zone (missions/, context/domains/, specs/, skills/custom/, @worktree/)")
}

/// `specs/001` §2.3 narrow-only rule: an override may not widen the built-in role's scope or skills,
/// except to attach a ratified custom/operator skill whose permissions fit the built-in scope (D-21).
pub fn override_widening(builtin: &Mapping, ovr: &Mapping, attachable: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut errs = Vec::new();
    let scope = |m: &Mapping, k: &str| -> BTreeSet<String> {
        m.get(Value::String("default_access_scope".into()))
            .and_then(|v| v.as_mapping())
            .map(|s| seq_strs(s.get(Value::String(k.into()))).into_iter().collect())
            .unwrap_or_default()
    };
    // `g` is within `b` when `b` matches it as a path and `b`'s only wildcards are `**` (so a `*` in
    // `g` can only meet a `**` in `b`, never a narrower pattern).
    let within = |b: &str, g: &str| b == g || (b.split('/').all(|s| s == "**" || !s.contains(['*', '?'])) && delphi_core::pathguard::glob_match(b, g));
    for k in ["read", "write", "execute"] {
        let base = scope(builtin, k);
        for g in scope(ovr, k) {
            let ok = if k == "execute" { base.contains(&g) } else { base.contains("*") && k == "read" || base.iter().any(|b| within(b, &g)) };
            if !ok {
                errs.push(format!("override widens default_access_scope.{} with `{}` (narrow-only, specs/001 §2.3)", k, g));
            }
        }
    }
    let base: BTreeSet<String> = str_list(builtin, "authorized_skills").into_iter().collect();
    for s in str_list(ovr, "authorized_skills") {
        if !base.contains(&s) && !attachable(&s) {
            errs.push(format!("override adds skill `{}` that is not a ratified within-scope custom/operator skill", s));
        }
    }
    errs
}

fn seq_strs(v: Option<&Value>) -> Vec<String> {
    v.and_then(|v| v.as_sequence())
        .map(|s| s.iter().filter_map(|x| x.as_str().map(|y| y.to_string())).collect())
        .unwrap_or_default()
}

fn str_list(m: &Mapping, key: &str) -> Vec<String> {
    seq_strs(m.get(Value::String(key.into())))
}

// ── canonical role names (REV-ARCH-05) ──────────────────────────────────────

fn check_names(tree: &Tree, names: &[String], r: &mut Report) {
    if names.is_empty() {
        return;
    }
    let alternation = names.iter().map(|n| regex::escape(n)).collect::<Vec<_>>().join("|");
    let re = Regex::new(&format!(r"(?i)\b({})\b", alternation)).unwrap();
    let council = Regex::new(r"^missions/[^/]+/councils/").unwrap();
    for path in tree.with_ext(&[".md", ".toml"]) {
        // Theme packs define the names; historical council records are verbatim (specs/001 §7).
        if path.starts_with("themes/") || council.is_match(path) {
            continue;
        }
        let text = tree.read(path).unwrap_or_default();
        for (i, line) in text.lines().enumerate() {
            for m in re.find_iter(line) {
                let next = line[m.end()..].chars().next();
                if next == Some('-') {
                    continue; // e.g. the external project `hermes-agent`
                }
                if m.as_str().eq_ignore_ascii_case("prometheus") && (line.contains("--prom") || line.to_lowercase().contains("prometheus text") || line.to_lowercase().contains("prometheus format") || line.to_lowercase().contains("prometheus metrics") || line.to_lowercase().contains("prometheus export")) {
                    continue; // the Prometheus monitoring system / exposition format (specs/033)
                }
                r.fail(
                    "canonical-names",
                    format!("{}:{}", path, i + 1),
                    format!("theme name `{}` outside themes/ (REV-ARCH-05: use the canonical role ID)", m.as_str()),
                );
            }
        }
    }
}

// ── Rule of 25 caps (specs/004 §2.2, D-09; doctor check 4) ──────────────────

fn check_caps(tree: &Tree, r: &mut Report) {
    let files: Vec<String> = tree
        .files
        .keys()
        .filter(|k| {
            k.ends_with("heuristics.md") && (k.starts_with("context/") || k.as_str() == "heuristics.md" || k.starts_with("operator/"))
                || (k.starts_with("memory/agents/") || k.starts_with("operator/memory/agents/")) && k.ends_with("/lessons.md")
        })
        .cloned()
        .collect();
    for path in files {
        let text = tree.read(&path).unwrap_or_default();
        for msg in cap_errors(&text) {
            r.fail("rule-caps", path.clone(), msg);
        }
    }
}


// ── links and absolute paths (doctor check 5) ───────────────────────────────

fn strip_fences(text: &str) -> String {
    let mut out = String::new();
    let mut in_fence = false;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            in_fence = !in_fence;
            out.push('\n');
            continue;
        }
        if !in_fence {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

/// Normalize `a/b/../c` → `a/c`. Returns None if it climbs above the root.
pub fn normalize(path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            s => parts.push(s),
        }
    }
    Some(parts.join("/"))
}

fn check_links(tree: &Tree, r: &mut Report) {
    let re = Regex::new(r"\]\(([^)\s#]+)(#[^)\s]*)?\)").unwrap();
    for path in tree.with_ext(&[".md"]) {
        let text = strip_fences(&tree.read(path).unwrap_or_default());
        // Operator overrides and skills are loaded as if they sat at their logical counterpart, so
        // their relative links resolve from there.
        let logical = if let Some(rest) = path.strip_prefix("operator/core/") {
            rest.to_string()
        } else if path.starts_with("operator/skills/") {
            path.trim_start_matches("operator/").to_string()
        } else {
            path.clone()
        };
        let dir = match logical.rfind('/') {
            Some(i) => &logical[..i],
            None => "",
        };
        let seeded = tree.seeded.contains(path);
        for (i, line) in text.lines().enumerate() {
            for c in re.captures_iter(line) {
                let target = &c[1];
                let anchor = c.get(2).map(|a| a.as_str()).unwrap_or("");
                if target.contains("://") || target.starts_with("mailto:") {
                    continue;
                }
                let joined = if dir.is_empty() { target.to_string() } else { format!("{}/{}", dir, target) };
                let loc = format!("{}:{}", path, i + 1);
                match normalize(&joined) {
                    None => r.fail("links", loc, format!("link `{}` escapes the tree", target)),
                    Some(n) if n.is_empty() => {}
                    Some(n) if tree.exists(&n) => {
                        if let Some(e) = line_anchor_error(tree, &n, anchor) {
                            r.fail("links", loc, format!("link `{}{}`: {}", target, anchor, e));
                        }
                    }
                    Some(n) => {
                        if tree.mode == Mode::Workspace && seeded && UNSEEDED.iter().any(|u| n.starts_with(u)) {
                            r.push(Level::Skipped, "links", loc, format!("link to unseeded design record `{}`", n));
                        } else {
                            r.fail("links", loc, format!("broken link `{}` (resolves to `{}`)", target, n));
                        }
                    }
                }
            }
        }
    }
}

/// `#Lstart-Lend` anchors must point inside the target file (`specs/006` §5 check 5).
fn line_anchor_error(tree: &Tree, target: &str, anchor: &str) -> Option<String> {
    let re = Regex::new(r"^#L(\d+)(?:-L(\d+))?$").unwrap();
    let c = re.captures(anchor)?;
    let start: usize = c[1].parse().ok()?;
    let end: usize = c.get(2).and_then(|m| m.as_str().parse().ok()).unwrap_or(start);
    let lines = tree.read(target)?.lines().count();
    if start == 0 || end < start || end > lines {
        return Some(format!("line range {}-{} is outside the file ({} lines)", start, end, lines));
    }
    None
}

fn check_abs_paths(tree: &Tree, r: &mut Report) {
    let re = Regex::new(r"/(Users|home)/[A-Za-z0-9._-]+/").unwrap();
    for path in tree.with_ext(&TEXT_EXTS) {
        let text = tree.read(path).unwrap_or_default();
        for (i, line) in text.lines().enumerate() {
            if re.is_match(line) {
                r.fail("abs-paths", format!("{}:{}", path, i + 1), "absolute home path (REV-SEC-05)");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_skill_may_name_assets_as_it_names_templates_and_both_must_exist() {
        let fm = Mapping::new();
        let has = |p: &str| p == "assets/form.md" || p == "templates/memo.md";
        assert!(skill_package_errors("Fill assets/form.md then templates/memo.md now", &fm, &has).is_empty());
        let e = skill_package_errors("Fill assets/missing.md and templates/gone.md now", &fm, &has);
        assert_eq!(e.len(), 2, "{:?}", e);
    }

    #[test]
    fn write_glob_rules() {
        assert!(write_glob_error("builder", "@worktree/**").is_none());
        assert!(write_glob_error("writer", "@worktree/docs/**").is_none());
        // `specs/107` §12.6 item 3 (A4-AC10): the writer's one new scope, and nothing next to it.
        assert!(write_glob_error("writer", "@worktree/changelog.d/**").is_none());
        for wider in ["@worktree/**", "@worktree/changelog.dx/**", "@worktree/changelog.d/../src/**", "@worktree/src/**", "@worktree/CHANGELOG.md"] {
            assert!(write_glob_error("writer", wider).is_some(), "{wider}");
        }
        assert!(write_glob_error("scout", "@worktree/changelog.d/**").is_some());
        assert!(write_glob_error("red-team", "@worktree/**").is_some());
        assert!(write_glob_error("builder", "@worktree/.git/hooks/x").is_some());
        assert!(write_glob_error("messenger", ".github/**").is_some());
        assert!(write_glob_error("builder", "skills/review/scripts/**").is_some());
        assert!(write_glob_error("builder", "skills/custom/x/scripts/**").is_none());
        assert!(write_glob_error("scout", "/etc/passwd").is_some());
        assert!(write_glob_error("scout", ".delphi/worktrees/**").is_some());
        assert!(write_glob_error("scout", "missions/**/research/**").is_none());
        assert!(write_glob_error("builder", "@worktree/.GIT/**").is_some());
        assert!(write_glob_error("builder", "@worktree/*git*/x").is_some());
        assert!(write_glob_error("builder", "@worktree/.GITHUB/**").is_some());
        assert!(write_glob_error("scout", "specs/**").is_some());
        assert!(write_glob_error("architect", "specs/**").is_none());
        assert!(write_glob_error("scout", "skills/custom/**").is_some());
        assert!(write_glob_error("orchestrator", "context/heuristics.md").is_some());
        assert!(write_glob_error("red-team", "missions/**/councils/.barrier/**").is_some());
        assert!(write_glob_error("orchestrator", "missions/m1/events.jsonl").is_some());
        assert!(write_glob_error("builder", "@project/app/**").is_some());
        assert!(read_glob_error("/etc/passwd").is_some());
        assert!(read_glob_error("operator/**").is_some());
        assert!(read_glob_error("@worktree/.git/**").is_some());
        assert!(read_glob_error("*").is_none() && read_glob_error("specs/**").is_none());
        for g in ["l*/**", "o*/**", "prop*/x", "memory/op*/x", "r?n/x", "**/local/**"] {
            assert!(read_glob_error(g).is_some(), "{}", g);
        }
        assert!(read_glob_error("lib*/x").is_none() && read_glob_error("@worktree/local/x").is_none());
        for g in ["missions/**/events*.jsonl", "missions/**/councils/.barrier*", "missions/**/councils/.*/x", "local/**", "config.toml", "ratified/**", "proposals/**"] {
            assert!(read_glob_error(g).is_some(), "{}", g);
            assert!(write_glob_error("orchestrator", g).is_some(), "{}", g);
        }
        assert!(write_glob_error("builder", "skills/custom/**").is_some());
        assert!(write_glob_error("builder", "skills/custom/**/scripts/**").is_none());
        for g in ["skills/custom/scripts/**", "skills/custom/scripts/SKILL.md", "skills/custom/x/scripts", "skills/custom/x/scripts/SKILL.md"] {
            assert!(write_glob_error("builder", g).is_some(), "{}", g);
        }
        assert!(write_glob_error("scout", "context/domains/*heuristics*").is_some());
    }

    /// A repository with the three files of `check_prototype_hash`, each as given; `None` leaves one out.
    fn prototype_findings(file: Option<&[u8]>, ledger: Option<&str>, spec: Option<&str>) -> Vec<(String, String)> {
        let d = tempfile::tempdir().unwrap();
        for (path, body) in [(PROTOTYPE_FILE, file), (PROTOTYPE_LEDGER, ledger.map(str::as_bytes)), (PROTOTYPE_SPEC, spec.map(str::as_bytes))] {
            if let Some(b) = body {
                let p = d.path().join(path);
                fs::create_dir_all(p.parent().unwrap()).unwrap();
                fs::write(p, b).unwrap();
            }
        }
        // Through `run`, so the check is one of those `delphi lint` makes.
        let r = run(&Tree::from_repo(d.path()).unwrap());
        r.findings.iter().filter(|f| f.check == "prototype-hash").inspect(|f| assert_eq!(f.level, Level::Fail)).map(|f| (f.location.clone(), f.message.clone())).collect()
    }

    // specs/151 AC-A6-13
    #[test]
    fn the_prototype_its_ledger_and_the_spec_name_one_version() {
        let file: &[u8] = b"<!doctype html>\xff<p>the prototype</p>\n";
        let hash = delphi_engine::note_record::sha256(file);
        let other = "0".repeat(64);
        let ledger = |h: &str| format!("# Ledger\n\n- Prototype: `x.html`\n- SHA-256: `{h}`\n");
        let spec = |h: &str| format!("### 14.2 The rules\n\n3. **A change.** The version this section adopts is the file with SHA-256 `{h}`.\n\n### 14.3 The exceptions\n\nNothing.\n");
        let (l, s) = (ledger(&hash), spec(&hash));
        assert!(prototype_findings(Some(file), Some(&l), Some(&s)).is_empty());
        assert!(prototype_findings(None, None, None).is_empty(), "a repository with none of them");
        // Any one of the three changed.
        for (f, l, s) in [(&b"another"[..], l.clone(), s.clone()), (file, ledger(&other), s.clone()), (file, l.clone(), spec(&other)), (file, ledger(&other), spec(&other))] {
            let found = prototype_findings(Some(f), Some(&l), Some(&s));
            assert_eq!(found.len(), 1, "{found:?}");
            assert!(found[0].1.contains(PROTOTYPE_LEDGER) && found[0].1.contains(PROTOTYPE_SPEC) && found[0].1.contains("add a row to the ledger"), "{found:?}");
        }
        // Any one of the three missing, or two.
        for (f, l, s, named) in [
            (None, Some(&l), Some(&s), vec![PROTOTYPE_FILE]),
            (Some(file), None, Some(&s), vec![PROTOTYPE_LEDGER]),
            (Some(file), Some(&l), None, vec![PROTOTYPE_SPEC]),
            (Some(file), None, None, vec![PROTOTYPE_LEDGER, PROTOTYPE_SPEC]),
        ] {
            let found = prototype_findings(f, l.map(String::as_str), s.map(String::as_str));
            assert_eq!(found.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), named, "{found:?}");
        }
        // No hash line, two of them, one that is no SHA-256, and one outside rule 3's section.
        for bad in ["# Ledger\n".to_string(), format!("{l}{l}"), ledger("abc")] {
            let found = prototype_findings(Some(file), Some(&bad), Some(&s));
            assert_eq!(found.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), [PROTOTYPE_LEDGER], "{found:?}");
        }
        for bad in ["### 14.2 The rules\n\n### 14.3 The exceptions\n".to_string(), s.replace("### 14.2 ", "### 14.1 ")] {
            let found = prototype_findings(Some(file), Some(&l), Some(&bad));
            assert_eq!(found.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), [PROTOTYPE_SPEC], "{found:?}");
            assert!(found[0].1.contains("rule 3"), "{found:?}");
        }
    }

    // specs/151 AC-A6-13: this repository's own three, so a rename of one is not read as "none of them exists".
    #[test]
    fn this_repository_has_the_prototype_its_ledger_and_the_spec() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        for f in [PROTOTYPE_FILE, PROTOTYPE_LEDGER, PROTOTYPE_SPEC] {
            assert!(root.join(f).is_file(), "{f}");
        }
    }

    // specs/001 §7 test 15 (manifest part)
    #[test]
    fn override_cannot_widen() {
        let b: Mapping = serde_yaml::from_str("default_access_scope: {read: ['*'], write: ['@worktree/**'], execute: ['test-runner']}\nauthorized_skills: [tdd-execution]").unwrap();
        let o: Mapping = serde_yaml::from_str("default_access_scope: {read: ['*'], write: ['**'], execute: ['test-runner']}\nauthorized_skills: [tdd-execution, my-skill, evil]").unwrap();
        let errs = override_widening(&b, &o, &|s| s == "my-skill");
        assert_eq!(errs.len(), 2, "{:?}", errs);
        assert!(errs.iter().any(|e| e.contains("`**`")));
        assert!(errs.iter().any(|e| e.contains("evil")));
    }

    fn tree_of(files: &[(&str, &str)]) -> (tempfile::TempDir, Tree) {
        let t = tempfile::tempdir().unwrap();
        for (k, v) in files {
            let p = t.path().join(k);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, v).unwrap();
        }
        let tree = Tree::from_repo(t.path()).unwrap();
        (t, tree)
    }

    fn fails(tree: &Tree, check: &str) -> Vec<String> {
        run(tree).findings.into_iter().filter(|f| f.level == Level::Fail && f.check == check).map(|f| format!("{} {}", f.location, f.message)).collect()
    }

    // specs/135 §14.10: a per-slice tracker file is checked for its own format, not for provenance.
    #[test]
    fn per_slice_tracker_files_are_checked() {
        let d = crate::tracker::DIR;
        let ok = "---\nstate: built\ndate: 2026-11-22\npr: 9\ntitle: the view\n---\nBuilt.\n";
        let files = [
            ("specs/135-forge.md".to_string(), "x".to_string()),
            (format!("{d}/135/E1.md"), ok.to_string()),
            (format!("{d}/135/E2.md"), "---\nstate: done\ndate: 2026-11-22\nowner: me\n---\n".to_string()),
            (format!("{d}/135/E3.md"), "---\nstate: built\n---\n".to_string()),
            (format!("{d}/999/E1.md"), ok.to_string()),
            (format!("{d}/135/.x.md"), ok.to_string()),
            (format!("{d}/E1.md"), ok.to_string()),
        ];
        let refs: Vec<(&str, &str)> = files.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        let (_t, tree) = tree_of(&refs);
        let f = fails(&tree, "tracker-slice");
        let of = |p: &str| f.iter().filter(|m| m.starts_with(&format!("{d}/{p} "))).count();
        assert_eq!(of("135/E1.md"), 0, "{:?}", f);
        assert_eq!(of("135/E2.md"), 2, "a bad state and an unknown key: {:?}", f);
        assert_eq!(of("135/E3.md"), 1, "no date: {:?}", f);
        assert!(f.iter().any(|m| m.contains("999/E1.md") && m.contains("no spec is numbered 999")), "{:?}", f);
        assert_eq!(of("135/.x.md"), 1, "a slice id starts with a letter or digit: {:?}", f);
        assert_eq!(of("E1.md"), 1, "the spec directory is missing: {:?}", f);
        // No provenance finding for them.
        assert!(fails(&tree, "frontmatter").iter().all(|m| !m.starts_with(d)), "{:?}", fails(&tree, "frontmatter"));
    }

    // specs/036 section 9: a malformed release-note fragment fails the lint; the README and files elsewhere are not fragments.
    #[test]
    fn a_malformed_changelog_fragment_fails_and_the_readme_does_not() {
        let good = "---\nsection: Fixed\n---\n- **A fix.** What it changes.\n";
        let (_t, tree) = tree_of(&[
            ("changelog.d/README.md", "# How to write a fragment\n"),
            ("changelog.d/good.md", good),
            ("changelog.d/no-section.md", "---\n---\n- a\n"),
            ("changelog.d/Bad Name.md", good),
            ("changelog.d/nested/x.md", good),
            ("changelog.d/nested/y.md", good),
            ("docs/changelog.d/elsewhere.md", "not a fragment"),
        ]);
        let mut f: Vec<String> = fails(&tree, "changelog-fragment").into_iter().map(|m| m.split_whitespace().next().unwrap_or("").to_string()).collect();
        f.sort();
        assert_eq!(f, vec!["changelog.d/Bad", "changelog.d/nested", "changelog.d/no-section.md"]);
    }

    // specs/090: a number names one spec. Letters make distinct numbers (005a, 005b), and files below `specs/` do not count.
    #[test]
    fn two_spec_files_may_not_share_a_number() {
        let (_t, tree) = tree_of(&[("specs/014-documents.md", "x"), ("specs/014-relay.md", "y"), ("specs/015-other.md", "z")]);
        let f = fails(&tree, "spec-number");
        assert_eq!(f.len(), 2, "both files are named: {:?}", f);
        assert!(f.iter().all(|m| m.contains("spec number 014") && m.contains("specs/014-documents.md") && m.contains("specs/014-relay.md")), "{:?}", f);
    }

    #[test]
    fn letters_distinct_numbers_and_files_below_specs_are_not_clashes() {
        let (_t, tree) = tree_of(&[
            ("specs/005-console.md", "a"),
            ("specs/005a-avatars.md", "b"),
            ("specs/005b-decks.md", "c"),
            ("specs/history/005-console.md", "d"),
            ("specs/external/app/005-plan.md", "e"),
            ("specs/ui-wireframes-and-blueprints.md", "f"),
            ("specs/006-notes.txt", "g"),
            ("specs/006-installer.md", "h"),
        ]);
        assert!(fails(&tree, "spec-number").is_empty(), "{:?}", fails(&tree, "spec-number"));
    }

    // specs/088: a group named in a spec is ignored, and lint says so (a warning, never a failure).
    #[test]
    fn a_group_line_in_a_spec_warns_and_a_spec_without_one_does_not() {
        let with = "---\nid: spec-001-a\ntitle: A\nstatus: approved\ngroup: console\n---\nbody\n";
        let without = "---\nid: spec-002-b\ntitle: B\nstatus: approved\n---\nbody\n";
        let (_t, tree) = tree_of(&[("specs/001-a.md", with), ("specs/002-b.md", without), ("specs/history/003-c.md", with), ("docs/x.md", with)]);
        let warns: Vec<String> = run(&tree).findings.into_iter().filter(|f| f.check == "spec-group-line").map(|f| format!("{:?} {}", f.level, f.location)).collect();
        assert_eq!(warns, vec!["Warn specs/001-a.md".to_string()], "only a spec directly under specs/ with the line");
    }

    // specs/124 section 7: a spec numbered 125 or above says which options it considered. Older specs and superseded ones are exempt.
    #[test]
    fn a_new_spec_without_options_considered_is_reported_at_the_configured_level() {
        let spec = |status: &str, body: &str| format!("---\nid: spec-x\ntitle: X\nstatus: {status}\n---\n# Spec\n{body}\n");
        let (_t, tree) = tree_of(&[
            ("specs/124-the-rule.md", &spec("approved", "## 1. Scope")),
            ("specs/090-old.md", &spec("approved", "## 1. Scope")),
            ("specs/125-missing.md", &spec("draft", "## 1. Scope\nWe thought about options considered, in prose only.")),
            ("specs/126-has-it.md", &spec("draft", "## 1. Scope\n### 1.3 Options Considered\n| A | B | C |")),
            ("specs/127-gone.md", &spec("superseded", "## 1. Scope")),
            ("specs/128a-approved.md", &spec("approved", "## 1. Scope\n```\n## Options considered\n```")),
            ("specs/history/129-folded.md", &spec("draft", "## 1. Scope")),
            ("docs/130-not-a-spec.md", &spec("draft", "## 1. Scope")),
        ]);
        let got: Vec<String> = run(&tree).findings.into_iter().filter(|f| f.check == "spec-options").map(|f| format!("{:?} {}", f.level, f.location)).collect();
        let want: Vec<String> = ["specs/125-missing.md", "specs/128a-approved.md"].iter().map(|p| format!("{:?} {}", OPTIONS_CONSIDERED_LEVEL, p)).collect();
        assert_eq!(got, want, "a heading is needed (prose and a fenced block do not count); 124 and older, superseded specs and files below specs/ are exempt");
    }

    // OD-4 of spec 124: the rule starts as a warning, so it cannot fail a lint run until the constant is changed on purpose.
    #[test]
    fn the_options_rule_starts_as_a_warning_and_the_repo_has_no_finding() {
        assert!(OPTIONS_CONSIDERED_LEVEL == Level::Warn, "changing this to Fail is the planned second step (see the constant); update this test in the same change");
        let (_t, tree) = tree_of(&[("specs/125-missing.md", "---\nid: spec-x\ntitle: X\nstatus: draft\n---\n# Spec\n")]);
        assert!(fails(&tree, "spec-options").is_empty(), "the missing section is a warning, so it cannot fail the run");
        assert_eq!(run(&tree).findings.iter().filter(|f| f.check == "spec-options" && f.level == Level::Warn).count(), 1);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let real = run(&Tree::from_repo(&root).unwrap());
        let found: Vec<_> = real.findings.iter().filter(|f| f.check == "spec-options").map(|f| f.location.clone()).collect();
        assert!(found.is_empty(), "specs in this repository without the section: {:?}", found);
    }

    fn skill_md(name: &str, roles: &[&str], body: &str) -> String {
        format!("---\nname: {name}\ndescription: d\nauthorized_agents: [{}]\ninput_schema: {{type: object}}\noutput_schema: {{type: object}}\nrequired_permissions: []\n---\n# {name}\n{body}\n", roles.join(", "))
    }

    fn manifest_md(id: &str, skills: &[&str]) -> String {
        format!("---\nid: {id}\nauthorized_skills: [{}]\n---\nBody\n", skills.join(", "))
    }

    // specs/124 O-8: a role a skill authorizes lists the skill; an on-demand skill is in no manifest.
    #[test]
    fn a_skill_that_authorizes_a_role_whose_manifest_does_not_list_it_fails() {
        let done = "## Done when\n- x";
        let (_t, tree) = tree_of(&[
            ("agents/scout/AGENT.md", &manifest_md("scout", &["agreed", "reading-labels"])),
            ("agents/writer/AGENT.md", &manifest_md("writer", &["agreed"])),
            ("skills/agreed/SKILL.md", &skill_md("agreed", &["scout", "writer"], done)),
            ("skills/one-sided/SKILL.md", &skill_md("one-sided", &["scout", "writer", "builder"], done)),
            ("skills/reading-labels/SKILL.md", &skill_md("reading-labels", &["scout", "writer"], done)),
            ("skills/critical-path-sequencing/SKILL.md", &skill_md("critical-path-sequencing", &["writer"], done)),
            ("skills/custom/mine/SKILL.md", &skill_md("mine", &["scout"], done)),
        ]);
        let f = fails(&tree, "skill-roles");
        assert_eq!(f.len(), 3, "{:?}", f);
        assert!(f.iter().any(|m| m.starts_with("skills/one-sided/SKILL.md authorizes `scout`")), "{:?}", f);
        assert!(f.iter().any(|m| m.starts_with("skills/one-sided/SKILL.md authorizes `writer`")), "{:?}", f);
        assert!(f.iter().any(|m| m.starts_with("skills/reading-labels/SKILL.md") && m.contains("listed by scout")), "an on-demand skill a manifest lists: {:?}", f);
        assert!(!f.iter().any(|m| m.contains("builder") || m.contains("custom") || m.contains("critical-path")), "a role with no manifest in the tree, a custom skill and an on-demand skill in no manifest are not findings: {:?}", f);
    }

    #[test]
    fn the_skill_roles_rule_passes_on_this_repository_and_its_on_demand_list_is_live() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let tree = Tree::from_repo(&root).unwrap();
        assert!(fails(&tree, "skill-roles").is_empty(), "{:?}", fails(&tree, "skill-roles"));
        for name in ON_DEMAND_SKILLS {
            assert!(tree.files.contains_key(&format!("skills/{name}/SKILL.md")), "`{name}` is in ON_DEMAND_SKILLS and is not a skill: delete the entry");
        }
        // The check is not vacuous here: it reads the real manifests, and every role has one.
        assert_eq!(tree.files.keys().filter(|k| k.starts_with("agents/") && k.ends_with("/AGENT.md")).count(), 13);
    }

    // specs/124 O-8: a skill made from spec 124 onward has a "Done when" section; the older ones are named, not retrofitted.
    #[test]
    fn a_new_skill_without_done_when_is_reported_and_an_exempt_one_is_not() {
        let (_t, tree) = tree_of(&[
            ("skills/new-with/SKILL.md", &skill_md("new-with", &["scout"], "## 5. Done When\n- x")),
            ("skills/new-without/SKILL.md", &skill_md("new-without", &["scout"], "- **Done when:** in prose only\n```\n## Done when\n```")),
            ("skills/tui-design/SKILL.md", &skill_md("tui-design", &["scout"], "no section")),
            ("skills/custom/mine/SKILL.md", &skill_md("mine", &["scout"], "no section")),
        ]);
        let got: Vec<String> = run(&tree).findings.into_iter().filter(|f| f.check == "skill-done-when").map(|f| format!("{:?} {}", f.level, f.location)).collect();
        assert_eq!(got, vec![format!("{:?} skills/new-without/SKILL.md", DONE_WHEN_LEVEL)], "a heading is needed (prose and a fenced block do not count); an exempt skill and a custom one are not checked");
    }

    #[test]
    fn the_done_when_rule_is_a_warning_and_the_repo_has_no_finding() {
        assert!(DONE_WHEN_LEVEL == Level::Warn, "changing this to Fail is a decision (see the constant); update this test in the same change");
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let tree = Tree::from_repo(&root).unwrap();
        let found: Vec<_> = run(&tree).findings.into_iter().filter(|f| f.check == "skill-done-when").map(|f| f.location).collect();
        assert!(found.is_empty(), "skills in this repository without the section: {:?}", found);
        // The exempt list only shrinks: an entry is a real skill that still lacks the section.
        for name in DONE_WHEN_EXEMPT {
            let text = tree.read(&format!("skills/{name}/SKILL.md")).unwrap_or_else(|| panic!("`{name}` is in DONE_WHEN_EXEMPT and is not a skill: delete the entry"));
            assert!(!has_done_when(&frontmatter::parse(&text).unwrap().body), "`{name}` has a \"Done when\" section now: delete its entry from DONE_WHEN_EXEMPT");
        }
    }

    #[test]
    fn the_spec_number_rule_has_no_allowlist_and_the_repo_passes_it() {
        // The real specs/ directory of this repository: every number is used once.
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let tree = Tree::from_repo(&root).unwrap();
        assert!(fails(&tree, "spec-number").is_empty(), "{:?}", fails(&tree, "spec-number"));
        // specs/135 §14.10: so are the repository's per-slice tracker files.
        assert!(fails(&tree, "tracker-slice").is_empty(), "{:?}", fails(&tree, "tracker-slice"));
    }

    // specs/035 D-14: a manifest says its default tier in a word we know, and no built-in role starts on the top one.
    #[test]
    fn default_tier_is_checked_and_no_built_in_role_starts_on_the_top_tier() {
        let with = |t: &str| frontmatter_of(&BUILDER.replace("cognitive_profile: code-craft\n", &format!("cognitive_profile: code-craft\ndefault_tier: {}\n", t))).unwrap();
        assert!(manifest_errors(&with("workhorse"), "builder").is_empty());
        assert!(manifest_errors(&with("fast"), "builder").is_empty());
        assert!(manifest_errors(&with("huge"), "builder").iter().any(|e| e.contains("default_tier `huge`")));
        assert!(manifest_errors(&with("frontier"), "builder").iter().any(|e| e.contains("no built-in role starts on the top tier")));
        assert!(manifest_errors(&with("frontier"), "custom/builder").is_empty(), "an operator's own override may start a role on the top tier");
    }

    // specs/098 §3.2: an optional `locus` on a role or a skill names where it runs, in a word we know.
    // Spec 124 §3 item 3 and AC-1: an `execute` name outside the one known list fails; a known one, or none, passes.
    #[test]
    fn an_execute_name_nothing_grants_fails_the_manifest() {
        let with = |names: &str| frontmatter_of(&BUILDER.replace("execute: ['test-runner']", &format!("execute: [{names}]"))).unwrap();
        assert!(manifest_errors(&with("'test-runner', 'shell-worktree-scoped'"), "builder").is_empty());
        assert!(manifest_errors(&with(""), "builder").is_empty(), "a role may list none");
        for gone in ["scope-analyzer", "gh-cli-scoped", "council-barrier", "Shell-Worktree-Scoped", "shell"] {
            let errs = manifest_errors(&with(&format!("'test-runner', '{gone}'")), "builder");
            assert!(errs.len() == 1 && errs[0].contains(&format!("names `{gone}`, which nothing grants")), "{gone}: {errs:?}");
            assert!(manifest_errors(&with(&format!("'{gone}'")), "custom/builder").iter().any(|e| e.contains("which nothing grants")), "an override is held to the same list");
        }
    }

    #[test]
    fn locus_is_optional_and_checked_on_roles_and_skills() {
        let role = |v: &str| frontmatter_of(&BUILDER.replace("cognitive_profile: code-craft\n", &format!("cognitive_profile: code-craft\nlocus: {}\n", v))).unwrap();
        for ok in ["host", "inside", "either"] {
            assert!(manifest_errors(&role(ok), "builder").is_empty(), "{ok}");
        }
        for bad in ["elsewhere", "Host", "[host]", "7"] {
            assert!(manifest_errors(&role(bad), "builder").iter().any(|e| e.contains("locus must be one of host, inside, either")), "{bad}");
        }
        assert!(manifest_errors(&frontmatter_of(BUILDER).unwrap(), "builder").is_empty(), "absent means either");
        let skill = |extra: &str| frontmatter_of(&format!("---\nname: demo\ndescription: d\nauthorized_agents: [builder]\ninput_schema: {{type: object}}\noutput_schema: {{type: object}}\nrequired_permissions: [read:all]\n{extra}---\nbody\n")).unwrap();
        assert!(skill_errors(&skill(""), "demo", false).is_empty());
        assert!(skill_errors(&skill("locus: inside\n"), "demo", false).is_empty());
        assert!(skill_errors(&skill("locus: nowhere\n"), "demo", false).iter().any(|e| e.contains("locus must be one of")));
    }

    const BUILDER: &str = "---\nid: builder\ntitle: B\nrole: b\ncognitive_profile: code-craft\nmemory_scope: memory/agents/builder/\nmax_turn_budget: 5\ndefault_access_scope: {read: ['*'], write: ['@worktree/**'], execute: ['test-runner']}\nauthorized_skills: [tdd-execution]\n---\nbody\n";

    // specs/001 §7 tests 1 and 15, end to end through `lint::run`
    #[test]
    fn team_override_widening_fails_lint() {
        let ovr = BUILDER.replace("['@worktree/**']", "['@worktree/**', 'specs/**']").replace("['test-runner']", "['test-runner', 'shell-host']");
        let (_t, tree) = tree_of(&[("agents/builder/AGENT.md", BUILDER), ("agents/custom/builder/AGENT.md", &ovr), ("skills/tdd-execution/SKILL.md", &skill("tdd-execution", "[builder]"))]);
        let f = fails(&tree, "manifest");
        assert!(f.iter().any(|e| e.contains("widens default_access_scope.write")), "{:?}", f);
        assert!(f.iter().any(|e| e.contains("widens default_access_scope.execute")), "{:?}", f);
        // Narrowing to a sub-glob is allowed.
        let narrow = BUILDER.replace("['@worktree/**']", "['@worktree/crates/**']");
        let (_t, tree) = tree_of(&[("agents/builder/AGENT.md", BUILDER), ("agents/custom/builder/AGENT.md", &narrow), ("skills/tdd-execution/SKILL.md", &skill("tdd-execution", "[builder]"))]);
        assert!(fails(&tree, "manifest").is_empty(), "{:?}", fails(&tree, "manifest"));
    }

    // D-21: a custom skill attaches only when the built-in scope already grants its permissions.
    #[test]
    fn custom_skill_attachment_needs_full_permissions() {
        let ovr = BUILDER.replace("[tdd-execution]", "[tdd-execution, mine]");
        let mine = skill("mine", "[builder]").replace("[read:all]", "[read:all, shell:scoped_scripts]");
        let (_t, tree) = tree_of(&[("agents/builder/AGENT.md", BUILDER), ("agents/custom/builder/AGENT.md", &ovr), ("skills/tdd-execution/SKILL.md", &skill("tdd-execution", "[builder]")), ("skills/custom/mine/SKILL.md", &mine)]);
        assert!(fails(&tree, "manifest").iter().any(|e| e.contains("`mine`")), "builder lacks shell-worktree-scoped here");
        let no_perms = skill("mine", "[builder]").replace("required_permissions: [read:all]\n", "");
        let (_t, tree) = tree_of(&[("agents/builder/AGENT.md", BUILDER), ("agents/custom/builder/AGENT.md", &ovr), ("skills/tdd-execution/SKILL.md", &skill("tdd-execution", "[builder]")), ("skills/custom/mine/SKILL.md", &no_perms)]);
        assert!(fails(&tree, "manifest").iter().any(|e| e.contains("`mine`")), "missing permissions must not attach vacuously");
    }

    fn skill(name: &str, agents: &str) -> String {
        format!("---\nname: {}\ndescription: d\nauthorized_agents: {}\ninput_schema: {{type: object}}\noutput_schema: {{type: object}}\nrequired_permissions: [read:all]\n---\nbody\n", name, agents)
    }

    #[test]
    fn skill_must_authorize_the_role_and_follow_schema() {
        let (_t, tree) = tree_of(&[("agents/builder/AGENT.md", BUILDER), ("skills/tdd-execution/SKILL.md", &skill("tdd-execution", "[writer]"))]);
        assert!(fails(&tree, "manifest").iter().any(|e| e.contains("authorized_agents")));
        let bad = skill("wrong-name", "[builder]") .replace("---\nbody", "deterministic_scripts: [{path: scripts/x.sh, timeout_ms: 1, sandbox_mode: readonly}]\n---\nbody");
        let (_t, tree) = tree_of(&[("skills/tdd-execution/SKILL.md", &bad)]);
        let f = fails(&tree, "skill");
        assert!(f.iter().any(|e| e.contains("match directory")) && f.iter().any(|e| e.contains("custom skills")), "{:?}", f);
    }

    #[test]
    fn envelopes_validated() {
        let good = "handoff_id: h\nmission_id: m\nparent_span_id: s\ncaller_agent: orchestrator\ntarget_agent: architect\nobjective: o\ncontext_pointers: [{uri: 'specs/a.md#L1-L2', heading: h, blake3: x, reason: r}]\nexpected_output: {artifact_type: spec}\nrouting_directive: {model_tier: workhorse}\ndone_when: [{kind: file_exists, value: out.md}]\nstop_when: stop and report what blocks you\n";
        assert!(envelope_errors(good).is_empty(), "{:?}", envelope_errors(good));
        let bad = good.replace("architect", "athena").replace("specs/a.md", "/etc/passwd").replace("{model_tier: workhorse}", "{model_id: x}");
        assert_eq!(envelope_errors(&bad).len(), 4, "{:?}", envelope_errors(&bad));
        assert_eq!(envelope_errors(&good.replace("#L1-L2", "")).len(), 1);
        assert_eq!(envelope_errors(&good.replace("heading: h", "heading: ''")).len(), 1);
        let no_ptrs: String = good.lines().filter(|l| !l.starts_with("context_pointers")).map(|l| format!("{}\n", l)).collect();
        assert_eq!(envelope_errors(&no_ptrs).len(), 1);
    }

    /// `specs/082` §5: `done_when` and `stop_when` are required of an authored envelope, and each failure names the field.
    #[test]
    fn envelopes_need_done_when_and_stop_when() {
        let base = "handoff_id: h\nmission_id: m\nparent_span_id: s\ncaller_agent: orchestrator\ntarget_agent: architect\nobjective: o\ncontext_pointers: [{uri: 'specs/a.md#L1-L2', heading: h, blake3: x, reason: r}]\nexpected_output: {artifact_type: spec}\n";
        let with = |extra: &str| format!("{base}{extra}");
        let ok = with("done_when: [{kind: command, value: cargo test}, {kind: operator_judgment, value: the operator agrees}]\nstop_when: report blocked\n");
        assert!(envelope_errors(&ok).is_empty(), "{:?}", envelope_errors(&ok));
        let one = |extra: &str, needle: &str| {
            let e = envelope_errors(&with(extra));
            assert_eq!(e.len(), 1, "{extra}: {e:?}");
            assert!(e[0].contains(needle), "{extra}: {e:?}");
        };
        one("stop_when: s\n", "missing `done_when`");
        one("done_when: [{kind: command, value: x}]\n", "missing `stop_when`");
        one("done_when: []\nstop_when: s\n", "`done_when` is empty");
        one("done_when: x\nstop_when: s\n", "`done_when` must be a list");
        one("done_when: [{kind: shell, value: x}]\nstop_when: s\n", "done_when[0].kind");
        one("done_when: [{kind: command, value: ''}]\nstop_when: s\n", "done_when[0].value");
        one("done_when: [{kind: command, value: x, status: passed}]\nstop_when: s\n", "only `kind` and `value`");
        one("done_when: [just words]\nstop_when: s\n", "must be a mapping");
        one("done_when: [{kind: command, value: x}]\nstop_when: ''\n", "`stop_when` is empty");
        let long = "x".repeat(301);
        one(&format!("done_when: [{{kind: command, value: {long}}}]\nstop_when: s\n"), "done_when[0].value");
        one(&format!("done_when: [{{kind: command, value: x}}]\nstop_when: {long}\n"), "`stop_when` is over");
        let nine = "{kind: command, value: x}, ".repeat(9);
        one(&format!("done_when: [{nine}]\nstop_when: s\n"), "has 9 items");
    }

    /// The template an agent starts from must itself pass the check it is checked by.
    #[test]
    fn the_handoff_template_passes_the_check() {
        let t = include_str!("../../../skills/handoff-packaging/templates/handoff-envelope.yaml");
        let e = envelope_errors(t);
        // The template carries placeholder pointers; only the new fields are this test's concern.
        assert!(!e.iter().any(|x| x.contains("done_when") || x.contains("stop_when")), "{e:?}");
    }

    #[test]
    fn runtime_council_records_must_carry_a_matching_minority_report() {
        let ok = "---\ncouncil_format: 1\n---\n\n## Round 2 structured output\n\n- red-team | P0 | Drops work\n- red-team | concur | false\n\n## Verdict\n\nx\n\n## Accepted Risks & Minority Report (Red-Team / Dissent)\n\n- [P0] red-team: Drops work\n";
        let (_t, tree) = tree_of(&[("missions/m/councils/001-x.md", ok)]);
        let bad = |t: &Tree| fails(t, "council").len();
        assert_eq!(bad(&tree), 0);
        let forged = ok.replace("- [P0] red-team: Drops work\n", "Unanimous — no unresolved P0/P1 (Red-Team concurs).\n");
        let (_t, tree) = tree_of(&[("missions/m/councils/001-x.md", &forged)]);
        assert!(bad(&tree) > 0);
        // Historical records (no `council_format`) are verbatim and exempt.
        let (_t, tree) = tree_of(&[("missions/m/councils/001-old.md", "# old\nno section")]);
        assert_eq!(bad(&tree), 0);
    }

    /// Spec 104 section 13 G5: a cited counted Panel and a daemon Council pass; an uncounted Panel, an unknown id and a malformed entry
    /// fail; a spec with no `reviewed_by` is untouched.
    #[test]
    fn a_spec_citing_a_review_is_held_to_its_record() {
        let rec = |id: &str, venue: &str, counts: &str| format!("---\nid: x\nvenue: {venue}\ncouncil_id: {id}\n{counts}council_format: 1\n---\n\n# Council\n");
        let spec = |by: &str| format!("---\nid: s\n{by}---\n\nbody\n");
        let records = [
            ("missions/m/councils/001-a.md", rec("t-yes", "panel", "counts_as_independent_review: true\n")),
            ("missions/m/councils/002-b.md", rec("t-no", "panel", "counts_as_independent_review: false\n")),
            ("missions/m/councils/003-c.md", rec("t-daemon", "daemon", "")),
            ("missions/m/councils/004-d.md", rec("t-one", "panel", "counts_as_independent_review: false\nnot_independent_because: single family\n")),
        ];
        let with = |by: &str| {
            let s = spec(by);
            let mut files: Vec<(&str, &str)> = records.iter().map(|(p, t)| (*p, t.as_str())).collect();
            files.push(("specs/200-x.md", s.as_str()));
            let (_t, tree) = tree_of(&files);
            fails(&tree, "reviewed-by")
        };
        assert!(with("reviewed_by: [panel:t-yes, council:t-daemon]\n").is_empty());
        assert!(with("").is_empty(), "a spec that cites no review is not affected");
        let f = with("reviewed_by: [panel:t-no]\n");
        assert!(f.len() == 1 && f[0].contains("does not count as an independent review") && f[0].contains("did not witness that they ran apart"), "a record without reasons is read as not witnessed: {f:?}");
        // Spec 104 section 12 A8 (amended 2026-11-21): a witnessed Panel of one family does not count, and the lint says why.
        let f = with("reviewed_by: [panel:t-one]\n");
        assert!(f.len() == 1 && f[0].contains("does not count as an independent review") && f[0].contains("single family") && !f[0].contains("did not witness"), "{f:?}");
        let f = with("reviewed_by: [panel:t-nope]\n");
        assert!(f.len() == 1 && f[0].contains("resolves to no Council or Panel record"), "{f:?}");
        let f = with("reviewed_by: [panel:t-yes, \"t-yes\", 7]\n");
        assert!(f.len() == 2 && f.iter().all(|m| m.contains("malformed")), "{f:?}");
        let f = with("reviewed_by: panel:t-yes\n");
        assert!(f.len() == 1 && f[0].contains("must be a list"), "{f:?}");
    }

    // REV-ARCH-05: case-insensitive, no "theme" substring exemption, only missions/*/councils/ exempt
    #[test]
    fn theme_names_caught_in_any_case() {
        let pack = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../themes/greek/theme.md")).unwrap();
        let (_t, tree) = tree_of(&[("themes/greek/theme.md", &pack), ("context/a.md", "x\nif the theme is greek, athena reviews\n"), ("missions/m/councils/r1.md", "Athena said")]);
        let f = fails(&tree, "canonical-names");
        assert_eq!(f.len(), 1, "{:?}", f);
        assert!(f[0].starts_with("context/a.md:2"));
    }

    // specs/116 §5 item 2: a finding's file may say `kind: finding` and carry a host's `host:<tool>/<model>` author; no other file may.
    #[test]
    fn a_host_finding_passes_and_a_host_author_elsewhere_fails() {
        let fm = |author: &str, kind: &str| format!("---\nid: m/q\ntitle: \"Q?\"\nauthor: {author}\ntimestamp: 2026-11-14T00:00:00Z\nsource_type: external_untrusted\nconfidence: low\nstatus: active\nkind: {kind}\nsource_mission: m\ntags: [finding]\n---\n\n# Q?\n");
        let host = "host:antigravity-client/unknown";
        let (_t, tree) = tree_of(&[
            ("missions/m/findings/q.md", &fm(host, "finding")),
            ("missions/m/findings/r.md", &fm(host, "rumour")),
            ("missions/m/notes.md", &fm(host, "finding")),
            ("memory/agents/builder/lessons.md", &fm(host, "procedure")),
        ]);
        let f = fails(&tree, "frontmatter");
        assert!(!f.iter().any(|m| m.starts_with("missions/m/findings/q.md")), "{f:?}");
        assert!(f.iter().any(|m| m.starts_with("missions/m/findings/r.md") && m.contains("`kind: rumour`")), "{f:?}");
        assert!(!f.iter().any(|m| m.starts_with("missions/m/findings/r.md") && m.contains("author")), "{f:?}");
        for other in ["missions/m/notes.md", "memory/agents/builder/lessons.md"] {
            assert!(f.iter().any(|m| m.starts_with(other) && m.contains(&format!("author `{host}`"))), "{other}: {f:?}");
        }
        assert!(f.iter().any(|m| m.starts_with("missions/m/notes.md") && m.contains("`kind: finding`")), "{f:?}");
    }

    #[test]
    fn nested_target_dirs_are_still_linted() {
        let (_t, tree) = tree_of(&[("context/target/a.md", "no frontmatter\n"), ("target/ignored.md", "x"), ("sub/.git/x.md", "x")]);
        assert!(tree.files.contains_key("context/target/a.md") && !tree.files.contains_key("target/ignored.md") && !tree.files.contains_key("sub/.git/x.md"));
        assert!(!fails(&tree, "frontmatter").is_empty());
    }

    #[test]
    fn line_anchors_and_abs_paths() {
        let (_t, tree) = tree_of(&[("a.md", "[x](b.md#L2-L9)\n"), ("b.md", "1\n2\n3\n"), ("tool.py", &format!("p = '/{}/someone/x'\n", "Users"))]);
        assert_eq!(fails(&tree, "links").len(), 1);
        assert_eq!(fails(&tree, "abs-paths").len(), 1);
    }

    // specs/006 §6 test 8: this source repository lints clean.
    #[test]
    fn source_repo_lints_clean() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let tree = Tree::from_repo(&root).unwrap();
        let r = run(&tree);
        let fails: Vec<_> = r.findings.iter().filter(|f| f.level == Level::Fail).map(|f| format!("{} {}", f.location, f.message)).collect();
        assert!(fails.is_empty(), "{:#?}", fails);
    }

    #[test]
    fn normalize_paths() {
        assert_eq!(normalize("a/b/../c").as_deref(), Some("a/c"));
        assert_eq!(normalize("../x"), None);
    }

    // ── the parity ledger (specs/146 §12.3, AC-18 to AC-21) ──

    const MINI_SPEC: &str = "# Spec 146\n\n### 5.1 The checklist\n\n| # | What | Where | Covered by | Status |\n| --: | :-- | :-- | :-- | :-- |\n| 1 | Type a prompt | composer | 138a D1 | 138a D1, D2 (not built); chat (exists) |\n| 7 | `/build` | run.ts | none | **gap**: a build request (138b, 3-4 h); terminal: chat `/build` |\n| 12 | `/more` | run.ts | the app | app (main) |\n| 19 | the decisions pane | x | x | **gap**: list them |\n| 20 | `/permissions` | x | x | terminal: chat `/permissions` |\n| 22 | `/decisions` | x | x | 138b; terminal meanwhile: `delphi decisions` |\n| 43 | `/pace sprint|frugal` | x | x | 138b |\n| 59 | `?` help | x | x | dropped |\n\n### 5.2 Summary\n\n### 12.2 Row corrections\n\n| Row | What | Was | Now: closed by | Terminal fallback after R1 |\n| --: | :-- | :-- | :-- | :-- |\n| 22 | `/decisions` | 138b | 138b C3 (`app.decisions_review`) | `delphi decisions` |\n| 43 | `/pace sprint|frugal` | 138b | 138b C1, toward `frugal` | chat `/pace` |\n| 66 (new) | other acts | (missing) | conditions: 138b P2. The other three: **dropped** | none |\n\n### 12.3 The gate\n\n2. **The six no-fallback rows** (19, 33) also need a pass in 138b H6's rehearsal.\n3. **The 138a rows** (1, 57) also need their live checks.\n\n### 12.4 A halt\n\n   - The rows the remaining slices would close stay open: 7, 22 and 43.\n\n## 13. Amendment 146-A2\n\n**Status: approved.**\n\n1. **Row 7** (`/build`): `terminal`, chat `/build` (on main).\n";

    const ROWS_HEAD: &str = "| # | status | kind | closed by | evidence | tracker | rehearsal | live check | note |\n| --: | :-- | :-- | :-- | :-- | :-- | :-- | :-- | :-- |\n";

    fn mini_rows() -> Vec<(u32, String)> {
        [
            (1, "| 1 | open | 138a | #989 | `good_test` | 138a/A1 | | not run | |"),
            (7, "| 7 | closed | terminal | chat /build, on main | `good_test` | | | | |"),
            (12, "| 12 | closed | app | the app, on main | check: 2026-12-11, delphi 0.7.2, opened a long reply on a scratch home, it showed whole | | | | |"),
            (19, "| 19 | open | gap | | | | not run | | |"),
            (20, "| 20 | closed | terminal + chat | chat /permissions, on main | `app/test/a.test.ts::a title` | | | | |"),
            (22, "| 22 | open | 138b | | | | | | |"),
            (43, "| 43 | open | 138b | | | | | | |"),
            (59, "| 59 | closed | dropped | OD-5 | | | | | |"),
            (66, "| 66 | closed | 138b + dropped | #1068 | `lib.rs::good_test`; the rest dropped by 146-A1 | 138b/P2 | | | |"),
        ]
        .into_iter()
        .map(|(n, l)| (n, l.to_string()))
        .collect()
    }

    fn ledger_text(rows: &[(u32, String)], extra: &str) -> String {
        let body: String = rows.iter().map(|(_, l)| format!("{l}\n")).collect();
        format!("# Ledger\n\nAn agent never writes an `operator-said:` field.\n{extra}\n## Rows\n\n{ROWS_HEAD}{body}\n## AC-11\n\n| Test today | What it proves | Replacement | Result |\n| :-- | :-- | :-- | :-- |\n| e2e x | y | `good_test` | passes |\n\nday-trial: open (not run)\n")
    }

    const TRACKER_BUILT: &str = "---\nstate: built\ndate: 2026-12-05\n---\n\nBuilt.\n";
    const TRACKER_NOT_BUILT: &str = "---\nstate: not-built\ndate: 2026-12-05\n---\n\nNot built.\n";

    /// The parity check's failures over the mini spec, a ledger and the files a ledger names; `ui` says whether `ui/` exists.
    fn ledger_fails(ledger: &str, ui: bool) -> Vec<String> {
        ledger_fails_with(MINI_SPEC, ledger, ui)
    }

    /// As [`ledger_fails`], over the spec text given.
    fn ledger_fails_with(spec: &str, ledger: &str, ui: bool) -> Vec<String> {
        let t138a = format!("{}/138a/A1.md", crate::tracker::DIR);
        let t138b = format!("{}/138b/P2.md", crate::tracker::DIR);
        let t138b6 = format!("{}/138b/P6.md", crate::tracker::DIR);
        let mut files = vec![
            ("specs/146-retire.md", spec),
            (PARITY_LEDGER, ledger),
            ("crates/x/src/lib.rs", "#[cfg(test)]\nmod tests {\n    #[test]\n    fn good_test() {}\n    #[test]\n    #[ignore = \"needs a model\"]\n    fn ignored_test() {}\n    fn not_a_test() {}\n}\n"),
            ("app/test/a.test.ts", "test('a title', () => {});\ntest.skip('a skipped title', () => {});\n"),
            (t138a.as_str(), TRACKER_BUILT),
            (t138b.as_str(), TRACKER_BUILT),
            (t138b6.as_str(), TRACKER_NOT_BUILT),
        ];
        if ui {
            files.push(("ui/src/main.tsx", "x"));
        }
        let (_t, tree) = tree_of(&files);
        let mut r = Report::default();
        check_parity_ledger(&tree, &mut r);
        r.findings.into_iter().filter(|f| f.level == Level::Fail).map(|f| f.message).collect()
    }

    fn with_row(n: u32, line: &str) -> Vec<(u32, String)> {
        mini_rows().into_iter().map(|(m, l)| if m == n { (m, line.to_string()) } else { (m, l) }).collect()
    }

    fn any(fails: &[String], needle: &str) -> bool {
        fails.iter().any(|f| f.contains(needle))
    }

    #[test]
    fn spec_146_ac_18_the_ledger_has_every_row_and_evidence_of_its_kind() {
        assert_eq!(ledger_fails(&ledger_text(&mini_rows(), ""), true), Vec::<String>::new());
        // A row of the spec with no line.
        let missing: Vec<_> = mini_rows().into_iter().filter(|(n, _)| *n != 20).collect();
        assert!(any(&ledger_fails(&ledger_text(&missing, ""), true), "row 20 of specs/146 section 5.1 has no line"));
        // A row the spec does not have, and a row twice.
        let mut extra = mini_rows();
        extra.push((99, "| 99 | open | app | | | | | | |".into()));
        extra.push((12, "| 12 | open | app | | | | | | |".into()));
        let f = ledger_fails(&ledger_text(&extra, ""), true);
        assert!(any(&f, "row 99 is not a row") && any(&f, "row 12 has more than one line"), "{f:?}");
        // A closed app row with neither a test nor a recorded check; a check without a version is not one.
        let f = ledger_fails(&ledger_text(&with_row(12, "| 12 | closed | app | on main | looked at it | | | | |"), ""), true);
        assert!(any(&f, "row 12: an app (main), terminal or chat row names a test"), "{f:?}");
        let f = ledger_fails(&ledger_text(&with_row(12, "| 12 | closed | app | on main | check: 2026-12-11, opened it | | | | |"), ""), true);
        assert!(any(&f, "row 12: an app (main)"), "{f:?}");
        // A closed slice row without its pull request, test or tracker row.
        let f = ledger_fails(&ledger_text(&with_row(66, "| 66 | closed | 138b + dropped | P2 | 146-A1 | | | | |"), ""), true);
        assert!(any(&f, "names its merged pull request") && any(&f, "names a test") && any(&f, "names its tracker row"), "{f:?}");
        // A dropped row says who dropped it; a gap is never closed as a gap; a status is closed or open.
        let f = ledger_fails(&ledger_text(&with_row(59, "| 59 | closed | dropped | nobody needs it | | | | | |"), ""), true);
        assert!(any(&f, "row 59: a dropped row names the decision"), "{f:?}");
        let f = ledger_fails(&ledger_text(&with_row(19, "| 19 | closed | gap | | `good_test` | | | | |"), ""), true);
        assert!(any(&f, "row 19: a gap is closed only by the slice that owns it"), "{f:?}");
        let f = ledger_fails(&ledger_text(&with_row(22, "| 22 | done | 138b | | | | | | |"), ""), true);
        assert!(any(&f, "row 22: status `done`"), "{f:?}");
        // The head says an agent never writes the operator's words.
        let f = ledger_fails(&ledger_text(&mini_rows(), "").replace("An agent never writes", "Nobody writes"), true);
        assert!(any(&f, "the head must say that an agent never writes"), "{f:?}");
    }

    #[test]
    fn spec_146_ac_18_a_missing_or_ignored_test_or_an_unbuilt_tracker_row_fails() {
        for (token, why) in [("missing_test", "no function of that name"), ("ignored_test", "is not a test that runs"), ("not_a_test", "is not a test that runs"), ("app/test/a.test.ts::a skipped title", "is skipped"), ("app/test/a.test.ts::no such title", "no test of that title"), ("app/test/gone.test.ts::a title", "does not exist"), ("app/src/a.ts::a title", "under app/test or ui/test")] {
            let f = ledger_fails(&ledger_text(&with_row(7, &format!("| 7 | closed | terminal | on main | `{token}` | | | | |")), ""), true);
            assert!(any(&f, why), "{token}: {f:?}");
            // An open row's named test is checked too.
            let f = ledger_fails(&ledger_text(&with_row(22, &format!("| 22 | open | 138b | | `{token}` | | | | |")), ""), true);
            assert!(any(&f, why), "{token} on an open row: {f:?}");
        }
        let f = ledger_fails(&ledger_text(&with_row(66, "| 66 | closed | 138b + dropped | #1068 | `good_test`, 146-A1 | 138b/P6 | | | |"), ""), true);
        assert!(any(&f, "tracker row 138b/P6 is `not-built`"), "{f:?}");
        let f = ledger_fails(&ledger_text(&with_row(66, "| 66 | closed | 138b + dropped | #1068 | `good_test`, 146-A1 | 138b/P9 | | | |"), ""), true);
        assert!(any(&f, "tracker row 138b/P9 is missing"), "{f:?}");
        // T1's AC-11 table must be there, and its replacements must be tests that run.
        let no_table = ledger_text(&mini_rows(), "").replace("## AC-11", "## Something else");
        assert!(any(&ledger_fails(&no_table, true), "AC-11 table"));
        let bad_table = ledger_text(&mini_rows(), "").replace("| `good_test` | passes |", "| `ignored_test` | passes |");
        assert!(any(&ledger_fails(&bad_table, true), "AC-11 table: `ignored_test` is not a test that runs"));
    }

    #[test]
    fn spec_146_ac_19_a_no_fallback_row_closes_only_on_a_rehearsal_pass_with_the_operators_words() {
        let full = "outcome: pass; date: 2026-12-20; delphi: 0.8.0; app: 0.8.0; private: yes (the pairing offer); raised: a question decision; digest_answer: a claim review; digest_review: an acquisition; review: yes; operator-said: <the operator's words, as typed>";
        let row = |rehearsal: &str| format!("| 19 | closed | 138b | #1029 | `good_test` | 138b/P2 | {rehearsal} | | |");
        assert_eq!(ledger_fails(&ledger_text(&with_row(19, &row(full)), ""), true), Vec::<String>::new());
        for (broken, what) in [
            (full.replace("outcome: pass", "outcome: fail"), "a fail"),
            (full.replace("outcome: pass", "outcome: not run"), "not run"),
            (full.replace("private: yes (the pairing offer)", "private: no"), "private: no"),
            (full.replace("private: yes (the pairing offer)", "private: yes"), "private without how"),
            (full.replace("; operator-said: <the operator's words, as typed>", ""), "no operator-said"),
            (full.replace("<the operator's words, as typed>", ""), "an empty operator-said"),
            (full.replace("app: 0.8.0; ", ""), "no app version"),
            ("not run".to_string(), "nothing recorded"),
        ] {
            let f = ledger_fails(&ledger_text(&with_row(19, &row(&broken)), ""), true);
            assert!(any(&f, "row 19 closes only on a rehearsal pass"), "{what}: {f:?}");
        }
        // Row 19's rehearsal also records the three answers and whether the key held `review`.
        let f = ledger_fails(&ledger_text(&with_row(19, &row(&full.replace("digest_review: an acquisition; review: yes; ", ""))), ""), true);
        assert!(any(&f, "`digest_review:`") && any(&f, "`review:`"), "{f:?}");
        // Field names are whole: `digest_review:` is not `review:`.
        assert_eq!(field("digest_review: x; review: yes", "review"), Some("yes"));
        assert_eq!(field("digest_review: x", "review"), None);
    }

    #[test]
    fn spec_146_ac_19_a_138a_row_needs_its_live_check() {
        let closed = |live: &str| with_row(1, &format!("| 1 | closed | 138a | #989 | `good_test` | 138a/A1 | | {live} | |"));
        assert!(any(&ledger_fails(&ledger_text(&closed("not run"), ""), true), "row 1: a 138a row needs 138b H6's live check"));
        assert!(any(&ledger_fails(&ledger_text(&closed("fail 2026-12-20"), ""), true), "row 1: a 138a row needs"));
        assert!(any(&ledger_fails(&ledger_text(&closed("pass"), ""), true), "row 1: a 138a row needs"), "a pass has its date");
        assert_eq!(ledger_fails(&ledger_text(&closed("pass, 2026-12-20, drive and Take over on the bundled app"), ""), true), Vec::<String>::new());
    }

    #[test]
    fn spec_146_ac_20_without_ui_an_open_row_or_a_missing_day_trial_fails() {
        let text = ledger_text(&mini_rows(), "");
        assert!(ledger_fails(&text, true).is_empty(), "with ui/ an open row and an open day trial are allowed");
        let f = ledger_fails(&text, false);
        for n in [1, 19, 22, 43] {
            assert!(any(&f, &format!("row {n} is open and ui/ is gone")), "{n}: {f:?}");
        }
        assert!(any(&f, "the day trial is not a recorded pass"), "{f:?}");
        assert!(any(&ledger_fails(&text.replace("day-trial: open (not run)\n", ""), true), "the `day-trial:` line is missing"));
        let passed = text.replace("day-trial: open (not run)", "day-trial: pass; date: 2026-12-21; delphi: 0.8.0; app: 0.8.0; rows added: none; operator-said: <the operator's words>");
        assert!(!any(&ledger_fails(&passed, false), "day trial"), "a recorded pass with the operator's words");
        assert!(any(&ledger_fails(&passed.replace("; operator-said: <the operator's words>", ""), false), "the day trial is not a recorded pass"));
    }

    #[test]
    fn spec_146_ac_21_a_row_is_terminal_or_dropped_only_where_the_spec_says_so() {
        // Row 7 is terminal by the amendment's correction; row 20 is terminal in section 5.1 but never dropped; row 22's "terminal
        // meanwhile" is a fallback, and §12.2 made it 138b only; row 43's pipe inside backticks does not move its status cell.
        for (n, line, want) in [
            (20, "| 20 | closed | dropped | OD-5 | | | | | |", "row 20: `dropped` is not a status"),
            (22, "| 22 | closed | terminal | delphi decisions | `good_test` | | | | |", "row 22: `terminal` is not a status"),
            (43, "| 43 | closed | terminal | chat /pace | `good_test` | | | | |", "row 43: `terminal` is not a status"),
            (19, "| 19 | closed | terminal | chat | `good_test` | | | | |", "row 19: `terminal` is not a status"),
            (12, "| 12 | closed | appx | on main | `good_test` | | | | |", "row 12: `appx` is not a status word"),
        ] {
            assert!(any(&ledger_fails(&ledger_text(&with_row(n, line), ""), true), want), "{line}");
        }
        let spec = parity_spec(MINI_SPEC).unwrap();
        assert_eq!(spec.allowed[&7], [Kind::Terminal, Kind::Chat].into());
        assert_eq!(spec.allowed[&22], [Kind::B138].into());
        assert_eq!(spec.allowed[&43], [Kind::B138].into());
        assert_eq!(spec.allowed[&66], [Kind::B138, Kind::Dropped].into());
        // A halt reclasses nothing: a halt row stays open unless the spec makes it terminal or dropped.
        let halted = |rows: &[(u32, String)]| ledger_fails(&ledger_text(rows, "\nhalt: 2026-12-22, the operator's words recorded by the operator\n"), true);
        assert!(halted(&mini_rows()).is_empty(), "row 7 is terminal by the amendment, so it may stay closed");
        let f = halted(&with_row(22, "| 22 | closed | 138b | #1100 | `good_test` | 138b/P2 | | | |"));
        assert!(any(&f, "row 22: a halt keeps this row open"), "{f:?}");
        assert!(ledger_fails(&ledger_text(&with_row(22, "| 22 | closed | 138b | #1100 | `good_test` | 138b/P2 | | | |"), ""), true).is_empty(), "without a halt it closes on its evidence");
    }

    /// A draft amendment proposes and binds nothing: its corrections, in either form, change no row's status until it is approved.
    #[test]
    fn spec_146_t1_fix_a_draft_amendment_is_ignored() {
        let amendment = |status: &str| format!("{MINI_SPEC}\n## 14. Amendment X-A3 (operator, 2026-12-12): rows 22 and 43\n\n{status}\n\n### 14.1 The correction\n\n1. **Row 43** (`/pace`): `terminal`, chat `/pace`.\n\n| Row | What | `terminal` command | What the app keeps |\n| --: | :-- | :-- | :-- |\n| 22 | `/decisions` | `delphi decisions`; chat `/decisions` | nothing |\n");
        for status in ["**Status: draft.** Not approved; the operator has not seen it.", "", "**Status: proposed, not approved.**"] {
            let spec = parity_spec(&amendment(status)).unwrap();
            assert_eq!(spec.allowed[&43], [Kind::B138].into(), "{status:?}");
            assert_eq!(spec.allowed[&22], [Kind::B138].into(), "{status:?}");
            let line = "| 43 | closed | terminal + chat | chat /pace | `good_test` | | | | |";
            let mut files_spec = amendment(status);
            files_spec.push('\n');
            let f = ledger_fails_with(&files_spec, &ledger_text(&with_row(43, line), ""), true);
            assert!(any(&f, "row 43: `terminal` is not a status"), "{status:?}: {f:?}");
        }
        let spec = parity_spec(&amendment("**Status: approved.** `approved_by: operator (2026-12-12)`")).unwrap();
        assert_eq!(spec.allowed[&43], [Kind::Terminal, Kind::Chat].into());
        assert_eq!(spec.allowed[&22], [Kind::Terminal, Kind::Chat].into());
        // An approved amendment's heading may say so instead.
        let spec = parity_spec(&amendment("").replace("rows 22 and 43\n", "rows 22 and 43 (APPROVED)\n")).unwrap();
        assert_eq!(spec.allowed[&43], [Kind::Terminal, Kind::Chat].into());
    }

    /// 146-A3 §14.2's form: a table with a `` `terminal` command `` column makes each row it lists `terminal` (plus chat where the
    /// command is chat's), read from the row's end so a pipe inside backticks (`/pace sprint|frugal`) moves nothing; "reclassed from
    /// `gap` (owed by 138b P6) to `terminal`" (146-A4) is `terminal` only.
    #[test]
    fn spec_146_t1_fix_the_a3_table_is_honoured() {
        let text = format!("{MINI_SPEC}\n## 14. Amendment 146-A3 (operator, 2026-12-11): the C group\n\n**Status: approved.**\n\n### 14.2 The correction\n\n| Row | What | `terminal` command | What the app keeps |\n| --: | :-- | :-- | :-- |\n| 22 | `/decisions` | `delphi decisions`; chat `/decisions` | the needs-you list (138b P1, row 19) |\n| 43 | `/pace sprint|frugal` | chat `/pace` (A1-C3) | nothing new |\n| 20 | `/permissions` | `delphi retro accept` and `reject` (a terminal and a typed yes) | proposed rules (138b P1) |\n\nRows 8 and 9 stay as 138b P6 closes them.\n\n## 15. Amendment 146-A4\n\n**Status: approved.**\n\n1. **Row 7** (`/timer`) is reclassed from `gap` (owed by 138b P6) to `terminal`, with the commands named:\n");
        let spec = parity_spec(&text).unwrap();
        assert_eq!(spec.allowed[&22], [Kind::Terminal, Kind::Chat].into());
        assert_eq!(spec.allowed[&43], [Kind::Terminal, Kind::Chat].into());
        assert_eq!(spec.allowed[&20], [Kind::Terminal].into(), "the app-keeps cell's 138b is not the row's status");
        assert_eq!(spec.allowed[&7], [Kind::Terminal].into(), "what it was reclassed from is not a status, and the later amendment wins");
        // The ledger may now close rows 22 and 43 at a terminal, with evidence; `138b` is no longer theirs.
        let rows = |r22: &str, r43: &str| -> Vec<(u32, String)> {
            mini_rows()
                .into_iter()
                .map(|(n, l)| match n {
                    20 => (n, "| 20 | closed | terminal | chat /permissions | `good_test` | | | | |".to_string()),
                    22 => (n, r22.to_string()),
                    43 => (n, r43.to_string()),
                    _ => (n, l),
                })
                .collect()
        };
        let closed = rows("| 22 | closed | terminal + chat | delphi decisions | `good_test` | | | | |", "| 43 | closed | terminal | chat /pace | check: 2026-12-12, delphi 0.7.2, on a scratch home: /pace sprint then /pace read back sprint | | | | |");
        assert_eq!(ledger_fails_with(&text, &ledger_text(&closed, ""), true), Vec::<String>::new());
        let f = ledger_fails_with(&text, &ledger_text(&rows("| 22 | open | 138b | | | | | | |", "| 43 | open | terminal | | | | | | |"), ""), true);
        assert!(any(&f, "row 22: `138b` is not a status"), "{f:?}");
    }

    /// The statuses come from the spec's own text: the real spec 146 has rows 1 to 71 (66, plus 67 to 71 from 146-A6), with the
    /// words of section 5.1 as §12.2 and 146-A2 amend them; and the ledger in this repository passes the check.
    #[test]
    fn spec_146_the_rows_and_their_statuses_are_read_from_the_spec_and_the_ledger_passes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let path = fs::read_dir(root.join("specs")).unwrap().flatten().map(|e| e.path()).find(|p| p.file_name().unwrap().to_string_lossy().starts_with("146-")).unwrap();
        let text = fs::read_to_string(path).unwrap();
        let spec = parity_spec(&text).unwrap();
        assert_eq!(spec.allowed.keys().copied().collect::<Vec<_>>(), (1..=71).collect::<Vec<_>>());
        // 146-A6 §17.1: rows 67 and 68 at a terminal, 69 dropped, 70 in the app, 71 in chat.
        assert_eq!(spec.allowed[&67], [Kind::Terminal].into(), "row 67");
        assert_eq!(spec.allowed[&68], [Kind::Terminal].into(), "row 68");
        assert_eq!(spec.allowed[&69], [Kind::Dropped].into(), "row 69");
        assert_eq!(spec.allowed[&70], [Kind::App].into(), "row 70");
        assert_eq!(spec.allowed[&71], [Kind::Chat].into(), "row 71");
        let is = |n: u32, k: Kind| spec.allowed[&n].contains(&k);
        assert!(is(7, Kind::Terminal) && is(11, Kind::Terminal), "146-A2 keeps rows 7 and 11 at a terminal");
        assert!(!is(8, Kind::Terminal) && is(8, Kind::Gap), "row 8's terminal fallback is not its status");
        assert!(is(27, Kind::Terminal));
        // 146-A3 §14.2's table keeps the C group's rows at a terminal; 146-A4 does the same for row 9 (timers).
        for n in [10, 22, 28, 41, 43] {
            assert_eq!(spec.allowed[&n], [Kind::Terminal, Kind::Chat].into(), "row {n}");
        }
        for n in [9, 29, 30] {
            assert_eq!(spec.allowed[&n], [Kind::Terminal].into(), "row {n}");
        }
        assert_eq!(spec.allowed[&59], [Kind::Dropped].into());
        assert!(is(66, Kind::Dropped) && is(66, Kind::B138));
        // 146-A9 (section 20): row 51 is dropped, five rows are rehearsed, and nothing else about the gate changes (AC-A9-1, AC-A9-2).
        assert_eq!(spec.allowed[&51], [Kind::Dropped].into(), "row 51");
        assert_eq!(spec.rehearsal, [19, 33, 36, 39, 46].into());
        let start = text.find("\n## 20. ").expect("section 20");
        let end = text[start + 1..].find("\n## ").map_or(text.len(), |i| start + 1 + i);
        let without = parity_spec(&format!("{}{}", &text[..start], &text[end..])).unwrap();
        assert!(!without.allowed[&51].contains(&Kind::Dropped), "section 20 is what drops row 51");
        let others = |s: &ParitySpec| s.allowed.iter().filter(|(n, _)| **n != 51).map(|(n, k)| (*n, k.clone())).collect::<Vec<_>>();
        assert_eq!(others(&spec), others(&without));
        assert_eq!((&spec.live, &spec.halt), (&without.live, &without.halt));
        assert_eq!(spec.live, [1, 2, 4, 5, 6, 14, 18, 42, 57].into());
        assert!(spec.halt.contains(&3) && spec.halt.contains(&43) && !spec.halt.contains(&19));
        let mut r = Report::default();
        check_parity_ledger(&Tree::from_repo(&root).unwrap(), &mut r);
        let fails: Vec<_> = r.findings.iter().filter(|f| f.level == Level::Fail).map(|f| f.message.clone()).collect();
        assert!(fails.is_empty(), "{fails:#?}");
    }

    // ── slice-table (specs/153 §12.2 item 7; AC-A2-9, AC-A2-10) ──────────────

    fn slice_spec(status: &str, body: &str) -> String {
        format!("---\nid: spec-999\ntitle: X\nstatus: {status}\n---\n# 999. X\n\n{body}")
    }

    const SLICE_TABLE: &str = "| Slice | What |\n| :-- | :-- |\n| S1 | one |\n| S2 | two |\n";

    #[test]
    fn a_slices_heading_needs_a_slice_table_and_a_draft_is_not_judged() {
        let bare = slice_spec("approved", "## 8. Slices\n\nS1 then S2, in prose.\n\n## 9. Acceptance\n\n| Slice | What |\n| :-- | :-- |\n| S1 | late |\n");
        assert_eq!(slice_table_violations(&bare), Some(vec![("8. Slices".to_string(), SliceTableKind::NoTable)]), "a table under the next heading does not count");
        let good = slice_spec("approved", &format!("## 8. Slices\n\n### 8.1 Order\n\n{SLICE_TABLE}\n## 9. Acceptance\n"));
        assert_eq!(slice_table_violations(&good), Some(vec![]), "a table in a subsection counts");
        assert_eq!(slice_table_violations(&slice_spec("draft", "## 8. Slices\n\nprose\n")), None);
        // Headings that say Slices after their number, in amendments too; other headings are not judged.
        let amend = slice_spec("approved", &format!("## 8. Slices\n\n{SLICE_TABLE}\n## 12. Amendment one (operator)\n\n**Status: approved** today.\n\n### 12.5 Slices (one per pull request)\n\nprose only\n\n### 12.6 Slicer notes\n\n## Slice tables elsewhere\n"));
        assert_eq!(slice_table_violations(&amend), Some(vec![("12.5 Slices (one per pull request)".to_string(), SliceTableKind::NoTable)]));
        // A draft amendment's headings bind nothing.
        let draft_amend = slice_spec("approved", &format!("## 8. Slices\n\n{SLICE_TABLE}\n## 13. Amendment two (draft)\n\n**Status: draft**\n\n### 13.5 Slices\n\nprose only\n"));
        assert_eq!(slice_table_violations(&draft_amend), Some(vec![]));
        // A heading inside a fenced block is not a heading.
        let fenced = slice_spec("approved", &format!("## 8. Slices\n\n{SLICE_TABLE}\n```\n## 9. Slices\n```\n"));
        assert_eq!(slice_table_violations(&fenced), Some(vec![]));
    }

    #[test]
    fn an_id_in_two_tables_fails() {
        let dup = slice_spec("approved", &format!("## 8. Slices\n\n{SLICE_TABLE}\n## 12. Amendment one\n\n**Status: approved**\n\n### 12.5 Slices\n\n| Slice | What |\n| :-- | :-- |\n| `s2` | again |\n| S3 | three |\n"));
        assert_eq!(slice_table_violations(&dup), Some(vec![("s2".to_string(), SliceTableKind::Duplicate)]));
    }

    #[test]
    fn a_listed_violation_warns_and_an_unlisted_one_in_the_same_spec_fails() {
        let text = slice_spec("approved", &format!("## 8. Slices\n\nprose\n\n## 9. Slices again\n\nprose\n\n## 10. Slices, more\n\n{SLICE_TABLE}{}", "| S1 | dup |\n"));
        let (_t, tree) = tree_of(&[("specs/999-x.md", &text)]);
        let baseline: &[(&str, &str, &str)] = &[("specs/999-x.md", "8. Slices", "no-table")];
        let mut r = Report::default();
        check_slice_tables_against(&tree, &mut r, baseline);
        let got: Vec<(Level, String)> = r.findings.iter().map(|f| (f.level, f.message.clone())).collect();
        assert_eq!(got.len(), 3, "{got:#?}");
        assert!(got[0].0 == Level::Warn && got[0].1.contains("`8. Slices`") && got[0].1.contains("baseline"), "{got:#?}");
        assert!(got[1].0 == Level::Fail && got[1].1.contains("`9. Slices again`"), "{got:#?}");
        assert!(got[2].0 == Level::Fail && got[2].1.contains("`s1`"), "{got:#?}");
        // A renamed heading is a new violation.
        let renamed: &[(&str, &str, &str)] = &[("specs/999-x.md", "8. Slices (old name)", "no-table")];
        let mut r = Report::default();
        check_slice_tables_against(&tree, &mut r, renamed);
        assert!(r.findings.iter().all(|f| f.level == Level::Fail), "{:#?}", r.findings);
    }

    /// The list only shrinks: an entry whose violation is gone fails here, so the fix and the deletion land together.
    #[test]
    fn every_slice_table_baseline_entry_still_fails() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut passing = Vec::new();
        for (path, subject, kind) in SLICE_TABLE_BASELINE {
            let text = fs::read_to_string(root.join(path)).unwrap_or_default();
            let found = slice_table_violations(&text).unwrap_or_default();
            if !found.iter().any(|(s, k)| s == subject && k.word() == *kind) {
                passing.push(format!("{path} {subject} {kind}"));
            }
        }
        assert!(passing.is_empty(), "these baseline entries pass now; delete them from SLICE_TABLE_BASELINE: {passing:#?}");
        let mut uniq = BTreeSet::new();
        assert!(SLICE_TABLE_BASELINE.iter().all(|e| uniq.insert(*e)), "a baseline entry is listed twice");
        // The repository itself: nothing unlisted.
        let mut r = Report::default();
        check_slice_tables(&Tree::from_repo(&root).unwrap(), &mut r);
        let fails: Vec<_> = r.findings.iter().filter(|f| f.level == Level::Fail).map(|f| format!("{} {}", f.location, f.message)).collect();
        assert!(fails.is_empty(), "{fails:#?}");
    }

    /// AC-A2-10: on shared fixtures the lint reads the same ids as `delphi merge --by-slice`, and refuses the same ids.
    #[test]
    fn slice_table_reading_matches_the_merge_parser() {
        let fixtures: &[(&str, &str)] = &[
            ("well-formed", "## 8. Slices\n\n| Slice | What |\n| :-- | :-- |\n| S1 | a |\n| `S2a` | b |\n| A1-S3 | c |\n\n### more\n\n| slice | x |\n|---|---|\n| P4 | d |\n"),
            ("malformed: no separator", "| Slice | What |\n| S1 | a |\n| S2 | b |\n"),
            ("malformed: not first cell", "| What | Slice |\n| :-- | :-- |\n| a | S1 |\n"),
            ("malformed: blank and dash cells", "| Slice | What |\n| --- | --- |\n|  | a |\n| -- | b |\n| S1 | c |\nS2 | not a row\n| S3 | after a break |\n"),
            ("malformed: loose separator", "| Slice | What |\n:-- | --:\n| S1 | a |\n"),
            ("fenced", "```\n| Slice | What |\n| :-- | :-- |\n| F1 | in a fence |\n```\n\n| Slice | What |\n| :-- | :-- |\n| F2 | out |\n"),
            ("duplicate", "| Slice | What |\n| :-- | :-- |\n| D1 | a |\n| D2 | b |\n\n| Slice | Again |\n| :-- | :-- |\n| d1 | c |\n| D3 | d |\n"),
            ("none", "## 8. Slices\n\nD1 then D2, in prose.\n"),
        ];
        for (name, body) in fixtures {
            let text = slice_spec("approved", body);
            let lint = slice_tables(&text);
            let (parsed, dups) = crate::merge::slices::parse_spec_slices(&text);
            let ids: Vec<String> = parsed.iter().map(|s| s.id.clone()).collect();
            assert_eq!(lint.ids, ids, "{name}: ids");
            assert_eq!(lint.dups, dups, "{name}: duplicates");
            let lint_dups: BTreeSet<String> = slice_table_violations(&text).unwrap().into_iter().filter(|(_, k)| *k == SliceTableKind::Duplicate).map(|(s, _)| s).collect();
            assert_eq!(lint_dups, dups, "{name}: duplicate violations");
            // Refusals, through the quote parser itself: an id the lint calls a duplicate is refused, any other is read; a
            // spec with no table is refused whole.
            let files = vec!["specs/999-x.md".to_string()];
            let quote = |id: &str| crate::merge::slices::parse_slice_quote(&format!("merge 999 {id} when ready"), &files, |_| Ok(text.clone()));
            if lint.ids.is_empty() {
                let e = quote("D1").unwrap_err();
                assert!(e.contains("no slice tables"), "{name}: {e}");
            }
            for id in &lint.ids {
                match quote(id) {
                    Ok(q) => assert!(!lint.dups.contains(&id.to_ascii_lowercase()) && q.slices == vec![id.clone()], "{name}: {id} read as {:?}", q.slices),
                    Err(e) => assert!(lint.dups.contains(&id.to_ascii_lowercase()) && e.contains("listed twice"), "{name}: {id}: {e}"),
                }
            }
        }
    }
}
