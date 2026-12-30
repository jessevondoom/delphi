//! `delphi check council <folder>` (CHK-16): what a program can hold a Council to. It starts nobody and calls no model (PURP-6).

use crate::check::{mark, Claim, Finding, Level};
use crate::library::{sha256_hex, Library};
use crate::markers;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const LENGTH: usize = 1500;
const POSITION: [&str; 5] = ["Position", "Reasons", "Case against", "What would change it", "Not known"];
const ANSWER: [&str; 5] = ["Decision needed", "Recommendation", "How the seats split", "Strongest dissent", "Still unknown"];
const AGREED: [&str; 11] = [
    "all agree", "all three", "all four", "all five", "all seats", "every seat", "everyone", "each seat", "unanimous", "consensus", "nobody disagree",
];
const RULE: &str = "CHK-16";

struct Paper {
    path: String,
    seat: char,
    text: String,
}

struct Report(Vec<Finding>);

impl Report {
    fn add(&mut self, path: &str, line: usize, level: Level, reason: String) {
        self.0.push(Finding { path: path.into(), line, rule: RULE, level, reason });
    }
    fn fail(&mut self, path: &str, line: usize, reason: String) {
        self.add(path, line, Level::Failed, reason);
    }
    fn failed(&self) -> bool {
        self.0.iter().any(|f| f.level == Level::Failed)
    }
}

fn read(folder: &Path, name: &str) -> Result<Option<String>, String> {
    match std::fs::read_to_string(folder.join(name)) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot read {name}: {e}")),
    }
}

/// The papers of one round, by seat letter.
fn papers(folder: &Path, round: &str, report: &mut Report) -> Result<Vec<Paper>, String> {
    let entries = match std::fs::read_dir(folder.join(round)) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("cannot read {round}: {e}")),
    };
    let mut names = Vec::new();
    for e in entries {
        names.push(e.map_err(|e| format!("cannot read {round}: {e}"))?.file_name().to_string_lossy().into_owned());
    }
    names.sort();
    let mut out = Vec::new();
    for name in names.iter().filter(|n| !n.starts_with('.')) {
        let path = format!("{round}/{name}");
        match name.strip_suffix(".md").map(|s| s.chars().collect::<Vec<_>>()).as_deref() {
            Some([c]) if c.is_ascii_lowercase() => {
                let text = read(folder, &path)?.unwrap_or_default();
                out.push(Paper { path, seat: c.to_ascii_uppercase(), text });
            }
            _ => report.fail(&path, 1, "a paper is named by its seat's letter: `a.md`, `b.md`, `c.md`".into()),
        }
    }
    Ok(out)
}

fn headings(report: &mut Report, path: &str, text: &str, wanted: &[&str]) {
    for h in wanted {
        let mut inside = false;
        let mut found = false;
        let mut filled = false;
        for l in text.lines() {
            if let Some(t) = l.strip_prefix("## ") {
                inside = t.trim().to_lowercase().starts_with(&h.to_lowercase());
                found |= inside;
            } else if inside && !l.trim().is_empty() {
                filled = true;
            }
        }
        if !found {
            report.fail(path, 1, format!("no heading `## {h}`; the paper may have been cut off"));
        } else if !filled {
            report.fail(path, 1, format!("nothing under `## {h}`"));
        }
    }
}

fn length(report: &mut Report, path: &str, text: &str, limit: usize) {
    let n = text.split_whitespace().count();
    if n > limit {
        report.fail(path, 1, format!("{n} words; the brief allows {limit}: hand it back to be cut"));
    }
}

/// `Length: 900 words` on a line of the brief.
fn limit(brief: &str) -> usize {
    brief.lines().find_map(|l| l.trim().strip_prefix("Length:")?.split_whitespace().next()?.parse().ok()).unwrap_or(LENGTH)
}

fn is_point(w: &str) -> bool {
    let mut c = w.chars();
    c.next().is_some_and(|f| f.is_ascii_uppercase()) && c.as_str().parse::<u8>().is_ok()
}

/// Point ids (`A1`) standing alone in `text`, kept to those that exist.
fn points_in<'a>(text: &'a str, known: &BTreeSet<String>) -> BTreeSet<&'a str> {
    text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| known.contains(*w)).collect()
}

