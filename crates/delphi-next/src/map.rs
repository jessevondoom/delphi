//! `library map` (LIB-26): what rests on what, worked out from the files at each run. No score, no model, no network, and it writes nothing.

use crate::cli::{fail, Ctx, Outcome};
use crate::citation::{self, Citation, Facts};
use crate::frontmatter::{self, Front};
use crate::library::{self, Captured, Library, Record};
use crate::markers;
use crate::page_facts;
use crate::paper_ids::{self, Id, Named};
use crate::reading::{self, How, State};
use crate::status::{clean, cut};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;

/// The most lines a list shows without `--all`.
const MOST: usize = 12;
const WORKS: [&str; 4] = ["claims", "findings", "pages", "research"];
/// The most citations shown under one source without `--all`.
const CITATIONS: usize = 3;
const USAGE: &str = "run `delphi library map <words, s-source, c-claim or path> [--all]` or `delphi library map --unread`";

struct Source {
    rec: Record,
    state: State,
    papers: Vec<Id>,
}

impl Source {
    fn label(&self) -> String {
        format!("s-{}", reading::id_of(&self.rec))
    }

    fn is_file(&self) -> bool {
        self.rec.front.text("address").is_some_and(|a| a.starts_with("file://"))
    }
}

/// A claim, a finding or a page, and what it rests on directly.
pub struct Work {
    pub rec: Record,
    pub to: Vec<To>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum To {
    /// Its place in `Map::sources`.
    Source(usize),
    /// Its place in `Map::works`.
    Work(usize),
    /// Named, and not held here.
    Missing(String),
}

impl Work {
    fn kind(&self) -> &str {
        library::kind_of(&self.rec.rel).unwrap_or("file")
    }

    pub fn label(&self) -> String {
        match self.kind() {
            "claims" => format!("c-{}", reading::id_of(&self.rec)),
            _ => self.rec.rel.clone(),
        }
    }

    fn said(&self) -> String {
        shown(self.rec.front.text("statement").or(self.rec.front.text("conclusion")).map_or_else(|| self.rec.title(), String::from).as_str())
    }
}

/// A work and the web addresses it cites, each with its record here, if there is one.
pub(crate) struct Cited<'m> {
    pub(crate) project: &'m str,
    /// The day of the work: its own, or its file's. Empty when it is not known.
    pub(crate) day: String,
    pub(crate) sources: Vec<(String, Option<(&'m Record, &'m State)>)>,
}

fn shown(s: &str) -> String {
    cut(&clean(s), 160)
}

pub struct Map<'a> {
    lib: &'a Library,
    sources: Vec<Source>,
    pub works: Vec<Work>,
    /// Records of one paper stand in one group: for each source, the first of its group.
    group: Vec<usize>,
    by_id: HashMap<String, Vec<usize>>,
    by_text: HashMap<String, Vec<usize>>,
    by_path: HashMap<String, usize>,
    by_paper: HashMap<String, usize>,
    /// The sources of each group, under its first.
    in_group: HashMap<usize, Vec<usize>>,
    left_out: usize,
    unreadable: Vec<String>,
    folders: std::cell::RefCell<HashMap<String, Option<PathBuf>>>,
}

fn paper_key(id: &Id) -> String {
    page_facts::written(id, None).to_lowercase()
}

impl<'a> Map<'a> {
    pub fn read(lib: &'a Library) -> Map<'a> {
        let (mut sources, mut works, mut left_out, mut unreadable) = (Vec::new(), Vec::new(), 0, Vec::new());
        for rel in lib.all_files() {
            let kind = library::kind_of(&rel);
            if kind != Some("sources") && !kind.is_some_and(|k| WORKS.contains(&k)) {
                continue;
            }
            if !lib.allows(&rel) {
                left_out += 1;
                continue;
            }
            let Some(rec) = lib.read(&rel) else {
                unreadable.push(rel);
                continue;
            };
            if kind == Some("sources") {
                let papers = page_facts::papers_of(&rec.front).into_iter().map(|(id, _)| id).collect();
                sources.push(Source { state: reading::state(lib, &rec), papers, rec });
            } else {
                works.push(Work { rec, to: Vec::new() });
            }
        }
        let mut map = Map { lib, group: (0..sources.len()).collect(), sources, works, by_id: HashMap::new(), by_text: HashMap::new(), by_path: HashMap::new(), by_paper: HashMap::new(), in_group: HashMap::new(), left_out, unreadable, folders: Default::default() };
        let mut same: HashMap<String, usize> = HashMap::new();
        for i in 0..map.sources.len() {
            let s = &map.sources[i];
            let id = reading::id_of(&s.rec).to_string();
            if let Some(sha) = s.rec.front.text("sha256") {
                map.by_text.entry(sha.trim_start_matches("sha256:").to_lowercase()).or_default().push(i);
            }
            let keys: Vec<String> = s.papers.iter().map(paper_key).chain([format!("s-{id}")]).collect();
            map.by_id.entry(id).or_default().push(i);
            for key in keys {
                let first = *same.entry(key).or_insert(i);
                let (a, b) = (map.first(first), map.first(i));
                map.group[a.max(b)] = a.min(b);
            }
        }
        for i in 0..map.group.len() {
            map.group[i] = map.first(i);
            map.in_group.entry(map.group[i]).or_default().push(i);
            for key in map.sources[i].papers.iter().map(paper_key) {
                map.by_paper.entry(key).or_insert(i);
            }
        }
        map.by_path = map.works.iter().enumerate().map(|(i, w)| (w.rec.rel.clone(), i)).collect();
        let to: Vec<Vec<To>> = map.works.iter().map(|w| map.links(&w.rec)).collect();
        map.works.iter_mut().zip(to).for_each(|(w, to)| w.to = to);
        map
    }

    /// What the claims, findings and pages cite themselves on the web, each address once.
    pub(crate) fn cited(&self) -> Vec<Cited<'_>> {
        self.works.iter().filter(|w| WORKS[..3].contains(&w.kind())).map(|w| self.cited_by(w)).collect()
    }

