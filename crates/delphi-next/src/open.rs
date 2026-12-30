//! What is open (`open.md`, LIB-23), and whether a decision was acted on (LIB-24).
//!
//! An entry is one line, `- O-4 (2026-12-20): <request> | stands: <where> (since <day>) | from: <pointer>`, and the lines indented under it.
//! A `|` inside a text is written `\|`. A closed entry has `closed:` in place of `stands:`, then what it was closed with. A save rewrites the
//! entry it changes, gives a line typed by hand the id it needs, and keeps every other byte, parts of a line it does not know among them.
//! The first piece of a line is always the request, whatever it opens with.

use crate::cli::{fail, Ctx, Outcome};
use crate::library::Library;
use crate::old_words::{self, Checkout, Stays};
use crate::project::Place;
use crate::question::{self, Question, Reply};
use crate::status::clean;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

pub const FILE: &str = "open.md";
const TEMPLATE: &str = "# Open list\n\nEach entry is one line that opens with `- `. You can edit this file by hand.\n\n## Next step\n\n## Owed to the operator\n\n## Waiting on the operator\n\n## Closed\n";
const KEYS: [&str; 12] = ["stands", "from", "gone", "closed", "told", "proof", "stays", "commit", "received_at", "received_by", "acted_on", "outcome"];
/// The registry is held by another session, or damaged.
pub(crate) const SETTLE: &str = "run the same command again; if it says the same, fix or restore `.local/projects.toml` in the library";
const RETRY: &str = "check the library folder and `open.md` in it, then run the same command again";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Next,
    Owed,
    Waiting,
    Closed,
}
use Part::{Closed, Next, Owed, Waiting};

impl Part {
    const ALL: [Part; 4] = [Next, Owed, Waiting, Closed];

    fn heading(self) -> &'static str {
        match self {
            Next => "## Next step",
            Owed => "## Owed to the operator",
            Waiting => "## Waiting on the operator",
            Closed => "## Closed",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Next => "next",
            Owed => "owed",
            Waiting => "waiting",
            Closed => "closed",
        }
    }

    fn said(self) -> &'static str {
        match self {
            Next => "the next step",
            Owed => "owed to the operator",
            Waiting => "waiting on the operator",
            Closed => "closed",
        }
    }

    /// The part a heading opens, by its first word. What stands under any other heading, or under none, is owed: it is never lost.
    fn under(line: &str) -> Part {
        let first = line.trim_start_matches('#').split_whitespace().next().unwrap_or("").to_lowercase();
        Part::ALL.into_iter().find(|p| p.key() == first).unwrap_or(Owed)
    }
}

// ---- one line ----

/// The pieces between the `|` signs that are not written `\|`.
fn pieces(line: &str) -> Vec<&str> {
    let (mut out, mut from) = (Vec::new(), 0);
    for (at, _) in line.match_indices('|') {
        if !line[..at].ends_with('\\') {
            out.push(&line[from..at]);
            from = at + 1;
        }
    }
    out.push(&line[from..]);
    out
}

/// A piece such as ` told: <text>`, when its key is one of [`KEYS`].
fn field(piece: &str) -> Option<(&str, String)> {
    let (key, value) = piece.trim().split_once(':')?;
    KEYS.contains(&key).then(|| (key, value.trim().replace("\\|", "|")))
}

fn with(line: &str, key: &str, value: &str) -> String {
    format!("{} | {key}: {}", line.trim_end(), value.replace('|', "\\|"))
}

fn without(line: &str, key: &str) -> String {
    pieces(line).into_iter().filter(|p| field(p).is_none_or(|(k, _)| k != key)).collect::<Vec<_>>().join("|").trim_end().to_string()
}

/// `<text> (since <day>)`, taken apart.
fn since(value: &str) -> (String, Option<String>) {
    let split = value.strip_suffix(')').and_then(|v| v.rsplit_once(" (since ")).filter(|(_, day)| crate::decisions::is_real_date(day));
    split.map_or((value.to_string(), None), |(text, day)| (text.to_string(), Some(day.to_string())))
}

#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub(crate) part: Part,
    pub(crate) id: Option<String>,
    day: Option<String>,
    pub(crate) request: String,
    fields: Vec<(String, String)>,
    /// The line as it stands, and the lines indented under it.
    line: String,
    more: Vec<String>,
    /// Its lines in the file.
    at: std::ops::Range<usize>,
}

/// The number in an id of this list.
fn number(id: &str) -> Option<u64> {
    id.strip_prefix("O-").filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))?.parse().ok()
}

/// `- O-4 (2026-12-20): rest`: its id, its day and the rest.
fn head(line: &str) -> (Option<&str>, Option<&str>, &str) {
    let mut rest = line.get(2..).unwrap_or("").trim_start();
    let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '-').unwrap_or(rest.len());
    let id = Some(&rest[..end]).filter(|id| number(id).is_some());
    if id.is_some() {
        rest = rest[end..].trim_start();
    }
    let dated = rest.strip_prefix('(').and_then(|r| r.split_once(')')).filter(|(day, _)| crate::decisions::is_real_date(day));
    if let Some((_, after)) = dated {
        rest = after;
    }
    if id.is_some() || dated.is_some() {
        rest = rest.trim_start().strip_prefix(':').unwrap_or(rest).trim_start();
    }
    (id, dated.map(|(day, _)| day), rest)
}

impl Entry {
    fn parse(part: Part, line: &str, more: Vec<String>, at: std::ops::Range<usize>) -> Entry {
        let (id, day, rest) = head(line);
        let all = pieces(rest);
        let request: Vec<&str> = all[..1].iter().chain(all[1..].iter().take_while(|p| field(p).is_none())).copied().collect();
        Entry {
            part,
            id: id.map(String::from),
            day: day.map(String::from),
            request: request.join("|").trim().replace("\\|", "|"),
            fields: all[1..].iter().filter_map(|p| field(p)).map(|(k, v)| (k.to_string(), v)).collect(),
            line: line.to_string(),
            more,
            at,
        }
    }

    fn all(&self, key: &str) -> Vec<&str> {
        self.fields.iter().filter(|(k, _)| k == key).map(|(_, v)| v.as_str()).collect()
    }

    fn one(&self, key: &str) -> Option<&str> {
        self.all(key).first().copied()
    }

    /// The question it asks (REV-7). One without an id cannot be answered yet: the next command that writes gives it one.
    fn ask(&self) -> Option<Question> {
        self.id.as_ref().and_then(|_| Question::of(&self.request, &self.more))
    }

    /// The part it is shown in: an open question waits for as long as no answer to it holds (or a `Ready for you` entry was marked `Later`), wherever its line stands.
    fn shown(&self) -> Part {
        self.shown_for(None)
    }

    fn shown_for(&self, live_hash: Option<&str>) -> Part {
        match self.part {
            Owed | Waiting => self.ask().map_or(self.part, |q| {
                let hash = live_hash.map_or_else(|| q.hash(), str::to_string);
                match q.holds_for(&hash) {
                    Some(g) if !q.is_later_pick(g.pick) => Owed,
                    _ => Waiting,
                }
            }),
            part => part,
        }
    }

    /// The decision of this project it comes from.
    fn decision(&self) -> Option<&str> {
        self.one("from").filter(|f| is_decision(f, 'D'))
    }

    /// How it was closed, the day apart: `standing`, `replaced by D-7`.
    fn closed_as(&self) -> &str {
        self.one("closed").and_then(|c| c.split_once(',')).map_or("", |(_, how)| how.trim())
    }

    /// The `given` answer number recorded when this entry was closed (`closed: ..., on answer <n>`).
    fn closed_given(&self) -> Option<u64> {
        self.closed_as().strip_prefix("on answer ")?.trim().parse().ok()
    }

    /// Build JSON for this entry, preserving the recorded `given` answer on closed entries even if images changed or were deleted later.
    fn closed_ask_json(&self, ask: &Question, base: &mut Value) {
        if self.part == Closed {
            if let Some(g) = self.closed_given().and_then(|n| ask.given.iter().find(|g| g.n == n)) {
                base["given"] = question::given_json(g);
                base["lapsed"] = json!(false);
            }
        }
    }

    fn json(&self, today: &str) -> Value {
        let (stands, since) = self.one("stands").map(since).unwrap_or_default();
        json!({
            "id": self.id,
            "part": self.shown().key(),
            "day": self.day,
            "age_days": age(self.day.as_deref(), today),
            "request": self.request,
            "stands": stands,
            "since": since,
            "from": self.one("from"),
            "gone": self.all("gone"),
            "closed": self.one("closed"),
            "told": self.one("told"),
            "proof": self.all("proof"),
            "stays": self.all("stays"),
            "commit": self.one("commit"),
            "received_at": self.one("received_at"),
            "received_by": self.one("received_by"),
            "acted_on": self.one("acted_on"),
            "outcome": self.one("outcome"),
            "more": self.more,
            "ask": self.ask().map(|q| q.json()),
        })
    }

