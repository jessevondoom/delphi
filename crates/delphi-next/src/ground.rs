//! What a finding stands on in the end (LIB-27): each line of evidence followed through our own records and the files made with Delphi
//! (LIB-29) to a source and how far it was read, to lines of code or of a numbered rule, to what a command showed, or to nothing but
//! our own notes.

use crate::answer::{clean_path, Known, Place};
use crate::capture;
use crate::library::{self, sha256_hex, Library, Record};
use crate::made::Made;
use crate::markers;
use crate::page_facts;
use crate::paper_ids::Id;
use crate::reading::{self, How, Passage, Reach};
use crate::status::{clean, Git, Opened};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Said when a finding rests on such lines alone.
pub const WORDS_SHOW: &str = "They show what was decided or answered, not that it is right.";
pub const LINES_SHOW: &str = "They show what the code does or the rule says, not that a remark in them about the world is right.";
pub const NOT_KNOWN_TO_BE_MADE: &str = "Not known to be made with Delphi; if a session wrote it, run `library made`.";
pub const OWN_NOTES: &str = "rests only on our own notes";
/// Said of each source that was counted on a part.
pub const LINES_SEEN: &str = "Code saw these lines read. Whether they hold all that this finding needs is your word.";
/// What counts as code: programs, scripts, style sheets, build files and settings, by ending and by name. Every other file is a document.
const CODE: &[&str] = &[
    "rs", "go", "c", "h", "cc", "cpp", "cxx", "hh", "hpp", "hxx", "m", "mm", "java", "kt", "kts", "scala", "groovy", "gradle", "swift", "cs", "fs", "vb", "py", "pyi", "pyw", "pyc", "ipynb", "rb", "php", "pl", "pm", "lua", "r", "jl", "hs", "ml",
    "mli", "ex", "exs", "erl", "clj", "cljs", "dart", "zig", "nim", "js", "mjs", "cjs", "jsx", "ts", "mts", "cts", "tsx", "map", "vue", "svelte", "sh", "bash", "zsh", "fish", "ps1", "bat", "cmd", "sql", "css", "scss", "sass", "less", "toml", "yaml",
    "yml", "ini", "cfg", "conf", "properties", "plist", "env", "lock", "mk", "cmake", "tf", "hcl", "nix", "proto", "graphql", "wasm", "so", "dylib", "dll", "exe", "o", "a", "class", "jar", "patch", "diff",
];
const CODE_NAMES: &[&str] = &[
    "makefile", "gnumakefile", "dockerfile", "containerfile", "justfile", "rakefile", "gemfile", "procfile", "pipfile", "vagrantfile", "jenkinsfile", "configure", "cmakelists.txt", "requirements.txt", "package.json", "package-lock.json", "composer.json",
    "deno.json", "tsconfig.json", "jsconfig.json", "go.mod", "go.sum", ".gitignore", ".gitattributes", ".gitmodules", ".dockerignore", ".editorconfig", ".npmrc", ".prettierrc", ".eslintrc", ".eslintrc.json", ".bashrc", ".zshrc", ".profile",
];
/// Data and logs, of which the rows used are enough.
const DATA: &[&str] = &["csv", "tsv", "xls", "xlsx", "xltx", "ods", "numbers", "json", "jsonl", "ndjson", "geojson", "parquet", "sav", "dta", "log"];
const RULES: &str = "spec/CORE.md";
/// The key of a finding for the texts whose lines it names.
pub(crate) const LINES_OF: &str = "lines_of";
/// Where `test` keeps its output, in the library (CHK-19).
const TEST_OUTPUT: &str = ".cache/tests/";

/// Whether a file is a document, by its name.
pub fn is_document(file: &Path) -> bool {
    let name = file.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    !CODE.contains(&capture::ending(file).as_str()) && !CODE_NAMES.contains(&name.as_str())
}

/// Whether a file is data or a log, by its name.
pub(crate) fn is_data(file: &Path) -> bool {
    DATA.contains(&capture::ending(file).as_str())
}

/// The same of a saved source, by what its capture wrote down, or by its address where an earlier version saved it. The word of a team's or
/// a bundle's record does not count.
pub(crate) fn is_data_source(rec: &Record) -> bool {
    let front = &rec.front;
    library::section_of(&rec.rel).is_some() && front.text("data").map_or_else(|| front.text("reader") != Some("html") && front.text("address").is_some_and(is_data_address), |d| d == "yes")
}

/// Whether a file that is of the project and is saved from its own path may be judged as data is (CAP-6): it is no code and no web page, by its
/// name, by the reader that read it and by its text. One decision, for capture, `Library::citable` and the ground of a finding.
pub(crate) fn is_plain_file(file: &Path, html_reader: bool, text: &str) -> bool {
    let ending = capture::ending(file);
    is_document(file) && !["html", "htm"].contains(&ending.as_str()) && !html_reader && !capture::is_page(text)
}

/// The same of a saved source, by what its capture wrote down (`own_file: yes`, decided there: the file lay in the project's folder and was no
/// code and no web page). Only this library's own records; one without the field keeps the strict test until it is captured again.
pub(crate) fn is_own_plain(rec: &Record) -> bool {
    library::section_of(&rec.rel).is_some() && rec.front.text("own_file") == Some("yes") && rec.front.text("address").is_some_and(|a| a.starts_with("file://"))
}

pub(crate) fn is_data_address(address: &str) -> bool {
    is_data(Path::new(address.split(['?', '#']).next().unwrap_or(address)))
}

/// Whether `given` names a kept output of `test` in this library, by its whole path or from the library's root.
pub(crate) fn is_test_output(lib: &Library, given: &str) -> bool {
    library::path_in(&lib.root, &lib.root.join(given)).is_some_and(|rel| rel.starts_with(TEST_OUTPUT) && rel.ends_with(".txt") && lib.root.join(rel).is_file())
}

/// Whether `given` is `commit <id>` and the project's repository has that commit.
pub(crate) fn is_commit(folder: &Path, given: &str) -> bool {
    commit_id(given).is_some_and(|id| matches!(Git::open(folder), Opened::Repo(git) if git.names(&format!("{id}^{{commit}}"))))
}

/// Why nobody can say whether a commit is there: git is asked for this and for nothing else, and a project may be without it.
pub(crate) fn not_asked(folder: &Path, given: &str) -> Option<String> {
    commit_id(given)?;
    let why = match Git::open(folder) {
        Opened::Repo(_) => return None,
        Opened::None => "the project is in no git repository".into(),
        Opened::Unknown(e) => e,
    };
    Some(format!("it cannot be looked up, since {why}"))
}

pub(crate) fn commit_id(given: &str) -> Option<&str> {
    let id = given.trim().strip_prefix("commit")?.trim_start_matches(':').trim();
    ((7..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_hexdigit())).then_some(id)
}

/// The parts of a `[source: …]` pointer, each with the lines it names. The name of a file that is there is one part, whatever it holds.
pub(crate) fn parts(folder: &Path, value: &str) -> Vec<(String, Option<Place>)> {
    let whole = value.trim().trim_matches('`');
    if !whole.is_empty() && folder.join(clean_path(whole)).is_file() {
        return vec![(whole.to_string(), None)];
    }
    let named = crate::answer::places(&[folder], std::iter::once(value));
    if named.is_empty() { vec![(whole.to_string(), None)] } else { named }
}

/// The lines of the file, from 1, that stand in a rule in the form of GOV-5: from its opening to the next one or a heading.
fn lines_of_rules(text: &str) -> BTreeSet<usize> {
    let (mut out, mut inside, mut fenced) = (BTreeSet::new(), false, false);
    for (i, line) in text.lines().enumerate() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if !fenced && crate::spec::opening(line).is_some() {
            inside = true;
        } else if !fenced && line.starts_with('#') && line.trim_start_matches('#').starts_with(' ') {
            inside = false;
        }
        if inside {
            out.insert(i + 1);
        }
    }
    out
}

/// Whether these are lines of the project's numbered rules, and of nothing else.
fn is_rule(file: &Path, rel: &str, place: Option<&Place>) -> bool {
    let (RULES, Some((_, from, to))) = (rel, place) else { return false };
    let rules = lines_of_rules(&std::fs::read_to_string(file).unwrap_or_default());
    (*from..=*to).all(|l| rules.contains(&l))
}

