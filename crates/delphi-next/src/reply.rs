//! A reader's reply on file (CHK-18): the line `check <file>` prints about it, and `check reply`, which checks a reply and files it.

use crate::check::{Finding, Level, Unread};
use crate::cli::{fail, Ctx, Outcome};
use crate::frontmatter;
use crate::library::{self, Library};
use crate::markers;
use crate::project::{Place, UNFILED};
use crate::verdict::{verdict, VERDICTS};
use delphi_bundle::carry;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const USAGE: &str = "run `delphi check reply <reply> --of <file> [--claims <list>]`";
const LIMIT: &str = "Code cannot tell who wrote a reply, or whether it is right.";
const FINGERPRINT: usize = 16;

/// What a record holds where no list was given.
const NO_LIST: &str = "Not given: what was asked is not known.";
const LIST_HEAD: &str = "# The claims the reader was given\n\n";
const REPLY_HEAD: &str = "\n\n# The reply\n\n";

/// What a reader copies to say which text it read: the text as a bundle holds it, so that how it was saved makes no other text of it.
pub fn fingerprint(bytes: &[u8]) -> String {
    let sha = match std::str::from_utf8(bytes) {
        Ok(text) => library::sha256_hex(carry::normal(text).as_bytes()),
        Err(_) => library::sha256_hex(bytes),
    };
    sha[..FINGERPRINT].to_string()
}

pub(crate) fn is_fingerprint(word: &str) -> bool {
    word.len() == FINGERPRINT && word.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The section a file's replies are kept in, and the file's place there: from the folder of the project it lies in, else from the
/// library, else whole and in `unfiled`.
pub(crate) fn place_of(lib: &Library, place: &Place, file: &Path) -> (String, String) {
    let whole = file.canonicalize().unwrap_or_else(|_| file.to_path_buf());
    if let Some(rel) = library::path_in(&lib.root, file) {
        return (library::section_of(&rel).unwrap_or(UNFILED).to_string(), rel);
    }
    let inside = |place: &Place| match place {
        Place::Known { id, folder, .. } => folder.canonicalize().ok().and_then(|f| Some((id.clone(), whole.strip_prefix(f).ok()?.to_string_lossy().into_owned()))),
        _ => None,
    };
    let own = || inside(&crate::project::find(&lib.root, whole.parent()?).ok()?);
    inside(place).or_else(own).unwrap_or_else(|| (UNFILED.into(), whole.to_string_lossy().into_owned()))
}

/// One reply on file.
pub(crate) struct Reply {
    section: String,
    /// The fingerprint of the text it is about.
    pub of: String,
    pub day: String,
    /// When it was filed, to the microsecond; only the day where it was filed before that was kept.
    pub filed: String,
    place: String,
    /// No pointer or quotation in it failed when it was filed (CHK-13), and it opened with the text's fingerprint.
    pub sound: bool,
    /// It opened with `Read: <fingerprint>` matching the folder it is filed under.
    pub opening_ok: bool,
    list: Option<String>,
    pub text: String,
}

/// Every reply in the projects this library view may read, `unfiled` included.
pub(crate) fn on_file(lib: &Library) -> Vec<Reply> {
    let files = |dir: PathBuf| std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path());
    let mut out = Vec::new();
    for section in &lib.order {
        let reads = lib.root.join("projects").join(section).join("reads");
        out.extend(files(reads).flat_map(files).filter(|p| p.to_string_lossy().ends_with("-reply.md")).filter_map(|p| Reply::read(section, &p)));
    }
    out
}

impl Reply {
    fn read(section: &str, path: &Path) -> Option<Reply> {
        let record = std::fs::read_to_string(path).ok()?;
        let (front, body) = frontmatter::split(&record);
        let of = path.parent()?.file_name()?.to_string_lossy().into_owned();
        let body = body.strip_prefix(LIST_HEAD)?;
        let (list, text) = match front.text("list_bytes").and_then(|s| s.parse::<usize>().ok()) {
            Some(n) => (body.get(..n)?, body.get(n..)?.strip_prefix(REPLY_HEAD)?),
            None if front.text("opening").is_some() => return None,
            // The list may hold the same heading; the reply opens with its fingerprint.
            None => body.match_indices(REPLY_HEAD).map(|(i, h)| (&body[..i], &body[i + h.len()..])).find(|(_, t)| read_line(t).as_deref() == Some(of.as_str()))?,
        };
        let opening_ok = front.text("opening").is_none();
        // One filed before this field was written says only that something was missing.
        let sound = opening_ok && front.text("failed").map_or(!front.fields.contains_key("missing"), |n| n == "0");
        Some(Reply { section: section.into(), day: front.text("day")?.into(), filed: front.text("filed").or(front.text("day"))?.into(), place: front.text("place")?.into(), sound, opening_ok, list: (list != NO_LIST).then(|| list.into()), text: text.into(), of })
    }