    /// How `open list` prints it.
    fn text(&self, today: &str, live_hash: Option<&str>) -> String {
        let id = self.id.as_deref().unwrap_or("(no id yet: the next `open` command that writes gives it one)");
        let mut out = format!("- {id} ({}): {}\n", aged(self.day.as_deref(), today), clean(&self.request));
        for (key, value) in &self.fields {
            out.push_str(&format!("    {key}: {}\n", clean(value)));
        }
        out.extend(self.more.iter().map(|l| format!("{}\n", clean(l))));
        if let Some(q) = self.ask().filter(|_| self.part != Closed) {
            let hash = live_hash.map_or_else(|| q.hash(), str::to_string);
            out.push_str(&match q.holds_for(&hash) {
                Some(g) => format!("    hash: {hash}; what holds is `given {}`; closing it takes `--given {}`\n", g.n, g.n),
                None if q.lapsed_for(&hash) => format!("    hash: {hash}; the answer given before has lapsed: the question has changed since, so it waits again\n"),
                None => format!("    hash: {hash}\n"),
            });
        }
        out
    }
}

pub(crate) fn is_decision(id: &str, prefix: char) -> bool {
    id.strip_prefix(prefix).and_then(|r| r.strip_prefix('-')).is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// Days since 1970 (Howard Hinnant's `days_from_civil`).
fn day_number(day: &str) -> Option<i64> {
    let mut parts = day.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (parts.next()??, parts.next()??, parts.next()??);
    let y = if m <= 2 { y - 1 } else { y };
    let (era, of_era) = (y.div_euclid(400), y.rem_euclid(400));
    let of_year = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    Some(era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468)
}

fn age(day: Option<&str>, today: &str) -> Option<i64> {
    Some((day_number(today)? - day_number(day?)?).max(0))
}

fn age_text(day: Option<&str>, today: &str) -> String {
    match age(day, today) {
        None => "day unknown".into(),
        Some(0) => "today".into(),
        Some(1) => "1 day".into(),
        Some(n) => format!("{n} days"),
    }
}

/// The day and the age.
fn aged(day: Option<&str>, today: &str) -> String {
    day.map_or_else(|| "day unknown".into(), |d| format!("asked {d}, {}", age_text(day, today)))
}

/// Oldest first, ties broken by entry id number; what has no day comes last.
fn oldest_first(entries: &mut [Entry]) {
    entries.sort_by_key(|e| (e.day.is_none(), e.day.clone(), e.id.as_deref().and_then(number).unwrap_or(u64::MAX)));
}

/// Every answer the operator gave to a question in the list, as it was filed (REV-7, LIB-27).
pub(crate) fn answers(text: &str) -> Vec<crate::operators_words::Words> {
    let list = List { path: PathBuf::new(), before: None, lines: text.split('\n').map(String::from).collect() };
    let mut out = Vec::new();
    for e in list.entries() {
        let Some((q, id)) = e.ask().zip(e.id.as_deref()) else { continue };
        for (n, first, last) in question::answered(&e.more) {
            let Some(given) = q.given.iter().find(|g| g.n == n) else { continue };
            let then = match q.last() {
                Some(l) if l.n != n => Some(format!("{id} given {n} was followed by {id} given {}: it shows what was answered then.", l.n)),
                _ if q.holds_for(&q.hash()).is_none() => Some(format!("The question of {id} has changed since given {n}: it shows what was answered then.")),
                _ => None,
            };
            let say = given.pick.and_then(|p| q.answers.get(p.checked_sub(1)?)).map(|(say, _)| say.clone());
            let words = if given.words.trim().is_empty() { say.unwrap_or_default() } else { given.words.clone() };
            out.push(crate::operators_words::Words { id: Some(format!("{id} given {n}")), at: (e.at.start + 2 + first, e.at.start + 2 + last), words, then });
        }
    }
    out
}

// ---- the file ----

fn is_section(line: &str) -> bool {
    line.starts_with("# ") || line.starts_with("## ")
}

fn is_indented(line: &str) -> bool {
    line.starts_with([' ', '\t']) && !line.trim().is_empty()
}

#[derive(Debug, Clone)]
pub(crate) struct List {
    path: PathBuf,
    /// The file as it was, or `None` when there is none.
    before: Option<String>,
    lines: Vec<String>,
}

impl List {
    pub(crate) fn read(library_root: &Path, project_id: &str) -> Result<List, String> {
        let path = library_root.join("projects").join(project_id).join(FILE);
        let before = match std::fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(format!("cannot read {}: {e}", path.display())),
        };
        let text = before.as_deref().filter(|t| !t.trim().is_empty()).unwrap_or(TEMPLATE);
        Ok(List { lines: text.split('\n').map(String::from).collect(), path, before })
    }

    pub(crate) fn entries(&self) -> Vec<Entry> {
        let (mut out, mut part, mut i) = (Vec::new(), Owed, 0);
        while i < self.lines.len() {
            let line = self.lines[i].trim_end();
            if is_section(line) {
                part = Part::under(line);
            } else if line.starts_with("- ") || line.starts_with("* ") {
                let (mut end, mut j) = (i + 1, i + 1);
                while j < self.lines.len() && (is_indented(&self.lines[j]) || self.lines[j].trim().is_empty()) {
                    j += 1;
                    if is_indented(&self.lines[j - 1]) {
                        end = j;
                    }
                }
                out.push(Entry::parse(part, line, self.lines[i + 1..end].to_vec(), i..end));
                i = end;
                continue;
            }
            i += 1;
        }
        out
    }

    fn part(&self, part: Part) -> Vec<Entry> {
        let mut found: Vec<Entry> = self.entries().into_iter().filter(|e| e.shown() == part).collect();
        // The closed ones stand newest first, as they were closed.
        if part != Closed {
            oldest_first(&mut found);
        }
        found
    }

    /// The one entry with this id.
    fn find(&self, id: &str) -> Result<Entry, String> {
        let mut found: Vec<Entry> = self.entries().into_iter().filter(|e| e.id.as_deref() == Some(id)).collect();
        match found.len() {
            0 => Err(format!("no entry `{}` in the open list", clean(id))),
            1 => Ok(found.remove(0)),
            _ => Err(format!("more than one entry is called {id} in {}: give each its own id", self.path.display())),
        }
    }

    fn next_id(&self) -> String {
        format!("O-{}", self.entries().iter().filter_map(|e| number(e.id.as_deref()?)).max().unwrap_or(0) + 1)
    }

    /// Give a line typed by hand the id it is changed and closed by, and today as its day when it names none.
    fn name_all(&mut self, today: &str) {
        for e in self.entries().into_iter().filter(|e| e.id.is_none()) {
            let (_, day, rest) = head(&e.line);
            self.lines[e.at.start] = format!("- {} ({}): {rest}", self.next_id(), day.unwrap_or(today));
        }
    }

    fn insert(&mut self, part: Part, block: Vec<String>) {
        let headings: Vec<usize> = (0..self.lines.len()).filter(|i| is_section(&self.lines[*i])).collect();
        let named = |p: Part| headings.iter().copied().find(|i| Part::under(&self.lines[*i]) == p && self.lines[*i].to_lowercase().contains(p.key()));
        let at = if let Some(h) = named(part) {
            let end = headings.iter().copied().find(|i| *i > h).unwrap_or(self.lines.len());
            let last = self.entries().into_iter().map(|e| e.at.end).filter(|e| *e > h && *e <= end).max();
            // The newest closed one first, everything else in the order it was asked.
            last.filter(|_| part != Closed).unwrap_or(h + 1)
        } else if let Some(later) = Part::ALL.into_iter().skip_while(|p| *p != part).find_map(named) {
            self.lines.splice(later..later, [part.heading().to_string(), String::new()]);
            later + 1
        } else {
            let end = self.lines.len() - usize::from(self.lines.last().is_some_and(|l| l.is_empty()));
            self.lines.splice(end..end, [String::new(), part.heading().to_string()]);
            end + 2
        };
        self.lines.splice(at..at, block);
    }

    /// Put an entry, with its changed line, into a part.
    fn put(&mut self, entry: &Entry, part: Part, line: String) {
        if entry.part == part {
            self.lines[entry.at.start] = line;
            return;
        }
        let mut block: Vec<String> = self.lines.drain(entry.at.clone()).collect();
        block[0] = line;
        self.insert(part, block);
    }

    #[allow(clippy::too_many_arguments)]
    fn add(&mut self, part: Part, day: &str, request: &str, stands: &str, from: Option<&str>, gone: &[String]) -> Entry {
        let id = self.next_id();
        let mut line = with(&format!("- {id} ({day}): {}", request.trim().replace('|', "\\|")), "stands", &format!("{stands} (since {day})"));
        if let Some(from) = from {
            line = with(&line, "from", from);
        }
        for old in gone {
            line = with(&line, "gone", old);
        }
        self.insert(part, vec![line]);
        self.find(&id).expect("it was just added")
    }

    /// File answers under their questions, which are then owed: all of them, or none and why. True for one that was not there yet (REV-7).
    fn file(&mut self, replies: &[Reply], today: &str, project_root: &Path, reviews_root: Option<&Path>) -> Result<Vec<(Entry, bool)>, String> {
        // Use the exact same page-wide 10 MiB cap and entry order as `page_data` and `open list`.
        let dash_entries = dashboard_entries(self);
        let (resolved_map, _) = resolve_entries(&dash_entries, project_root, reviews_root, false);
        let taken: Vec<Result<bool, String>> = replies
            .iter()
            .map(|r| {
                let entry = self.find(&r.id)?;
                if entry.part == Closed {
                    return Err(format!("{} is closed", r.id));
                }
                let q = entry.ask().ok_or_else(|| format!("{} asks no question that can be answered here", r.id))?;
                let current_hash = resolved_map
                    .get(r.id.as_str())
                    .map(|(h, _)| h.clone())
                    .unwrap_or_else(|| q.hash());
                q.takes_for(r, &current_hash).map_err(|e| format!("{} {e}", r.id))
            })
            .collect();
        let faults: Vec<&str> = taken.iter().filter_map(|t| t.as_ref().err().map(String::as_str)).collect();
        if !faults.is_empty() {
            return Err(faults.join("; "));
        }
        let mut out = Vec::new();
        for (r, new) in replies.iter().zip(taken.into_iter().flatten()) {
            if new {
                let entry = self.find(&r.id)?;
                let lines = entry.ask().map(|q| q.given_lines(r)).unwrap_or_default();
                self.lines.splice(entry.at.end..entry.at.end, lines);
                let entry = self.find(&r.id)?;
                let is_later = entry.ask().is_some_and(|q| q.is_later_pick(r.pick));
                let (to_part, stands) = if is_later { (Waiting, "later") } else { (Owed, "answered") };
                self.put(&entry, to_part, with(&without(&entry.line, "stands"), "stands", &format!("{stands} (since {today})")));
            }
            out.push((self.find(&r.id)?, new));
        }
        Ok(out)
    }

    /// Close an entry; `how` says as what, when it was not simply done.
    fn close(&mut self, entry: &Entry, today: &str, how: &str, kept: &[(&str, String)]) {
        let mut line = with(&without(&entry.line, "stands"), "closed", &if how.is_empty() { today.to_string() } else { format!("{today}, {how}") });
        for (key, value) in kept {
            line = with(&line, key, value);
        }
        self.put(entry, Closed, line);
    }

    #[cfg(test)]
    pub(crate) fn move_to(&mut self, path: PathBuf) {
        self.path = path;
    }

    /// Whether the file can take a new text; one the operator made read-only is theirs to keep.
    fn writable(&self) -> Result<(), String> {
        match std::fs::metadata(&self.path) {
            Ok(m) if m.permissions().readonly() => Err(format!("cannot write {}: it is read-only", self.path.display())),
            _ => Ok(()),
        }
    }

    pub(crate) fn save(&self) -> Result<(), String> {
        self.writable()?;
        // An editor takes no lock: what the operator saved while this command ran is not written over.
        if std::fs::read_to_string(&self.path).ok() != self.before {
            return Err(format!("{} was changed by hand while this ran", self.path.display()));
        }
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        crate::project::atomic_write(&self.path, self.lines.join("\n").as_bytes())
    }
}