/// Where a line of evidence ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// A source that was read in full: which, and what counted in its place, for a summary page.
    Full(String, Option<String>),
    /// A source of which the passage named was read, where that is enough: which, its id, what lines were read of how many, and whether it
    /// is a very long one that the finding rests on.
    Part { source: String, id: Option<String>, lines: String, of: usize, long: bool, more: String },
    /// A source that was not read far enough: which, how far, and what to do. The id is there when a full read of it is possible.
    Short { source: String, id: Option<String>, how: String, then: String },
    /// The output of a command, or a commit.
    Shown,
    /// Lines of the project's own code, or of a rule.
    Lines,
    /// The operator's own words: a decision, or an answer they gave; and what there is to say, when it no longer holds or may be another.
    Words(Option<String>),
    /// Our own records, or a circle of them; the file made with Delphi that a line ends in, where it is one.
    Own(Option<String>),
    /// What nobody can say the origin of now: a document that may be ours while the list cannot be read, or a commit without git. Which, and why.
    Unsure(String, String),
    /// A file made with Delphi that changed after its line was written.
    Changed { file: String, renew: String },
    /// It names nothing that is held here.
    Gone(String),
}

impl End {
    fn holds(&self) -> bool {
        matches!(self, End::Full(..) | End::Part { .. } | End::Shown | End::Lines | End::Words(_))
    }
}

/// One line of evidence with all its ends.
#[derive(Debug, Clone)]
pub struct Line {
    pub pointer: String,
    pub ends: Vec<End>,
    /// Whether an outside source stands behind it as a foundation, and whether one does that only backs it up.
    founded: bool,
    backed: bool,
}

fn own_words(line: &Line, file: Option<&str>) -> String {
    // A line that held a decision when it was cited may hold something else now.
    let of_a_list = [crate::decisions::FILE, crate::open::FILE].iter().any(|f| line.pointer.contains(&format!("{f}#")));
    let way = match file {
        Some(f) => format!(": {f} is noted as made with Delphi; {}", crate::made::way_out(f)),
        None if of_a_list => ": no decision or answer stands there now; lines of that list move, so cite it by its id, such as `D-2` or `O-1 given 1`".into(),
        None => String::new(),
    };
    format!("[{}] {OWN_NOTES}{way}", clean(&line.pointer))
}

/// What `lines` lack for a finding on them to be confirmed, each thing once, in words with what to do about it.
pub fn lacks(lines: &[Line]) -> Vec<String> {
    said(lines, |line, end| match end {
        End::Short { source, how, then, .. } => Some(format!("{source} was not read far enough: {how}; {then}")),
        End::Own(file) => Some(own_words(line, file.as_deref())),
        End::Unsure(file, why) => Some(format!("{file}: {why}")),
        End::Changed { file, renew } => Some(format!("{file} was changed since its line in the list of files made with Delphi was written, so what that line names no longer counts; renew it with `{renew}`, or {}", crate::made::way_out(file))),
        End::Gone(name) => Some(format!("{name} is not held here")),
        _ => None,
    })
}

/// The same in few words, for a line of a list.
pub fn lead(lines: &[Line]) -> Option<String> {
    let all = said(lines, |line, end| match end {
        End::Short { source, how, .. } => Some(format!("{source}: {how}")),
        End::Own(file) => Some(own_words(line, file.as_deref())),
        End::Unsure(file, why) => Some(format!("{file}: {why}")),
        End::Changed { file, .. } => Some(format!("{file} was changed since its line was written")),
        End::Gone(name) => Some(format!("{name} is not held here")),
        _ => None,
    });
    (!all.is_empty()).then(|| all.join("; "))
}

/// The same in one short line, for a hit of a search.
fn lead_short(lines: &[Line]) -> Option<String> {
    let of = |want: bool| -> BTreeSet<&str> { lines.iter().flat_map(|l| &l.ends).filter_map(|e| match e { End::Full(s, _) | End::Part { source: s, .. } if !want => Some(s.as_str()), End::Short { source, .. } => Some(source.as_str()), _ => None }).collect() };
    let first = lines.iter().flat_map(|l| &l.ends).find_map(|e| if let End::Short { source, .. } = e { Some(source) } else { None });
    if let Some(first) = first {
        return Some(match (of(true).len(), of(false).len()) {
            (1, 1) => format!("its source was not read far enough: {first}"),
            (short, all) => format!("{short} of {all} sources not read far enough, the first is {first}"),
        });
    }
    let of = |count: fn(&End) -> bool| lines.iter().filter(|l| l.ends.iter().any(count)).count();
    let (own, rest) = (of(|e| matches!(e, End::Own(_))), of(|e| !e.holds()));
    (rest > 0).then(|| if own > 0 { format!("{own} of {} lines of evidence rest only on our own notes", lines.len()) } else { format!("{rest} of {} lines of evidence do not hold now", lines.len()) })
}

/// What was counted in place of a summary page.
pub fn counted(lines: &[Line]) -> Vec<String> {
    said(lines, |_, end| if let End::Full(_, Some(note)) = end { Some(note.clone()) } else { None })
}

fn said(lines: &[Line], say: impl Fn(&Line, &End) -> Option<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for text in lines.iter().flat_map(|l| l.ends.iter().filter_map(|e| say(l, e)).collect::<Vec<_>>()) {
        if !out.contains(&text) {
            out.push(text);
        }
    }
    out
}

/// The sources that were counted on a part, each with the lines that were read.
pub fn counted_in_part(lines: &[Line]) -> Vec<String> {
    said(lines, |_, end| if let End::Part { source, lines, of, more, .. } = end { Some(format!("{source} was read in part: lines {lines} of {of}. {LINES_SEEN}{more}")) } else { None })
}

/// What is said of a finding whose only outside sources are marked as backing it up: code cannot tell whether that is so.
pub fn nothing_outside(lines: &[Line]) -> Option<String> {
    (lines.iter().any(|l| l.backed) && !lines.iter().any(|l| l.founded)).then(|| "Nothing this finding rests on is an outside source: those it names are marked as only backing it up. If it would fall without one, name that one with `--evidence`.".into())
}

/// What there is to say of a source counted on a part: the quoted words taken for its passage, and that it was cut or only backs something up.
fn more(quotes: &[String], cut: bool, backs: bool) -> String {
    let short = |q: &String| if q.chars().count() > 120 { format!("\"{}…\"", q.chars().take(120).collect::<String>()) } else { format!("\"{q}\"") };
    let mut out = String::new();
    if !quotes.is_empty() {
        out.push_str(&format!(" Taken as its passage: {}.", clean(&quotes.iter().map(short).collect::<Vec<_>>().join(", "))));
    }
    if cut {
        out.push_str(" The text itself was cut when it was saved, so there is more of it than is held here.");
    }
    if backs {
        out.push_str(" Marked as only backing this up. If the finding would fall without it, name it with `--evidence`.");
    }
    out
}

/// The very long sources a finding rests on of which a part was read, for its record.
pub fn long_in_part(lines: &[Line]) -> Vec<String> {
    let named = |s: &str| if s.starts_with("s-") { format!("[{s}]") } else { format!("[source: {s}]") };
    said(lines, |_, end| if let End::Part { source, lines, of, long: true, .. } = end { Some(format!("{} lines {lines} of {of}", named(source))) } else { None })
}

/// The sources that can be read in full and were not: the id of each, and how the finding names it.
pub fn not_in_full(lines: &[Line]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for end in lines.iter().flat_map(|l| &l.ends) {
        if let End::Part { source, id: Some(id), .. } | End::Short { source, id: Some(id), .. } = end {
            if !out.iter().any(|(held, _)| held == id) {
                out.push((id.clone(), source.clone()));
            }
        }
    }
    out
}

/// Whether there is a source among the ends that was not read far enough.
pub fn a_source_is_short(lines: &[Line]) -> bool {
    lines.iter().flat_map(|l| &l.ends).any(|e| matches!(e, End::Short { .. }))
}

pub fn only_lines(lines: &[Line]) -> bool {
    !lines.is_empty() && lines.iter().all(|l| !l.ends.is_empty() && l.ends.iter().all(|e| *e == End::Lines))
}

