//! The final check before work goes out (CHK-23): which texts have had none, the question that asks for an override, the line in the log,
//! and what the receiver is told (LAYER-5). One implementation for each command that shares or publishes (SHARE-7). It catches forgetting
//! and haste, not a person who means to go round it.

use crate::answer::Known;
use crate::check::loose;
use crate::cli::{Ctx, Outcome};
use crate::library::Library;
use crate::markers;
use crate::reply::{self, Ready, Reply};
use crate::status::clean;
use delphi_bundle::carry;
use delphi_guard::share_check::{Closing, Files, Review, SETTINGS_CHANGED, UNCONFIRMED};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

const LOG: &str = ".local/send-log.txt";
pub(crate) const NO_LOG: &str = "nothing went out: its line could not be written in";
const LIMIT: &str = "Code cannot tell who wrote a reply, or whether it is right.";
const NO_REASON: &str = "no reason given";
pub(crate) const NOT_LOGGED: &str = "; and this could not be written in";
const MEND: &str = "correct the text first; a corrected text needs a new reply";
const NEXT: &str = "have a reader who did not write them read each text named, and file the reply";
const SKILL: &str = "`delphi skill show fresh-read --section \"Before it goes out\"`";

/// What the receiver of a bundle or a package is told after an override: the number, never the reason. Nothing where there is none.
pub(crate) fn told(n: usize) -> String {
    if n == 0 { String::new() } else { format!("The sender says that {n} of its texts went out without a final check.") }
}

/// The same for a team (SHARE-3).
pub(crate) fn told_team(n: usize) -> String {
    if n == 0 { String::new() } else { format!("The senders say that {n} of this team's texts went out without a final check.") }
}

/// One text that would go out.
struct Text {
    rel: String,
    /// Where it stands on this computer: by this an earlier override is known again.
    full: String,
    print: String,
    /// Why it has had no final check; none when it has had one.
    lacks: Vec<String>,
    /// `check` failed, or a reader objected: no reply can help this text as it stands.
    mend: bool,
    /// It names sources, and passed on a reader's word that it makes no claim.
    no_claims: bool,
    /// How many places in it code did not read (CHK-5).
    unread: usize,
    /// How many citations in backticks were passed over as examples.
    examples: usize,
    /// An unclear answer that a later plain yes settled, in the reader's words.
    settled: Option<String>,
    /// The day, the reason and the fingerprint of its last override.
    last: Option<(String, String, String)>,
}

/// What the final check of a set of texts found.
pub(crate) struct Look {
    texts: Vec<Text>,
    others: Vec<String>,
    /// Sources held only as a summary, across all the texts, and others that were not read in full.
    summaries: usize,
    unread: usize,
    /// What our own files and findings among the sources lack themselves, across all the texts.
    behind: BTreeSet<String>,
    /// Sources of which no reply on file for the text that cites them names the text saved now (LIB-28).
    unnamed: usize,
    root: PathBuf,
}

/// What would go out, for the question and for the log.
pub(crate) struct Going<'a> {
    pub command: &'a str,
    pub what: &'a str,
    pub hash: &'a str,
    pub action: &'a str,
    pub destination: &'a str,
    pub files: &'a Files,
    pub plain: Option<&'a str>,
    /// What the receiver will be told; nothing where every text had its check.
    pub told: &'a str,
}

/// Whether a file's name says it is Markdown, which is what the final check and the strict look read.
pub(crate) fn is_markdown(rel: &str) -> bool {
    Path::new(rel).extension().is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
}

