//! Files made with Delphi (LIB-29): `made.md` in the project's section, a plain list that the operator can read and edit, `library made`,
//! which keeps it, and what the hook saw a session write, in `.local/written/`. It says where a file comes from, never that it is right.

use crate::cli::{fail, Ctx, Outcome};
use crate::ground;
use crate::library::{self, sha256_hex, Library};
use crate::project::Place;
use crate::reading::DIGITS;
use crate::status::clean;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FILE: &str = "made.md";
pub const TAGS: [&str; 3] = ["research", "planning", "work-output"];
const HEAD: &str = "# Files made with Delphi\n\nA line for each file: its path | its tag | what it is for | the day | who made it | the first 16 digits of its SHA-256 | what it rests on.\n\n";
const WRITTEN: &str = ".local/written";
/// Folders nobody keeps work in: temporary ones, and those that tools fill by themselves (CHK-21). The hidden ones are left out by their dot.
const ASIDE: [&str; 4] = ["tmp", "temp", "node_modules", "__pycache__"];
pub const NO_SOURCE: &str = "This file names no source, so nothing can rest on it alone. Name what it rests on with `--from`.";
const USAGE: &str = "run `delphi library made <path>… --as <research|planning|work-output> [--for \"<what>\"] [--from <pointer>…]`, `delphi library made <path> --not-ours`, or `delphi library made` for the list";

/// One line of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub path: String,
    pub tag: String,
    pub what: String,
    day: String,
    by: String,
    hash: String,
    /// What it rests on besides the markers in its own text, each as it stands inside its brackets.
    pub from: Vec<String>,
}

/// The cells of a line; `\|` is a bar inside one.
fn cells(line: &str) -> Vec<String> {
    let (mut out, mut cell, mut chars) = (Vec::new(), String::new(), line.chars().peekable());
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => cell.extend(chars.next()),
            '|' => out.push(std::mem::take(&mut cell).trim().to_string()),
            c => cell.push(c),
        }
    }
    out.push(cell.trim().to_string());
    out
}

/// A line without its list mark, and whether that is one of Markdown's three.
fn unmarked(line: &str) -> (&str, bool) {
    let line = line.trim_start();
    match line.strip_prefix(['-', '*', '+']).filter(|l| l.starts_with(char::is_whitespace)) {
        Some(rest) => (rest, true),
        None => (line, false),
    }
}

fn is_digits(cell: &str) -> bool {
    cell.len() == DIGITS && cell.bytes().all(|b| b.is_ascii_hexdigit())
}

impl Line {
    /// An entry as it was meant: with any of Markdown's list marks, and its tag in any capitals.
    fn parse(line: &str) -> Option<Line> {
        let (line, marked) = unmarked(line);
        let mut cells = cells(line).into_iter();
        let mut next = || cells.next().unwrap_or_default();
        let (path, tag, what, day, by, hash, rests) = (next(), next(), next(), next(), next(), next(), next());
        let from: Vec<String> = crate::check::evidence_pointers(&rests).into_iter().map(String::from).collect();
        // A pointer that lost a bracket would be passed over without a word, so such a line is damaged.
        let left = from.iter().fold(rests, |left, p| left.replacen(&format!("[{p}]"), "", 1));
        let whole = marked && cells.next().is_none() && !left.contains(char::is_alphanumeric);
        let made = Line { path: path.trim_matches('`').to_string(), tag: tag.to_lowercase(), what, day, by, hash: hash.to_ascii_lowercase(), from };
        (whole && !made.path.is_empty() && TAGS.contains(&made.tag.as_str()) && is_digits(&made.hash)).then_some(made)
    }

    fn text(&self) -> String {
        let from: Vec<String> = self.from.iter().map(|p| format!("[{p}]")).collect();
        let cells = [&self.path, &self.tag, &self.what, &self.day, &self.by, &self.hash, &from.join(" ")].map(|c| c.replace('|', "\\|"));
        format!("- {}", cells.join(" | ")).trim_end().to_string()
    }

    /// In words, for a person: `drafts/memo.md: the lag memo`.
    pub fn said(&self) -> String {
        clean(&if self.what.is_empty() { self.path.clone() } else { format!("{}: {}", self.path, self.what) })
    }