/// What is said whenever a finding rests on the operator's own words, and of each of them that no longer holds.
pub fn about_words(lines: &[Line]) -> Vec<String> {
    let on_words = lines.iter().flat_map(|l| &l.ends).any(|e| matches!(e, End::Words(_)));
    let notes = said(lines, |_, end| if let End::Words(Some(note)) = end { Some(note.clone()) } else { None });
    on_words.then(|| WORDS_SHOW.to_string()).into_iter().chain(notes).collect()
}

pub fn only_own(lines: &[Line]) -> bool {
    !lines.is_empty() && lines.iter().all(|l| !l.ends.is_empty() && l.ends.iter().all(|e| matches!(e, End::Own(_))))
}

pub fn holds(lines: &[Line]) -> bool {
    lines.iter().all(|l| l.ends.iter().all(End::holds))
}

/// A project met on the way: where its files are, and which of them were made with Delphi.
struct Spot {
    section: String,
    folder: Option<PathBuf>,
    made: Made,
}

impl Spot {
    /// A file tagged `research` or `planning` is no code, whatever its ending.
    fn is_document(&self, file: &Path, rel: &str) -> bool {
        is_document(file) || self.made.is_prose(rel)
    }

    fn root(&self) -> &Path {
        self.folder.as_deref().unwrap_or(Path::new("/nonexistent-delphi-folder"))
    }
}

/// Where a file that a pointer names stands, with its path from there.
enum Where {
    Library(String),
    Project(String),
}

/// What a record names, each as it stands inside its brackets, and for each source the part it plays and the passage named of it.
#[derive(Debug, Clone, Default)]
pub struct Named {
    pub pointers: Vec<String>,
    of: HashMap<String, Role>,
}

#[derive(Debug, Clone, Default)]
struct Role {
    /// It only backs up what stands already.
    backs: bool,
    passage: Passage,
}

impl Named {
    fn role(&self, named: &str, place: Option<&Place>) -> Role {
        self.of.get(&base(named, place)).cloned().unwrap_or_default()
    }

    /// Words that may be quoted from any of the sources named so far.
    fn quoted(&mut self, words: &[String]) {
        self.of.values_mut().for_each(|r| r.passage.quotes.extend(words.iter().cloned()));
    }

    /// Words that may be quoted from any of `sources` beside which no line and no quote stands.
    fn quoted_where_none(&mut self, words: &[String], sources: &[String]) {
        let bare = |r: &&mut Role| r.passage.lines.is_empty() && r.passage.quotes.is_empty();
        sources.iter().for_each(|s| if let Some(r) = self.of.get_mut(s).filter(bare) { r.passage.quotes.extend(words.iter().cloned()) });
    }

    /// Whether a source or file only backs something up, and the passage named of it.
    pub(crate) fn part(&self, named: &str) -> (bool, Passage) {
        let role = self.of.get(&base(named, None)).cloned().unwrap_or_default();
        (role.backs, role.passage)
    }
}

/// The source or file a part of a pointer names, without its lines.
fn base(named: &str, place: Option<&Place>) -> String {
    clean_path(place.map_or(named, |p| p.0.as_str()))
}

/// The records passed on one line of evidence.
#[derive(Default)]
struct Way {
    passed: Vec<String>,
    /// Followed to its ends already on this line.
    done: BTreeSet<String>,
    /// The text of the record or file whose pointers are followed now.
    text: String,
    named: Rc<Named>,
    /// Behind a source that only backs something up all are corroborating.
    backs: bool,
    ends: Vec<End>,
    founded: bool,
    backed: bool,
}

impl Way {
    /// An outside source was met, as one or the other.
    fn met(&mut self, backs: bool) {
        *(if backs { &mut self.backed } else { &mut self.founded }) = true;
    }
}

/// The digest of a document's text, and whether it would be cut; or why there is none.
type TextNow = Result<(String, bool), String>;
/// Runs of lines, each from its first to its last.
type Lines = Vec<(usize, usize)>;
type Papers = Vec<(Id, Option<u32>)>;

pub struct Ground<'a> {
    lib: &'a Library,
    /// A document of the current project that is no source yet becomes one, with what was seen read of it.
    keep: bool,
    first: Rc<Spot>,
    spots: RefCell<HashMap<String, Rc<Spot>>>,
    /// The digest of a document's text, as a capture would keep it now, and whether it would be cut; or why there is none.
    texts: RefCell<HashMap<PathBuf, TextNow>>,
    by_text: RefCell<Option<HashMap<String, Vec<Record>>>>,
    full: RefCell<Option<Vec<(Record, Papers)>>>,
    taken: RefCell<BTreeSet<String>>,
}

impl<'a> Ground<'a> {
    /// `folder` is the project's own, from which `section`'s files are read.
    pub fn new(lib: &'a Library, section: &str, folder: Option<&Path>) -> Ground<'a> {
        let folder = folder.and_then(|f| f.canonicalize().ok());
        let first = Rc::new(Spot { section: section.into(), folder, made: Made::read(lib, section) });
        Ground { lib, keep: false, first, spots: Default::default(), texts: Default::default(), by_text: Default::default(), full: Default::default(), taken: Default::default() }
    }

    /// The ground of the record at `rel`, whose project's folder is looked up.
    pub fn of_record(lib: &'a Library, rec: &Record) -> Ground<'a> {
        let section = library::section_of(&rec.rel).unwrap_or(crate::project::UNFILED);
        let named = rec.front.text("folder").map(PathBuf::from).filter(|_| section == crate::project::UNFILED);
        Ground::new(lib, section, named.or_else(|| folder_of(lib, section)).as_deref())
    }

    pub fn keeping(mut self) -> Ground<'a> {
        self.keep = true;
        self
    }

    /// The documents of the project that were taken for files like any other, by path.
    pub fn taken(&self) -> Vec<String> {
        self.taken.borrow().iter().cloned().collect()
    }

    /// Every line of evidence of a finding or a claim, and of what its own text cites, followed to its ends.
    pub fn of(&self, rec: &Record) -> Vec<Line> {
        self.lines_in(self.pointers_of(rec, &self.first), &rec.rel, &words_of(rec), &self.first)
    }

    /// What a record names.
    pub(crate) fn named_by(&self, rec: &Record) -> Named {
        self.pointers_of(rec, &self.first)
    }

    /// The first digits of the text that `named` has now, where lines of it can move.
    fn text_behind(&self, named: &str) -> Option<String> {
        let source = |id: &str| reading::digits_of(&self.lib.source_for(Some(&self.first.section), id)?.front);
        if let Some(id) = named.strip_prefix("s-") {
            return source(id);
        }
        if capture::is_web_address(named) {
            return source(&capture::source_id(&capture::recorded_address(named)));
        }
        let (file, Where::Project(rel)) = self.file(named, None, &self.first)? else { return None };
        (self.first.is_document(&file, &rel) && rel != RULES).then(|| Some(self.text_now(&file).ok()?.0[..reading::DIGITS].to_string())).flatten()
    }

    /// Each source a record names lines of, with the first digits of the text they are lines of.
    pub(crate) fn texts_of_lines(&self, rec: &Record) -> Vec<String> {
        let named = self.named_by(rec);
        let mut out: Vec<String> = named.of.iter().filter(|(_, r)| !r.passage.lines.is_empty()).filter_map(|(k, _)| Some(format!("{k} {}", self.text_behind(k)?))).collect();
        out.sort();
        out
    }

    /// The sources whose lines were named in a text that has been replaced since.
    pub(crate) fn lines_of_earlier_texts(&self, rec: &Record) -> Vec<String> {
        let of = rec.front.list(LINES_OF);
        let moved = |l: &String| l.rsplit_once(' ').filter(|(k, digits)| self.text_behind(k).is_some_and(|now| now != *digits)).map(|(k, _)| k.to_string());
        of.iter().filter_map(moved).map(|k| format!("the lines of {} were named in an earlier text of it: look whether they still hold what is meant, and if not save the finding again with the lines it has now", clean(&k))).collect()
    }

    /// The same for a record of any project.
    pub fn of_any(&self, rec: &Record) -> Vec<Line> {
        let spot = self.spot(library::section_of(&rec.rel).unwrap_or(crate::project::UNFILED));
        self.lines_in(self.pointers_of(rec, &spot), &rec.rel, &words_of(rec), &spot)
    }

    /// The same for what one statement names; `from` is the record it stands in, or nothing.
    pub fn lines(&self, named: Named, from: &str) -> Vec<Line> {
        self.lines_in(named, from, "", &self.first)
    }

    fn lines_in(&self, named: Named, from: &str, text: &str, spot: &Rc<Spot>) -> Vec<Line> {
        let named = Rc::new(named);
        let one = |pointer: &String| {
            let mut way = Way { passed: vec![from.to_string()], text: text.into(), named: named.clone(), ..Way::default() };
            self.follow(pointer, spot, &mut way);
            Line { pointer: pointer.clone(), ends: way.ends, founded: way.founded, backed: way.backed }
        };
        named.pointers.iter().map(one).collect()
    }

    /// What a text names, as foundations.
    pub(crate) fn named(&self, text: &str) -> Named {
        let mut out = Named::default();
        self.add(&mut out, text, false, &self.first, |_| true);
        out
    }

    /// Take in what a text names. The first word on a source tells which part it plays, and a passage is what is quoted in the same paragraph.
    fn add(&self, out: &mut Named, text: &str, backs: bool, spot: &Spot, take: impl Fn(&String) -> bool) {
        for paragraph in paragraphs(text) {
            let quotes: Vec<String> = markers::quotes_of(&paragraph).into_iter().map(|(q, _)| q).filter(|q| q.split_whitespace().count() > 2).collect();
            for pointer in named_in(&paragraph).into_iter().filter(&take) {
                let value = pointer.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case("source")).map_or(pointer.as_str(), |(_, v)| v);
                for (named, place) in parts(spot.root(), value) {
                    let role = out.of.entry(base(&named, place.as_ref())).or_insert_with(|| Role { backs, ..Role::default() });
                    role.passage.quotes.extend(quotes.iter().cloned());
                    role.passage.lines.extend(place.map(|(_, from, to)| (from, to)));
                }
                if !out.pointers.contains(&pointer) {
                    out.pointers.push(pointer);
                }
            }
        }
    }