/// A quotation that names a captured source is looked up in it; one that names none is told.
fn quotes(report: &mut Report, library: &Result<Library, String>, path: &str, text: &str) {
    for (i, line) in text.lines().enumerate() {
        let quotes: Vec<String> = markers::quotes_of(line).into_iter().map(|q| q.0).filter(|q| q.split_whitespace().count() >= 6).collect();
        if quotes.is_empty() {
            continue;
        }
        let cites = markers::markers(line);
        if cites.is_empty() {
            report.add(path, i + 1, Level::Noted, "a quotation names no captured source (`[s-…]`)".into());
            continue;
        }
        match library {
            Ok(lib) => {
                let pick = |source| cites.iter().filter(|c| c.source == source).map(|c| c.id.clone()).collect();
                let m = mark(lib, None, &Claim { statement: "", signs: Default::default(), quotes, sources: pick(true), claims: pick(false), files: Vec::new(), elsewhere: &[] });
                if m.level != Level::Checked {
                    report.add(path, i + 1, m.level, m.reason);
                }
            }
            Err(e) => report.add(path, i + 1, Level::Noted, format!("the quotation was not checked: {e}")),
        }
    }
}

/// `- B1: disagree, because …` (or `B1: …` without a bullet) in a round-two paper: the point, the word, whether a reason follows, and whether it had a bullet.
fn reply(line: &str) -> Option<(&str, &str, bool, bool)> {
    let t = line.trim();
    let (body, bulleted) = match t.strip_prefix('-').or_else(|| t.strip_prefix("* ")) {
        Some(rest) => (rest, true),
        None => (t, false),
    };
    let (id, rest) = body.split_once(':')?;
    let id = id.trim_matches(['*', '`', ' ']);
    let rest = rest.trim_start_matches(['*', '`', ' ']);
    let word = rest.split(|c: char| !c.is_ascii_alphabetic()).next()?;
    is_point(id).then_some((id, word, rest.split_whitespace().count() > 3, bulleted))
}

fn sealed(brief: &str, round1: &[Paper]) -> String {
    let mut out = format!("{}  brief.md\n", sha256_hex(brief.as_bytes()));
    for p in round1 {
        out.push_str(&format!("{}  {}\n", sha256_hex(p.text.as_bytes()), p.path));
    }
    out
}

fn seals(folder: &Path, report: &mut Report, brief: &str, round1: &[Paper], later: bool) -> Result<(), String> {
    let now = sealed(brief, round1);
    match read(folder, "seals.txt")? {
        Some(then) => {
            let old: BTreeSet<&str> = then.lines().collect();
            let new: BTreeSet<&str> = now.lines().collect();
            let names: BTreeSet<&str> = old.symmetric_difference(&new).filter_map(|l| l.split_once("  ")).map(|l| l.1).collect();
            for n in names {
                report.fail(n, 1, "added, removed or changed after round 1 was sealed".into());
            }
        }
        None if later => report.fail("seals.txt", 1, "round 2 began before round 1 was sealed, so nothing shows that round 1 was blind".into()),
        None if report.failed() => {}
        None => {
            std::fs::write(folder.join("seals.txt"), now).map_err(|e| format!("cannot write seals.txt: {e}"))?;
            report.add("seals.txt", 1, Level::Checked, format!("round 1 is sealed: {} papers and the brief", round1.len()));
        }
    }
    Ok(())
}