    fn cited_by<'m>(&'m self, w: &'m Work) -> Cited<'m> {
        let own = w.rec.front.text("captured").or(w.rec.front.text("date"));
        let day = match own.and_then(|d| d.get(..10)).filter(|d| crate::decisions::is_real_date(d)) {
            Some(d) => d.to_string(),
            None if own == Some(crate::import::DAY_UNKNOWN) => String::new(),
            None => std::fs::metadata(self.lib.root.join(&w.rec.rel)).and_then(|m| m.modified()).map(crate::status::format_date).unwrap_or_default(),
        };
        let mut sources: BTreeMap<String, Option<(&Record, &State)>> = BTreeMap::new();
        for to in &w.to {
            match to {
                To::Source(i) => sources.extend(self.sources[*i].rec.front.text("address").map(|a| (a.to_string(), Some((&self.sources[*i].rec, &self.sources[*i].state))))),
                To::Missing(a) if crate::capture::is_web_address(a) => {
                    sources.entry(a.clone()).or_insert(None);
                }
                _ => {}
            }
        }
        Cited { project: library::section_of(&w.rec.rel).unwrap_or_default(), day, sources: sources.into_iter().collect() }
    }

    /// The folder of a project, looked up once.
    fn folder(&self, section: Option<&str>) -> Option<PathBuf> {
        let section = section.unwrap_or(&self.lib.current);
        self.folders.borrow_mut().entry(section.into()).or_insert_with(|| crate::ground::folder_of(self.lib, section)).clone()
    }

    fn first(&self, mut i: usize) -> usize {
        while self.group[i] != i {
            i = self.group[i];
        }
        i
    }

    /// Whether a group holds files of this computer only: a paper that is also saved from the web is listed like any other.
    fn is_files(&self, first: usize) -> bool {
        self.members(first).iter().all(|s| s.is_file())
    }

    fn members(&self, first: usize) -> Vec<&Source> {
        self.in_group.get(&first).into_iter().flatten().map(|i| &self.sources[*i]).collect()
    }

    fn source(&self, section: Option<&str>, id: &str) -> To {
        let all = self.by_id.get(id).map(Vec::as_slice).unwrap_or_default();
        match all {
            [] => To::Missing(format!("s-{id}")),
            [one] => To::Source(*one),
            // The same choice `check` makes among several sections (LIB-8).
            many => self.lib.source_for(section, id).and_then(|r| many.iter().find(|i| self.sources[**i].rec.rel == r.rel)).map_or(To::Source(many[0]), |i| To::Source(*i)),
        }
    }

    /// What a claim, a finding, a page or another file rests on directly.
    fn links(&self, rec: &Record) -> Vec<To> {
        let section = library::section_of(&rec.rel);
        let mut out: Vec<To> = Vec::new();
        let mut add = |to: To| {
            if !out.contains(&to) {
                out.push(to);
            }
        };
        if library::kind_of(&rec.rel) == Some("claims") {
            // The forms `citation::statements` takes: `s-id#L1-L5`, and a bracket of markers.
            for s in rec.front.list("sources") {
                if s.contains('[') {
                    self.named_by(section, &s).into_iter().for_each(&mut add);
                } else {
                    add(self.source(section, s.split('#').next().unwrap_or(&s).trim_start_matches("s-")));
                }
            }
            return out;
        }
        self.named_by(section, &([rec.front.list("evidence"), rec.front.list("corroborates"), rec.front.list("ruled_out")].concat().join("\n") + "\n" + &rec.body))
    }

    /// What the markers and pointers of a text name.
    fn named_by(&self, section: Option<&str>, text: &str) -> Vec<To> {
        let mut out: Vec<To> = Vec::new();
        let marked = markers::markers(text).into_iter().map(|c| if c.source { self.source(section, &c.id) } else { self.own(section, &c.id) });
        for to in marked.chain(citation::pointers(text).iter().filter_map(|p| self.pointed(section, p)).flatten()) {
            if !out.contains(&to) {
                out.push(to);
            }
        }
        out
    }