    /// The command that writes this line anew.
    pub fn renew(&self) -> String {
        let quote = crate::capture::shell_quote;
        let what = if self.what.is_empty() { String::new() } else { format!(" --for {}", quote(&self.what)) };
        let from: String = self.from.iter().map(|p| format!(" --from {}", quote(&format!("[{p}]")))).collect();
        format!("delphi library made {} --as {}{what}{from}", quote(&self.path), self.tag)
    }
}

/// A line that begins like an entry and cannot be read as one. What it says of its file is not known, nor which file that is.
#[derive(Debug, Clone)]
struct Damaged {
    /// Its number in the list, from 1.
    at: usize,
    path: String,
    digits: Option<String>,
}

impl Damaged {
    /// A line without a bar is the operator's own, and so is one with neither a list mark nor what only an entry holds.
    fn parse(at: usize, line: &str) -> Option<Damaged> {
        let (bare, marked) = unmarked(line);
        let cells = cells(bare);
        let digits = cells.iter().find(|c| is_digits(c)).map(|c| c.to_ascii_lowercase());
        let begun = marked || digits.is_some() || cells.iter().any(|c| TAGS.contains(&c.to_lowercase().as_str()));
        let path = cells[0].trim_start_matches(|c: char| "•–—· ".contains(c)).trim_matches('`').to_string();
        (cells.len() > 1 && begun).then_some(Damaged { at, path, digits })
    }

    fn is_of(&self, path: &str, hash: Option<&str>) -> bool {
        self.path == path || (hash.is_some() && self.digits.as_deref() == hash)
    }
}

/// A file the hook saw a session begin.
#[derive(Debug, Clone)]
struct Note {
    file: PathBuf,
    path: String,
    data: Value,
}

impl Note {
    fn newest(&self) -> Option<&str> {
        self.data["hashes"].as_array()?.last()?.as_str()
    }

    fn holds(&self, hash: &str) -> bool {
        self.data["hashes"].as_array().is_some_and(|all| all.iter().any(|h| h == hash))
    }
}

/// What is known of the files of one project.
#[derive(Debug, Clone, Default)]
pub struct Made {
    /// The text of the list, as it stands.
    text: String,
    pub lines: Vec<Line>,
    damaged: Vec<Damaged>,
    notes: Vec<Note>,
    /// Why the list as a whole cannot be read. What the hook noted holds all the same.
    trouble: Option<String>,
    path: PathBuf,
}

/// What a file made with Delphi rests on, besides the markers in its own text.
#[derive(Debug, Clone, Default)]
pub struct Origin {
    /// The path in its line, or in the hook's note.
    pub path: String,
    pub from: Vec<String>,
    /// Its line, when that names something and was written for another text.
    pub changed: Option<Line>,
}

fn path_of(lib: &Library, section: &str) -> PathBuf {
    lib.root.join("projects").join(section).join(FILE)
}

fn notes(lib: &Library, section: &str) -> Vec<Note> {
    let read = |file: PathBuf| {
        let data: Value = serde_json::from_slice(&std::fs::read(&file).ok()?).ok()?;
        (data["project"] == section).then_some(Note { path: data["path"].as_str()?.to_string(), file, data })
    };
    let mut all: Vec<Note> = std::fs::read_dir(lib.root.join(WRITTEN)).into_iter().flatten().flatten().filter_map(|e| read(e.path())).collect();
    all.sort_by(|a, b| a.path.cmp(&b.path));
    all
}

/// The command that says of a file that nobody made it with Delphi.
pub(crate) fn way_out(path: &str) -> String {
    format!("if someone else wrote it, run `delphi library made {} --not-ours`, only on the operator's word: ask first", clean(&crate::capture::shell_quote(path)))
}

/// The digits that name the bytes of a file, whatever their form.
pub(crate) fn digits(file: &Path) -> Option<String> {
    Some(sha256_hex(&std::fs::read(file).ok()?)[..DIGITS].to_string())
}