    pub fn is_at(&self, (section, place): &(String, String)) -> bool {
        self.section == *section && self.place == *place
    }

    pub fn ready(&self) -> Ready {
        ready(&self.text)
    }

    /// Whether it was filed after `other`. Of two filed at one moment neither is the later.
    pub fn after(&self, other: &Reply) -> bool {
        self.filed > other.filed
    }

    /// The reader says that the text makes no claim, for one that names sources.
    pub fn no_claims(&self) -> bool {
        self.text.lines().any(|l| l.trim_matches(|c: char| !c.is_alphanumeric()).eq_ignore_ascii_case("no claims to check"))
    }

    /// Every claim on its list, with its answers. A number that stands on the list twice is answered by none.
    pub fn claims(&self) -> Vec<Asked> {
        let (asked, answers) = (items(self.list.as_deref().unwrap_or_default()), answers(&self.text));
        let one = |n: usize| asked.iter().filter(|(m, ..)| *m == n).count() == 1;
        let to = |n: usize| answers.iter().filter(|(m, ..)| *m == n && one(n)).map(|(.., a)| verdict(a)).collect::<Vec<_>>();
        asked.iter().map(|(n, _, words)| (n, words, to(*n))).map(|(n, words, to)| Asked { number: *n, words: claim(words), item: words.clone(), answers: to.len(), given: to.into_iter().flatten().collect() }).collect()
    }

    /// The first `stretched` or `wrong` in it, with the claim it is about when the list has it.
    pub fn fault(&self) -> Option<(&'static str, String)> {
        let asked = items(self.list.as_deref().unwrap_or_default());
        answers(&self.text).into_iter().find_map(|(n, _, words)| {
            let listed = asked.iter().find(|(m, ..)| *m == n);
            let word = verdict(&words).filter(|v| ["stretched", "wrong"].contains(v))?;
            Some((word, listed.map_or_else(|| format!("number {n}"), |(.., w)| claim(w))))
        })
    }
}

/// One claim of a reply's list.
pub(crate) struct Asked {
    pub number: usize,
    pub words: String,
    /// All that stands under its number, its sources too.
    pub item: String,
    /// How many answers have its number, with a verdict or without.
    pub answers: usize,
    /// The verdicts among them.
    pub given: Vec<&'static str>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Ready {
    Yes,
    /// It opens with `no`, with the reader's own line.
    No(String),
    /// Neither a plain yes nor a no, with the reader's own line.
    Unclear(String),
    Unsaid,
}

const READY: &str = "ready to send:";

/// What a reader says on every line that opens with `Ready to send:`, outside a code block or a quotation. A no outweighs one
/// that is unclear, since no later reply settles it, and both outweigh a yes.
pub(crate) fn ready(reply: &str) -> Ready {
    let blocks = markers::code_blocks(reply);
    let (mut yes, mut no, mut unclear) = (false, None, None);
    for (_, line) in reply.lines().enumerate().filter(|(i, _)| !blocks.iter().any(|b| (b.first..=b.last).contains(i))) {
        let Some(says) = says_ready(line) else { continue };
        let whole = markers::norm(&format!("Ready to send: {says}"));
        if bare(says.strip_suffix('.').unwrap_or(says)).eq_ignore_ascii_case("yes") {
            yes = true;
        } else if says.split(|c: char| !c.is_alphanumeric()).next().is_some_and(|w| w.eq_ignore_ascii_case("no")) {
            no.get_or_insert(whole);
        } else {
            unclear.get_or_insert(whole);
        }
    }
    no.map(Ready::No).or(unclear.map(Ready::Unclear)).unwrap_or(if yes { Ready::Yes } else { Ready::Unsaid })
}