impl Look {
    /// Look at every Markdown file of `files`, as it stands in `folder`. The caller leaves out decisions and what code makes.
    pub fn at<'a>(asked: &Ctx, lib: &Library, folder: &Path, files: impl Iterator<Item = (&'a String, &'a Vec<u8>)>) -> Look {
        // What a text is held to comes from the text, never from how the sharing command was called.
        let ctx = &Ctx { answer: false, ..asked.clone() };
        let folder = folder.canonicalize().unwrap_or_else(|_| folder.to_path_buf());
        let (replies, overrides) = (reply::on_file(lib), overrides(&lib.root));
        let (mut texts, mut others, mut summaries, mut unread_sources, mut unnamed, mut behind) = (Vec::new(), Vec::new(), BTreeSet::new(), BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        for (rel, bytes) in files {
            if !is_markdown(rel) {
                others.push(rel.clone());
                continue;
            }
            let path = folder.join(rel);
            let full = path.to_string_lossy().into_owned();
            let text = carry::normal(&String::from_utf8_lossy(bytes));
            let sources = crate::sources::of_file(ctx, &path, &text);
            summaries.extend(sources.summaries().iter().cloned());
            unread_sources.extend(sources.unread().cloned());
            behind.extend(sources.behind().iter().cloned());
            let mut lacks = failed(ctx, lib, &full, &text);
            let mut mend = !lacks.is_empty();
            let print = reply::fingerprint(bytes);
            let here: Vec<&Reply> = replies.iter().filter(|r| r.of == print).collect();
            if !here.is_empty() {
                let named: Vec<_> = here.iter().map(|r| crate::citation::named_texts(&r.text)).collect();
                let names = |id: &str, now: &String| named.iter().any(|n| n.get(id).is_some_and(|given| given.contains(now)));
                unnamed.extend(sources.texts_now().into_iter().filter(|(id, now)| !names(id, now)).map(|(id, _)| id));
            }
            let (no_claims, settled) = if here.is_empty() {
                // Asked only now: the place takes a look at the disk.
                let at = reply::place_of(lib, &crate::project::Place::None, &path);
                let changed = replies.iter().any(|r| r.is_at(&at));
                lacks.push(if changed { "the text has changed since the reply on file".into() } else { "no reader's reply is on file for it".into() });
                (false, None)
            } else {
                let left = unanswered(&here, crate::cli::with_known(ctx, Some(lib), &path, |known| cites(known, &text)));
                mend |= left.objection;
                lacks.extend(left.lacks);
                (left.no_claims, left.settled)
            };
            let unread = crate::cli::with_known(ctx, Some(lib), &path, |known| crate::check::unread(known, &text, crate::cli::is_answer(ctx, &text)));
            texts.push(Text { rel: rel.clone(), last: overrides.get(&full).cloned(), full, print, lacks, mend, no_claims, unread: unread.places.len(), examples: unread.examples, settled });
        }
        Look { texts, others, summaries: summaries.len(), unread: unread_sources.len(), behind, unnamed: unnamed.len(), root: lib.root.clone() }
    }

    fn lacking(&self) -> impl Iterator<Item = &Text> {
        self.texts.iter().filter(|t| !t.lacks.is_empty())
    }

    /// How many texts have had no final check.
    pub fn count(&self) -> usize {
        self.lacking().count()
    }

    /// Each text that has had no final check: its path among the files, and its fingerprint.
    pub fn unchecked(&self) -> impl Iterator<Item = (&str, &str)> {
        self.lacking().map(|t| (t.rel.as_str(), t.print.as_str()))
    }

    fn counted(&self) -> String {
        format!("{} of {} {} had no final check", self.count(), self.texts.len(), if self.texts.len() == 1 { "text has" } else { "texts have" })
    }