impl Made {
    /// The list, or as much of it as can be read; `unsure` says when that is not all.
    pub fn read(lib: &Library, section: &str) -> Made {
        let path = path_of(lib, section);
        let (text, trouble) = match std::fs::read_to_string(&path) {
            Ok(t) => (t, None),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (String::new(), None),
            Err(e) => (String::new(), Some(format!("the list of files made with Delphi cannot be read ({e}): {}", path.display()))),
        };
        let mut made = Made { notes: notes(lib, section), trouble, path, ..Made::default() };
        for (i, line) in text.lines().enumerate() {
            match Line::parse(line) {
                Some(l) => made.lines.push(l),
                None => made.damaged.extend(Damaged::parse(i + 1, line)),
            }
        }
        made.text = text;
        made
    }

    /// The same for a command that shows the list or writes to it: not one that cannot be read.
    fn whole(lib: &Library, section: &str) -> Result<Made, String> {
        let made = Made::read(lib, section);
        match &made.trouble {
            Some(why) => Err(format!("{why}; nothing was changed")),
            None => Ok(made),
        }
    }

    /// Why nobody can say of a document that is not known here that it is not ours: the list, or a line of it, cannot be read.
    pub fn unsure(&self) -> Option<String> {
        let lines: Vec<String> = self.damaged.iter().map(|d| d.at.to_string()).collect();
        let one = lines.len() == 1;
        let damaged = || format!("line{} {} of the list of files made with Delphi cannot be read, so {} may name this file; mend {}: {}", if one { "" } else { "s" }, lines.join(", "), if one { "it" } else { "one" }, if one { "it" } else { "them" }, self.path.display());
        self.trouble.clone().or_else(|| (!lines.is_empty()).then(damaged))
    }

    /// Whether the file at `path` with these digits is known to be made with Delphi: by its path, or as a copy.
    pub fn of(&self, path: &str, hash: &str) -> Option<Origin> {
        let mut same = self.lines.iter().filter(|l| l.hash == hash).peekable();
        if let Some(first) = same.peek().map(|l| l.path.clone()) {
            let mut from: Vec<String> = Vec::new();
            same.flat_map(|l| &l.from).for_each(|p| if !from.contains(p) { from.push(p.clone()) });
            return Some(Origin { path: first, from, changed: None });
        }
        if let Some(line) = self.lines.iter().find(|l| l.path == path) {
            return Some(Origin { path: path.into(), from: Vec::new(), changed: (!line.from.is_empty()).then(|| line.clone()) });
        }
        // What a damaged line of it names is not known, also when the hook noted the file.
        if self.damaged.iter().any(|d| d.is_of(path, Some(hash))) {
            return None;
        }
        self.notes.iter().find(|n| n.path == path || n.holds(hash)).map(|n| Origin { path: n.path.clone(), ..Origin::default() })
    }

    /// Whether the list calls the file at `path` research or planning: then it is no code, whatever its ending (LIB-27).
    pub(crate) fn is_prose(&self, path: &str) -> bool {
        self.lines.iter().any(|l| l.path == path && l.tag != TAGS[2])
    }

    /// Every path that a line or a note names, for comparing the texts.
    pub fn paths(&self) -> impl Iterator<Item = &str> {
        self.lines.iter().map(|l| l.path.as_str()).chain(self.notes.iter().map(|n| n.path.as_str()))
    }

    /// The line that one for the file at `path` with these digits renews: its own, or that of a file which was moved there.
    fn before(&self, path: &str, hash: &str, folder: &Path) -> Option<&Line> {
        let gone = |l: &Line| !folder.join(&l.path).is_file();
        self.lines.iter().find(|l| l.path == path).or_else(|| self.lines.iter().find(|l| l.hash == hash && gone(l)))
    }