/// Words without the space, bold or backticks around them.
fn bare(words: &str) -> &str {
    words.trim_matches(|c: char| c.is_whitespace() || matches!(c, '*' | '_' | '`'))
}

/// What stands after `Ready to send:` on a line that opens with it, after a list or a heading mark, without bold or backticks around either.
fn says_ready(line: &str) -> Option<&str> {
    let line = line.trim_start().trim_start_matches('#');
    let line = bare(crate::units::list_item(line).unwrap_or(line));
    line.get(..READY.len()).filter(|h| h.eq_ignore_ascii_case(READY)).map(|_| bare(&line[READY.len()..]))
}

/// The words of a claim on a list, without what stands below it or the bars of a table.
fn claim(words: &str) -> String {
    let words: Vec<&str> = words.lines().skip_while(|l| l.trim_matches(['*', '#', ':', '|', ' ']).is_empty()).take_while(|l| !l.trim().is_empty()).collect();
    markers::norm(words.join(" ").trim_matches(['|', ' ']))
}

/// The numbered answers of a reply, without the line that says whether the text is ready.
fn answers(reply: &str) -> Vec<(usize, usize, String)> {
    items(&reply.lines().map(|l| if says_ready(l).is_some() { "" } else { l }).collect::<Vec<_>>().join("\n"))
}

/// The line about a reader's reply for a file in which nothing failed but, perhaps, statements that cite nothing. It changes no verdict.
pub(crate) fn line(library: Option<(&Library, &Place)>, file: &Path, bytes: &[u8], unread: &Unread) -> (String, Value) {
    let print = fingerprint(bytes);
    let (filed, place) = library.map_or_else(Default::default, |(lib, place)| (on_file(lib), place_of(lib, place, file)));
    let here: Vec<&String> = filed.iter().filter(|r| r.of == print).map(|r| &r.day).collect();
    let newest = here.iter().max().map(|d| d.to_string());
    let changed = here.is_empty() && filed.iter().any(|r| r.is_at(&place));
    let says = match (&newest, changed) {
        (Some(day), _) => format!("A reader's reply is on file for this text. {}, the newest of {day}.", if here.len() == 1 { "1 reply".into() } else { format!("{} replies", here.len()) }),
        (None, true) => "The text has changed since the reader's reply on file.".into(),
        (None, false) => "No reader's reply is on file for this text.".into(),
    };
    let skill = if newest.is_none() { " Skill: `fresh-read`." } else { "" };
    let Unread { statements, uncited, places, examples } = unread;
    let passed = match examples {
        0 => String::new(),
        1 => "; 1 citation in backticks was passed over as an example".into(),
        n => format!("; {n} citations in backticks were passed over as examples"),
    };
    let read = format!("For the reader: of {statements} statement{} code read, {uncited} cite{} nothing; not read by code: {}{passed}.", if *statements == 1 { "" } else { "s" }, if *uncited == 1 { "s" } else { "" }, if places.is_empty() { "nothing".into() } else { places.join(", ") });
    (
        format!("{says} Fingerprint: {print}. {read}{skill} {LIMIT}\n"),
        json!({"fingerprint": print, "replies": here.len(), "newest": newest, "changed": changed, "statements": statements, "cite_nothing": uncited, "not_read": places, "examples": examples}),
    )
}

/// The `Read: <fingerprint>` a reply opens with.
fn read_line(reply: &str) -> Option<String> {
    let first = reply.trim_start_matches('\u{feff}').lines().find(|l| !l.trim().is_empty())?;
    let given = first.trim().trim_matches(['*', '`']).strip_prefix("Read:")?.trim_matches(|c: char| c.is_whitespace() || matches!(c, '*' | '`' | '.'));
    (given.len() == FINGERPRINT && given.bytes().all(|b| b.is_ascii_hexdigit())).then(|| given.to_ascii_lowercase())
}