    /// What a finding names only with `--corroborates`.
    fn backing(&self, rec: &Record) -> Vec<To> {
        let named = |key: &str| self.named_by(library::section_of(&rec.rel), &rec.front.list(key).join("\n"));
        let evidence = named("evidence");
        named("corroborates").into_iter().filter(|to| !evidence.contains(to)).collect()
    }

    /// One of our own claims or findings.
    fn own(&self, section: Option<&str>, id: &str) -> To {
        let (kind, name) = if let Some(n) = id.strip_prefix("c-") { ("claims", n) } else { ("findings", id.trim_start_matches("f-")) };
        let places = section.into_iter().chain(self.lib.order.iter().map(String::as_str));
        let found = places.filter_map(|s| self.by_path.get(&format!("projects/{s}/{kind}/{name}.md"))).next();
        found.map_or(To::Missing(id.into()), |i| To::Work(*i))
    }

    /// What a pointer names by a web address or a path; `None` for a file of the library that is no record, such as its decisions.
    fn pointed(&self, section: Option<&str>, part: &str) -> Option<Vec<To>> {
        let missing = || vec![To::Missing(part.into())];
        if crate::capture::is_web_address(part) {
            let to = self.source(section, &crate::capture::source_id(&crate::capture::recorded_address(part)));
            return Some(if matches!(to, To::Missing(_)) { missing() } else { vec![to] });
        }
        if let Some(id) = part.strip_prefix("s-").map(|id| markers::with_lines(part).map_or(id, |(s, _)| &s[2..])).filter(|id| !id.contains(['/', '#', ' '])) {
            // A file of the project whose name begins with `s-` is a file when no source has that id.
            let to = self.source(section, id);
            if matches!(to, To::Source(_)) {
                return Some(vec![to]);
            }
        }
        let path = crate::answer::pointer(part).map_or_else(|| part.to_string(), |(path, ..)| path);
        // A document of the project that was saved is that source (LIB-27).
        let own = || Some(self.source(section, &crate::capture::source_id(&format!("file://{}", self.folder(section)?.join(crate::answer::clean_path(&path)).canonicalize().ok()?.display())))).filter(|to| matches!(to, To::Source(_)));
        let Some(rel) = library::path_in(&self.lib.root, &self.lib.root.join(crate::answer::clean_path(&path))) else { return Some(own().map_or_else(missing, |to| vec![to])) };
        if let Some(sha) = rel.strip_prefix(".captures/").and_then(|f| f.strip_suffix(".txt")) {
            return Some(self.by_text.get(&sha.to_lowercase()).map_or_else(missing, |all| all.iter().map(|i| To::Source(*i)).collect()));
        }
        if let Some(i) = self.by_path.get(&rel) {
            return Some(vec![To::Work(*i)]);
        }
        if let Some(i) = self.sources.iter().position(|s| s.rec.rel == rel) {
            return Some(vec![To::Source(i)]);
        }
        (!self.lib.root.join(&rel).is_file()).then(missing)
    }

    /// The sources behind these links, followed through our own claims and findings: each with what names it, the first way found.
    fn behind(&self, to: &[To]) -> (BTreeMap<usize, Vec<usize>>, Vec<String>) {
        let (mut found, mut missing): (BTreeMap<usize, Vec<usize>>, Vec<String>) = Default::default();
        let mut seen = BTreeSet::new();
        let mut open: std::collections::VecDeque<(&To, Vec<usize>)> = to.iter().map(|t| (t, Vec::new())).collect();
        while let Some((to, way)) = open.pop_front() {
            match to {
                To::Source(i) => {
                    found.entry(*i).or_insert(way);
                }
                To::Work(i) if matches!(self.works[*i].kind(), "claims" | "findings") && seen.insert(*i) => {
                    open.extend(self.works[*i].to.iter().map(|t| (t, way.iter().copied().chain([*i]).collect())));
                }
                To::Work(_) => {}
                To::Missing(name) if !missing.contains(name) => missing.push(name.clone()),
                To::Missing(_) => {}
            }
        }
        (found, missing)
    }