    /// The part of the one question that is about the final check: its last words.
    pub fn question(&self, told: &str) -> String {
        let mut out = String::from("\nThe final check, by a reader who did not write it and by `delphi check`:\n");
        out.push_str(&match (self.texts.len(), self.count()) {
            (0, _) if !self.others.is_empty() => format!("No Markdown text is new or changed; {} not looked at.\n", if self.others.len() == 1 { "1 other file was".into() } else { format!("{} other files were", self.others.len()) }),
            (0, _) => "No text is new or changed, so there was nothing to look at.\n".into(),
            (1, 0) => "The one text has had its final check.\n".into(),
            (n, 0) => format!("Each of the {n} texts has had its final check.\n"),
            _ => format!("{}:\n", self.counted()),
        });
        for t in self.lacking() {
            out.push_str(&format!("  - {}: {}\n", t.rel, t.lacks.join("; ")));
            if let Some((day, reason, print)) = &t.last {
                out.push_str(&format!("    Overridden on {day}: {}. The text has {}changed since.\n", clean(reason), if *print == t.print { "not " } else { "" }));
            }
        }
        let quiet: Vec<&str> = self.texts.iter().filter(|t| t.no_claims && t.lacks.is_empty()).map(|t| t.rel.as_str()).collect();
        if !quiet.is_empty() {
            out.push_str(&format!("Passed though it names sources, on a reader's `No claims to check`: {}\n", quiet.join(", ")));
        }
        for t in self.texts.iter().filter(|t| t.lacks.is_empty()) {
            if let Some(said) = &t.settled {
                out.push_str(&format!("Passed on a later yes, after a reader said `{}`: {}\n", markers::short(&clean(said)).replace('`', "'"), t.rel));
            }
        }
        if !self.others.is_empty() {
            out.push_str(&format!("Not looked at, since it is no Markdown: {}\n", self.others.join(", ")));
        }
        let (places, texts) = (self.texts.iter().map(|t| t.unread).sum::<usize>(), self.texts.iter().filter(|t| t.unread > 0).count());
        if places > 0 {
            let (s, was) = if places == 1 { ("", "was") } else { ("s", "were") };
            out.push_str(&format!("{places} place{s} in {texts} text{} {was} not read by code, such as a code block; `delphi check <file>` names {}.\n", if texts == 1 { "" } else { "s" }, if places == 1 { "it" } else { "them" }));
        }
        let (shown, texts) = (self.texts.iter().map(|t| t.examples).sum::<usize>(), self.texts.iter().filter(|t| t.examples > 0).count());
        if shown > 0 {
            let (s, was) = if shown == 1 { ("", "was passed over as an example") } else { ("s", "were passed over as examples") };
            out.push_str(&format!("{shown} citation{s} in backticks in {texts} text{} {was}.\n", if texts == 1 { "" } else { "s" }));
        }
        out.push_str(&crate::sources::short_of_full(self.summaries, self.unread));
        out.extend(self.behind.iter().map(|n| format!("Behind our own files: {n}\n")));
        if self.unnamed > 0 {
            out.push_str(&format!("For {} of the sources no reader's reply names the text saved now, so what the reader said may be about another text.\n", self.unnamed));
        }
        out.push_str(&format!("{LIMIT}\n"));
        if !told.is_empty() {
            out.push_str(&format!("Whoever gets it is told: \"{told}\" Your reason stays with you.\n"));
        }
        out + &format!("Earlier overrides are in {}\n", self.root.join(LOG).display())
    }

    /// Ask the one question of SHARE-7 with this in it, and write the run in the log before anything goes out.
    pub fn ask(&self, review: &mut Review, going: &Going) -> Result<(), String> {
        let closing = self.question(going.told);
        let answer = review.check_closing(going.action, going.destination, going.files, going.plain, &Closing { text: &closing, overrides: self.count() > 0 });
        let (result, reason) = match &answer {
            Ok(None) => ("checked", None),
            Ok(Some(reason)) => ("override", Some(if reason.is_empty() { NO_REASON } else { reason })),
            Err(e) if e.starts_with(UNCONFIRMED) || e == SETTINGS_CHANGED => ("stopped", None),
            // Refused before anybody could be asked.
            Err(_) => return answer.map(|_| ()),
        };
        let logged = self.log(going, result, reason);
        match (answer, logged) {
            (Ok(_), Err(e)) => Err(format!("{NO_LOG} {}: {e}", self.root.join(LOG).display())),
            (Err(e), Err(log)) => Err(format!("{e}{NOT_LOGGED} {}: {log}", self.root.join(LOG).display())),
            (answer, Ok(())) => answer.map(|_| ()),
        }
    }