/// The numbered items of a text, each with its line and all its words: `3. …`, `3) …`, `**3:** …`, `| 3 | …`, `Claim 3: …`.
pub(crate) fn items(text: &str) -> Vec<(usize, usize, String)> {
    fn number(line: &str) -> Option<(usize, &str)> {
        if line.len() - line.trim_start().len() > 3 {
            return None;
        }
        let t = line.trim_start_matches([' ', '-', '*', '|', '#', '>']);
        let t = ["Claim ", "claim ", "Statement ", "statement "].iter().find_map(|w| t.strip_prefix(w)).unwrap_or(t);
        let digits = t.bytes().take_while(u8::is_ascii_digit).count();
        let n = t[..digits].parse().ok().filter(|_| digits <= 3)?;
        let rest = t[digits..].trim_start();
        let words = rest.trim_start_matches(['.', ')', ':', '*', '|', '-', '–', '—', ',']);
        let marked = words.len() < rest.len() && !words.starts_with(|c: char| c.is_ascii_digit());
        (marked || VERDICTS.iter().any(|v| rest.to_lowercase().starts_with(v))).then_some((n, words))
    }
    let mut out: Vec<(usize, usize, String)> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        match (number(line), out.last_mut()) {
            (Some((n, words)), _) => out.push((n, i + 1, words.to_string())),
            (None, Some(last)) => last.2 = format!("{}\n{line}", last.2),
            (None, None) => {}
        }
    }
    out
}

/// The words of an answer in lower case, outside what it quotes.
fn own_words(answer: &str) -> Vec<String> {
    let own: String = answer.replace(['“', '”'], "\"").split('"').step_by(2).collect::<Vec<_>>().join(" ").to_lowercase();
    own.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).map(String::from).collect()
}

/// The answers readers gave to these very words (CHK-23), each with its day, oldest first.
pub(crate) fn answers_to(lib: &Library, statement: &str) -> Vec<(String, &'static str)> {
    let words = crate::check::loose(statement);
    let mut out: Vec<(String, &'static str)> = on_file(lib)
        .iter()
        .flat_map(|r| r.claims().into_iter().filter(|c| crate::check::loose(&c.words) == words).flat_map(|c| c.given).map(|v| (r.day.clone(), v)).collect::<Vec<_>>())
        .collect();
    out.sort();
    out
}

/// What a reply left out of the list it was given, each with the line it concerns.
fn missing(list: &str, reply: &str) -> Vec<(usize, String)> {
    let mut answers: BTreeMap<usize, Vec<(usize, String)>> = BTreeMap::new();
    for (n, line, words) in self::answers(reply) {
        answers.entry(n).or_default().push((line, words));
    }
    let mut asked: BTreeMap<usize, usize> = BTreeMap::new();
    let claims = items(list);
    claims.iter().for_each(|(n, ..)| *asked.entry(*n).or_default() += 1);
    if asked.is_empty() {
        return vec![(1, "the list holds no numbered claim, so what was asked is not known".into())];
    }
    let mut out: Vec<(usize, String)> = claims.iter().filter(|(.., words)| crate::check::loose(&claim(words)).is_empty()).map(|(n, ..)| (1, format!("claim {n} on the list has no words, so no answer settles it"))).collect();
    for (n, times) in &asked {
        if *times > 1 {
            out.push((1, format!("number {n} is on the list {times} times, so an answer to it settles neither: number each claim once")));
        }
        match answers.get(n).map(Vec::as_slice) {
            None => out.push((1, format!("claim {n} has no answer"))),
            Some([(line, words)]) if verdict(words).is_none() => {
                let further_on = own_words(words).iter().any(|w| VERDICTS.contains(&w.as_str()));
                let qualified = words.trim_start_matches(|c: char| !c.is_alphanumeric()).get(..5).is_some_and(|w| w.eq_ignore_ascii_case("holds"));
                out.push((*line, if qualified { format!("the answer to claim {n} goes on after \"holds\" with more than a \"but\", so it counts as open: ask for one plain verdict word (holds, stretched, wrong)") } else if further_on { format!("the answer to claim {n} does not open with its verdict word (holds, stretched, wrong)") } else { format!("the answer to claim {n} has none of the verdict words (holds, stretched, wrong)") }));
            }
            Some([_]) => {}
            Some(several) => out.push((several[1].0, format!("claim {n} has {} answers", if several.len() == 2 { "two".into() } else { several.len().to_string() }))),
        }
    }
    out.extend(answers.iter().filter(|(n, _)| !asked.contains_key(n)).map(|(n, a)| (a[0].0, format!("there is an answer to number {n}, which is not on the list"))));
    out
}

fn yaml(s: &str) -> String {
    format!("\"{}\"", crate::status::clean(s).replace('\\', "\\\\").replace('"', "\\\""))
}

/// Whether any numbered answer in `reply` gives a `stretched` or `wrong` verdict.
pub(crate) fn has_fault(reply: &str) -> bool {
    answers(reply).into_iter().any(|(_, _, words)| verdict(&words).is_some_and(|v| ["stretched", "wrong"].contains(&v)))
}

/// Inputs to the core reply checker and filer, shared by `check reply` and `ask --final`.
pub(crate) struct Filing<'a> {
    pub reply: &'a str,
    pub print: &'a str,
    pub work: &'a [u8],
    pub list: Option<&'a str>,
    pub of: &'a Path,
    /// The section and place of `of`, when they were found before the read: the file may be gone since.
    pub at: Option<(String, String)>,
    pub label: &'a str,
    /// True for `ask --final`: an answer without the matching `Read: <print>` opening is filed as a broken reply.
    pub allow_broken_opening: bool,
    pub lib: &'a Library,
    pub place: &'a Place,
    pub folder: &'a Path,
}