    /// What is known of every link to a source from `work` and from the claims and findings it goes through (LIB-28), by group, and how
    /// many more there are that nothing here checks.
    fn citations(&self, work: &Work, facts: &mut Facts) -> (BTreeMap<usize, Vec<Citation>>, Unchecked) {
        // Whether each only stands behind the corroborating evidence of a finding, whichever ways lead there.
        let mut through: BTreeMap<usize, bool> = BTreeMap::new();
        let next = |w: &Work, under: bool| {
            let backing = if w.kind() == "findings" { self.backing(&w.rec) } else { Vec::new() };
            w.to.iter().map(|to| (to.clone(), under || backing.contains(to))).collect::<Vec<_>>()
        };
        let mut open = next(work, false);
        while let Some((to, under)) = open.pop() {
            let To::Work(i) = to else { continue };
            if matches!(self.works[i].kind(), "claims" | "findings") && through.get(&i).is_none_or(|before| *before && !under) {
                through.insert(i, under);
                open.extend(next(&self.works[i], under));
            }
        }
        let (mut out, mut more): (BTreeMap<usize, Vec<Citation>>, Unchecked) = Default::default();
        for (w, backs) in std::iter::once((work, false)).chain(through.iter().map(|(i, b)| (&self.works[*i], *b)).filter(|(w, _)| w.rec.rel != work.rec.rel)) {
            let section = library::section_of(&w.rec.rel);
            for s in citation::statements(self.lib, &w.rec, &w.label()) {
                for id in s.cites.iter().filter_map(|c| c.strip_prefix("s-")) {
                    if let To::Source(i) = self.source(section, id) {
                        out.entry(self.group[i]).or_default().push(facts.of(&s, section, &self.sources[i].rec, backs));
                    }
                }
                let pointed: Vec<Vec<To>> = s.pointers.iter().filter_map(|p| self.pointed(section, p)).collect();
                let named = |to: &To| matches!(to, To::Source(i) if s.cites.contains(&self.sources[*i].label()));
                more.pointers += pointed.iter().filter(|to| to.iter().any(|t| matches!(t, To::Source(_))) && !to.iter().any(named)).count();
                let has_source = s.cites.iter().any(|c| c.starts_with("s-")) || pointed.iter().flatten().any(|t| matches!(t, To::Source(_)));
                let own = s.cites.iter().filter(|c| !c.starts_with("s-")).map(|c| self.own(section, c)).chain(pointed.into_iter().flatten()).any(|t| matches!(t, To::Work(_)));
                more.own += (own && !has_source) as usize;
            }
        }
        (out, more)
    }

    /// Where two works that cite the claim `label` give different numbers (CHK-8), each pair once.
    fn differing(&self, label: &str) -> Vec<(String, Value)> {
        let i = self.works.iter().position(|w| w.label() == label);
        let mut out: Vec<(String, Value)> = Vec::new();
        let mut done: Vec<&str> = Vec::new();
        for w in self.works.iter().filter(|w| i.is_some_and(|i| w.to.contains(&To::Work(i)))) {
            for f in crate::check::figure_consistency(self.lib, &w.rec.rel, &w.rec) {
                let other_told = done.iter().any(|d| f.reason.contains(&format!("; {d}:")));
                if f.reason.contains(&format!("citing `{label}`;")) && !other_told {
                    out.push((format!("{}:{} {}", w.rec.rel, f.line, clean(&f.reason)), f.to_json()));
                }
            }
            done.push(&w.rec.rel);
        }
        out
    }

    /// For each group of sources the works that rest on it, directly or through a claim or finding.
    fn resting(&self) -> BTreeMap<usize, Vec<usize>> {
        let mut out: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (w, work) in self.works.iter().enumerate() {
            let groups: BTreeSet<usize> = self.behind(&work.to).0.keys().map(|s| self.group[*s]).collect();
            groups.into_iter().for_each(|g| out.entry(g).or_default().push(w));
        }
        out
    }

    fn how(&self, first: usize) -> How {
        self.members(first).iter().map(|s| s.state.how).min().unwrap_or(How::NotKnown)
    }

    /// One line for a paper or page, with the state of each of its records, and its data.
    fn line(&self, first: usize) -> (String, Value) {
        let all = self.members(first);
        let papers: BTreeSet<String> = all.iter().flat_map(|s| &s.papers).map(|p| page_facts::written(p, None)).collect();
        let title = all.iter().map(|s| s.rec.title()).find(|t| !t.is_empty()).unwrap_or_default();
        let ids = if papers.is_empty() { String::new() } else { format!(" ({})", papers.iter().map(|p| clean(p)).collect::<Vec<_>>().join(", ")) };
        let states: Vec<String> = all.iter().map(|s| format!("{}: {}", s.label(), s.state.words())).collect();
        let data = json!({"title": title, "papers": papers, "records": all.iter().map(|s| json!({"source": s.label(), "path": s.rec.rel, "address": s.rec.front.text("address"), "reading": s.state.json()})).collect::<Vec<_>>()});
        (format!("\"{}\"{ids}; {}", shown(&title), states.join("; ")), data)
    }

    /// The status of a claim, finding or page, computed now where Delphi computes one.
    fn status(&self, work: &Work, superseded: &BTreeMap<String, Vec<String>>) -> String {
        match work.kind() {
            "claims" => {
                let (level, _, _) = crate::search_marks::claim_mark(self.lib, &work.rec);
                let newer = superseded.get(reading::id_of(&work.rec)).map(|by| format!(", superseded by {}", by.join(", "))).unwrap_or_default();
                format!("{}{newer}", crate::search_marks::shown(level))
            }
            "findings" => clean(&work.rec.status_said().unwrap_or("no status".into())),
            _ => match crate::check::check_library_file(self.lib, self.folder(library::section_of(&work.rec.rel)).as_deref().unwrap_or(&self.lib.root), &work.rec.rel) {
                Ok(found) => format!("check: {}", crate::check::verdict(&found).1),
                Err(_) => "could not be checked".into(),
            },
        }
    }