    /// One line a run, which a person can read and code can count.
    fn log(&self, going: &Going, result: &str, reason: Option<&str>) -> std::io::Result<()> {
        let unchecked: Vec<Value> = self.lacking().map(|t| json!({"path": t.full, "fingerprint": t.print})).collect();
        let fields = [("day", json!(crate::decisions::today())), ("command", json!(going.command)), ("what", json!(going.what)), ("hash", json!(going.hash)), ("result", json!(result)), ("reason", json!(reason)), ("unchecked", json!(unchecked))];
        let line = fields.iter().map(|(k, v)| format!("{}: {v}", json!(k))).collect::<Vec<_>>().join(", ");
        let path = self.root.join(LOG);
        crate::library_ignore::ensure(&self.root)?;
        std::fs::create_dir_all(path.parent().unwrap_or(&self.root))?;
        let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
        file.write_all(format!("{{{line}}}\n").as_bytes())?;
        file.sync_all()
    }

    /// The outcome of a run that nobody confirmed: it names the texts without a final check, and says what to do about them.
    pub fn stopped(&self, out: Outcome) -> Outcome {
        if self.count() == 0 {
            return out;
        }
        // Somebody at a terminal has just read it.
        let read = out.verdict.contains("not confirmed");
        let next = match (self.lacking().any(|t| t.mend), self.lacking().all(|t| t.mend)) {
            (true, true) => format!("{MEND}: {SKILL}"),
            (true, false) => format!("where `check` failed or a reader objected, {MEND}. For the others, {NEXT}: {SKILL}"),
            _ => format!("{NEXT}: {SKILL}"),
        };
        let mut data = if out.data.is_object() { out.data } else { json!({}) };
        data["unchecked"] = self.lacking().map(|t| json!({"text": t.rel, "path": t.full, "fingerprint": t.print, "reason": t.lacks.join("; ")})).collect();
        Outcome { text: if out.text.is_empty() && !read { self.question("") } else { out.text }, verdict: format!("{}; {}", out.verdict, self.counted()), next: format!("{next}; then {}", out.next), data, ..out }
    }
}

/// What `check` fails in it, the first in words.
fn failed(ctx: &Ctx, lib: &Library, file: &str, text: &str) -> Vec<String> {
    let found = match crate::cli::check_text(ctx, Ok(lib), file, text) {
        Ok(found) => found,
        Err(out) => return vec![format!("`check` could not read it: {}", out.verdict)],
    };
    let failed: Vec<_> = found.iter().filter(|f| f.wrong()).collect();
    let more = if failed.len() > 1 { format!(", and {} more", failed.len() - 1) } else { String::new() };
    failed.first().map(|f| format!("`check` failed at line {}: {}{more}", f.line, clean(&f.reason))).into_iter().collect()
}

/// What the replies on file for one text leave to be done.
struct Left {
    lacks: Vec<String>,
    /// A reader said that it is not ready, or that a claim is stretched or wrong.
    objection: bool,
    /// It passed on `No claims to check` alone.
    no_claims: bool,
    /// An unclear answer that a later plain yes settled.
    settled: Option<String>,
}