/// Core of `check reply`: check a reply against its list and work, then file it under `filing.print`.
pub(crate) fn file(filing: Filing<'_>) -> Outcome {
    let Filing { reply, print: given, work, list, of, at: known_place, label, allow_broken_opening, lib, place, folder } = filing;
    let actual_opening = read_line(reply);
    let opening_issue = if actual_opening.as_deref() == Some(given) {
        None
    } else if !allow_broken_opening {
        return fail(2, "the reply does not open with `Read: <fingerprint>`, so nothing tells which text was read; nothing was filed", format!("give the reader the fingerprint that `delphi check {}` prints, and ask for that line first", of.display()));
    } else {
        Some(if actual_opening.is_none() { "missing" } else { "wrong" })
    };
    let says = ready(reply);
    if !lib.root.is_dir() {
        return fail(2, format!("there is no library at {}; nothing was filed", lib.root.display()), "run `delphi setup`, or pass --library <dir>");
    }
    if place.is_unsettled() {
        return fail(2, place.status_line(), place.next());
    }

    let mut found: Vec<Finding> = Vec::new();
    if let Some(issue) = opening_issue {
        let reason = match (issue, actual_opening.as_deref()) {
            ("wrong", Some(other)) => format!("the answer opens with fingerprint {other} instead of {given}, so it was filed as a broken reply"),
            _ => format!("the answer does not open with `Read: {given}`, so it was filed as a broken reply"),
        };
        found.push(Finding { path: label.into(), line: 1, rule: "CHK-18", level: Level::Failed, reason });
    }
    // Line by line: a reader may head the answers with the word that opens an answer's own claims.
    found.extend(crate::numbers::shown(crate::answer::check_ordinary(folder, Ok(lib), label, reply), false));
    let left_out = list.map(|l| missing(l, reply)).unwrap_or_default();
    found.extend(left_out.into_iter().map(|(line, reason)| Finding { path: label.into(), line, rule: "CHK-18", level: Level::Noted, reason }));

    found.extend(list.map(|l| crate::citation::unnamed(lib, l, reply, label)).unwrap_or_default());
    if let Ready::Unclear(line) = &says {
        let reason = format!("\"{}\" is neither a plain yes nor a no: it counts as a no until a later reply to the same text gives one", crate::status::clean(line));
        found.push(Finding { path: label.into(), line: 1, rule: "CHK-18", level: Level::Noted, reason });
    }

    let (section, at) = known_place.unwrap_or_else(|| place_of(lib, place, of));
    if !lib.order.contains(&section) {
        return fail(2, format!("project \"{}\" is separate; nothing was filed", lib.project_name(&section)), "run this from its folder");
    }
    let name = of.file_name().unwrap_or_default().to_string_lossy();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let time = format!("{}.{:06}Z", delphi_xenia::time::format_utc(now.as_secs() as i64).trim_end_matches('Z'), now.subsec_micros());
    let list_section = list.map_or(NO_LIST, str::trim_end);
    let mut record = format!("---\ntitle: {}\nday: {}\nfiled: \"{time}\"\nwork: {}\nplace: {}\n", yaml(&format!("A reader's reply on {name}")), crate::decisions::today(), yaml(&name), yaml(&at));
    if let Some(issue) = opening_issue {
        record.push_str(&format!("opening: {issue}\n"));
    }
    if opening_issue.is_some() || list_section.contains(REPLY_HEAD) {
        record.push_str(&format!("list_bytes: {}\n", list_section.len()));
    }
    record.push_str(&format!("failed: {}\n", found.iter().filter(|f| f.level == Level::Failed).count()));
    let said: Vec<&Finding> = found.iter().filter(|f| f.level == Level::Failed || f.rule == "CHK-18").collect();
    if !said.is_empty() {
        record.push_str("missing:\n");
        said.iter().for_each(|f| record.push_str(&format!("  - {}\n", yaml(&f.reason))));
    }
    record.push_str(&format!("---\n{LIST_HEAD}{list_section}{REPLY_HEAD}"));
    record.push_str(reply);
    // Named by its own words, so that filing one reply twice leaves one, and no other is ever overwritten. The same words count anew
    // where a plain yes and an unclear answer took turns: what matters then is which came last. So do those on file only as broken, once
    // what they point at is there.
    let before: Vec<Reply> = on_file(lib).into_iter().filter(|r| r.of == given).collect();
    let same = |r: &Reply| r.text == reply && r.list.as_deref() == list.map(str::trim_end) && r.opening_ok == opening_issue.is_none();
    let turned = |r: &Reply| matches!((r.ready(), &says), (Ready::Unclear(_), Ready::Yes) | (Ready::Yes, Ready::Unclear(_)));
    let mended = !found.iter().any(|f| f.level == Level::Failed) && !before.iter().any(|r| same(r) && r.sound);
    let anew = before.iter().any(same) && (mended || before.iter().any(|r| turned(r) && !before.iter().any(|s| same(s) && s.after(r))));
    let words = format!("{}\0{reply}{}", list.unwrap_or_default(), if anew { format!("\0{time}") } else { String::new() });
    let id = &library::sha256_hex(words.as_bytes())[..FINGERPRINT];
    let dir = lib.root.join("projects").join(&section).join("reads").join(given);
    let path = dir.join(format!("{id}-reply.md"));
    let filed = if path.exists() {
        "It was on file already"
    } else {
        let tmp = dir.join(format!(".{id}.tmp"));
        let written = crate::library_ignore::ensure(&lib.root).and_then(|_| std::fs::create_dir_all(&dir)).and_then(|_| std::fs::write(&tmp, record)).and_then(|_| std::fs::rename(&tmp, &path));
        if let Err(e) = written {
            return fail(2, format!("cannot write {}: {e}; nothing was filed", path.display()), "check the library folder's permissions");
        }
        "Filed"
    };

    let (verdict, word, code) = crate::check::verdict(&found);
    let mut text: String = found.iter().map(|f| f.line_text() + "\n").collect();
    text.push_str(&format!("{filed}: {}\n", path.display()));
    if given != fingerprint(work) {
        text.push_str(&format!("The reply is about another text than {} holds now: it gives {given}, and the file is {}.\n", of.display(), fingerprint(work)));
    }
    if list.is_none() {
        text.push_str("No list of claims was given, so what was asked is not known.\n");
    }
    if says == Ready::Unsaid {
        text.push_str("This reply is no final check: it has no line `Ready to send: yes`, with nothing after it, or `Ready to send: no, because …`. Work that goes out needs one.\n");
    }
    text.push_str(&format!("Code does not know which claims of the work were never put to the reader. {LIMIT}\n"));
    let next = if matches!(says, Ready::Unclear(_)) { "ask the reader for `Ready to send: yes`, with nothing after it on that line, or `Ready to send: no, because …` with the reason, and file that reply too".to_string() } else if said.is_empty() { "open the source yourself for each finding before you change anything".to_string() } else { "ask the reader again about each claim left out, and drop a finding whose words are not in the source".to_string() };
    let data = json!({"findings": found.iter().map(Finding::to_json).collect::<Vec<_>>(), "filed": path, "fingerprint": given, "ready": match says { Ready::Yes => Some(true), Ready::No(_) => Some(false), _ => None }});
    Outcome { code, text, verdict, next, data, word: Some(word), exact: false }
}