    /// What a record rests on: a claim's sources, a finding's evidence, and what the text of any names.
    fn pointers_of(&self, rec: &Record, spot: &Rc<Spot>) -> Named {
        let front = |key: &str| rec.front.list(key);
        let quotes = |key: &str| rec.front.text(key).map(|t| markers::quotes_of(t).into_iter().map(|(q, _)| q).collect::<Vec<_>>()).unwrap_or_default();
        let mut out = Named::default();
        let mut bare: Vec<String> = Vec::new();
        match library::kind_of(&rec.rel) {
            Some("claims") => {
                for s in front("sources") {
                    let marked = if crate::check::evidence_pointers(&s).is_empty() { format!("[s-{}]", s.trim_start_matches("s-")) } else { s };
                    self.add(&mut out, &marked, false, spot, |_| true);
                }
                out.quoted(&rec.front.text("quote").map(String::from).into_iter().collect::<Vec<_>>());
                out.quoted(&quotes("statement"));
            }
            Some("findings") => {
                front("evidence").iter().for_each(|e| self.add(&mut out, e, false, spot, |_| true));
                front("corroborates").iter().for_each(|e| self.add(&mut out, e, true, spot, |_| true));
                // What was ruled out is looked up as evidence is: a source named there that nobody read says nothing for the finding.
                front("ruled_out").iter().for_each(|e| self.add(&mut out, e, false, spot, |_| true));
                bare = out.of.keys().cloned().collect();
            }
            _ => {}
        }
        // A finding's text may point to other findings and notes of ours. Only a source it names there is evidence.
        let evidence = library::kind_of(&rec.rel) != Some("findings");
        self.add(&mut out, &self.without_examples(&rec.body, spot), false, spot, |p| evidence || !self.is_own(p, spot));
        let words: Vec<String> = quotes("conclusion").into_iter().filter(|q| q.split_whitespace().count() > 2).collect();
        out.quoted_where_none(&words, &bare);
        out
    }

    /// A text without its code blocks and without the markers it shows as examples (CHK-13).
    fn without_examples(&self, text: &str, spot: &Spot) -> String {
        let blocks = markers::code_blocks(text);
        let known = Known { roots: spot.folder.iter().map(PathBuf::as_path).chain([self.lib.root.as_path()]).collect(), library: Some(self.lib), section: Some(&spot.section) };
        let lines = text.lines().enumerate().filter(|(i, _)| !blocks.iter().any(|b| (b.first..=b.last).contains(i)));
        lines.map(|(_, l)| known.without_examples(l).0 + "\n").collect()
    }

    fn spot(&self, section: &str) -> Rc<Spot> {
        if section == self.first.section {
            return self.first.clone();
        }
        let new = || Rc::new(Spot { section: section.into(), folder: folder_of(self.lib, section).and_then(|f| f.canonicalize().ok()), made: Made::read(self.lib, section) });
        self.spots.borrow_mut().entry(section.into()).or_insert_with(new).clone()
    }