    /// The ids and addresses the captured text of a source names, without its own.
    fn named_in(&self, s: &Source) -> Vec<Named> {
        let Captured::Text(text) = self.lib.captured(&s.rec) else { return Vec::new() };
        let mut seen = BTreeSet::new();
        let own = self.by_id.get(reading::id_of(&s.rec)).map(|all| self.members(self.group[all[0]])).unwrap_or_default();
        let is_own = |id: &Id| own.iter().any(|o| o.papers.iter().any(|p| p.same(id)));
        paper_ids::mentions(&text)
            .into_iter()
            .map(|m| m.named)
            .filter(|n| match n {
                Named::Paper(id, _) => !is_own(id) && seen.insert(paper_key(id)),
                Named::Address(a) => seen.insert(a.clone()),
                Named::Malformed(..) => false,
            })
            .collect()
    }
}

/// Citations that no quote and no reader's verdict is looked up for.
#[derive(Default)]
struct Unchecked {
    /// By a web address or a file in place of a source's id.
    pointers: usize,
    /// Statements that rest on our own claims or findings alone.
    own: usize,
}

/// One list of the answer: at most twelve lines, unless all were asked for.
#[derive(Default)]
struct Answer {
    text: String,
    data: serde_json::Map<String, Value>,
    all: bool,
}

impl Answer {
    fn list(&mut self, key: &str, head: &str, lines: Vec<(String, Value)>) {
        let (n, most) = (lines.len(), if self.all { usize::MAX } else { MOST });
        let mut kept = Vec::new();
        self.text.push_str(&format!("{head}: {}\n", if n == 0 { "none".into() } else { n.to_string() }));
        for (line, data) in lines.into_iter().take(most) {
            self.text.push_str(&format!("- {line}\n"));
            kept.push(data);
        }
        let left = n - kept.len();
        if left > 0 {
            self.text.push_str(&format!("  {left} more left out; add --all to see them\n"));
        }
        self.data.insert(key.into(), json!({"count": n, "left_out": left, "items": kept}));
    }

    fn say(&mut self, line: impl AsRef<str>) {
        self.text.push_str(line.as_ref());
        self.text.push('\n');
    }

    /// Files of this computer are counted in one line (LIB-26).
    fn files(&mut self, n: usize) {
        if n > 0 {
            self.say(format!("files of this computer, not listed: {n}; name one to see it"));
        }
        self.data.insert("files".into(), json!(n));
    }
}

/// `library map <words, source or work>`, `library map --unread`.
pub fn run(ctx: &Ctx) -> Outcome {
    let words = ctx.args[1..].join(" ");
    if words.trim().is_empty() != ctx.unread {
        return fail(2, if ctx.unread { "--unread takes no words" } else { "library map needs words, a source, a work or --unread" }, USAGE);
    }
    let lib = match crate::cli::library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "configure the library"),
    };
    let map = Map::read(&lib);
    let mut out = Answer { all: ctx.all, ..Answer::default() };
    let (verdict, next) = if ctx.unread {
        unread(&map, &mut out)
    } else {
        match asked(&map, &words) {
            Asked::Source(i) => of_source(&map, i, &mut out),
            Asked::Work(rec, to) => of_work(&map, &rec, &to, &mut out),
            Asked::NotHeld => return fail(2, format!("{} is not in this library", clean(&words)), "run `delphi library search <words>` to find it"),
            Asked::Words => with_words(&map, &words, &mut out),
        }
    };
    if map.left_out > 0 {
        out.say(format!("left out: {} record{} of separate projects", map.left_out, if map.left_out == 1 { "" } else { "s" }));
    }
    if !map.unreadable.is_empty() {
        out.list("unreadable", "records that could not be read, so left out", map.unreadable.iter().map(|r| (clean(r), json!(r))).collect());
    }
    out.data.insert("left_out_separate".into(), json!(map.left_out));
    Outcome { code: 0, text: out.text, verdict, next, data: Value::Object(out.data), word: None, exact: false }
}

enum Asked {
    Source(usize),
    Work(Box<Record>, Vec<To>),
    Words,
    /// An id or a web address that nothing here has.
    NotHeld,
}