// ---- decisions (LIB-24) ----

/// What `decision save` was told about the work a decision asks for.
#[derive(Debug, Clone, Default)]
pub struct Work<'a> {
    pub standing: bool,
    pub parts: &'a [String],
    pub gone: &'a [String],
}

impl Work<'_> {
    /// The parts, each on one line, or why these flags do not go together. It writes nothing.
    pub(crate) fn check(&self, everywhere: bool) -> Result<Vec<String>, String> {
        if everywhere && !self.parts.is_empty() {
            return Err("a decision for every project is standing, so it takes no `--do`. Note work it asks for in one project there, with `delphi open add '<request>'`".into());
        }
        if self.standing && !self.parts.is_empty() {
            return Err("`--standing` is for a decision that asks for nothing to be made, `--do` for what it asks for: give one of them".into());
        }
        if !self.gone.is_empty() && (everywhere || self.standing || self.parts.len() > 1) {
            return Err("`--gone` belongs to one open entry, so a save takes it only when it makes exactly one. For several parts, leave it out here and add each part with `delphi open add '<part>' --from <id> --gone '<old words>'`".into());
        }
        old_words_given(self.gone)?;
        self.parts.iter().map(|p| crate::decisions::one_line(p, "the text after `--do`")).collect()
    }
}

fn old_words_given(gone: &[String]) -> Result<(), String> {
    for old in gone {
        if crate::decisions::one_line(old, "`--gone`").is_err() || old_words::words(old).is_empty() {
            return Err("`--gone` takes the old words that must no longer stand anywhere".into());
        }
    }
    Ok(())
}

/// What a new decision changes in the list, worked out and not yet written.
pub(crate) struct Followed {
    pub(crate) list: List,
    pub(crate) made: Vec<Entry>,
    /// The entries of the decision it replaces that were still open.
    pub(crate) closed: Vec<Entry>,
}

/// The entries of a new decision, and the open ones of the decision it replaces closed. The caller holds the lock.
#[allow(clippy::too_many_arguments)]
pub(crate) fn follow(library_root: &Path, project_id: &str, decision: &str, day: &str, words: &str, replaces: Option<&str>, work: &Work, parts: &[String]) -> Result<Followed, String> {
    let today = crate::decisions::today();
    let mut list = List::read(library_root, project_id)?;
    list.writable()?;
    list.name_all(&today);
    let closed: Vec<Entry> = list.entries().into_iter().filter(|e| e.part != Closed && replaces.is_some() && e.decision() == replaces).collect();
    for old in &closed {
        let now = list.entries().into_iter().find(|e| e.id == old.id && e.part != Closed && e.decision() == replaces).expect("it is open");
        list.close(&now, &today, &format!("replaced by {decision}"), &[]);
    }
    let whole = [words.to_string()];
    let made = if parts.is_empty() { &whole } else { parts }.iter().map(|part| {
        let entry = list.add(Owed, day, part, "not begun", Some(decision), work.gone);
        if work.standing {
            list.close(&entry, &today, "standing", &[]);
        }
        entry
    });
    let made = made.collect();
    Ok(Followed { list, made, closed })
}

/// What `decision save` says of the list, after its first line.
pub(crate) fn saved_text(saved: &crate::decisions::Saved, no_parts_given: bool) -> String {
    let row = |e: &Entry| format!("- {}: {}\n", e.id.as_deref().unwrap_or("(no id)"), clean(&e.request));
    let mut text = String::new();
    if !saved.closed.is_empty() {
        text.push_str(&format!("Closed with the decision it replaces. What still holds, add again with `delphi open add '<request>' --from {}`:\n", saved.id));
        text.extend(saved.closed.iter().map(row));
    }
    if saved.state == "open" {
        text.push_str("Now in the open list:\n");
        text.extend(saved.made.iter().map(row));
        if let (true, [only]) = (no_parts_given, saved.made.as_slice()) {
            if !only.all("gone").is_empty() {
                return text;
            }
            text.push_str(&format!("If it asks for nothing to be made: `delphi open close {} --standing`\n", only.id.as_deref().unwrap_or("<id>")));
        }
    }
    text
}

/// How many decisions in force stand in each state, worked out from the entries (LIB-24).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct States {
    open: usize,
    done: usize,
    standing: usize,
    none: usize,
}

pub(crate) struct Summary {
    path: PathBuf,
    next: Vec<Entry>,
    owed: Vec<Entry>,
    waiting: Vec<Entry>,
    states: States,
    /// The decisions of the project without an entry: their id, and their words.
    no_state: Vec<(Option<String>, String)>,
    /// Live image hashes and resolved image metadata keyed by entry id.
    live: std::collections::HashMap<String, (String, Vec<crate::images::ResolvedImage>)>,
}

pub(crate) fn summary(library_root: &Path, project_id: &str, folder: Option<&Path>) -> Result<Summary, String> {
    summary_with(library_root, project_id, folder, crate::decisions::list_in_force)
}

/// The same for a session's start, where decisions that cannot be read are said by the block that holds them and take nothing with them.
pub(crate) fn start_summary(library_root: &Path, project_id: &str, folder: Option<&Path>) -> Result<Summary, String> {
    summary_with(library_root, project_id, folder, |path| Ok(crate::decisions::list_in_force(path).unwrap_or_default()))
}