fn unanswered(replies: &[&Reply], cites: bool) -> Left {
    let mut lacks = Vec::new();
    let quoted = |claim: &str| format!("\"{}\"", markers::short(&clean(claim)));
    // An unclear answer stands until a later reply that counts says plainly yes.
    let settled = |r: &Reply| replies.iter().any(|later| later.after(r) && later.sound && later.ready() == Ready::Yes);
    let unclear = replies.iter().filter(|r| settled(r)).find_map(|r| match r.ready() {
        Ready::Unclear(line) => Some(line.split_once(':').map_or_else(String::new, |(_, says)| says.trim().into())),
        _ => None,
    });
    let no = replies.iter().find_map(|r| match r.ready() {
        Ready::No(line) => Some(line),
        Ready::Unclear(line) if !settled(r) => Some(line),
        _ => None,
    });
    if let Some(no) = &no {
        lacks.push(format!("a reader said `{}`", markers::short(&clean(no)).replace('`', "'")));
    }
    if let Some((word, claim)) = replies.iter().find_map(|r| r.fault()) {
        lacks.push(format!("a reader found a claim {word}: {}", quoted(&claim)));
    }
    let objection = !lacks.is_empty();
    let yes: Vec<&&Reply> = replies.iter().filter(|r| r.ready() == Ready::Yes).collect();
    if yes.is_empty() && no.is_none() {
        lacks.push("no reader's reply says that it is ready".into());
    } else if !yes.is_empty() && !yes.iter().any(|r| r.sound) {
        lacks.push(if yes.iter().all(|r| !r.opening_ok) {
            "the reply that says it is ready does not count: it did not open with the text's fingerprint".into()
        } else {
            "the reply that says it is ready does not count: a pointer or a quotation in it is broken".into()
        });
    }
    // A claim is known by its words: each reader's list may begin with a claim 1 of its own.
    let mut claims: BTreeMap<String, (String, bool)> = BTreeMap::new();
    for reply in replies {
        for claim in reply.claims() {
            let key = loose(&claim.words);
            let answered = reply.sound && !key.is_empty() && claim.answers == 1 && matches!(claim.given[..], ["holds" | "holds, but"]);
            let open = if key.is_empty() {
                format!("claim {} on a reader's list has no words, so no answer settles it", claim.number)
            } else if claim.answers > 1 {
                format!("claim {} has {} answers in one reply; ask the reader to number each answer once", claim.number, if claim.answers == 2 { "two".into() } else { claim.answers.to_string() })
            } else {
                format!("a claim was left open: {}", quoted(&claim.words))
            };
            claims.entry(key).or_insert((open, false)).1 |= answered;
        }
    }
    let open: Vec<&String> = claims.values().filter(|(_, answered)| !answered).map(|(why, _)| why).collect();
    if let Some(first) = open.first() {
        lacks.push(format!("{first}{}", if open.len() > 1 { format!(", and {} more like it", open.len() - 1) } else { String::new() }));
    }
    let no_claims = cites && claims.is_empty() && yes.iter().any(|r| r.sound && r.no_claims());
    if cites && claims.is_empty() && !no_claims {
        lacks.push("it cites a source, and no claims were listed for the reader".into());
    }
    Left { lacks, objection, no_claims, settled: unclear }
}

/// The sources a text's top names under `source` or `sources`, whatever the case of that word.
pub(crate) fn front_sources(front: &crate::frontmatter::Front) -> Vec<String> {
    let named = front.fields.keys().filter(|k| ["source", "sources"].iter().any(|s| k.eq_ignore_ascii_case(s)));
    named.flat_map(|k| front.list(k)).collect()
}

/// Every line of a text that code reads: what the lines of its top say, then its body.
pub(crate) fn lines_read(known: &Known, text: &str) -> Vec<String> {
    let (front, body) = crate::frontmatter::split(text);
    front.said.into_iter().map(|(_, said)| said).chain(crate::units::parse(body, known).read().map(|(_, line)| line.to_string())).collect()
}

/// Whether one line cites a source in any way CHK-23 names.
pub(crate) fn line_cites(known: &Known, line: &str) -> bool {
    known.cites(line) || refers(&markers::without_code(line))
}

/// Whether a text cites a source: a citation `check` holds to what it names, or, outside code, a paper's id, a numbered reference, or
/// sources named at its top.
pub(crate) fn cites(known: &Known, text: &str) -> bool {
    !front_sources(&crate::frontmatter::split(text).0).is_empty() || lines_read(known, text).iter().any(|line| line_cites(known, line))
}