    fn follow(&self, pointer: &str, spot: &Rc<Spot>, way: &mut Way) {
        let Some((_, value)) = pointer.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case("source")) else {
            let role = way.named.role(pointer.split('#').next().unwrap_or(pointer), None);
            return self.marker(pointer, &role, spot, way);
        };
        for (named, place) in parts(spot.root(), value) {
            self.part(&named, place, spot, way);
        }
    }

    /// Whether a pointer names records of ours or files made with Delphi, and nothing else.
    fn is_own(&self, pointer: &str, spot: &Rc<Spot>) -> bool {
        let source = |id: &str| self.lib.source_for(Some(&spot.section), id.split('#').next().unwrap_or(id)).is_some_and(|rec| self.ours(&rec, spot).is_some());
        let Some((_, value)) = pointer.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case("source")) else { return pointer.strip_prefix("s-").is_none_or(source) };
        parts(spot.root(), value).iter().all(|(named, place)| match self.file(named, place.as_ref(), spot) {
            Some((_, Where::Library(rel))) => match self.record_at(&rel) {
                Some(rec) => self.ours(&rec, spot).is_some(),
                None => !rel.starts_with(TEST_OUTPUT) && !rel.starts_with(".captures/"),
            },
            Some((file, Where::Project(rel))) => spot.is_document(&file, &rel) && spot.made.of(&rel, &crate::made::digits(&file).unwrap_or_default()).is_some(),
            None => crate::operators_words::is_id(named) || named.starts_with("c-") || named.strip_prefix("s-").is_some_and(source),
        })
    }

    /// The file a part of a pointer names, and where that is.
    fn file(&self, named: &str, place: Option<&Place>, spot: &Spot) -> Option<(PathBuf, Where)> {
        let path = clean_path(place.map_or(named, |p| p.0.as_str()));
        let file = spot.folder.iter().chain([&self.lib.root]).map(|root| root.join(&path)).find(|f| f.is_file())?.canonicalize().ok()?;
        let at = library::path_in(&self.lib.root, &file).map(Where::Library).or_else(|| library::path_in(spot.folder.as_ref()?, &file).map(Where::Project))?;
        Some((file, at))
    }

    /// The source record that a path of the library names, by itself or by its text.
    fn record_at(&self, rel: &str) -> Option<Record> {
        if let Some(sha) = rel.strip_prefix(".captures/").and_then(|f| f.strip_suffix(".txt")) {
            return self.with_text(sha, None);
        }
        (library::kind_of(rel) == Some("sources") && self.lib.allows(rel)).then(|| self.lib.read(rel)).flatten()
    }

    /// `s-…`, or one of our own claims or findings.
    fn marker(&self, id: &str, role: &Role, spot: &Rc<Spot>, way: &mut Way) {
        let id = id.split('#').next().unwrap_or(id);
        let section = Some(spot.section.as_str());
        let found = match id.strip_prefix("s-") {
            Some(source) => {
                return match self.lib.source_for(section, source) {
                    Some(rec) => self.record(&rec, role, spot, way),
                    None => way.ends.push(End::Gone(id.into())),
                }
            }
            None if id.starts_with("f-") => self.lib.order.iter().find_map(|s| self.lib.read(&format!("projects/{s}/findings/{}.md", &id[2..]))),
            None => self.lib.claim_for(section, id.trim_start_matches("c-")),
        };
        match found {
            Some(rec) => self.own(&rec, role.backs, way),
            None => way.ends.push(End::Gone(clean(id))),
        }
    }

    fn part(&self, named: &str, place: Option<Place>, spot: &Rc<Spot>, way: &mut Way) {
        let gone = |way: &mut Way| way.ends.push(End::Gone(clean(named)));
        let mut role = way.named.role(named, place.as_ref());
        if capture::is_web_address(named) {
            let id = capture::source_id(&capture::recorded_address(named));
            return match self.lib.source_for(Some(&spot.section), &id) {
                Some(rec) => self.record(&rec, &role, spot, way),
                None => way.ends.push(End::Short { source: clean(named), id: None, how: "it is not saved here".into(), then: format!("save it with `delphi capture {}`, then read it", capture::shell_quote(named)) }),
            };
        }
        // A file whose path begins like an id is that file, unless a source has the name.
        let held = || named.strip_prefix("s-").is_some_and(|id| self.lib.source_for(Some(&spot.section), id.split('#').next().unwrap_or(id)).is_some());
        if (named.starts_with("s-") || named.starts_with("c-")) && (held() || self.file(named, place.as_ref(), spot).is_none()) {
            return self.marker(named, &role, spot, way);
        }
        if let Some(found) = crate::operators_words::find(self.lib, &spot.section, named).filter(|_| place.is_none()) {
            return way.ends.push(found.map_or_else(|_| End::Gone(clean(named)), |w| End::Words(w.then)));
        }
        if commit_id(named).is_some() {
            return match not_asked(spot.root(), named) {
                Some(why) => way.ends.push(End::Unsure(clean(named), clean(&why))),
                None if is_commit(spot.root(), named) => way.ends.push(End::Shown),
                None => gone(way),
            };
        }
        match self.file(named, place.as_ref(), spot) {
            Some((_, Where::Library(rel))) => {
                // The lines of a source's record are none of its text.
                role.passage.lines.retain(|_| rel.starts_with(".captures/"));
                self.library_file(&rel, place.as_ref(), &role, spot, way)
            }
            Some((file, Where::Project(rel))) => self.project_file(&file, &rel, place, role, spot, way),
            None => gone(way),
        }
    }

    fn library_file(&self, rel: &str, place: Option<&Place>, role: &Role, spot: &Rc<Spot>, way: &mut Way) {
        if rel.starts_with(TEST_OUTPUT) {
            return way.ends.push(End::Shown);
        }
        if let Some(rec) = self.record_at(rel) {
            return self.record(&rec, role, spot, way);
        }
        // Of the operator's lists only the operator's own words count. A list of ours names many things, and none is what an entry rests on.
        if let Some(held) = crate::operators_words::list(self.lib, rel) {
            let Some(found) = place.and_then(|(_, from, to)| crate::operators_words::at(held, *from, *to)) else { return way.ends.push(End::Own(None)) };
            let text = crate::check::loose(&way.text);
            let ends = found.into_iter().map(|w| {
                let words = crate::check::loose(&w.words);
                let there = w.id.as_deref().map_or("a decision with no id yet".into(), |id| format!("`{id}`"));
                let moved = || format!("`{}` is cited by its line, and that line may have moved: {there} stands there now. Cite a decision or an answer by its id.", clean(rel));
                End::Words(if !words.is_empty() && text.contains(&words) { w.then } else { Some(moved()) })
            });
            return way.ends.extend(ends);
        }
        if library::section_of(rel).is_some_and(|s| rel == format!("projects/{s}/{}", crate::made::FILE)) {
            return way.ends.push(End::Own(None));
        }
        match self.lib.read(rel).filter(|_| self.lib.allows(rel)) {
            Some(rec) => self.own(&rec, role.backs, way),
            None => way.ends.push(End::Gone(clean(rel))),
        }
    }

    /// The file of a project of this library that a source was saved from, whether it is still there or not.
    fn home_of(&self, rec: &Record, spot: &Rc<Spot>) -> Option<(Rc<Spot>, PathBuf, String)> {
        let path = PathBuf::from(rec.front.text("address")?.strip_prefix("file://")?);
        // The project may have more folders than the one its files are read from here.
        let named = path.parent().and_then(|dir| crate::project::find(&self.lib.root, dir).ok()).and_then(|p| if let crate::project::Place::Known { id, folder, .. } = p { Some((self.spot(&id), folder)) } else { None });
        let here = |s: Rc<Spot>| Some((s.folder.clone()?, s)).map(|(folder, s)| (s, folder));
        let of_record = library::section_of(&rec.rel).map(|s| self.spot(s));
        [here(spot.clone()), of_record.and_then(here), named].into_iter().flatten().find_map(|(s, folder)| {
            let rel = path.strip_prefix(folder).ok()?.to_str()?.to_string();
            Some((s, path.clone(), rel))
        })
    }

    /// Whether a source is one of our own files, by the place it was saved from or by its text; in whose project, and what is known of it.
    /// What Delphi fetched itself is not ours, whoever has a copy of it.
    fn ours(&self, rec: &Record, spot: &Rc<Spot>) -> Option<(Rc<Spot>, crate::made::Origin)> {
        let text = reading::digits_of(&rec.front)?;
        if let Some((spot, file, rel)) = self.home_of(rec, spot) {
            // The file may have changed since: then the saved text is judged by its own digits.
            let same = self.text_now(&file).is_ok_and(|(sha, _)| sha.starts_with(&text));
            let digits = crate::made::digits(&file).filter(|_| same).unwrap_or_else(|| text.clone());
            if let Some(origin) = spot.made.of(&rel, &digits) {
                return Some((spot, origin));
            }
        }
        if rec.front.text("handed_over") != Some("yes") {
            return None;
        }
        let mut spots = vec![spot.clone()];
        spots.extend(library::section_of(&rec.rel).filter(|s| *s != spot.section).map(|s| self.spot(s)));
        spots.into_iter().find_map(|spot| {
            // By the bytes, which for a plain text are the text; else by the text that a listed file has now.
            let by_text = || spot.made.paths().find(|p| {
                let file = spot.root().join(p);
                spot.is_document(&file, p) && file.is_file() && self.text_now(&file).is_ok_and(|(sha, _)| sha.starts_with(&text))
            });
            let origin = spot.made.of("", &text).or_else(|| by_text().and_then(|p| spot.made.of(p, &crate::made::digits(&spot.root().join(p))?)))?;
            Some((spot, origin))
        })
    }

    /// A saved source, unless it is a file of ours that was saved: that counts through what it rests on, however it is cited.
    fn record(&self, rec: &Record, role: &Role, spot: &Rc<Spot>, way: &mut Way) {
        if let Some((spot, origin)) = self.ours(rec, spot) {
            let text = match self.lib.captured(rec) {
                library::Captured::Text(t) => t.to_string(),
                _ => String::new(),
            };
            let (path, digits) = (origin.path.clone(), reading::digits_of(&rec.front).unwrap_or_default());
            return self.made(origin, &path, &digits, &text, role.backs, &spot, way);
        }
        way.met(role.backs || way.backs);
        let end = self.source(rec, &role.passage, role.backs || way.backs);
        // One that was saved from a project whose list cannot be read may be ours.
        let unsure = self.home_of(rec, spot).filter(|_| end.holds()).and_then(|(s, ..)| s.made.unsure());
        way.ends.push(unsure.map_or(end, |why| End::Unsure(format!("s-{}", reading::id_of(rec)), clean(&why))));
    }

    /// A file made with Delphi: what its text names, and what its line names besides.
    #[allow(clippy::too_many_arguments)]
    fn made(&self, origin: crate::made::Origin, rel: &str, digits: &str, text: &str, backs: bool, spot: &Rc<Spot>, way: &mut Way) {
        let mut named = Named::default();
        self.add(&mut named, &self.without_examples(text, spot), false, spot, |_| true);
        origin.from.iter().for_each(|p| self.add(&mut named, &format!("[{p}]"), false, spot, |_| true));
        if let Some(line) = origin.changed {
            way.ends.push(End::Changed { file: clean(rel), renew: clean(&line.renew()) });
            if named.pointers.is_empty() {
                return;
            }
        }
        if named.pointers.is_empty() {
            return way.ends.push(End::Own(Some(clean(rel))));
        }
        self.through(&format!("file {digits}"), named, text, backs, spot, way)
    }

    /// One of our own records: it proves nothing, and what it rests on may.
    fn own(&self, rec: &Record, backs: bool, way: &mut Way) {
        let spot = self.spot(library::section_of(&rec.rel).unwrap_or(crate::project::UNFILED));
        self.through(&rec.rel, self.pointers_of(rec, &spot), &words_of(rec), backs, &spot, way);
    }

    fn through(&self, name: &str, named: Named, text: &str, backs: bool, spot: &Rc<Spot>, way: &mut Way) {
        if way.passed.iter().any(|p| p == name) || named.pointers.is_empty() {
            return way.ends.push(End::Own(None));
        }
        // A circle through it was met when it was followed the first time.
        let backs = backs || way.backs;
        if !way.done.insert(format!("{name}{}", if backs { " as corroborating" } else { "" })) {
            return;
        }
        way.passed.push(name.to_string());
        let named = Rc::new(named);
        let before = (std::mem::replace(&mut way.text, text.to_string()), std::mem::replace(&mut way.named, named.clone()), std::mem::replace(&mut way.backs, backs));
        named.pointers.iter().for_each(|p| self.follow(p, spot, way));
        (way.text, way.named, way.backs) = before;
        way.passed.pop();
    }

    fn project_file(&self, file: &Path, rel: &str, place: Option<Place>, role: Role, spot: &Rc<Spot>, way: &mut Way) {
        if !spot.is_document(file, rel) {
            return way.ends.push(End::Lines);
        }
        if is_rule(file, rel, place.as_ref()) {
            return way.ends.push(End::Lines);
        }
        let bytes = match std::fs::read(file) {
            Ok(bytes) => bytes,
            Err(e) => return way.ends.push(End::Short { source: clean(rel), id: None, how: format!("it cannot be read: {e}"), then: "check its permissions".into() }),
        };
        let digits = &sha256_hex(&bytes)[..reading::DIGITS];
        if rel == crate::index_note::FILE && std::str::from_utf8(&bytes).is_ok_and(crate::index_note::is_ours) {
            return way.ends.push(End::Own(None));
        }
        if let Some(origin) = spot.made.of(rel, digits) {
            let text = capture::text_of(file).unwrap_or_default();
            return self.made(origin, rel, digits, &text, role.backs, spot, way);
        }
        if let Some(why) = spot.made.unsure() {
            return way.ends.push(End::Unsure(clean(rel), clean(&why)));
        }
        way.met(role.backs || way.backs);
        way.ends.push(self.document(file, rel, spot, role.passage, role.backs || way.backs));
    }

    fn text_now(&self, file: &Path) -> TextNow {
        self.texts.borrow_mut().entry(file.to_path_buf()).or_insert_with(|| capture::text_and_cut(file).map(|(t, cut)| (sha256_hex(t.as_bytes()), cut))).clone()
    }

    /// A document that nobody is known to have made with Delphi: the source with its text, whatever that is called.
    fn document(&self, file: &Path, rel: &str, spot: &Spot, mut passage: Passage, backs: bool) -> End {
        let (sha, cut) = match self.text_now(file) {
            Ok(now) => now,
            Err(why) => return End::Short { source: clean(rel), id: None, how: format!("no text of it can be read: {}", clean(&why)), then: "cite what its text was taken from".into() },
        };
        let own = capture::source_id(&format!("file://{}", file.display()));
        let mut rec = self.with_text(&sha, Some((&spot.section, &own)));
        let current = self.lib.current == spot.section;
        if self.keep && current && !delphi_guard::secret::secret_listed(rel) {
            if rec.is_none() {
                // What cannot be kept is named below as not saved.
                let _ = capture::capture_file_of(self.lib, file, None, None, spot.folder.as_deref());
                *self.by_text.borrow_mut() = None;
                rec = self.with_text(&sha, Some((&spot.section, &own)));
            }
            // A record of this file from before capture wrote down whether it is of the project is made again, so that it is judged by the rule.
            if rec.as_ref().is_some_and(|r| reading::id_of(r) == own && r.front.text("own_file").is_none()) {
                let _ = capture::capture_file_of(self.lib, file, None, None, spot.folder.as_deref());
                *self.by_text.borrow_mut() = None;
                rec = self.with_text(&sha, Some((&spot.section, &own)));
            }
            if let Some(held) = rec.as_ref().filter(|r| reading::state(self.lib, r).how != How::Full) {
                reading::note_kept(self.lib, &held.rel, &sha);
                rec = self.lib.read(&held.rel);
            }
        }
        let from_here = |r: &Record| r.front.text("address").is_none_or(|a| a.starts_with("file://"));
        if rec.as_ref().is_none_or(from_here) {
            self.taken.borrow_mut().insert(rel.to_string());
        }
        let text = if passage.lines.is_empty() && passage.quotes.is_empty() { String::new() } else { capture::text_of(file).unwrap_or_default() };
        if !passage.lines.is_empty() {
            (passage.lines, passage.lost) = lines_of_text(file, &text, &passage.lines);
        }
        // What the hook saw of this very text counts before a record of it is made. A record says more: that its text is only a summary.
        let before = reading::state_seen(self.lib, &sha, cut);
        let citable = |whole: &str| {
            let loose = (is_data(file) && !capture::is_page(whole)) || is_plain_file(file, false, whole);
            capture::citable(whole, None, loose).map_err(|why| End::Short { source: clean(rel), id: None, how: format!("not citable text: {why}"), then: "cite what its text was taken from".into() })
        };
        if rec.is_none() && before.how == How::Full {
            // What the hook saw whole still has to be a text that may be cited.
            let whole = capture::text_of(file).unwrap_or_default();
            return citable(&whole).map_or_else(|end| end, |()| End::Full(clean(rel), None));
        }
        let data = is_data(file) && !capture::is_page(&text);
        if let (None, Reach::Part(lines, of, quotes)) = (&rec, reading::reach(&text, "", &before, &passage, backs, data)) {
            return citable(&text).map_or_else(|end| end, |()| End::Part { source: clean(rel), id: None, lines: reading::ranges(&lines), of, long: !backs && !data, more: more(&quotes, cut, backs) });
        }
        if let Some(rec) = rec {
            let mine = reading::id_of(&rec) == own;
            let name = |source: String| if mine { clean(rel) } else { source };
            return match self.source(&rec, &passage, backs) {
                End::Short { source, id, how, then } if mine => End::Short { source: clean(rel), id, how, then: then.replace(&format!("read {source}"), &format!("read {}", clean(&capture::shell_quote(rel)))).replace(&format!("`{source}#"), &format!("`{}#", clean(rel))) },
                End::Part { source, id, lines, of, long, more } => End::Part { source: name(source), id, lines, of, long, more },
                end => end,
            };
        }
        if cut {
            return End::Short { source: clean(rel), id: None, how: reading::NOT_WHOLE.into(), then: reading::CITE_WHOLE.into() };
        }
        let how = match self.lib.source_for(Some(&spot.section), &own) {
            Some(before) => reading::state(self.lib, &before).entry.map_or("its text has changed since it was saved".into(), |e| format!("its text has changed since it was read {}", e.said())),
            None => "it is not saved here".into(),
        };
        End::Short { source: clean(rel), id: None, how, then: format!("read it with `delphi library read {}`", clean(&capture::shell_quote(rel))) }
    }

    /// For a document of the project that is a source like any other: its record, if there is one with the text it has now, and what there
    /// is to say when that was not read far enough for the part it has. `None` for code, a rule's own lines, and what was made with Delphi.
    pub(crate) fn standing(&self, named: &str, place: Option<&Place>, passage: Passage, backs: bool) -> Option<(Option<Record>, Option<String>)> {
        let (file, Where::Project(rel)) = self.file(named, place, &self.first)? else { return None };
        if !self.first.is_document(&file, &rel) || crate::made::digits(&file).is_some_and(|d| self.first.made.of(&rel, &d).is_some()) || is_rule(&file, &rel, place) {
            return None;
        }
        let rec = self.text_now(&file).ok().and_then(|(sha, _)| self.with_text(&sha, Some((&self.first.section, &capture::source_id(&format!("file://{}", file.display()))))));
        let note = match self.document(&file, &rel, &self.first, passage, backs) {
            End::Short { source, how, then, .. } => Some(format!("{source} was not read far enough: {how}; {then}")),
            _ => None,
        };
        Some((rec, note))
    }

    /// What the files made with Delphi and the findings among these pointers lack for a finding on them to be confirmed (CHK-20).
    pub(crate) fn behind(&self, mut named: Named, from: &str) -> Vec<String> {
        named.pointers.retain(|p| !p.starts_with("c-") && self.is_own(p, &self.first));
        let lines = self.lines(named, from);
        lacks(&lines).into_iter().chain(about_words(&lines).into_iter().filter(|w| w != WORDS_SHOW)).collect()
    }

    /// The record that holds this text: one that says it is a summary first, then one read in full, and `own` in this section before others.
    fn with_text(&self, sha: &str, own: Option<(&str, &str)>) -> Option<Record> {
        if self.by_text.borrow().is_none() {
            let mut all: HashMap<String, Vec<Record>> = HashMap::new();
            for rec in self.records() {
                if let Some(sha) = rec.front.text("sha256").filter(|_| rec.front.text("capture") != Some("failed")) {
                    all.entry(sha.trim_start_matches("sha256:").to_lowercase()).or_default().push(rec);
                }
            }
            *self.by_text.borrow_mut() = Some(all);
        }
        let held = self.by_text.borrow();
        let all = held.as_ref()?.get(sha)?;
        let section = own.map_or(self.first.section.as_str(), |(s, _)| s);
        // A mark taken off by `--full-text` in this section holds against a mark that stands in another.
        let here = |r: &Record| library::section_of(&r.rel) == Some(section);
        let lifted = all.iter().any(|r| here(r) && r.front.text("summary_only") == Some("no"));
        let mark = |r: &Record| if !reading::is_summary(&r.front) { 1 } else if lifted && !here(r) { 2 } else { 0 };
        let own_here = |r: &Record| own.is_some_and(|(_, id)| here(r) && reading::id_of(r) == id);
        // A saved web page of the same words that cannot be cited does not stand for the file (CAP-6): it is left out before one is chosen.
        let stands = |r: &Record| own.is_none() || own_here(r) || self.lib.citable(r).is_ok();
        all.iter().filter_map(|r| self.lib.read(&r.rel)).filter(stands).min_by_key(|r| (mark(r), reading::state(self.lib, r).how != How::Full, !own_here(r), !here(r)))
    }

    fn records(&self) -> impl Iterator<Item = Record> + '_ {
        self.lib.files().into_iter().filter(|f| library::kind_of(f) == Some("sources")).filter_map(|f| self.lib.read(&f))
    }

    /// The record that says that the text of `rec` is only a summary: its own, or another of the same text.
    pub(crate) fn marked(&self, rec: &Record) -> Option<Record> {
        let mark = self.same_text(rec).filter(|r| reading::is_summary(&r.front))?;
        Some(if reading::is_summary(&rec.front) { rec.clone() } else { mark })
    }

    /// The first by [`Ground::with_text`] of the records that hold the text of `rec`.
    fn same_text(&self, rec: &Record) -> Option<Record> {
        self.with_text(&rec.front.text("sha256")?.trim_start_matches("sha256:").to_lowercase(), None)
    }

    /// How far `rec` was read. The command that reads it may name another record of the same text, as when it is saved in two sections.
    pub(crate) fn state(&self, rec: &Record) -> reading::State {
        let state = reading::state(self.lib, rec);
        // A text that was cut at capture is not made whole by another record of the same words.
        if state.how == How::Full || state.is_cut() {
            return state;
        }
        self.same_text(rec).map(|r| reading::state(self.lib, &r)).filter(|s| s.how == How::Full).unwrap_or(state)
    }

    /// A saved source: whether it was read as far as its part in the finding asks.
    fn source(&self, rec: &Record, passage: &Passage, backs: bool) -> End {
        let id = reading::id_of(rec);
        let state = self.state(rec);
        let short = |how: String, then: String| End::Short { source: format!("s-{id}"), id: None, how, then };
        let address = rec.front.text("address").unwrap_or_default();
        if state.how == How::NoText {
            let what = if address.is_empty() { "<address or file>".into() } else { capture_words(rec, address) };
            return short(state.words(), format!("save it with `delphi capture {what}`, then read it"));
        }
        if state.needs_capture() {
            let what = capture_words(rec, address);
            return short(state.words(), format!("save it again with `delphi capture {what}`, then read it"));
        }
        if let Some(mark) = self.marked(rec) {
            return self.summary(rec, &mark, &state.words());
        }
        let text = match self.lib.captured(rec) {
            library::Captured::Text(t) => t,
            library::Captured::Failed(why) => return short(why.clone(), "cite what its text was taken from".into()),
            _ => return short(state.words(), "capture it again, then read it".into()),
        };
        let data = is_data_source(rec);
        let end = match reading::reach(&text, &rec.title(), &state, passage, backs, data) {
            Reach::Full => End::Full(format!("s-{id}"), None),
            Reach::Part(lines, of, quotes) => End::Part { source: format!("s-{id}"), id: (!state.is_cut()).then(|| id.to_string()), lines: reading::ranges(&lines), of, long: !backs && !data, more: more(&quotes, state.is_cut(), backs) },
            Reach::Not(lack) => {
                let then = lack.then(&format!("s-{id}"), &format!("delphi library read s-{id}"), state.is_cut());
                return End::Short { source: format!("s-{id}"), id: (!state.is_cut()).then(|| id.to_string()), how: if state.is_cut() { reading::NOT_WHOLE.into() } else { state.words() }, then };
            }
        };
        match self.lib.citable(rec) {
            Err(library::Captured::Failed(why)) => short(why.clone(), "cite what its text was taken from".into()),
            _ => end,
        }
    }

    /// A summary page stands with the full text of the same paper, read in full: for arXiv of the same version, both known.
    fn summary(&self, rec: &Record, mark: &Record, words: &str) -> End {
        let papers = page_facts::papers_of(&mark.front);
        if self.full.borrow().is_none() {
            let all = self.records().filter(|r| reading::state(self.lib, r).how == How::Full && self.marked(r).is_none() && self.lib.citable(r).is_ok()).map(|r| (page_facts::papers_of(&r.front), r)).filter(|(p, _)| !p.is_empty()).map(|(p, r)| (r, p)).collect();
            *self.full.borrow_mut() = Some(all);
        }
        let id = reading::id_of(rec);
        let mut other: Option<String> = None;
        for (full, theirs) in self.full.borrow().iter().flatten() {
            let shared: Vec<(&Id, Option<u32>, Option<u32>)> = papers.iter().flat_map(|(a, v)| theirs.iter().filter(move |(b, _)| a.same(b)).map(move |(_, w)| (a, *v, *w))).collect();
            let arxiv = shared.iter().find(|(p, ..)| matches!(p, Id::Arxiv(_)));
            let full_id = reading::id_of(full);
            let why = match arxiv {
                Some((_, Some(a), Some(b))) if a == b => None,
                Some((_, Some(a), Some(b))) => Some(format!("version {b}, and this page is about version {a}")),
                Some(_) => Some("and that both are of one version is not known".into()),
                None if shared.is_empty() => continue,
                None => None,
            };
            let Some(why) = why else {
                let day = full.front.text("captured").and_then(|d| d.get(..10)).unwrap_or("a day not known");
                return End::Full(format!("s-{id}"), Some(format!("s-{id} is a summary page; the full text of the same paper counts for it: s-{full_id}, saved {day}")));
            };
            other.get_or_insert_with(|| format!("a full text of the same paper was read in full, s-{full_id}, {why}, so it does not count here; that text can be cited itself"));
        }
        let by = if mark.rel == rec.rel { String::new() } else { format!("; {}, a record of the same text, says so", if reading::id_of(mark) == id { clean(&mark.rel) } else { format!("s-{}", reading::id_of(mark)) }) };
        let how = format!("it is only a summary page ({words}){by}");
        let save = full_text_command(mark, &papers);
        match other {
            Some(other) => End::Short { source: format!("s-{id}"), id: None, how: format!("{how}; {other}"), then: format!("cite s-… of the full text, or save the version you mean {save}, and read it") },
            None => End::Short { source: format!("s-{id}"), id: None, how, then: format!("save the full text {save}, then read it") },
        }
    }
}