fn summary_with(library_root: &Path, project_id: &str, folder: Option<&Path>, in_force: impl Fn(&Path) -> Result<Vec<crate::decisions::Entry>, String>) -> Result<Summary, String> {
    let list = List::read(library_root, project_id)?;
    // One for every project is standing.
    let mut states = States { standing: in_force(&crate::decisions::everywhere_path(library_root))?.len(), ..Default::default() };
    let mut no_state = Vec::new();
    let entries = list.entries();
    for d in in_force(&crate::decisions::project_path(library_root, project_id))? {
        let of: Vec<&Entry> = entries.iter().filter(|e| d.id.is_some() && e.decision() == d.id.as_deref() && !e.closed_as().starts_with("replaced")).collect();
        if of.iter().any(|e| e.part != Closed) {
            states.open += 1;
        } else if of.iter().any(|e| e.closed_as() == "standing") {
            states.standing += 1;
        } else if !of.is_empty() {
            states.done += 1;
        } else {
            states.none += 1;
            no_state.push((d.id, crate::decisions::words(&d.line)));
        }
    }
    let live = folder
        .map(|folder| {
            let reviews = library_root.join("projects").join(project_id).join(crate::review::FOLDER);
            let dash = dashboard_entries(&list);
            resolve_entries(&dash, folder, Some(&reviews), false).0
        })
        .unwrap_or_default();
    let live_hash_of = |e: &Entry| e.id.as_deref().and_then(|eid| live.get(eid)).map(|(h, _)| h.as_str());
    let mut next: Vec<Entry> = entries.iter().filter(|e| e.shown_for(live_hash_of(e)) == Next).cloned().collect();
    let mut owed: Vec<Entry> = entries.iter().filter(|e| e.shown_for(live_hash_of(e)) == Owed).cloned().collect();
    let mut waiting: Vec<Entry> = entries.iter().filter(|e| e.shown_for(live_hash_of(e)) == Waiting).cloned().collect();
    oldest_first(&mut next);
    oldest_first(&mut owed);
    oldest_first(&mut waiting);
    Ok(Summary { path: list.path.clone(), next, owed, waiting, states, no_state, live })
}

impl Summary {
    /// The lines of `status` (HOST-13).
    pub(crate) fn status_text(&self, limits: crate::status::Limits) -> String {
        let today = crate::decisions::today();
        let row = |e: &Entry| crate::status::cut(&clean(&e.request), limits.bytes);
        let mut out = match self.next.as_slice() {
            [] => "next step: none\n".to_string(),
            steps => steps.iter().take(limits.entries).map(|e| format!("next step ({}): {}\n", age_text(e.day.as_deref(), &today), row(e))).collect(),
        };
        for (part, entries) in [(Owed, &self.owed), (Waiting, &self.waiting)] {
            out.push_str(&format!("{}: {}\n", part.said(), entries.len()));
            for e in entries.iter().take(limits.entries) {
                out.push_str(&format!("  - {} ({}): {}\n", e.id.as_deref().unwrap_or("(no id)"), age_text(e.day.as_deref(), &today), row(e)));
            }
            if entries.len() > limits.entries {
                out.push_str(&format!("  ({} more left out)\n", entries.len() - limits.entries));
            }
        }
        let s = &self.states;
        out.push_str(&format!("decisions in force: {} open, {} done, {} standing, {} without a state\n", s.open, s.done, s.standing, s.none));
        out
    }

    pub(crate) fn status_json(&self, limit: usize) -> Value {
        let today = crate::decisions::today();
        let entry_json = |e: &Entry| {
            let mut v = e.json(&today);
            if let (Some(q), Some((live_hash, resolved_imgs))) = (e.ask(), e.id.as_deref().and_then(|eid| self.live.get(eid))) {
                v["part"] = json!(e.shown_for(Some(live_hash)).key());
                v["ask"] = q.json_with_hash_and_images(live_hash, Some(resolved_imgs));
            }
            v
        };
        let part = |entries: &[Entry]| json!({"count": entries.len(), "entries": entries.iter().take(limit).map(entry_json).collect::<Vec<_>>(), "left_out": entries.len().saturating_sub(limit)});
        let s = &self.states;
        json!({
            "next": self.next.iter().take(limit).map(entry_json).collect::<Vec<_>>(),
            "owed": part(&self.owed),
            "waiting": part(&self.waiting),
            "decision_states": {"open": s.open, "done": s.done, "standing": s.standing, "none": s.none},
        })
    }

    /// The session-start lines (HOST-15), at most three and [`MAX_START_CHARS`]; `None` when nothing is open and every decision has a state.
    pub(crate) fn start_text(&self) -> Option<String> {
        if self.next.is_empty() && self.owed.is_empty() && self.waiting.is_empty() && self.no_state.is_empty() {
            return None;
        }
        // The longest cut of the entries with which the whole still fits.
        (0..=MAX_START_CHARS).rev().map(|longest| self.start_lines(longest)).find(|text| text.chars().count() <= MAX_START_CHARS)
    }

    fn start_lines(&self, longest: usize) -> String {
        let today = crate::decisions::today();
        let one = |e: &Entry| {
            let request = clean(&e.request);
            let short = if request.chars().count() > longest { request.chars().take(longest.saturating_sub(1)).chain(['…']).collect() } else { request };
            format!("({}): {short}", age_text(e.day.as_deref(), &today))
        };
        let part = |part: Part, entries: &[Entry], no_state: usize| {
            let (n, decided) = (entries.len(), entries.iter().filter(|e| e.decision().is_some()).count());
            let mut line = format!("{}{}: {n}", part.said()[..1].to_uppercase(), &part.said()[1..]);
            if decided > 0 {
                line.push_str(&format!(", {decided} of them from decisions"));
            }
            if no_state > 0 {
                line.push_str(&format!("; {no_state} {} no state", if no_state == 1 { "decision has" } else { "decisions have" }));
            }
            line.push('.');
            match entries {
                [] => {}
                [only] => line.push_str(&format!(" It is {}", one(only))),
                [first, .., last] => line.push_str(&format!(" Oldest {}; newest {}", one(first), one(last))),
            }
            line
        };
        let mut lines = Vec::new();
        if let Some(step) = self.next.first() {
            lines.push(format!("Next step {}", one(step)));
        }
        if !self.owed.is_empty() || !self.no_state.is_empty() {
            lines.push(part(Owed, &self.owed, self.no_state.len()));
        }
        if !self.waiting.is_empty() {
            lines.push(part(Waiting, &self.waiting, 0));
        }
        lines.join("\n") + " [all of it: `delphi open list`]"
    }
}

/// What a session is told of a list that cannot be read: silence would read as "nothing is owed".
pub(crate) fn unread_text(why: &str) -> String {
    let why: String = clean(why).chars().take(MAX_START_CHARS - 100).collect();
    format!("The open list could not be read ({why}); tell the operator before you go on.")
}

/// The most characters the open list takes at a session's start (HOST-15).
pub(crate) const MAX_START_CHARS: usize = 700;

// ---- a worker's call (LIB-23) ----

/// Why a worker's shell command may not run: only the root session writes the list, and a decision's save writes it too.
pub(crate) fn refuse_worker(command: &str) -> Option<&'static str> {
    if !command.contains("delphi") {
        return None;
    }
    let writes = |words: Vec<String>| {
        let (name, ctx) = crate::cli::parse_args(crate::pushed::delphi_call(&words)?).ok()?;
        if ctx.help {
            return None;
        }
        match (name.as_str(), ctx.args.first().map(String::as_str)) {
            ("open", Some("list")) => None,
            ("open", _) => Some("delphi open: denied: only the root session writes the open list. Give the request or result back in your report\n"),
            ("spec", Some("review")) if ctx.answers.is_some() || ctx.wait.is_some() => Some("delphi spec review: denied: only the root session files the operator's answers. Give the page's path back in your report\n"),
            ("library", Some("relied-on")) if ctx.rely.is_some() || ctx.refuse.is_some() => Some("delphi library relied-on: denied: only the root session writes the operator's answer on a site. Give it back in your report\n"),
            ("decision", Some("save")) => Some("delphi decision save: denied: only the root session saves the operator's decisions. Give the words back in your report\n"),
            _ => None,
        }
    };
    crate::pushed::commands(command).into_iter().find_map(writes)
}

// ---- the commands ----

/// CLI handler for `delphi open add|state|answer|close|next|list`.
pub fn run(ctx: &Ctx) -> Outcome {
    let run = match ctx.args.first().map(String::as_str) {
        Some("add") if ctx.ask.is_some() => ask,
        Some("add") => add,
        Some("answer") => answer,
        Some("state") => state,
        Some("close") => close,
        Some("next") => next,
        Some("list") => list,
        _ => return fail(2, "unknown open command", "run `delphi open list`, or `delphi help open` for the others"),
    };
    let here = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let (library, place) = match crate::cli::library_and_place(ctx, &here) {
        Ok(pair) => pair,
        Err(e) => return fail(2, e, "configure the library or fix `.local/projects.toml`"),
    };
    let Place::Known { id, folder, .. } = &place else {
        return fail(2, format!("{}. There is no open list here", place.status_line()), place.next());
    };
    let at = At { library: &library, place: &place, id, folder, here: &here, today: crate::decisions::today() };
    let mut out = run(ctx, &at).unwrap_or_else(|refused| *refused);
    if out.code == 0 && ctx.args[0] != "list" {
        // The dashboard is a copy; the next `open list` makes one that is behind again.
        if let (Err(e), true) = (crate::review::refresh(ctx, &library, &place, false), ctx.ask.is_some()) {
            out.text.push_str(&format!("the operator dashboard was not made: {e}\n"));
        }
    }
    out
}