/// Every paper id and numbered reference in `text`.
pub(crate) fn refs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let paper = |w: &str| crate::numbers::is_paper_id(w.trim_matches(|c: char| !c.is_alphanumeric()));
    for w in text.split_whitespace() {
        let bare = |p: &str| p.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
        let parts: Vec<String> = w.split(['(', ')', '[', ']', '<', '>', ',', ';', '|', '"']).filter(|p| paper(p)).map(bare).collect();
        if parts.is_empty() && paper(w) {
            out.push(bare(w));
        }
        out.extend(parts);
    }
    out.extend(numbered_references(text));
    out
}

fn refers(text: &str) -> bool {
    !refs(text).is_empty()
}

/// `[9]`, `[9, 12]` or `[^9]`. `[text][9]` and `[9](address)` are links, and `[9]: address` is where such a link goes.
fn numbered_references(text: &str) -> Vec<String> {
    text.match_indices('[').filter_map(|(open, _)| {
        let close = text[open..].find(']').map(|i| open + i)?;
        let (inner, before, after) = (text[open + 1..close].trim_start_matches('^'), &text[..open], &text[close + 1..]);
        let number = |n: &str| (1..=3).contains(&n.trim().len()) && n.trim().bytes().all(|b| b.is_ascii_digit());
        (inner.split([',', ';', '-', '–']).all(number) && !before.ends_with(']') && !after.starts_with(['(', ':'])).then(|| text[open..=close].to_string())
    }).collect()
}

/// The last override of each file, by its full path. A line that cannot be read is passed over.
fn overrides(root: &Path) -> BTreeMap<String, (String, String, String)> {
    let mut out = BTreeMap::new();
    for line in std::fs::read_to_string(root.join(LOG)).unwrap_or_default().lines() {
        let Some(v) = serde_json::from_str::<Value>(line).ok().filter(|v| v["result"] == "override") else { continue };
        let said = |v: &Value| v.as_str().unwrap_or_default().to_string();
        for t in v["unchecked"].as_array().into_iter().flatten() {
            out.insert(said(&t["path"]), (said(&v["day"]), said(&v["reason"]), said(&t["fingerprint"])));
        }
    }
    out
}

/// What is said of a finding that was to be confirmed: whether a reader was given its conclusion, and how many sources are only a summary or were not read
/// in full.
pub(crate) fn on_a_conclusion(lib: &Library, saved: &crate::findings::Saved) -> String {
    let given = reply::answers_to(lib, &saved.conclusion);
    let mut out: String = given.iter().map(|(day, verdict)| format!("A reader answered this conclusion on {day}: {verdict}\n")).collect();
    if given.is_empty() {
        out.push_str("No reply on file answers this conclusion in these words.\n");
    }
    let rel = crate::library::path_in(&lib.root, &saved.path);
    let text = std::fs::read_to_string(&saved.path).unwrap_or_default();
    let known = Known { library: Some(lib), section: rel.as_deref().and_then(crate::library::section_of), ..Default::default() };
    let sources = crate::sources::read(&known, rel.as_deref(), &text, false);
    out + &crate::sources::short_of_full(sources.summaries().len(), sources.unread().len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chk_23_a_text_cites_by_a_marker_a_pointer_a_paper_a_number_or_its_top() {
        // An empty library: nothing a text names in backticks is there.
        let empty = Library::new("/nonexistent-delphi-library");
        let known = Known { roots: vec![Path::new("/nonexistent-delphi")], library: Some(&empty), section: None };
        for text in ["It lags [s-tide].", "So [c-lag].", "It is so [source: a.md#L1-L2].", "See arXiv:2608.25553.", "(doi:10.1000/xyz123)", "It lags [9].", "It lags [9, 12] and [3–5].", "It lags.[^2]", "---\ntitle: T\nsources: [tide]\n---\nWords.\n"] {
            assert!(cites(&known, text), "{text}");
        }
        for text in ["A [link](https://example.org/a) and [one][1].\n\n[1]: https://example.org\n", "`[9]` and `[source: a.md#L1]`", "```\n[s-tide]\n```\n", "- [x] done\n- [ ] not", "In [2026] it rose 3.5 percent.", "[9](https://example.org)"] {
            assert!(!cites(&known, text), "{text}");
        }
    }
}