    /// The list with `new` in the place of the line it renews, or at its end, and that older line.
    fn with(&self, new: &Line, folder: &Path) -> (String, Option<Line>) {
        let old = self.before(&new.path, &new.hash, folder).cloned();
        let mut text = if self.text.trim().is_empty() { HEAD.to_string() } else { self.text.clone() };
        match &old {
            Some(old) => text = text.lines().map(|l| if Line::parse(l).as_ref() == Some(old) { new.text() } else { l.to_string() } + "\n").collect(),
            None if self.damaged.iter().any(|d| d.path == new.path) => {
                let at = self.damaged.iter().find(|d| d.path == new.path).map(|d| d.at);
                text = text.lines().enumerate().map(|(i, l)| if Some(i + 1) == at { new.text() } else { l.to_string() } + "\n").collect();
            }
            None => {
                if !text.ends_with('\n') {
                    text.push('\n');
                }
                text.push_str(&(new.text() + "\n"));
            }
        }
        (text, old)
    }
}

fn write(lib: &Library, section: &str, text: &str) -> Result<(), String> {
    let path = path_of(lib, section);
    crate::library_ignore::ensure(&lib.root).map_err(|e| format!("cannot prepare library {}: {e}", lib.root.display()))?;
    std::fs::create_dir_all(path.parent().unwrap_or(&lib.root)).map_err(|e| format!("cannot create the project's section: {e}"))?;
    crate::project::atomic_write(&path, text.as_bytes())
}

/// The files of the project by their digits, read once and only when a file is not where it was.
struct Files<'a> {
    folder: &'a Path,
    all: Option<BTreeMap<String, Vec<String>>>,
}

impl Files<'_> {
    /// Where a file with these digits stands now: in the folder itself, without git, which leaves out what it ignores.
    fn with(&mut self, hash: &str) -> Vec<String> {
        let folder = self.folder;
        let all = self.all.get_or_insert_with(|| {
            let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
            let files = walkdir::WalkDir::new(folder).min_depth(1).sort_by_file_name().into_iter().filter_entry(|e| !(e.file_type().is_dir() && set_aside(e.path())));
            let files: Vec<PathBuf> = files.flatten().filter(|e| e.file_type().is_file()).map(|e| e.into_path()).collect();
            let step = crate::wait::start("looking for files that were moved", None);
            for (n, path) in files.iter().enumerate() {
                step.count(n, files.len());
                if let Some((rel, hash)) = library::path_in(folder, path).zip(digits(path)) {
                    out.entry(hash).or_default().push(rel);
                }
            }
            out
        });
        all.get(hash).cloned().unwrap_or_default()
    }
}

/// The files of the list that are at no path of the project and that no file holds a copy of by its hash: what `finding save` names beside
/// a file that was renamed and then changed (LIB-29).
pub fn gone(lib: &Library, section: &str, folder: &Path) -> Vec<String> {
    let made = Made::read(lib, section);
    if made.lines.iter().all(|l| folder.join(&l.path).is_file()) {
        return Vec::new();
    }
    let mut files = Files { folder, all: None };
    made.lines.iter().filter(|l| !folder.join(&l.path).is_file() && files.with(&l.hash).is_empty()).map(|l| l.path.clone()).collect()
}

/// `library made`.
pub fn run(ctx: &Ctx) -> Outcome {
    let here = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let (lib, place) = match crate::cli::library_and_place(ctx, &here) {
        Ok(pair) => pair,
        Err(e) => return fail(2, e, "configure the library or fix `.local/projects.toml`"),
    };
    let Place::Known { id, folder, .. } = &place else { return fail(2, format!("{}; files are listed for a project", place.status_line()), place.next()) };
    let paths = &ctx.args[1..];
    if paths.is_empty() {
        if ctx.as_id.is_some() || ctx.not_ours || ctx.for_task.is_some() || !ctx.from_all.is_empty() {
            return fail(2, "library made was given no file", USAGE);
        }
        return list(&lib, id, folder);
    }
    if ctx.not_ours && (ctx.as_id.is_some() || ctx.for_task.is_some() || !ctx.from_all.is_empty()) {
        return fail(2, "--not-ours is used alone", USAGE);
    }
    let mut files = Vec::new();
    for given in paths {
        let real = crate::project::file_from(&here, folder, given);
        // A file that is gone can still be taken out, by the path in the list.
        let rel = real.as_ref().map_or_else(|| ctx.not_ours.then(|| given.trim_start_matches("./").to_string()), |p| library::path_in(folder, p));
        let Some(rel) = rel else { return fail(2, format!("`{}` is no file of this project; nothing was changed", clean(given)), USAGE) };
        files.push((rel, real));
    }
    let _hold = crate::wait::hold();
    let lock = match crate::library_ignore::ensure(&lib.root).map_err(|e| e.to_string()).and_then(|_| crate::capture::SourceLock::acquire(&lib, &format!("made-{id}"))) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "run the same command again"),
    };
    let done = if ctx.not_ours { not_ours(&lib, id, &files) } else { tag(ctx, &lib, id, folder, &files) };
    let released = lock.release();
    let mut out = match done.and_then(|out| released.map(|_| out)) {
        Ok(out) => out,
        Err(e) => return fail(2, e, USAGE),
    };
    if let Some(note) = crate::index_note::refresh_note(&lib, &place) {
        out.text.push_str(&(note + "\n"));
    }
    out
}