fn reviews_root(library: &Library, project_id: &str) -> PathBuf {
    library.root.join("projects").join(project_id).join(crate::review::FOLDER)
}

/// Resolve live image hashes for all entries that hold questions, in dashboard order, returning `(entry_id -> (live_hash, resolved_images), total_bytes)`.
fn resolve_entries(
    entries: &[Entry],
    folder: &Path,
    reviews: Option<&Path>,
    include_data: bool,
) -> (std::collections::HashMap<String, (String, Vec<crate::images::ResolvedImage>)>, usize) {
    let mut map = std::collections::HashMap::new();
    let mut total_bytes = 0usize;
    for e in entries {
        let (Some(id), Some(q)) = (e.id.as_deref(), e.ask()) else { continue };
        if q.images.is_empty() {
            map.insert(id.to_string(), (q.hash(), Vec::new()));
            continue;
        }
        let resolved = crate::images::resolve_question_images(&q.images, folder, reviews, &mut total_bytes, include_data);
        let h = q.hash_with_resolved(&resolved);
        map.insert(id.to_string(), (h, resolved));
    }
    (map, total_bytes)
}

/// Order entries stably for page-wide 10 MiB resolution: Waiting entries and Owed entries with ask in oldest-first / id order, then Closed entries with ask.
fn dashboard_entries(list: &List) -> Vec<Entry> {
    let all = list.entries();
    let mut open: Vec<Entry> = all.iter().filter(|e| matches!(e.part, Waiting) || (matches!(e.part, Owed) && e.ask().is_some())).cloned().collect();
    oldest_first(&mut open);
    let closed: Vec<Entry> = all.into_iter().filter(|e| e.part == Closed && e.ask().is_some()).collect();
    open.extend(closed);
    open
}

fn page_mark_from(
    library: &Library,
    open: Option<&str>,
    resolved: &std::collections::HashMap<String, (String, Vec<crate::images::ResolvedImage>)>,
) -> String {
    let mut pairs: Vec<(&str, Vec<&str>)> = resolved
        .iter()
        .filter(|(_, (_, imgs))| !imgs.is_empty())
        .map(|(eid, (_, imgs))| (eid.as_str(), imgs.iter().map(|i| i.sha256.as_str()).collect()))
        .collect();
    pairs.sort_by_key(|(eid, _)| *eid);
    let held = |file: &str| std::fs::read(library.root.join(file)).map_or_else(|e| e.kind().to_string(), |b| crate::library::sha256_hex(&b));
    let (relied, older) = (held(crate::relied_on::OWN), held(crate::relied_on::OLDER));
    crate::library::sha256_hex(json!([env!("CARGO_PKG_VERSION"), open, json!(pairs), relied, older]).to_string().as_bytes())[..16].into()
}

/// The mark of the lists the Decisions page is made from: the open list, live image hashes, that of who the operator relies on, and the older one of blocked sites.
pub(crate) fn page_mark(library: &Library, place: &Place) -> Result<String, String> {
    if let Place::Known { id, folder, .. } = place {
        let list = List::read(&library.root, id)?;
        let entries = dashboard_entries(&list);
        let reviews = reviews_root(library, id);
        let (resolved, _) = resolve_entries(&entries, folder, Some(&reviews), false);
        Ok(page_mark_from(library, list.before.as_deref(), &resolved))
    } else {
        Ok(page_mark_from(library, None, &std::collections::HashMap::new()))
    }
}

/// What the Decisions page shows (REV-7): what waits on the operator, then the questions they answered and those that are closed; and the
/// mark of the list it was made from. Every image is validated, hashed and base64-embedded from a single read; invalid/missing/overgrown
/// images become visible `missing` placeholders with `sha256: "missing"` and never block page generation or `--wait` filing.
pub(crate) fn page_data(library: &Library, place: &Place) -> Result<(String, Value), String> {
    let Place::Known { id, folder, .. } = place else {
        return Ok((page_mark_from(library, None, &std::collections::HashMap::new()), json!([])));
    };
    let list = List::read(&library.root, id)?;
    let entries = dashboard_entries(&list);
    let reviews = reviews_root(library, id);
    let (resolved_map, _) = resolve_entries(&entries, folder, Some(&reviews), true);
    let mark = page_mark_from(library, list.before.as_deref(), &resolved_map);
    let shown = entries.iter().map(|e| {
        let ask = e.ask();
        let mut v = match (ask.as_ref(), e.id.as_deref().and_then(|eid| resolved_map.get(eid))) {
            (Some(q), Some((live_hash, resolved_imgs))) => q.json_with_hash_and_images(live_hash, Some(resolved_imgs)),
            (Some(q), None) => q.json(),
            (None, _) => json!({"title": e.request}),
        };
        if let Some(q) = ask.as_ref() {
            e.closed_ask_json(q, &mut v);
        }
        let more = json!({
            "id": e.id, "day": e.day, "closed": e.part == Closed, "told": e.one("told"), "from": e.one("from"), "stands": e.one("stands").map(|s| since(s).0),
            "received_at": e.one("received_at"), "received_by": e.one("received_by"), "acted_on": e.one("acted_on"), "outcome": e.one("outcome"),
            "proof": e.one("proof"),
            "link": ask.and_then(|q| question::link(q.page.as_deref()?, folder)),
        });
        v.as_object_mut().zip(more.as_object()).into_iter().for_each(|(v, more)| v.extend(more.clone()));
        v
    });
    Ok((mark, shown.collect()))
}

/// File the answers in a text from the Decisions page, copied or submitted: what was filed, or nothing and why (REV-6, REV-7).
pub(crate) fn file_text(library: &Library, place: &Place, here: &Path, text: &str) -> Result<String, Box<Outcome>> {
    let refused = |why: String| Box::new(fail(1, format!("{why}; nothing was filed"), "run `delphi open list` for the questions as they stand; a page that shows older ones has to be reloaded"));
    let Place::Known { id, folder, .. } = place else { return Err(refused("the text is from a Decisions page, and there is no project here".into())) };
    let replies = question::replies(text, id).map_err(refused)?;
    let at = At { library, place, id, folder, here, today: crate::decisions::today() };
    let reviews = reviews_root(library, id);
    let filed = at.change(|list| list.file(&replies, &at.today, folder, Some(&reviews)).map_err(refused))?;
    Ok(replies.iter().zip(&filed).map(|(r, (e, new))| filed_text(r, e, *new)).collect())
}

fn filed_text(r: &Reply, entry: &Entry, new: bool) -> String {
    let pick = r.pick.and_then(|p| Some((p, entry.ask()?.answers.get(p - 1)?.0.clone()))).map_or("own words".into(), |(p, say)| format!("answer {p}, {say}"));
    let words: String = r.words.lines().map(|l| format!("  > {}\n", clean(l))).collect();
    format!("{} ({}): {}{}\n{words}", r.id, clean(&entry.request), clean(&pick), if new { "" } else { "; it was filed already" })
}

struct At<'a> {
    library: &'a Library,
    place: &'a Place,
    id: &'a str,
    /// The project's folder, and the one the command runs in, which may be another worktree of it.
    folder: &'a Path,
    here: &'a Path,
    today: String,
}

type Refused = Box<Outcome>;

fn no(detail: impl Into<String>, next: impl Into<String>) -> Refused {
    Box::new(fail(2, detail, next))
}

impl At<'_> {
    fn read(&self) -> Result<List, Refused> {
        List::read(&self.library.root, self.id).map_err(|e| no(e, RETRY))
    }

    /// Change the list under the lock that every save takes; a refusal writes nothing.
    fn change<T>(&self, change: impl FnOnce(&mut List) -> Result<T, Refused>) -> Result<T, Refused> {
        let root = &self.library.root;
        crate::library_ignore::ensure(root).map_err(|e| no(format!("cannot prepare library {}: {e}", root.display()), RETRY))?;
        // Before the write: an error after it would have an agent run the command again and add its entry twice.
        crate::project::settle(root, self.place).map_err(|e| no(format!("{e}; nothing was changed"), SETTLE))?;
        let _lock = crate::decisions::lock(root, "waiting for another session to finish with the open list").map_err(|e| no(e, "run the same command again"))?;
        let mut list = self.read()?;
        list.name_all(&self.today);
        let done = change(&mut list)?;
        list.save().map_err(|e| no(format!("{e}; nothing was changed"), RETRY))?;
        Ok(done)
    }

    fn done(&self, text: String, verdict: String, next: impl Into<String>, entry: &Entry) -> Outcome {
        Outcome { code: 0, text, verdict, next: next.into(), data: entry.json(&self.today), word: None, exact: false }
    }
}