/// What a record says in its own words, to compare with what it cites.
fn words_of(rec: &Record) -> String {
    let fields = ["title", "question", "conclusion", "statement", "quote"].iter().filter_map(|k| rec.front.text(k)).map(String::from);
    fields.chain(rec.front.list("evidence")).chain([rec.body.clone()]).collect::<Vec<_>>().join("\n")
}

/// How to save the full text of a paper. arXiv's is a PDF, which `capture` takes only from a file.
fn save_full_text(papers: &Papers) -> String {
    let arxiv = papers.iter().find_map(|(id, v)| if let Id::Arxiv(n) = id { Some(format!("https://arxiv.org/pdf/{n}{}", v.map(|v| format!("v{v}")).unwrap_or_default())) } else { None });
    arxiv.map_or("with `delphi capture <its address>`".into(), |a| format!("from the PDF at {a}: download it, then run `delphi capture <file> --address {a}`"))
}

/// What follows `delphi capture` to save `rec` again: its file, or its address; a page that was handed over (a PDF from the web, say) is no
/// address to fetch, but a file to give with the address it came from.
fn capture_words(rec: &Record, address: &str) -> String {
    let quoted = |a: &str| clean(&capture::shell_quote(a));
    match address.strip_prefix("file://") {
        Some(file) => quoted(file),
        None if rec.front.text("handed_over") == Some("yes") => format!("<file> --address {}", quoted(address)),
        None => quoted(address),
    }
}