/// `check reply <reply> --of <file> [--claims <list>]`.
pub fn run(ctx: &Ctx) -> Outcome {
    let [_, reply_path] = ctx.args.as_slice() else {
        return fail(2, "check reply takes one reply", USAGE);
    };
    let Some(of) = ctx.of.as_deref() else {
        return fail(2, "check reply needs --of <file>, the work that was read", USAGE);
    };
    let read = |path: &Path| std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()));
    let as_text = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).into_owned();
    let (reply, work, list) = match (read(Path::new(reply_path)), read(of), ctx.claims.as_deref().map(read).transpose()) {
        (Ok(reply), Ok(work), Ok(list)) => (as_text(reply), work, list.map(as_text)),
        (Err(e), ..) | (_, Err(e), _) | (.., Err(e)) => return fail(2, e, "give a readable file"),
    };
    let Some(given) = read_line(&reply) else {
        return fail(2, "the reply does not open with `Read: <fingerprint>`, so nothing tells which text was read; nothing was filed", format!("give the reader the fingerprint that `delphi check {}` prints, and ask for that line first", of.display()));
    };
    let folder = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let (lib, place) = match crate::cli::library_and_place(ctx, &folder) {
        Ok(pair) => pair,
        Err(e) => return fail(2, format!("{e}; nothing was filed"), "configure the library"),
    };
    file(Filing { reply: &reply, print: &given, work: &work, list: list.as_deref(), of, at: None, label: reply_path, allow_broken_opening: false, lib: &lib, place: &place, folder: &folder })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chk_18_a_reply_is_read_in_the_shapes_readers_use() {
        for text in ["3. holds", "3) Holds, but …", "**3:** wrong", "**3.** stretched: x", "| 3 | holds | \"x\" |", "- Claim 3: holds", "3 — holds", "3 holds"] {
            let found = items(text);
            assert!(found.len() == 1 && found[0].0 == 3 && verdict(&found[0].2).is_some(), "{text}: {found:?}");
        }
        assert!(items("1998: a year\n3.5 percent\n12 boats left").is_empty());
        assert_eq!(verdict(" the page says \"the claim holds\""), None);
        assert_eq!(items("1. holds\n   for two lines\n2. wrong").iter().map(|i| i.1).collect::<Vec<_>>(), [1, 3]);
    }

    #[test]
    fn chk_23_only_a_plain_yes_says_that_a_text_is_ready() {
        for yes in ["Ready to send: yes", "**Ready to send: Yes.**", "Ready to send: **YES**.", "## Ready to send: yes", "1. holds\n`ready to send: yes`\nGood luck!\n", "Ready to send: yes\n```\nReady to send: no\n```"] {
            assert_eq!(ready(yes), Ready::Yes, "{yes}");
        }
        for no in ["Ready to send: no, because é", "Ready to send: yes\nReady to send: **NO**", "Ready to send: maybe\nReady to send: no", "## Ready to send: no, it is late", "### **Ready to send:** no"] {
            assert!(matches!(ready(no), Ready::No(_)), "{no}");
        }
        for unclear in ["Ready to send: yes, once mended", "Ready to send:", "Ready to send: not yet", "Ready to send: nothing missing", "Ready to send: yes!", "Ready to send: yes\nReady to send: maybe"] {
            assert!(matches!(ready(unclear), Ready::Unclear(_)), "{unclear}");
        }
        for unsaid in ["It is ready to send: yes", "> Ready to send: yes", "~~~\nReady to send: yes"] {
            assert_eq!(ready(unsaid), Ready::Unsaid, "{unsaid}");
        }
    }

    #[test]
    fn chk_18_the_first_line_names_the_text_that_was_read() {
        let f = "0123456789abcdef";
        assert_eq!(read_line(&format!("\n**Read: `{f}`**\n1. holds")).as_deref(), Some(f));
        for text in ["1. holds", "Read: 0123", "I did.\nRead: 0123456789abcdef", "Read: 0123456789abcdeg"] {
            assert_eq!(read_line(text), None, "{text}");
        }
    }
}