/// The one text a command takes, given as an argument or, as `-`, on standard input.
fn text_arg(ctx: &Ctx, at: usize, what: &str, usage: &str) -> Result<String, Refused> {
    let help = || format!("run `delphi open {usage}`, or give `-` and the text on standard input");
    if ctx.args.len() != at + 1 {
        return Err(no(format!("give {what} as one text"), help()));
    }
    let raw = if ctx.args[at] == "-" { crate::decisions::read_stdin_bounded("entry").map_err(|e| no(e, help()))? } else { ctx.args[at].clone() };
    crate::decisions::one_line(&raw, what).map(|t| t.trim().to_string()).map_err(|e| no(e, help()))
}

fn one_part(ctx: &Ctx) -> Result<Option<Part>, Refused> {
    match (ctx.waiting, ctx.owed) {
        (true, true) => Err(no("give `--waiting` or `--owed`, not both", "waiting is on the operator, owed is to them")),
        (true, _) => Ok(Some(Waiting)),
        (_, true) => Ok(Some(Owed)),
        _ => Ok(None),
    }
}

fn add(ctx: &Ctx, at: &At) -> Result<Outcome, Refused> {
    let request = text_arg(ctx, 1, "the request", "add '<request>'")?;
    let part = one_part(ctx)?.unwrap_or(Owed);
    let day = match ctx.asked.as_deref() {
        None => at.today.as_str(),
        Some(d) if crate::decisions::is_real_date(d) && d <= at.today.as_str() => d,
        Some(_) => return Err(no("`--asked` takes the day it was asked, as YYYY-MM-DD, no later than today", "leave it out for something asked today")),
    };
    old_words_given(&ctx.gone).map_err(|e| no(e, "give them as `--gone '<old words>'`"))?;
    let from = ctx.from.as_deref().map(|f| crate::decisions::one_line(f, "`--from`").map(|f| f.trim().to_string())).transpose().map_err(|e| no(e, "leave it out when there is nothing to point to"))?;
    let entry = at.change(|list| {
        // Under the lock, so that no save replaces the decision in between.
        if let Some(id) = from.as_deref().filter(|f| is_decision(f, 'D')) {
            let path = crate::decisions::project_path(&at.library.root, at.id);
            let held = crate::decisions::list_in_force(&path).map_err(|e| no(e, "fix or restore `decisions.md`"))?;
            if !held.iter().any(|d| d.id.as_deref() == Some(id)) {
                return Err(no(format!("{id} is not in force in this project"), "run `delphi decision list` for the id of the one that holds now"));
            }
        }
        Ok(list.add(part, day, &request, if part == Waiting { "asked" } else { "not begun" }, from.as_deref(), &ctx.gone))
    })?;
    let id = entry.id.clone().unwrap_or_default();
    let text = format!("Added {id}, {}: {} (asked {day})\n", part.said(), clean(&request));
    let next = if entry.decision().is_some() { format!("when it is done, run `delphi open close {id} --told '<result>' --proof '<pointer>'`") } else { format!("when it is done and the operator was told, run `delphi open close {id} --told '<result>'`") };
    Ok(at.done(text, format!("added {id}"), next, &entry))
}

/// `open add --ask <file>`: questions, all of them or none (REV-7).
fn ask(ctx: &Ctx, at: &At) -> Result<Outcome, Refused> {
    if ctx.args.len() > 1 || ctx.owed || ctx.from.is_some() || ctx.asked.is_some() || !ctx.gone.is_empty() {
        return Err(no("`--ask` takes a file and no words or other options: each question says its own", "run `delphi open add --ask <file>`"));
    }
    let next = "correct the file, then run the same command again; `delphi skill show operator-dashboard` shows its form";
    let file = ctx.ask.as_deref().unwrap_or_default();
    let text = std::fs::read_to_string(file).map_err(|e| no(format!("cannot read {}: {e}; nothing was added", clean(file)), next))?;
    let reviews = reviews_root(at.library, at.id);
    // Check existing page-wide image bytes inside the write lock so concurrent `open add --ask` calls cannot exceed 10 MiB.
    let made = at.change(|list| {
        let existing_entries = dashboard_entries(list);
        let (_, existing_image_bytes) = resolve_entries(&existing_entries, at.folder, Some(&reviews), false);
        let questions = question::asked(&text, at.folder, Some(&reviews), existing_image_bytes, &at.today)
            .map_err(|e| Box::new(fail(1, format!("{}; nothing was added", clean(&e)), next)))?;
        let mut made = Vec::new();
        for (q, day) in &questions {
            let entry = list.add(Waiting, day, &q.title, "asked", None, &[]);
            list.lines.splice(entry.at.end..entry.at.end, q.lines());
            made.push(list.find(entry.id.as_deref().unwrap_or_default()).map_err(|e| no(e, RETRY))?);
        }
        Ok(made)
    })?;
    let text = made.iter().map(|e| format!("Added {}, waiting on the operator: {}\n", e.id.as_deref().unwrap_or_default(), clean(&e.request))).collect();
    let verdict = format!("{} question{} added", made.len(), if made.len() == 1 { "" } else { "s" });
    let data = json!({"added": made.iter().map(|e| e.json(&at.today)).collect::<Vec<_>>()});
    Ok(Outcome { code: 0, text, verdict, next: "tell the operator in one line, then run `delphi spec review --wait` in the background where your host can".into(), data, ..Default::default() })
}

/// `open answer`: what the operator said in the session, filed as an answer from the page is (REV-7).
fn answer(ctx: &Ctx, at: &At) -> Result<Outcome, Refused> {
    let usage = "run `delphi open answer <id> --hash <as open list shows it> [--pick <n>] ['<words>']`, or give `-` and the words on standard input";
    let (id, words) = match ctx.args.as_slice() {
        [_, id] => (id, String::new()),
        [_, id, w] if w == "-" => (id, crate::decisions::read_stdin_bounded("answer").map_err(|e| no(e, usage))?),
        [_, id, w] => (id, w.clone()),
        _ => return Err(no("give the id of one question, and the operator's words as one text", usage)),
    };
    let Some(hash) = ctx.hash.clone() else { return Err(no("no `--hash` given: it shows that the answer is to the question as it stands", usage)) };
    let reply = Reply { id: id.clone(), hash, time: question::now(), pick: ctx.pick, words: words.replace("\r\n", "\n").trim().to_string() };
    let reviews = reviews_root(at.library, at.id);
    let filed = at.change(|list| list.file(std::slice::from_ref(&reply), &at.today, at.folder, Some(&reviews)).map_err(|e| no(format!("{e}; nothing was filed"), "run `delphi open list` for the question as it stands")))?;
    let (entry, new) = &filed[0];
    let n = entry.ask().and_then(|q| Some(q.holds_for(&reply.hash)?.n)).unwrap_or_default();
    Ok(at.done(filed_text(&reply, entry, *new), format!("answer {n} to {id} filed"), format!("say in one line how you read it; when it is done and told, run `delphi open close {id} --told '<result>' --given {n}`"), entry))
}

/// The entry `id` that is still open.
fn still_open(list: &List, id: &str) -> Result<Entry, Refused> {
    let entry = list.find(id).map_err(|e| no(e, "run `delphi open list`"))?;
    if entry.part == Closed {
        return Err(no(format!("{id} is closed and stays as it is"), "run `delphi open add '<request>'` for what is open again"));
    }
    Ok(entry)
}

fn state(ctx: &Ctx, at: &At) -> Result<Outcome, Refused> {
    let stands = text_arg(ctx, 2, "where it stands", "state <id> '<where it stands>'")?;
    let to = one_part(ctx)?;
    let id = &ctx.args[1];
    let entry = at.change(|list| {
        let entry = still_open(list, id)?;
        let line = with(&without(&entry.line, "stands"), "stands", &format!("{stands} (since {})", at.today));
        list.put(&entry, to.unwrap_or(entry.part), line);
        still_open(list, id)
    })?;
    Ok(at.done(format!("{id}, {}: {}\nstands: {}\n", entry.part.said(), clean(&entry.request), clean(&stands)), format!("changed {id}"), "run `delphi open list`", &entry))
}