fn tag(ctx: &Ctx, lib: &Library, id: &str, folder: &Path, files: &[(String, Option<PathBuf>)]) -> Result<Outcome, String> {
    let tag = ctx.as_id.as_deref().filter(|t| TAGS.contains(t)).ok_or("--as needs research, planning or work-output; nothing was changed")?;
    let what = ctx.for_task.as_deref().map(|w| crate::decisions::one_line(w, "`--for`")).transpose()?.map(|w| w.trim().to_string());
    let mut from: Vec<String> = Vec::new();
    for given in &ctx.from_all {
        let given = crate::findings::bracketed(lib, folder, id, &crate::decisions::one_line(given, "`--from`")?);
        let pointers = crate::check::evidence_pointers(&given);
        if pointers.is_empty() {
            return Err(format!("`{}` points at nothing: `--from` takes what a finding may cite, such as s-<source> or <file>#L1-L5; nothing was changed", clean(&given)));
        }
        for p in pointers {
            if let Some(why) = crate::check::pointer_errors(lib, folder, Some(id), p).into_iter().next() {
                return Err(format!("{why}; nothing was changed"));
            }
            if !from.iter().any(|f| f == p) {
                from.push(p.to_string());
            }
        }
    }
    let (mut text, mut data) = (String::new(), Vec::new());
    for (path, real) in files {
        let real = real.as_ref().ok_or("the file is gone")?;
        let hash = digits(real).ok_or_else(|| format!("cannot read `{}`", clean(path)))?;
        let made = Made::whole(lib, id)?;
        let old = made.before(path, &hash, folder);
        let seen = made.notes.iter().find(|n| n.path == *path || n.holds(&hash));
        let of = |key: &str| seen.and_then(|n| n.data[key].as_str()).filter(|s| !s.is_empty()).map(clean);
        let host = of("host").or_else(|| crate::reading::Reader::here().host);
        let by = [of("role"), host].into_iter().flatten().collect::<Vec<_>>().join(", ");
        let new = Line {
            path: path.clone(),
            tag: tag.into(),
            what: what.clone().or_else(|| old.map(|l| l.what.clone())).unwrap_or_default(),
            day: crate::decisions::today(),
            by: if by.is_empty() { old.map(|l| l.by.clone()).unwrap_or_default() } else { by },
            hash,
            from: from.clone(),
        };
        let (list, old) = made.with(&new, folder);
        write(lib, id, &list)?;
        text.push_str(&format!("{} as {tag}: {}\n", if old.is_some() { "Renewed" } else { "Listed" }, new.said()));
        let went: Vec<String> = old.iter().flat_map(|l| &l.from).filter(|p| !from.contains(p)).map(|p| format!("[{p}]")).collect();
        if !went.is_empty() {
            text.push_str(&format!("No longer named as what it rests on: {}\n", clean(&went.join(" "))));
        }
        // Code that is work output counts by its lines, as other code does.
        let code = tag == TAGS[2] && !ground::is_document(real);
        let none = tag != "planning" && !code && from.is_empty() && !ground::names_a_source(lib, folder, id, real);
        if none {
            text.push_str(&format!("{NO_SOURCE}\n"));
        }
        data.push(json!({"path": path, "tag": tag, "for": new.what, "sha256": new.hash, "from": new.from, "no_longer_from": went, "names_no_source": none}));
    }
    text.push_str(&format!("{}\n", path_of(lib, id).display()));
    Ok(Outcome { code: 0, text, verdict: format!("{} file{} listed as made with Delphi", files.len(), if files.len() == 1 { "" } else { "s" }), next: "when you change one that names what it rests on, run this again for it".into(), data: json!({"files": data}), word: None, exact: false })
}