fn asked(map: &Map, words: &str) -> Asked {
    let one = words.trim().trim_start_matches('[').trim_end_matches(']');
    let web = crate::capture::is_web_address(one);
    if web || one.starts_with("s-") || one.contains("sources/") {
        if let Some(i) = reading::named(map.lib, one).and_then(|r| map.sources.iter().position(|s| s.rec.rel == r.rel)) {
            return Asked::Source(i);
        }
        if web || (one.starts_with("s-") && !one.contains(' ')) {
            return Asked::NotHeld;
        }
    }
    let held = |i: usize| Asked::Work(Box::new(map.works[i].rec.clone()), map.works[i].to.clone());
    if let Some(id) = one.strip_prefix("c-").filter(|id| !id.contains(' ')) {
        return map.lib.claim_for(None, id).and_then(|r| map.by_path.get(&r.rel)).map_or(Asked::NotHeld, |i| held(*i));
    }
    let file = [PathBuf::from(one.strip_prefix("file://").unwrap_or(one)), map.lib.root.join(one)].into_iter().find(|p| p.is_file());
    let Some(file) = file else { return Asked::Words };
    let rel = library::path_in(&map.lib.root, &file);
    if let Some(i) = rel.as_ref().and_then(|r| map.by_path.get(r)) {
        return held(*i);
    }
    if rel.as_ref().is_some_and(|r| library::section_of(r).is_some() && !map.lib.allows(r)) {
        return Asked::NotHeld;
    }
    // A file that was saved is that source, unless it is one of ours (LIB-29).
    let real = file.canonicalize().unwrap_or(file.clone());
    if let To::Source(i) = map.source(None, &crate::capture::source_id(&format!("file://{}", real.display()))) {
        let ours = map.folder(None).and_then(|f| library::path_in(&f, &real)).is_some_and(|rel| crate::made::Made::read(map.lib, &map.lib.current).paths().any(|p| p == rel));
        if !ours {
            return Asked::Source(i);
        }
    }
    // Any other file, such as an answer: read as `check` reads one.
    let Ok(text) = std::fs::read_to_string(&file) else { return Asked::Words };
    let (front, body) = frontmatter::split(&text);
    let rec = Record { rel: rel.unwrap_or_else(|| file.display().to_string()), front, body: body.into() };
    let to = map.links(&rec);
    Asked::Work(Box::new(rec), to)
}

fn with_words(map: &Map, asked: &str, out: &mut Answer) -> (String, String) {
    let words: Vec<String> = asked.split_whitespace().map(str::to_lowercase).collect();
    let mut found: BTreeSet<usize> = BTreeSet::new();
    let mut files = 0;
    for (i, s) in map.sources.iter().enumerate() {
        let mut text = [s.rec.title(), s.rec.front.text("address").unwrap_or_default().into(), s.rec.front.list("keywords").join(" "), s.rec.body.clone()].join("\n");
        if let Captured::Text(t) = map.lib.captured(&s.rec) {
            text.push('\n');
            text.push_str(&t);
        }
        let text = text.to_lowercase();
        if words.iter().all(|w| text.contains(w.as_str())) {
            if map.is_files(map.group[i]) { files += 1 } else { found.insert(map.group[i]); }
        }
    }
    let rests = map.resting();
    let mut lines: Vec<(How, usize)> = found.into_iter().map(|g| (map.how(g), g)).collect();
    lines.sort();
    let lines: Vec<(String, Value)> = lines.into_iter().map(|(_, g)| {
        let (line, mut data) = map.line(g);
        let n = rests.get(&g).map_or(0, Vec::len);
        data["resting"] = json!(n);
        (format!("{line}; {}", rest_on(n)), data)
    }).collect();
    let n = lines.len();
    out.list("sources", &format!("sources that hold \"{}\", by how far they were read", shown(asked)), lines);
    out.files(files);
    (format!("{n} {} these words", if n == 1 { "source holds" } else { "sources hold" }), "name one to see what rests on it: `delphi library map <s-source>`".into())
}

fn rest_on(n: usize) -> String {
    match n {
        0 => "nothing here rests on it".into(),
        1 => "1 work rests on it".into(),
        n => format!("{n} works rest on it"),
    }
}

/// What a source states of itself and what is known of it, one line each.
fn known(front: &Front, out: &mut Answer, data: &mut Value) {
    for key in ["address", "captured", "paper", "published", "publisher", "keywords"] {
        let said: Vec<String> = front.list(key).iter().map(|v| shown(v)).collect();
        if !said.is_empty() {
            out.say(format!("{key}: {}", said.join(", ")));
            data[key] = json!(front.list(key));
        }
    }
    if front.text("cut") == Some("yes") {
        out.say("cut: the text was cut when it was captured");
    }
    let licences = page_facts::licences_of(front);
    if licences.is_empty() {
        out.say("licence: none on record; this does not mean free to use");
    }
    for [what, from, day] in &licences {
        out.say(format!("licence: {} ({}, seen {})", shown(what), shown(from), shown(day)));
    }
    data["licences"] = json!(licences);
    let registry = front.list("registry");
    let day = front.text("looked_up").map(shown);
    match (&day, registry.is_empty()) {
        (_, true) => out.say("registries: not looked up"),
        (day, false) => {
            out.say(format!("registries, asked on {}:", day.as_deref().unwrap_or("a day not given")));
            registry.iter().for_each(|r| out.say(format!("- {}", shown(r))));
        }
    }
    data["registry"] = json!({"answers": registry, "looked_up": front.text("looked_up")});
}