fn next(ctx: &Ctx, at: &At) -> Result<Outcome, Refused> {
    let step = text_arg(ctx, 1, "the next step", "next '<step and why>'")?;
    let (entry, before) = at.change(|list| {
        let id = list.next_id();
        let mut before = Vec::new();
        while let Some(old) = list.entries().into_iter().find(|e| e.part == Next) {
            // What a decision asks for closes only with a proof (LIB-24), also when somebody moved it here by hand.
            if old.decision().is_some() {
                list.put(&old, Owed, old.line.clone());
            } else {
                list.close(&old, &at.today, &format!("followed by {id}"), &[]);
                before.push(old);
            }
        }
        Ok((list.add(Next, &at.today, &step, "set", None, &[]), before))
    })?;
    let id = entry.id.clone().unwrap_or_default();
    let mut text = format!("Next step {id}: {}\n", clean(&step));
    text.extend(before.iter().map(|e| format!("closed the one before, {}: {}\n", e.id.as_deref().unwrap_or("(no id)"), clean(&e.request))));
    Ok(at.done(text, format!("next step {id}"), "run `delphi open list`", &entry))
}

/// The proof as it is kept, or why code does not find it (LIB-24).
fn proof(given: &str, at: &At, checkout: &Checkout, of: Option<&str>) -> Result<String, String> {
    let given = crate::decisions::one_line(given, "`--proof`")?.trim().to_string();
    let missing = |what: &str| Err(format!("`{}` {what}", clean(&given)));
    if let Some(look) = given.strip_prefix("no trace:") {
        return if look.trim().is_empty() { missing("does not say what a person can look at") } else { Ok(given) };
    }
    if is_decision(&given, 'D') || is_decision(&given, 'W') {
        let root = &at.library.root;
        let held = |id: &str| {
            let path = if id.starts_with('W') { crate::decisions::everywhere_path(root) } else { crate::decisions::project_path(root, at.id) };
            crate::decisions::list_in_force(&path).map(|all| all.into_iter().find(|d| d.id.as_deref() == Some(id)))
        };
        let Some(later) = held(&given)? else { return missing("is no decision in force") };
        let Some(first) = of.map(held).transpose()?.flatten() else { return Ok(given) };
        let n = |id: &str| id[2..].parse::<u64>().unwrap_or(0);
        // A line without a day counts as the newest, as everywhere in that file.
        let is_later = match (&later.date, &first.date) {
            _ if later.id == first.id => false,
            (Some(a), Some(b)) if a != b => a > b,
            (Some(_), None) => false,
            _ => given.starts_with('W') || n(&given) > n(first.id.as_deref().unwrap_or("D-0")),
        };
        return if is_later { Ok(given) } else { missing("is not later than the decision it should prove") };
    }
    let digits = given.strip_prefix("commit").map_or(given.as_str(), |r| r.trim_start_matches(':').trim());
    if (7..=64).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return checkout.has_commit(digits).map(|full| format!("commit {full}")).map_or_else(|| missing("is no commit in this checkout"), Ok);
    }
    if library_record(&given, at) || [checkout.root.as_path(), at.here, at.folder].iter().any(|root| crate::check::file_pointer_exists(root, &given)) || crate::check::library_pointer_exists(at.library, &given) {
        return Ok(given);
    }
    missing("points to nothing")
}

/// Whether this names a finding, or a receipt of a read, in the library: by its path there, in this project's section, or by a finding's name.
fn library_record(given: &str, at: &At) -> bool {
    let Ok(root) = at.library.root.canonicalize() else { return false };
    let section = root.join("projects").join(at.id);
    [root.join(given), section.join(given), section.join("findings").join(given), section.join("findings").join(format!("{given}.md"))].iter().any(|path| {
        // The real path decides, so neither `..` nor a link reaches another file or a separate project.
        let Some(rel) = path.canonicalize().ok().filter(|p| p.is_file()).and_then(|p| Some(p.strip_prefix(&root).ok()?.to_str()?.to_string())) else { return false };
        at.library.allows(&rel)
            && match crate::library::kind_of(&rel) {
                Some("findings") => rel.ends_with(".md"),
                Some("reads") => rel.ends_with("-receipt.json"),
                _ => false,
            }
    })
}

fn close(ctx: &Ctx, at: &At) -> Result<Outcome, Refused> {
    let again = "run it again with what is missing";
    let [_, id] = ctx.args.as_slice() else {
        return Err(no("give the id of one entry", "run `delphi open close <id> --told '<result>'`"));
    };
    let open_list = at.read()?;
    let entry = still_open(&open_list, id)?;
    let of = entry.decision();
    let told = ctx.told.as_deref().map(|t| crate::decisions::one_line(t, "`--told`").map(|t| t.trim().to_string())).transpose().map_err(|e| no(format!("{e}; nothing was closed"), again))?;
    if ctx.standing && of.is_none() {
        return Err(no(format!("{id} does not come from a decision, so it cannot be standing; nothing was closed"), "give what the operator was told: `--told '<result>'`"));
    }
    if !ctx.standing && told.is_none() {
        return Err(no("an entry closes with what the operator was told, or with their own words when they dropped it: `--told '<result>'`; nothing was closed", again));
    }
    if !ctx.standing && of.is_some() && ctx.proof.is_empty() {
        return Err(no(
            format!("{id} comes from a decision, so it closes with `--proof`: a file with its lines, a commit, a finding, a receipt or a later decision, or 'no trace: <what a person can look at>'; nothing was closed"),
            "give `--proof '<pointer>'`, or `--standing` when it asks for nothing to be made",
        ));
    }
    // The answer acted on is named, so that one that came in meanwhile is not passed over (REV-7).
    let how = match (entry.ask(), ctx.given) {
        (None, None) => if ctx.standing { "standing".to_string() } else { String::new() },
        (None, Some(_)) => return Err(no(format!("{id} asks no question, so it has no answer; nothing was closed"), "leave `--given` out")),
        (Some(q), n) => {
            let (resolved_map, _) = resolve_entries(&dashboard_entries(&open_list), at.folder, Some(&reviews_root(at.library, at.id)), false);
            let live_hash = resolved_map
                .get(id.as_str())
                .map(|(h, _)| h.clone())
                .unwrap_or_else(|| q.hash());
            match (q.holds_for(&live_hash), n) {
                (None, None) => "without an answer".into(),
                (None, Some(_)) => return Err(no(format!("{id} has no answer that holds; nothing was closed"), "run `delphi open list`; without `--given` it is closed as one that got no answer")),
                (Some(g), Some(n)) if g.n == n => format!("on answer {n}"),
                (Some(g), _) => return Err(no(format!("what holds for {id} is the answer marked `given {}`, and a close names the one acted on; nothing was closed", g.n), format!("read it with `delphi open list`; when it is the one you acted on, add `--given {}`", g.n))),
            }
        }
    };
    old_words_given(&ctx.gone).map_err(|e| no(format!("{e}; nothing was closed"), again))?;
    let mut gone: Vec<String> = entry.all("gone").into_iter().map(String::from).collect();
    let given: Vec<String> = ctx.gone.iter().filter(|g| !gone.contains(g)).cloned().collect();
    gone.extend(given.iter().cloned());
    let stays = ctx.stays.iter().map(|s| Some((crate::decisions::one_line(s, "`--stays`").ok()?.trim().to_string(), Stays::parse(s)?))).collect::<Option<Vec<_>>>();
    let stays = stays.ok_or_else(|| no("`--stays` takes '<path>[#L<line>]: <why>'; nothing was closed", again))?;
    if !stays.is_empty() && gone.is_empty() {
        return Err(no("`--stays` leaves out a place where old words rightly stay, and no `--gone` names any; nothing was closed", again));
    }

    let mut kept: Vec<(&str, String)> = told.iter().map(|t| ("told", t.clone())).chain(given.into_iter().map(|g| ("gone", g))).collect();
    if !ctx.proof.is_empty() || !gone.is_empty() {
        let checkout = Checkout::of(at.here, at.folder);
        for given in &ctx.proof {
            kept.push(("proof", proof(given, at, &checkout, of).map_err(|e| Box::new(fail(1, format!("{e}; nothing was closed"), "give a proof that is there, as `<file>#L<line>`, a commit, a finding, a receipt, a later decision or 'no trace: <what a person can look at>'")))?));
        }
        if !gone.is_empty() {
            let places = checkout.places(&gone, &at.library.root).map_err(|e| no(format!("{e}; nothing was closed"), "mend that, then run the same command again"))?;
            if let Some((idle, _)) = stays.iter().find(|(_, s)| !places.iter().any(|p| s.covers(p))) {
                return Err(no(format!("the old words do not stand where `--stays '{}'` says; nothing was closed", clean(idle)), "correct it or leave it out"));
            }
            let left: Vec<String> = places.iter().filter(|p| !stays.iter().any(|(_, s)| s.covers(p))).map(|p| p.text()).collect();
            if !left.is_empty() {
                let old = gone.iter().map(|g| format!("\"{}\"", clean(g))).collect::<Vec<_>>().join(", ");
                return Err(Box::new(Outcome {
                    code: 1,
                    text: left.iter().map(|p| format!("{p}\n")).collect(),
                    verdict: format!("{old} still {}; nothing was closed", if left.len() == 1 { "stands in 1 place".into() } else { format!("stands in {} places", left.len()) }),
                    next: "change them, or say why one rightly stays with `--stays '<path>#L<line>: <why>'`, then run the same command again".into(),
                    data: json!({"id": id, "gone": gone, "places": left}),
                    word: None,
                    exact: false,
                }));
            }
        }
        kept.extend(stays.into_iter().map(|(text, _)| ("stays", text)));
        kept.extend(checkout.commit().map(|c| ("commit", c)));
    }
    let closed = at.change(|list| {
        // The search ran without the lock, so that nobody waits for it.
        let now = still_open(list, id)?;
        if now.line != entry.line || now.more != entry.more {
            return Err(no(format!("{id} was changed while this ran; nothing was closed"), "run `delphi open list`, then the same command again"));
        }
        list.close(&now, &at.today, &how, &kept);
        list.find(id).map_err(|e| no(e, "run `delphi open list`"))
    })?;
    let text = format!("Closed {id}: {}\n", clean(&closed.request)) + &closed.fields.iter().map(|(k, v)| format!("{k}: {}\n", clean(v))).collect::<String>();
    Ok(at.done(text, format!("closed {id}"), "run `delphi open list`", &closed))
}