/// How to save the full text of a summary: where its record was marked by hand, for that same record, with the word that takes
/// the mark off (CAP-1).
fn full_text_command(mark: &Record, papers: &Papers) -> String {
    let address = mark.front.text("address").unwrap_or_default();
    if mark.front.text("summary_only") != Some("yes") || crate::sources::summary_of(address).is_some() {
        return save_full_text(papers);
    }
    let what = if address.is_empty() { "<its address>".into() } else { capture_words(mark, address) };
    format!("with `delphi capture {what} --full-text`")
}

/// The folder of a project in this library: the one the command runs in, where that is one of them, else the first that is there.
pub(crate) fn folder_of(lib: &Library, section: &str) -> Option<PathBuf> {
    let reg = crate::project::load_registry(&lib.root).ok()?;
    let here = std::env::current_dir().ok().and_then(|d| crate::project::find(&lib.root, &d).ok());
    if let Some(crate::project::Place::Known { id, folder, .. }) = here {
        if id == section {
            return Some(folder);
        }
    }
    reg.projects.get(section)?.folders.iter().find(|f| f.is_dir()).cloned()
}

/// The paragraphs of a text, each by itself.
fn paragraphs(text: &str) -> Vec<String> {
    text.lines().collect::<Vec<_>>().split(|l| l.trim().is_empty()).filter(|p| !p.is_empty()).map(|p| p.join("\n")).collect()
}