fn of_source(map: &Map, i: usize, out: &mut Answer) -> (String, String) {
    let (g, chosen) = (map.group[i], &map.sources[i]);
    let mut records = Vec::new();
    for s in std::iter::once(chosen).chain(map.members(g).into_iter().filter(|s| s.rec.rel != chosen.rec.rel)) {
        out.say(format!("{} \"{}\"", s.label(), shown(&s.rec.title())));
        let mut data = json!({"source": s.label(), "path": s.rec.rel, "title": s.rec.title(), "reading": s.state.json()});
        out.say(format!("how far read: {}", s.state.words()));
        known(&s.rec.front, out, &mut data);
        if let Some(original) = s.rec.front.text("original") {
            let held = map.source(None, &crate::capture::source_id(&crate::capture::recorded_address(original)));
            let held = if let To::Source(o) = held { format!("; held as {}", map.sources[o].label()) } else { "; not held here".into() };
            out.say(format!("goes back to: {} ({}{held})", shown(original), shown(s.rec.front.text("original_from").unwrap_or("no origin given"))));
            data["original"] = json!(original);
        }
        records.push(data);
        out.say("");
    }
    out.data.insert("records".into(), json!(records));
    let superseded = crate::search_marks::superseded_map(map.lib);
    let rests = map.resting().remove(&g).unwrap_or_default();
    let limit = if out.all { usize::MAX } else { MOST };
    let mut facts = Facts::new(map.lib);
    for (kind, head) in [("claims", "claims that rest on it"), ("findings", "findings that rest on it"), ("pages", "pages that rest on it")] {
        let here = rests.iter().map(|w| &map.works[*w]).filter(|w| w.kind() == kind || (kind == "pages" && w.kind() == "research"));
        let lines = here.enumerate().map(|(n, w)| {
            // A status is worked out for the lines that are shown only.
            let status = match kind {
                _ if n >= limit => String::new(),
                "claims" => format!("{}, verified citations: {}", map.status(w, &superseded), facts.count(&w.rec)),
                _ => map.status(w, &superseded),
            };
            (format!("{} ({status}) {}", w.label(), w.said()), json!({"path": w.rec.rel, "status": status}))
        });
        out.list(kind, head, lines.collect());
    }
    let mut names: BTreeSet<usize> = BTreeSet::new();
    for n in map.named_in(chosen) {
        let held = match n {
            Named::Paper(id, _) => map.by_paper.get(&paper_key(&id)).copied(),
            Named::Address(a) => map.by_id.get(&crate::capture::source_id(&crate::capture::recorded_address(&a))).map(|all| all[0]),
            Named::Malformed(..) => None,
        };
        names.extend(held.map(|h| map.group[h]).filter(|h| *h != g));
    }
    out.list("names", "held sources that its text names", names.into_iter().map(|g| map.line(g)).collect());
    let next = if map.how(g) == How::Full { "a source is read in full, not proved right: say what it supports, and what it does not".into() } else { format!("read it: `delphi library read {}`", chosen.label()) };
    (format!("{}: {}; {}", chosen.label(), chosen.state.words(), rest_on(rests.len())), next)
}

/// Files of this computer among some groups of sources: they are counted and not listed.
struct Files {
    all: usize,
    unread: usize,
}

impl Files {
    fn of<'a>(map: &Map, groups: impl Iterator<Item = &'a usize>) -> Files {
        let files: Vec<&usize> = groups.filter(|g| map.is_files(**g)).collect();
        Files { all: files.len(), unread: files.iter().filter(|g| map.how(***g) != How::Full).count() }
    }

    fn words(&self) -> String {
        format!("{} file{}", self.all, if self.all == 1 { "" } else { "s" })
    }
}