/// The counts, then whole entries under their headings for as long as a host passes them on, then how many are left out: a host cuts a
/// longer answer and says nothing.
fn bounded(counts: &str, groups: &[(String, Vec<String>)], path: &Path) -> String {
    let (mut text, mut used) = (format!("{counts}\n"), counts.chars().count());
    let all: Vec<(Option<&String>, &String)> = groups.iter().flat_map(|(heading, entries)| entries.iter().enumerate().map(move |(n, e)| ((n == 0).then_some(heading), e))).collect();
    for (n, (heading, entry)) in all.iter().enumerate() {
        let heading = heading.map(|h| format!("{h}\n")).unwrap_or_default();
        used += heading.chars().count() + entry.chars().count();
        if used > crate::decisions::PART_CHARS {
            text.push_str(&format!("{} more, not shown: read {}, and `delphi decision list` for the decisions\n", all.len() - n, path.display()));
            break;
        }
        text.push_str(&heading);
        text.push_str(entry);
    }
    text
}

fn list(ctx: &Ctx, at: &At) -> Result<Outcome, Refused> {
    if ctx.args.len() > 1 {
        return Err(no("open list takes no words", "run `delphi open list` or `delphi open list --closed`"));
    }
    if ctx.closed {
        let all = at.read()?;
        let closed = all.part(Closed);
        let text = bounded(&format!("{} closed", closed.len()), &[("Closed, the newest first".into(), closed.iter().map(|e| e.text(&at.today, None)).collect())], &all.path);
        let closed_json = |e: &Entry| {
            let mut v = e.json(&at.today);
            if let (Some(q), Some(ask_v)) = (e.ask(), v["ask"].as_object_mut()) {
                let mut ask_val = Value::Object(std::mem::take(ask_v));
                e.closed_ask_json(&q, &mut ask_val);
                v["ask"] = ask_val;
            }
            v
        };
        let data = json!({"closed": closed.iter().map(closed_json).collect::<Vec<_>>()});
        return Ok(Outcome { code: 0, text, verdict: format!("{} closed", closed.len()), next: "add again what does not hold: `delphi open add '<request>' [--from <decision>]`".into(), data, word: None, exact: false });
    }
    let s = summary(&at.library.root, at.id, Some(at.folder)).map_err(|e| no(e, RETRY))?;
    let live_hash_of = |e: &Entry| e.id.as_deref().and_then(|eid| s.live.get(eid)).map(|(h, _)| h.as_str());
    let (owed, waiting) = (&s.owed, &s.waiting);
    let entry_json = |e: &Entry| {
        let mut v = e.json(&at.today);
        if let (Some(q), Some((live_hash, resolved_imgs))) = (e.ask(), e.id.as_deref().and_then(|eid| s.live.get(eid))) {
            v["part"] = json!(e.shown_for(Some(live_hash)).key());
            v["ask"] = q.json_with_hash_and_images(live_hash, Some(resolved_imgs));
        }
        v
    };
    let nothing = s.next.is_empty() && owed.is_empty() && waiting.is_empty() && s.no_state.is_empty();
    let mut groups: Vec<(String, Vec<String>)> = [(Next, &s.next), (Owed, owed), (Waiting, waiting)].into_iter().map(|(part, entries)| (part.heading()[3..].to_string(), entries.iter().map(|e| e.text(&at.today, live_hash_of(e))).collect())).collect();
    let no_state = |(id, words): &(Option<String>, String)| format!("- {}: {}\n", id.as_deref().unwrap_or("(no id yet: the next `decision save` gives it one)"), clean(words));
    groups.push(("Decisions with no state: nothing here says whether they were acted on".into(), s.no_state.iter().map(no_state).collect()));
    let counts = format!("{} next step{}, {} owed, {} waiting, {} decisions with no state", s.next.len(), if s.next.len() == 1 { "" } else { "s" }, owed.len(), waiting.len(), s.no_state.len());
    let mut text = bounded(&counts, &groups, &s.path);
    let dashboard = crate::review::refresh(ctx, at.library, at.place, true);
    text.push_str(&match &dashboard {
        Ok(Some(path)) => format!("dashboard: {}\n", path.display()),
        Ok(None) => String::new(),
        Err(e) => format!("the operator dashboard was not made: {e}\n"),
    });
    let data = json!({
        "dashboard": dashboard.ok().flatten(),
        "path": s.path,
        "next_steps": s.next.iter().map(entry_json).collect::<Vec<_>>(),
        "owed": owed.iter().map(entry_json).collect::<Vec<_>>(),
        "waiting": waiting.iter().map(entry_json).collect::<Vec<_>>(),
        "no_state": s.no_state.iter().map(|(id, words)| json!({"id": id, "words": words})).collect::<Vec<_>>(),
    });
    let next = if !s.no_state.is_empty() {
        "for each decision with no state, run `delphi open add '<what it asks for>' --from <id>`, and close what is done or standing".into()
    } else if nothing {
        "run `delphi open add '<request>'` for what is not finished in this session".into()
    } else {
        "close what is done and told: `delphi open close <id> --told '<result>'`".to_string()
    };
    Ok(Outcome { code: 0, text, verdict: counts, next, data, word: None, exact: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(text: &str) -> List {
        List { path: PathBuf::from("open.md"), before: None, lines: text.split('\n').map(String::from).collect() }
    }

    #[test]
    fn lib_23_a_line_is_read_and_written_with_bars_quotes_and_brackets_in_it() {
        let mut l = list(TEMPLATE);
        let e = l.add(Owed, "2026-12-01", "Ask: \"a | from: b\" (2 of 3) \\", "c | told: d", Some("D-4"), &["x | y".into()]);
        assert_eq!((e.request.as_str(), e.one("stands"), e.decision(), e.all("gone")), ("Ask: \"a | from: b\" (2 of 3) \\", Some("c | told: d (since 2026-12-01)"), Some("D-4"), vec!["x | y"]));
        assert_eq!(since("done (since May)"), ("done (since May)".into(), None));
        for (line, id, day, request) in [
            ("- plain", None, None, "plain"),
            ("- O-3: with an id", Some("O-3"), None, "with an id"),
            ("- (2026-12-01) with a day", None, Some("2026-12-01"), "with a day"),
            ("* O-ring needed (soon): two", None, None, "O-ring needed (soon): two"),
            ("- (2026-02-30): no such day", None, None, "(2026-02-30): no such day"),
            ("- ", None, None, ""),
        ] {
            let e = Entry::parse(Owed, line, Vec::new(), 0..1);
            assert_eq!((e.id.as_deref(), e.day.as_deref(), e.request.as_str()), (id, day, request), "{line}");
        }
    }

    #[test]
    fn lib_23_missing_headings_are_made_in_their_order() {
        let mut l = list("Mine\n\n## Closed\n- O-1: old\n");
        l.add(Waiting, "2026-12-01", "q", "asked", None, &[]);
        l.add(Next, "2026-12-01", "n", "set", None, &[]);
        let text = l.lines.join("\n");
        let at = |s: &str| text.find(s).unwrap();
        assert!(at("Mine") < at("## Next") && at("## Next") < at("## Waiting") && at("## Waiting") < at("## Closed") && text.ends_with("- O-1: old\n"), "{text}");
    }

    #[test]
    fn lib_23_ages_count_days_over_months_and_leap_years() {
        assert_eq!(age(Some("2024-02-28"), "2024-03-01"), Some(2));
        assert_eq!(age(Some("2025-12-27"), "2026-12-27"), Some(365));
        assert_eq!((age(Some("2027-01-01"), "2026-12-27"), age(None, "2026-12-27")), (Some(0), None));
        assert_eq!(day_number("1970-01-01"), Some(0));
    }
}