pub fn check(folder: &Path, library: &Result<Library, String>) -> Result<Vec<Finding>, String> {
    let brief = read(folder, "brief.md")?.ok_or("the folder has no brief.md")?;
    let limit = limit(&brief);
    let mut r = Report(Vec::new());
    let round1 = papers(folder, "round1", &mut r)?;
    let round2 = papers(folder, "round2", &mut r)?;
    let answer = read(folder, "answer.md")?;
    if !(3..=5).contains(&round1.len()) {
        r.fail("round1", 1, format!("{} papers; a Council has three to five", round1.len()));
    }

    let mut known = BTreeSet::new();
    for p in &round1 {
        headings(&mut r, &p.path, &p.text, &POSITION);
        length(&mut r, &p.path, &p.text, limit);
        quotes(&mut r, library, &p.path, &p.text);
        let mut own = 0;
        for (i, line) in p.text.lines().enumerate() {
            let Some(id) = line.strip_prefix("### ").and_then(|l| l.trim_start_matches([' ', '*', '`']).split(|c: char| !c.is_ascii_alphanumeric()).next()).filter(|w| is_point(w)) else { continue };
            if !id.starts_with(p.seat) {
                r.fail(&p.path, i + 1, format!("`{id}` is not this seat's: its points are {0}1, {0}2 and so on", p.seat));
            } else if !known.insert(id.to_string()) {
                r.fail(&p.path, i + 1, format!("`{id}` is used twice"));
            }
            own += 1;
        }
        if own == 0 {
            r.fail(&p.path, 1, format!("no numbered point: give each its own heading, `### {}1 …`, so that the others can answer it", p.seat));
        }
    }
    seals(folder, &mut r, &brief, &round1, !round2.is_empty() || answer.is_some())?;

    let mut against: BTreeMap<String, BTreeSet<char>> = BTreeMap::new();
    let mut unsure: BTreeMap<String, BTreeSet<char>> = BTreeMap::new();
    for p in &round2 {
        length(&mut r, &p.path, &p.text, limit);
        quotes(&mut r, library, &p.path, &p.text);
        let mut answered = BTreeSet::new();
        for (i, line) in p.text.lines().enumerate() {
            let Some((id, word, reason, bulleted)) = reply(line) else { continue };
            if !known.contains(id) {
                if bulleted {
                    r.fail(&p.path, i + 1, format!("`{id}` is nobody's point"));
                }
            } else if id.starts_with(p.seat) {
                continue; // what it keeps or changes of its own
            } else if !matches!(word.to_ascii_lowercase().as_str(), "agree" | "disagree" | "unsure") {
                r.fail(&p.path, i + 1, format!("the reply to {id} must begin with agree, disagree or unsure"));
            } else if !reason {
                r.fail(&p.path, i + 1, format!("the reply to {id} gives no reason"));
            } else {
                answered.insert(id.to_string());
                if word.eq_ignore_ascii_case("disagree") {
                    against.entry(id.to_string()).or_default().insert(p.seat);
                } else if word.eq_ignore_ascii_case("unsure") {
                    unsure.entry(id.to_string()).or_default().insert(p.seat);
                }
            }
        }
        let missing: Vec<&str> = known.iter().filter(|k| !k.starts_with(p.seat) && !answered.contains(*k)).map(String::as_str).collect();
        if !missing.is_empty() {
            r.fail(&p.path, 1, format!("no reply to {} (`- B1: agree|disagree|unsure, because …`)", missing.join(", ")));
        }
    }
    if !round2.is_empty() || answer.is_some() {
        for p in round1.iter().filter(|p| !round2.iter().any(|q| q.seat == p.seat)) {
            r.fail("round2", 1, format!("seat {} has no round-2 paper", p.seat));
        }
        for p in round2.iter().filter(|p| !round1.iter().any(|q| q.seat == p.seat)) {
            r.fail(&p.path, 1, format!("seat {} has no round-1 paper", p.seat));
        }
    }
    if let Some(text) = &answer {
        headings(&mut r, "answer.md", text, &ANSWER);
        let named = points_in(text, &known);
        let missing: Vec<String> = known
            .iter()
            .filter(|k| !named.contains(k.as_str()))
            .map(|k| match against.get(k) {
                Some(s) => format!("{k} (disputed by {})", s.iter().map(char::to_string).collect::<Vec<_>>().join(", ")),
                None => k.clone(),
            })
            .collect();
        if !missing.is_empty() {
            r.fail("answer.md", 1, format!("says nothing of {}", missing.join(", ")));
        }
        for (i, line) in text.lines().enumerate() {
            let lower = line.to_lowercase();
            let Some(word) = AGREED.iter().find(|a| lower.contains(*a)) else { continue };
            let on = points_in(line, &known);
            if on.is_empty() {
                r.add("answer.md", i + 1, Level::Noted, format!("`{word}`: name the points it rests on"));
            }
            for id in on {
                if let Some(s) = against.get(id) {
                    let who = s.iter().map(char::to_string).collect::<Vec<_>>().join(", ");
                    r.add("answer.md", i + 1, Level::Noted, format!("`{word}` stands beside {id}, which {who} disputed: read that line again"));
                }
                if let Some(s) = unsure.get(id) {
                    let who = s.iter().map(char::to_string).collect::<Vec<_>>().join(", ");
                    r.add("answer.md", i + 1, Level::Noted, format!("`{word}` stands beside {id}, which {who} was unsure about: read that line again"));
                }
            }
        }
    }
    if !r.failed() {
        let done = if answer.is_some() { "round 1, round 2 and the answer" } else if round2.is_empty() { "round 1" } else { "rounds 1 and 2" };
        r.add("brief.md", 1, Level::Checked, format!("{done} are complete; whether the answer is fair needs a reader"));
    }
    Ok(r.0)
}