fn of_work(map: &Map, rec: &Record, to: &[To], out: &mut Answer) -> (String, String) {
    let work = Work { rec: rec.clone(), to: to.to_vec() };
    out.say(format!("{} \"{}\"", clean(&work.label()), work.said()));
    let (behind, missing) = map.behind(to);
    let mut facts = Facts::new(map.lib);
    let (mut citations, more) = map.citations(&work, &mut facts);
    let (all, verified) = (citations.values().map(Vec::len).sum::<usize>(), citations.values().flatten().filter(|c| c.verified()).count());
    // A paper with two records behind the work is one line.
    let mut groups: BTreeMap<usize, Vec<(usize, Vec<usize>)>> = BTreeMap::new();
    behind.into_iter().for_each(|(s, way)| groups.entry(map.group[s]).or_default().push((s, way)));
    let files = Files::of(map, groups.keys());
    groups.retain(|g, _| !map.is_files(*g));
    let unread = groups.keys().filter(|g| map.how(**g) != How::Full).count();
    let lines: Vec<(String, Value)> = groups.iter().map(|(g, links)| {
        let (line, mut data) = map.line(*g);
        let ways: Vec<String> = links.iter().map(|(s, way)| format!("{} {}", map.sources[*s].label(), if way.is_empty() { "cited here".into() } else { format!("through {}", way.iter().map(|w| map.works[*w].label()).collect::<Vec<_>>().join(", then ")) })).collect();
        data["links"] = json!(ways);
        let known = citations.remove(g).unwrap_or_default();
        data["citations"] = json!(known.iter().map(Citation::json).collect::<Vec<_>>());
        let most = if out.all { usize::MAX } else { CITATIONS };
        let mut line = format!("{line}; {}", ways.join("; "));
        known.iter().take(most).for_each(|c| line.push_str(&format!("\n    {}", clean(&c.words()))));
        if known.len() > most {
            line.push_str(&format!("\n    {} more citations of it; add --all to see them", known.len() - most));
        }
        (line, data)
    }).collect();
    let n = lines.len();
    out.list("sources", "sources behind it", lines);
    out.files(files.all);
    out.data.insert("files_not_read_in_full".into(), json!(files.unread));
    if !missing.is_empty() {
        out.list("missing", "named, and not held here", missing.iter().map(|m| (clean(m), json!(m))).collect());
    }
    let unchecked = more.pointers + more.own;
    if unchecked > 0 {
        let mut forms = Vec::new();
        if more.pointers > 0 {
            forms.push(format!("{} by a web address or a file", more.pointers));
        }
        if more.own > 0 {
            forms.push(format!("{} by one of our own claims or findings, with which the sentence was not compared", more.own));
        }
        out.say(format!("{unchecked} more cited in a form that is not checked: {}", forms.join(", ")));
    }
    out.data.insert("not_checked".into(), json!({"by_address_or_file": more.pointers, "by_own_claim_or_finding": more.own}));
    if work.kind() == "claims" {
        let count = facts.count(rec);
        out.say(format!("verified citations of this claim: {count} (those of one site or one text count as one)"));
        out.data.insert("verified_citations".into(), json!(count));
        let differ = map.differing(&work.label());
        if !differ.is_empty() {
            out.list("numbers", "numbers that differ where this claim is cited", differ);
        }
    }
    if all > 0 {
        out.say("Code cannot tell who wrote a reader's reply, or whether it is right.");
    }
    (format!("{n} source{} behind it, {unread} not read in full{}; {verified} of {all} citations verified{}", if n == 1 { "" } else { "s" }, if files.all > 0 { format!(", and {}, {} not read in full", files.words(), files.unread) } else { String::new() }, if unchecked > 0 { format!(", {unchecked} more not checked") } else { String::new() }), if unread + files.unread > 0 { "read them: `delphi library read <source>`".into() } else { "a source read in full is not proved right: check what each supports".into() })
}

fn unread(map: &Map, out: &mut Answer) -> (String, String) {
    let rests = map.resting();
    let mut cited: Vec<(usize, usize)> = rests.iter().map(|(g, w)| (w.len(), *g)).filter(|(_, g)| map.how(*g) != How::Full).collect();
    cited.sort_by(|a, b| b.0.cmp(&a.0).then(map.sources[a.1].rec.rel.cmp(&map.sources[b.1].rec.rel)));
    let files = Files::of(map, cited.iter().map(|(_, g)| g));
    cited.retain(|(_, g)| !map.sources[*g].is_file());
    let n = cited.len();
    out.list("unread", "cited and not read in full, the most used first", cited.into_iter().map(|(used, g)| {
        let (line, mut data) = map.line(g);
        data["resting"] = json!(used);
        (format!("{line}; {}", rest_on(used)), data)
    }).collect());
    out.files(files.all);
    let held: BTreeSet<String> = map.sources.iter().flat_map(|s| &s.papers).map(paper_key).collect();
    let mut leads: BTreeMap<String, (String, BTreeSet<String>)> = BTreeMap::new();
    for s in map.sources.iter().filter(|s| s.state.how == How::Full) {
        for named in map.named_in(s) {
            let Named::Paper(id, _) = named else { continue };
            // A PubMed Central id is none of the three.
            if !matches!(id, Id::Pmc(_)) && !held.contains(&paper_key(&id)) {
                leads.entry(paper_key(&id)).or_insert_with(|| (page_facts::written(&id, None), BTreeSet::new())).1.insert(s.label());
            }
        }
    }
    let mut leads: Vec<(String, BTreeSet<String>)> = leads.into_values().collect();
    leads.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
    let found = leads.len();
    out.list("leads", "papers that a source read in full names, not held here", leads.into_iter().map(|(id, by)| {
        let by: Vec<String> = by.into_iter().collect();
        (format!("{}, named by {}", shown(&id), cut(&by.join(", "), 200)), json!({"paper": id, "named_by": by}))
    }).collect());
    out.say("These papers are leads: they are saved nowhere and are no evidence.");
    let also = if files.all > 0 { format!(", and {}; ", files.words()) } else { ", ".into() };
    (format!("{n} cited and not read in full{also}{found} paper{} to look at", if found == 1 { "" } else { "s" }), "read the most used first: `delphi library read <source>`".into())
}