/// Take files out of the list and of what the hook noted: each by its path, and what has the text it has now, which would count for it as a
/// copy does.
fn not_ours(lib: &Library, id: &str, files: &[(String, Option<PathBuf>)]) -> Result<Outcome, String> {
    let mut text = String::new();
    let mut gone: Vec<String> = Vec::new();
    for (path, real) in files {
        let made = Made::whole(lib, id)?;
        let hash = real.as_deref().and_then(digits);
        let mine = |at: &str, now: Option<&str>| at == path || (hash.is_some() && now == hash.as_deref());
        let lines: Vec<&Line> = made.lines.iter().filter(|l| mine(&l.path, Some(&l.hash))).collect();
        let damaged: Vec<&Damaged> = made.damaged.iter().filter(|d| d.is_of(path, hash.as_deref())).collect();
        if !lines.is_empty() || !damaged.is_empty() {
            let goes = |at: usize, l: &str| Line::parse(l).map_or(damaged.iter().any(|d| d.at == at), |l| lines.contains(&&l));
            let kept: String = made.text.lines().enumerate().filter(|(i, l)| !goes(i + 1, l)).map(|(_, l)| format!("{l}\n")).collect();
            write(lib, id, &kept)?;
        }
        let (noted, others): (Vec<&Note>, Vec<&Note>) = made.notes.iter().partition(|n| mine(&n.path, n.newest()));
        for note in &noted {
            std::fs::remove_file(&note.file).map_err(|e| format!("cannot remove {}: {e}", note.file.display()))?;
        }
        // Another file of ours that once had this text stays ours, by its path and by what it became.
        for note in others.into_iter().filter(|n| hash.as_deref().is_some_and(|h| n.holds(h))) {
            let mut data = note.data.clone();
            data["hashes"].as_array_mut().into_iter().for_each(|all| all.retain(|h| h.as_str() != hash.as_deref()));
            crate::project::atomic_write(&note.file, data.to_string().as_bytes())?;
        }
        let mut names: Vec<String> = Vec::new();
        for name in lines.iter().map(|l| &l.path).chain(damaged.iter().map(|d| if d.path.is_empty() { path } else { &d.path })).chain(noted.iter().map(|n| &n.path)) {
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
        for name in &names {
            let line = lines.iter().find(|l| l.path == *name);
            text.push_str(&format!("Taken out: {}\n", clean(name)));
            if let Some(from) = line.map(|l| &l.from).filter(|f| !f.is_empty()) {
                text.push_str(&format!("No longer named as what it rests on: {}\n", clean(&from.iter().map(|p| format!("[{p}]")).collect::<Vec<_>>().join(" "))));
            }
            let undo = line.map_or_else(|| format!("delphi library made {} --as <research|planning|work-output>", crate::capture::shell_quote(name)), |l| l.renew());
            text.push_str(&format!("To undo: `{}`\n", clean(&undo)));
        }
        if names.is_empty() {
            text.push_str(&format!("{} was not known as made with Delphi\n", clean(path)));
        }
        gone.extend(names);
    }
    let n = gone.len();
    if n > 0 {
        text.push_str("From now on this counts as written by someone else, and a finding can rest on it alone. Take a file out only on the operator's word.\n");
    }
    Ok(Outcome { code: 0, text, verdict: format!("{n} file{} taken out", if n == 1 { "" } else { "s" }), next: "such a file is a source like any other: read it with `delphi library read <path>` before a finding rests on it".into(), data: json!({"taken_out": n, "files": gone}), word: None, exact: false })
}

/// `library made` alone.
fn list(lib: &Library, id: &str, folder: &Path) -> Outcome {
    let made = match Made::whole(lib, id) {
        Ok(m) => m,
        Err(e) => return fail(2, e, "check the library folder's permissions"),
    };
    let mut files = Files { folder, all: None };
    let (mut text, mut data, mut notes) = (String::new(), Vec::new(), Vec::new());
    for tag in TAGS {
        for (i, line) in made.lines.iter().filter(|l| l.tag == tag).enumerate() {
            if i == 0 {
                text.push_str(&format!("{tag}\n"));
            }
            let by = [&line.day, &line.by].into_iter().filter(|s| !s.is_empty()).map(|s| clean(s)).collect::<Vec<_>>().join(", ");
            let from = if line.from.is_empty() { String::new() } else { format!("; rests on {}", clean(&line.from.join(", "))) };
            text.push_str(&format!("- {} ({by}{from})\n", line.said()));
            let name = clean(&line.path);
            let now = digits(&folder.join(&line.path));
            let state = match now {
                Some(h) if h == line.hash => "there",
                Some(_) => {
                    let renew = if line.from.is_empty() { String::new() } else { format!(", so what its line names no longer counts; renew it with `{}`", clean(&line.renew())) };
                    notes.push(format!("changed: {name}{renew}"));
                    "changed"
                }
                None => match files.with(&line.hash) {
                    at if at.is_empty() => {
                        notes.push(format!("gone: {name}"));
                        "gone"
                    }
                    at if at.len() == 1 => {
                        notes.push(format!("moved: {name} is now {}", clean(&at[0])));
                        "moved"
                    }
                    at => {
                        notes.push(format!("moved: {name} stands at {} places and none is chosen: {}", at.len(), clean(&at.join(", "))));
                        "moved"
                    }
                },
            };
            data.push(json!({"path": line.path, "tag": line.tag, "for": line.what, "day": line.day, "by": line.by, "from": line.from, "state": state}));
        }
    }
    let mut untagged = Vec::new();
    for note in &made.notes {
        let now = digits(&folder.join(&note.path));
        let held = |h: &str| made.lines.iter().any(|l| l.hash == h);
        if made.lines.iter().any(|l| l.path == note.path) || now.as_deref().is_some_and(held) {
            continue;
        }
        let at = match now {
            Some(_) => vec![note.path.clone()],
            None => {
                let mut found: Vec<String> = note.data["hashes"].as_array().into_iter().flatten().filter_map(Value::as_str).flat_map(|h| files.with(h)).collect();
                found.dedup();
                found
            }
        };
        // One that is not here may be on another branch or in another folder of the project, so its note stays.
        untagged.extend(at.into_iter().filter(|p| !digits(&folder.join(p)).as_deref().is_some_and(held)));
    }
    text.extend(notes.iter().map(|n| format!("{n}\n")));
    if !untagged.is_empty() {
        text.push_str(&format!("written by a session and in no list yet: {}\n", clean(&untagged.join(", "))));
    }
    if !made.damaged.is_empty() {
        let lines: Vec<String> = made.damaged.iter().map(|d| d.at.to_string()).collect();
        text.push_str(&format!("cannot be read as an entry: line {} of {}\n", lines.join(", "), path_of(lib, id).display()));
    }
    let n = made.lines.len();
    let next = if untagged.is_empty() { "say of a file that should stay what it is: `delphi library made <path> --as <tag>`".into() } else { format!("tag those that should stay: `delphi library made {} --as <research|planning|work-output>`", crate::capture::shell_quote(&untagged[0])) };
    Outcome { code: 0, text, verdict: format!("{n} file{} made with Delphi, {} with no tag", if n == 1 { "" } else { "s" }, untagged.len()), next, data: json!({"files": data, "untagged": untagged, "unreadable_lines": made.damaged.iter().map(|d| d.at).collect::<Vec<_>>()}), word: None, exact: false }
}

/// The lines of the index note, by tag (LIB-20).
pub(crate) fn index_lines(lib: &Library, section: &str, folder: &Path) -> Vec<String> {
    let made = Made::read(lib, section);
    if made.trouble.is_some() {
        return vec![format!("- none is shown: {FILE} cannot be read")];
    }
    let line = |l: &Line| format!("- {}: {}{}", l.tag, l.said(), if folder.join(&l.path).is_file() { "" } else { " (no longer at this path)" });
    TAGS.iter().flat_map(|tag| made.lines.iter().filter(move |l| l.tag == *tag)).map(line).collect()
}

/// The hook saw the host's own tool write `file`. A new document of the project is noted, and one noted before gets its new digits. The
/// host says that a file is new only where a probe record shows it (HOST-9): Claude Code and Copilot.
pub(crate) fn written(lib: &Library, place: &Place, file: &Path, input: &Value) -> Option<()> {
    let Place::Known { id, folder, .. } = place else { return None };
    let rel = library::path_in(folder, file)?;
    if lib.root.canonicalize().is_ok_and(|r| file.starts_with(r)) {
        return None;
    }
    let at = lib.root.join(WRITTEN).join(format!("{}.json", &sha256_hex(format!("{id}\0{rel}").as_bytes())[..DIGITS]));
    let new = || input["tool_response"]["type"] == "create" && meant_to_stay(folder, &rel);
    if !at.is_file() && !new() {
        return None;
    }
    crate::library_ignore::ensure(&lib.root).ok()?;
    // Two sessions may write one file, or `--not-ours` take it out meanwhile.
    let _hold = crate::wait::hold();
    let _lock = crate::capture::SourceLock::acquire(lib, &format!("made-{id}")).ok()?;
    let before: Option<Value> = std::fs::read(&at).ok().and_then(|b| serde_json::from_slice(&b).ok());
    let mut data = match before {
        Some(data) => data,
        None if new() => {
            json!({"project": id, "path": rel, "day": crate::decisions::today(), "hashes": [], "host": input["host"], "role": input["agent_type"]})
        }
        None => return None,
    };
    let hash = digits(file)?;
    let hashes = data["hashes"].as_array_mut()?;
    if hashes.iter().any(|h| *h == hash) {
        return None;
    }
    hashes.push(json!(hash));
    std::fs::create_dir_all(at.parent()?).ok()?;
    crate::project::atomic_write(&at, &serde_json::to_vec(&data).ok()?).ok()
}

/// Whether nobody keeps work in a folder: a hidden or a temporary one, or one that tools fill.
fn set_aside(dir: &Path) -> bool {
    let name = dir.file_name().unwrap_or_default().to_string_lossy();
    name.starts_with('.') || ASIDE.iter().any(|a| name.eq_ignore_ascii_case(a)) || (name == "target" && dir.with_file_name("Cargo.toml").is_file())
}

/// A document in the open: no code, nothing on the secret list, and nothing in a hidden or temporary folder or in one that tools fill.
fn meant_to_stay(folder: &Path, rel: &str) -> bool {
    let rel_path = Path::new(rel);
    let in_the_open = !rel.split('/').any(|part| part.starts_with('.')) && !rel_path.ancestors().skip(1).any(|dir| !dir.as_os_str().is_empty() && set_aside(&folder.join(dir)));
    ground::is_document(rel_path) && in_the_open && rel != crate::index_note::FILE && !delphi_guard::secret::secret_listed(rel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lib_29_the_projects_own_folder_may_have_any_name() {
        assert!(meant_to_stay(Path::new("/nowhere/tmp"), "memo.md") && meant_to_stay(Path::new("/nowhere/.notes"), "drafts/memo.md"));
        assert!(!meant_to_stay(Path::new("/nowhere/tmp"), "tmp/memo.md"));
    }

    #[test]
    fn lib_29_a_line_is_the_same_after_it_was_read() {
        let line = Line { path: "drafts/a|b.md".into(), tag: "research".into(), what: "the lag | the wall".into(), day: "2026-12-27".into(), by: "writer, claude-code".into(), hash: "0123456789abcdef".into(), from: vec!["s-tide".into(), "source: src/a.rs#L1-L2".into()] };
        assert_eq!(Line::parse(&line.text()), Some(line.clone()));
        let bare = Line { what: String::new(), by: String::new(), from: vec![], ..line };
        assert_eq!(Line::parse(&bare.text()), Some(bare));
        assert!(Line::parse("- a note of the operator").is_none() && Line::parse("- a.md | other | x | d | b | 0123456789abcdef").is_none());
    }
}