/// These lines of a file as lines of its captured text. A PDF or a workbook has no other lines than those; a JSON file has a line before
/// its first, and a page of the web or a mail loses its lines in the reading. After them those that cannot be found again.
fn lines_of_text(file: &Path, text: &str, lines: &[(usize, usize)]) -> (Lines, Lines) {
    let bytes = std::fs::read(file).unwrap_or_default();
    let raw = String::from_utf8_lossy(&bytes);
    let (kept, raw): (Vec<&str>, Vec<&str>) = (text.lines().map(str::trim_end).collect(), raw.lines().map(str::trim_end).collect());
    if crate::answer::is_packed(&bytes) || raw.starts_with(&kept) {
        return (lines.to_vec(), Vec::new());
    }
    if kept.len() > 1 && raw.starts_with(&kept[1..]) {
        return (lines.iter().map(|(a, b)| (a + 1, b + 1)).collect(), Vec::new());
    }
    let found = |(a, b): &(usize, usize)| {
        let at = reading::returned_lines(&kept, raw.get(a.checked_sub(1)?..*b)?);
        (at.len() == b + 1 - a && at.last()? - at[0] == b - a).then(|| (at[0], at[at.len() - 1]))
    };
    (lines.iter().filter_map(found).collect(), lines.iter().copied().filter(|l| found(l).is_none()).collect())
}

/// The sources, claims and findings a text names by a marker or a pointer, each as it stands inside its brackets. A bare web address or
/// a name is none.
pub(crate) fn named_in(text: &str) -> Vec<String> {
    let pointers = crate::check::evidence_pointers(text).into_iter().filter(|p| !p.starts_with("s-")).map(String::from);
    let marked = markers::scan(text).into_iter().flat_map(|(_, _, c)| c).map(|c| c.label() + &c.lines.map(|(a, b)| format!("#L{a}-L{b}")).unwrap_or_default());
    let mut out: Vec<String> = Vec::new();
    marked.chain(pointers).for_each(|p| if !out.contains(&p) { out.push(p) });
    out
}

/// Whether a file's own text names what it rests on.
pub(crate) fn names_a_source(lib: &Library, folder: &Path, section: &str, file: &Path) -> bool {
    let ground = Ground::new(lib, section, Some(folder));
    capture::text_of(file).is_ok_and(|t| !named_in(&ground.without_examples(&t, &ground.first)).is_empty())
}

/// What is to be said of a record that rests on sources (LIB-17): `None` when each was read far enough. `check` gets the whole list, and a
/// hit of a search one short line.
pub fn note_on(lib: &Library, rec: &Record, short: bool) -> Option<String> {
    let finding = library::kind_of(&rec.rel) == Some("findings");
    let lines = Ground::of_record(lib, rec).of(rec);
    let why = if short { lead_short(&lines) } else { lead(&lines) }?;
    if finding && rec.front.text("status") == Some("confirmed") {
        return Some(format!("saved as confirmed; a lead now: {why}"));
    }
    a_source_is_short(&lines).then(|| format!("a lead: {why}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lib_27_a_rule_runs_to_the_next_one_or_a_heading() {
        let text = "# Spec\n\nIntro.\n\n**CAP-1 (v0) One.** Words.\n\n- a list\n\n```\n# no heading\n```\nmore\n\n## Next\nafter\n";
        assert_eq!(lines_of_rules(text).into_iter().collect::<Vec<_>>(), (5..=13).collect::<Vec<_>>());
    }

    #[test]
    fn lib_27_cap_6_only_a_record_of_this_library_says_that_it_is_data() {
        let dir = tempfile::tempdir().unwrap();
        let rows: String = (1..=300).map(|i| format!("{i},{}\n", 50 + i)).collect();
        let sha = sha256_hex(rows.as_bytes());
        std::fs::create_dir_all(dir.path().join(".captures")).unwrap();
        std::fs::write(dir.path().join(format!(".captures/{sha}.txt")), &rows).unwrap();
        let lib = Library::new(dir.path());
        let text = format!("---\naddress: \"https://data.example/lags.csv\"\nsha256: {sha}\ndata: yes\ncitable: yes\n---\n");
        let (front, body) = crate::frontmatter::split(&text);
        for (rel, data) in [("projects/unfiled/sources/lags.md", true), ("bundles/harbour/sources/lags.md", false), ("sources/lags.md", false)] {
            let rec = Record { rel: rel.into(), front: front.clone(), body: body.into() };
            assert_eq!((is_data_source(&rec), lib.citable(&rec).is_ok()), (data, data), "{rel}");
        }
    }

    #[test]
    fn lib_27_a_document_is_known_by_its_ending() {
        for (name, document) in [("a.md", true), ("a.PDF", true), ("a.htm", true), ("a.epub", true), ("a.json", true), ("a.tex", true), ("a.eml", true), ("a.odd", true), ("NOTES", true), ("a.rs", false), ("a.TOML", false), ("Makefile", false), ("package.json", false)] {
            assert_eq!(is_document(Path::new(name)), document, "{name}");
        }
    }
}
