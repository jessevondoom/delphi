//! `lookup <file>` (CHK-11): what arXiv, PubMed and Crossref have on record about the papers a file names by id. It is the one command
//! here that asks them. It sends ids and nothing else of the file, keeps to each registry's pace, asks again only when told to wait, and writes the
//! answers into the records of the sources the library holds, each as soon as it has it.

use crate::cli::{fail, Ctx, Outcome};
use crate::library::{self, Captured, Library, Record};
use crate::paper_ids::{self, Id, Mention, Named};
use crate::sources::at_lines;
use crate::relied_on::{List, Purpose};
use delphi_fetch::fact_fetch::Address;
use delphi_fetch::research::transport::{HttpTransport, Response, Transport};
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, Instant};

pub const LAST_LINE: &str = "Nothing on record is not proof that a paper is right.";
/// The most one answer may hold.
const MAX_ANSWER: usize = 8 << 20;
/// Ids in one question to PubMed.
const BATCH: usize = 50;
/// The one name these services are given. No address of a person goes with it, also where one is asked for.
const CLIENT: &str = concat!("delphi-lookup/", env!("CARGO_PKG_VERSION"));
const UNKNOWN: &str = "not known there; it may be mistyped, very new or registered elsewhere";

#[derive(Debug, Clone)]
pub struct Registry {
    pub name: &'static str,
    pub base: String,
    /// The least time from one question to the next.
    pub pause: Duration,
}

/// Which registries may be asked, at which address and pace: here and nowhere else.
#[derive(Debug, Clone)]
pub struct Registries {
    pub arxiv: Registry,
    pub pubmed: Registry,
    pub crossref: Registry,
    /// How long one answer may take.
    pub limit: Duration,
    /// How long to leave a registry alone that says "too many", before it is asked that once more.
    pub again: Duration,
    /// True only for `Registries::stand_in()` test doubles on localhost.
    pub stand_in: bool,
}

impl Default for Registries {
    fn default() -> Registries {
        let one = |name, base: &str, pause| Registry { name, base: base.into(), pause: Duration::from_millis(pause) };
        Registries {
            // One question every three seconds, one connection (arXiv's terms of use for its APIs). This is its OAI-PMH service: the one that
            // gives every version with its day and marks a withdrawn one, which the search API at export.arxiv.org does not.
            arxiv: one("arXiv", "https://oaipmh.arxiv.org", 3000),
            // Three a second without a key.
            pubmed: one("PubMed", "https://eutils.ncbi.nlm.nih.gov", 400),
            // At most five a second, one at a time, without a contact address. Now and then it says "too many" (status 429) at any pace,
            // and answers again a second later.
            crossref: one("Crossref", "https://api.crossref.org", 500),
            limit: Duration::from_secs(20),
            again: Duration::from_secs(5),
            stand_in: false,
        }
    }
}

impl Registries {
    /// All three at one address, with no pause: for a stand-in.
    pub fn stand_in(base: &str) -> Registries {
        let one = |name| Registry { name, base: base.into(), pause: Duration::ZERO };
        Registries { arxiv: one("arXiv"), pubmed: one("PubMed"), crossref: one("Crossref"), limit: Duration::from_secs(5), again: Duration::ZERO, stand_in: true }
    }

    fn of(&self, id: &Id) -> &Registry {
        match id {
            Id::Arxiv(_) => &self.arxiv,
            Id::Pubmed(_) | Id::Pmc(_) => &self.pubmed,
            Id::Doi(_) => &self.crossref,
        }
    }
}

fn registry_name(id: &Id) -> &'static str {
    match id {
        Id::Arxiv(_) => "arXiv",
        Id::Pubmed(_) | Id::Pmc(_) => "PubMed",
        Id::Doi(_) => "Crossref",
    }
}

/// A newer version, a correction, an expression of concern or a withdrawal.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Notice {
    kind: &'static str,
    day: String,
    address: String,
    /// Who told Crossref.
    by: Option<String>,
}

const WITHDRAWN: &str = "withdrawn";
const CONCERN: &str = "an expression of concern";
const CORRECTION: &str = "a correction";
pub(crate) const NEWER: &str = "a newer version";

impl Notice {
    /// As a record holds it. The address is encoded, so `; ` stands only between notices.
    fn on_record(&self) -> String {
        format!("{}, {}, {}", self.kind, self.day, self.address)
    }

    fn text(&self) -> String {
        format!("{}{}", self.on_record(), self.by.as_ref().map(|b| format!(" (from {b})")).unwrap_or_default())
    }
}

/// What a registry holds on one paper.
#[derive(Debug, Clone, Default)]
struct Known {
    /// The title first, then its other forms.
    titles: Vec<String>,
    notices: Vec<Notice>,
    /// arXiv's newest version and the moment it came out.
    newest: Option<(u32, String)>,
    /// The DOI this answer names for the same paper.
    doi: Option<Id>,
    /// The licences Crossref states for the paper.
    licences: Vec<String>,
    /// PubMed Central knows the paper, PubMed has no record of it: nothing its own registry said of it can be kept.
    no_record: bool,
}

#[derive(Debug, Clone)]
enum Reply {
    Known(Known),
    Unknown,
    /// Why there is no answer, and whether it was asked at all.
    Silent(String, bool),
}

struct Paper {
    id: Id,
    mentions: Vec<Mention>,
    versions: Vec<u32>,
    lines: Vec<usize>,
    /// Those that stand in a list under a heading for sources.
    listed: Vec<usize>,
    /// The records the work cites, by marker or by address.
    cited: Vec<String>,
    /// Every record here of this paper.
    records: Vec<Record>,
    reply: Reply,
    /// The registry of the id that the answer named for the same paper, and what it said: only what is wrong with the paper is taken from it.
    second: Option<(Id, Reply)>,
}

// ---- asking ----

/// One registry, asked at its pace, and left alone after two failures in a row.
struct Line<'a> {
    http: &'a HttpTransport,
    registry: &'a Registry,
    limit: Duration,
    again: Duration,
    last: Option<Instant>,
    failures: u32,
    closed: Option<String>,
    /// Where the last answer said to go, within the same records.
    moved: Option<String>,
    /// Whether the last question was sent.
    sent: bool,
    list: &'a List,
    /// What it is relied on for, or why it is not asked at all (CHK-25).
    purpose: Result<Purpose, String>,
}

impl Line<'_> {
    /// One question. Crossref answers for a DOI that has another name now with that name's place in its own records: there, once, and
    /// nowhere else, it is followed.
    fn get(&mut self, path: &str) -> Result<Response, String> {
        let got = self.once(path);
        let (Some(place), true) = (self.moved.take(), got.is_err()) else { return got };
        self.closed = None;
        self.failures -= 1;
        let got = self.once(&place);
        self.moved = None;
        got
    }

    fn once(&mut self, path: &str) -> Result<Response, String> {
        self.sent = false;
        if let Err(why) = &self.purpose {
            return Err(why.clone());
        }
        if let Some(why) = &self.closed {
            return Err(why.clone());
        }
        let mut got = self.send(path, self.registry.pause)?;
        if matches!(&got, Ok(r) if r.status == 429) {
            got = self.send(path, self.registry.pause.max(self.again))?;
        }
        let why = match got {
            Ok(r) if r.truncated => "its answer was too large".to_string(),
            Ok(r) if r.status == 200 || (r.status == 404 && r.body.starts_with(b"Resource not found")) => {
                self.failures = 0;
                return Ok(r);
            }
            Ok(r) if r.status == 429 => "it asked to be left alone for now, status 429".into(),
            Ok(r) => {
                let place = r.location.as_deref().map(|l| l.strip_prefix(&self.registry.base).unwrap_or(l)).filter(|l| r.status / 100 == 3 && l.starts_with("/works/") && path.starts_with("/works/"));
                self.moved = place.map(String::from);
                let there = r.location.as_deref().filter(|_| r.status / 100 == 3).and_then(|l| Address::parse(l).ok()).and_then(|a| self.list.refuses(a.host_str()?));
                there.map_or_else(|| format!("it answered with status {}", r.status), |why| format!("it sent on to {}", why.replacen(" is never opened", ", which is never opened", 1)))
            }
            Err(why) => why,
        };
        self.failures += 1;
        if self.failures > 1 || why.ends_with("429") {
            self.closed = Some(why.clone());
        }
        Err(why)
    }

    /// Send one question when `pause` has passed since the last. The outer error is a stop.
    fn send(&mut self, path: &str, pause: Duration) -> Result<Result<Response, String>, String> {
        while self.last.is_some_and(|t| t.elapsed() < pause) && !crate::wait::stopped() {
            std::thread::sleep(Duration::from_millis(20));
        }
        if crate::wait::stopped() {
            return Err("stopped".into());
        }
        self.sent = true;
        let got = self.http.get(&format!("{}{path}", self.registry.base), &[], MAX_ANSWER, self.limit);
        self.last = Some(Instant::now());
        Ok(got)
    }

    fn silent(&self, why: impl std::fmt::Display) -> Reply {
        let what = if self.purpose.is_err() { "was not asked" } else { "did not answer" };
        Reply::Silent(format!("{} {what} ({why})", self.registry.name), self.sent)
    }
}

const UNREADABLE: &str = "its answer could not be read";

/// All but the characters RFC 3986 leaves alone, so that no part of an id can end the path or start another.
const IN_PATH: &AsciiSet = &NON_ALPHANUMERIC.remove(b'-').remove(b'.').remove(b'_').remove(b'~');

fn doi_address(doi: &str) -> String {
    let (prefix, rest) = doi.split_once('/').unwrap_or((doi, ""));
    format!("https://doi.org/{}/{}", utf8_percent_encode(prefix, IN_PATH), utf8_percent_encode(rest, IN_PATH))
}

/// The text of the first `<name>` in a piece of XML, entities read.
fn element(xml: &str, name: &str) -> Option<String> {
    let from = xml.find(&format!("<{name}>"))? + name.len() + 2;
    let to = from + xml[from..].find(&format!("</{name}>"))?;
    Some(crate::html::decode_entities(xml[from..to].trim()))
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

fn month(word: &str) -> Option<usize> {
    MONTHS.iter().position(|m| *m == word).map(|i| i + 1)
}

/// `Wed, 02 Aug 2023 00:41:18 GMT` as `2023-08-02T00:41:18Z`.
fn moment(s: &str) -> Option<String> {
    let mut words = s.split_whitespace().skip(1);
    let (day, m, year, time) = (words.next()?.parse::<u8>().ok()?, month(words.next()?)?, words.next()?.parse::<u16>().ok()?, words.next()?);
    let clock = time.len() == 8 && time.bytes().enumerate().all(|(i, b)| if i == 2 || i == 5 { b == b':' } else { b.is_ascii_digit() });
    clock.then(|| format!("{year:04}-{m:02}-{day:02}T{time}Z"))
}

/// arXiv's record of a paper with its versions. One that arXiv's own page shows as "(withdrawn)" has the `source_type` `I`, or, as many
/// from before 2011, none and no text: `0kb`. Some say it only in the comment.
fn read_arxiv(paper: &str, xml: &str) -> Option<Reply> {
    if xml.contains("<error code='idDoesNotExist'") || xml.contains("<error code=\"idDoesNotExist\"") {
        return Some(Reply::Unknown);
    }
    // A record that was cut off may lack the version or the comment that tells of a withdrawal.
    if !xml.contains("</arXivRaw>") {
        return None;
    }
    let versions = xml.split("<version version=\"v").skip(1).map(|v| {
        let inside = v.split("</version>").next()?;
        let withdrawn = element(inside, "source_type").as_deref() == Some("I") || element(inside, "size").as_deref() == Some("0kb");
        Some((inside.split('"').next()?.parse::<u32>().ok()?, moment(&element(inside, "date")?)?, withdrawn))
    });
    let (n, came, withdrawn) = versions.collect::<Option<Vec<_>>>()?.into_iter().max()?;
    let withdrawn = withdrawn || element(xml, "comments").is_some_and(|c| told_in_comment(&c));
    let notice = Notice { kind: WITHDRAWN, day: came[..10].into(), address: format!("https://arxiv.org/abs/{paper}v{n}"), by: None };
    let doi = element(xml, "doi").and_then(|d| paper_ids::doi_alone(d.split_whitespace().next()?));
    Some(Reply::Known(Known { titles: element(xml, "title").into_iter().collect(), notices: withdrawn.then_some(notice).into_iter().collect(), newest: Some((n, came)), doi, no_record: false, ..Default::default() }))
}

/// Whether an author's comment says that this paper has been withdrawn: here, not from a journal, and not another paper.
fn told_in_comment(comment: &str) -> bool {
    let low = comment.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    let ends = |rest: &str| !rest.starts_with(" from ") || rest.starts_with(" from arxiv") || rest.starts_with(" from the arxiv");
    let after = |lead: &str| low.match_indices(lead).any(|(i, _)| ends(&low[i + lead.len()..]));
    let paper = ["this paper", "this article", "this manuscript", "this submission", "this preprint", "this work", "the paper"];
    let said = paper.iter().any(|p| ["has been withdrawn", "is withdrawn", "was withdrawn", "is being withdrawn", "has been retracted"].iter().any(|v| after(&format!("{p} {v}"))));
    let alone = low.split(['.', ',', ';', ':']).map(str::trim).any(|part| {
        ["withdrawn", "paper withdrawn", "paper has been withdrawn", "temporarily withdrawn"].iter().any(|w| part.strip_prefix(w).is_some_and(|rest| rest.is_empty() || [" by ", " due to ", " because ", " pending "].iter().any(|n| rest.starts_with(n))))
    });
    said || alone
}

/// `Lancet. 2010 Feb 6;375(9713):445.` as `2010-02-06`, as far as a day is given.
fn day_of_print(source: &str) -> String {
    let words: Vec<&str> = source.split(['.', ' ', ';', ':']).filter(|w| !w.is_empty()).collect();
    let number = |w: Option<&&str>, len: usize| w.filter(|w| w.len() <= len && w.bytes().all(|b| b.is_ascii_digit())).and_then(|w| w.parse::<u32>().ok());
    let Some(at) = words.iter().position(|w| w.len() == 4 && number(Some(w), 4).is_some_and(|y| (1700..2200).contains(&y))) else { return NO_DAY.into() };
    match (words.get(at + 1).and_then(|w| month(w)), number(words.get(at + 2), 2)) {
        (Some(m), Some(d)) => format!("{}-{m:02}-{d:02}", words[at]),
        (Some(m), None) => format!("{}-{m:02}", words[at]),
        _ => words[at].into(),
    }
}

const NO_DAY: &str = "no day given";

/// Whether a registered title is marked as a withdrawn paper's: `RETRACTED: …`, `Retracted Article: …`, `[Retracted] …`, or no more than
/// that word. "Retracted articles: a survey" is a paper about them.
fn told_in_title(title: &str) -> bool {
    let title = title.trim().trim_start_matches('[');
    let low = title.to_lowercase();
    let marked = ["retracted article", "retracted", "withdrawn article", "withdrawn"].iter().any(|w| low.strip_prefix(w).is_some_and(|rest| rest.trim_start().starts_with([':', ']'])));
    let whole = low.trim_matches(|c: char| !c.is_alphabetic());
    let shouted = title.starts_with("RETRACTED") || title.starts_with("WITHDRAWN");
    marked || ["retracted", "withdrawn", "retracted article", "article retracted", "article withdrawn", "this article has been retracted", "this article has been withdrawn"].contains(&whole) || (shouted && title.chars().any(char::is_lowercase))
}

/// A withdrawal that a registry tells only in the title it holds, or in the kind of paper.
fn told_otherwise(known: &mut Known, marked: bool, address: String) {
    let titled = known.titles.first().is_some_and(|t| told_in_title(t));
    if (marked || titled) && !known.notices.iter().any(|n| n.kind == WITHDRAWN) {
        known.notices.push(Notice { kind: WITHDRAWN, day: NO_DAY.into(), address, by: None });
    }
}

/// The value of one kind of id in a summary.
fn article_id<'a>(one: &'a Value, kind: &str) -> Option<&'a str> {
    one["articleids"].as_array()?.iter().find(|a| a["idtype"] == kind)?["value"].as_str()
}

fn named_doi(one: &Value) -> Option<Id> {
    article_id(one, "doi").and_then(paper_ids::doi_alone)
}

/// One paper in PubMed's summary.
fn read_pubmed(id: &str, one: &Value) -> Reply {
    if one["error"].as_str().is_some() {
        return Reply::Unknown;
    }
    let here = format!("https://pubmed.ncbi.nlm.nih.gov/{id}/");
    let mut known = Known { titles: ["title", "vernaculartitle"].iter().filter_map(|k| one[k].as_str()).filter(|t| !t.is_empty()).map(plain).collect(), doi: named_doi(one), ..Default::default() };
    for r in one["references"].as_array().into_iter().flatten() {
        let kind = match r["reftype"].as_str().unwrap_or_default().to_lowercase().as_str() {
            "retraction in" | "partial retraction in" | "retracted and republished in" => WITHDRAWN,
            "expression of concern in" => CONCERN,
            "erratum in" | "corrected and republished in" => CORRECTION,
            "update in" => NEWER,
            _ => continue,
        };
        let address = r["pmid"].as_u64().filter(|n| *n > 0).map_or_else(|| here.clone(), |n| format!("https://pubmed.ncbi.nlm.nih.gov/{n}/"));
        known.notices.push(Notice { kind, day: day_of_print(r["refsource"].as_str().unwrap_or_default()), address, by: None });
    }
    let marked = one["pubtype"].as_array().into_iter().flatten().any(|t| t.as_str() == Some("Retracted Publication"));
    told_otherwise(&mut known, marked, here);
    Reply::Known(known)
}

/// Crossref's record of a DOI. Its kinds of update are free text; one that is none of ours is left out.
fn read_crossref(doi: &str, body: &[u8]) -> Option<Reply> {
    let v: Value = serde_json::from_slice(body).ok()?;
    let m = v["message"].as_object()?;
    let all = |key: &str| m.get(key).and_then(Value::as_array).into_iter().flatten();
    let mut known = Known { titles: ["title", "subtitle", "original-title", "short-title"].iter().flat_map(|k| all(k)).filter_map(Value::as_str).map(plain).collect(), ..Default::default() };
    for u in all("updated-by") {
        let kind = match u["type"].as_str().unwrap_or_default().to_lowercase().replace('-', "_") {
            t if t.contains("retra") || t == "withdrawal" || t == "removal" => WITHDRAWN,
            t if t == "expression_of_concern" => CONCERN,
            t if t == "new_version" || t == "new_edition" => NEWER,
            t if t.starts_with("correct") || t.starts_with("err") || ["corrigendum", "addendum", "clarification"].contains(&t.as_str()) => CORRECTION,
            _ => continue,
        };
        let day: Vec<String> = u["updated"]["date-parts"][0].as_array().into_iter().flatten().filter_map(Value::as_u64).map(|n| format!("{n:02}")).collect();
        let address = doi_address(u["DOI"].as_str().unwrap_or(doi));
        let by = u["source"].as_str().map(|s| if s == "publisher" { "the publisher".into() } else { shown(s, 40) });
        if !known.notices.iter().any(|n| n.kind == kind && n.address.eq_ignore_ascii_case(&address)) {
            known.notices.push(Notice { kind, day: if day.is_empty() { NO_DAY.into() } else { day.join("-") }, address, by });
        }
    }
    for stated in all("license").filter_map(|l| l["URL"].as_str()).map(|s| shown(s.trim(), 300)) {
        if !stated.is_empty() && !known.licences.contains(&stated) {
            known.licences.push(stated);
        }
    }
    told_otherwise(&mut known, false, doi_address(doi));
    Some(Reply::Known(known))
}

/// A registered title without the tags and entities some hold.
fn plain(title: &str) -> String {
    let (mut out, mut rest) = (String::new(), title);
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        let tag = rest[at + 1..].starts_with(|c: char| c == '/' || c.is_ascii_alphabetic()).then(|| rest[at..].find('>')).flatten();
        out.push_str(if tag.is_some() { "" } else { "<" });
        rest = &rest[at + tag.map_or(1, |end| end + 1)..];
    }
    out.push_str(rest);
    crate::html::decode_entities(&out)
}

/// PubMed's summaries of `ids` from one of its databases, each id with its own.
fn summaries(line: &mut Line, db: &str, ids: &[String]) -> Vec<(String, Result<Value, String>)> {
    let mut out = Vec::new();
    for some in ids.chunks(BATCH) {
        let got = line.get(&format!("/entrez/eutils/esummary.fcgi?db={db}&retmode=json&tool=delphi&id={}", some.join(",")));
        let read = got.and_then(|r| serde_json::from_slice::<Value>(&r.body).ok().filter(|v| v["result"].is_object()).ok_or(UNREADABLE.into()));
        for id in some {
            let one = read.clone().and_then(|v| {
                let one = &v["result"][id];
                let unknown = one["error"].as_str().is_some_and(|e| e.contains("cannot get document summary"));
                if one["title"].is_string() || unknown { Ok(one.clone()) } else { Err(UNREADABLE.into()) }
            });
            out.push((id.clone(), one));
        }
    }
    out
}

/// The three registries during one run, and every answer so far: no id is asked about twice.
struct Asking<'a> {
    arxiv: Line<'a>,
    pubmed: Line<'a>,
    crossref: Line<'a>,
    answers: Vec<(Id, Reply)>,
}

impl Asking<'_> {
    fn known(&self, id: &Id) -> Option<&Reply> {
        self.answers.iter().find(|(i, _)| i.same(id)).map(|(_, r)| r)
    }

    /// The answer of an id's own registry. `next` are the PubMed ids still to come: many go in one question.
    fn about(&mut self, id: &Id, next: &[Id]) -> Reply {
        if let Some(reply) = self.known(id) {
            return reply.clone();
        }
        let (line, got) = match id {
            Id::Arxiv(paper) => {
                let got = self.arxiv.get(&format!("/oai?verb=GetRecord&metadataPrefix=arXivRaw&identifier=oai:arXiv.org:{paper}"));
                (&self.arxiv, got.and_then(|r| read_arxiv(paper, &String::from_utf8_lossy(&r.body)).ok_or(UNREADABLE.into())))
            }
            Id::Doi(doi) => {
                let got = self.crossref.get(&format!("/works/{}", utf8_percent_encode(doi, IN_PATH)));
                (&self.crossref, got.and_then(|r| if r.status == 404 { Ok(Reply::Unknown) } else { read_crossref(doi, &r.body).ok_or(UNREADABLE.into()) }))
            }
            _ => {
                self.batch(next);
                return self.known(id).cloned().unwrap_or_else(|| self.pubmed.silent(UNREADABLE));
            }
        };
        let reply = got.unwrap_or_else(|why| line.silent(why));
        self.answers.push((id.clone(), reply.clone()));
        reply
    }

    /// PubMed's answers about its own papers, and about those of PubMed Central by the PubMed id that one gives.
    fn batch(&mut self, ids: &[Id]) {
        let pmc: Vec<String> = ids.iter().filter_map(|i| if let Id::Pmc(n) = i { Some(n.clone()) } else { None }).collect();
        let mut wanted: Vec<(Id, String)> = ids.iter().filter(|i| matches!(i, Id::Pubmed(_))).map(|i| (i.clone(), i.text())).collect();
        for (n, one) in summaries(&mut self.pubmed, "pmc", &pmc) {
            let reply = match one {
                Err(why) => self.pubmed.silent(why),
                Ok(v) if v["error"].is_string() => Reply::Unknown,
                Ok(v) => match article_id(&v, "pmid").filter(|s| s.len() <= 9 && s.parse::<u64>().is_ok_and(|n| n > 0)) {
                    Some(pmid) => {
                        wanted.push((Id::Pmc(n), pmid.into()));
                        continue;
                    }
                    None => Reply::Known(Known { titles: v["title"].as_str().map(plain).into_iter().collect(), doi: named_doi(&v), no_record: true, ..Default::default() }),
                },
            };
            self.answers.push((Id::Pmc(n), reply));
        }
        let mut pmids: Vec<String> = wanted.iter().map(|(_, n)| n.clone()).filter(|n| self.known(&Id::Pubmed(n.clone())).is_none()).collect();
        pmids.sort();
        pmids.dedup();
        for (pmid, one) in summaries(&mut self.pubmed, "pubmed", &pmids) {
            let reply = one.map_or_else(|why| self.pubmed.silent(why), |v| read_pubmed(&pmid, &v));
            self.answers.push((Id::Pubmed(pmid), reply));
        }
        for (id, pmid) in wanted.into_iter().filter(|(id, _)| matches!(id, Id::Pmc(_))) {
            if let Some(reply) = self.known(&Id::Pubmed(pmid)).cloned() {
                self.answers.push((id, reply));
            }
        }
    }
}

/// The oldest moment a record of this paper was last asked about: none at all comes first, and a paper with no record here last, for
/// nothing of it can be kept.
fn turn(paper: &Paper) -> (bool, String) {
    (paper.records.is_empty(), paper.records.iter().map(|r| r.front.text("last_asked").unwrap_or_default().to_string()).min().unwrap_or_default())
}

/// The least time the questions known beforehand take, at each registry's pace and with a second for each answer.
fn expected(papers: &[Paper], registries: &Registries) -> Duration {
    let (mut time, mut pubmed) = (Duration::ZERO, 0);
    for paper in papers {
        match paper.id {
            Id::Pubmed(_) | Id::Pmc(_) => pubmed += 1,
            _ => time += registries.of(&paper.id).pause.max(Duration::from_secs(1)),
        }
        // Most answers of PubMed name a DOI, and that one is asked about too.
        if matches!(paper.id, Id::Pubmed(_) | Id::Pmc(_)) {
            time += registries.crossref.pause.max(Duration::from_secs(1));
        }
    }
    time + Duration::from_secs(pubmed_questions(pubmed))
}

fn pubmed_questions(papers: usize) -> u64 {
    papers.div_ceil(BATCH) as u64 * 2
}

const KEPT: &str = "What was learned until then is in the records of the library; run the same command again for the rest.";

/// Ask about every paper, and write what is learned of each as soon as its registries have been asked. What could not be written.
fn ask<'a>(papers: &mut [Paper], registries: &'a Registries, list: &'a List, lib: Option<&Library>) -> Result<Vec<String>, String> {
    let http = HttpTransport::named(CLIENT)?.allow_private(registries.stand_in).respect_proxy(true);
    let line = |registry: &'a Registry| Line { http: &http, list, purpose: list.registry(registry.name, &registry.base), registry, limit: registries.limit, again: registries.again, last: None, failures: 0, closed: None, moved: None, sent: false };
    let mut asking = Asking { arxiv: line(&registries.arxiv), pubmed: line(&registries.pubmed), crossref: line(&registries.crossref), answers: vec![] };
    let mut order: Vec<usize> = (0..papers.len()).collect();
    order.sort_by_key(|&i| turn(&papers[i]));
    let step = crate::wait::start(format!("asking the registries about {}, which takes about {}", count(papers.len(), "paper", "papers"), spent(expected(papers, registries))), None).kept(KEPT);
    let (mut waiting, mut failed, mut done) = (order.clone(), Vec::new(), 0);
    while !waiting.is_empty() {
        step.count(done, papers.len());
        let at = waiting.remove(0);
        let ids: Vec<Id> = [at].iter().chain(&waiting).map(|&i| papers[i].id.clone()).filter(|i| matches!(i, Id::Pubmed(_) | Id::Pmc(_))).take(BATCH).collect();
        let reply = asking.about(&papers[at].id, &ids);
        if crate::wait::stopped() {
            break;
        }
        // Another paper of the same question that is to be asked nowhere else is finished now too.
        let ready: Vec<usize> = waiting.iter().copied().filter(|&i| asking.known(&papers[i].id).is_some_and(|r| !matches!(r, Reply::Known(k) if k.doi.is_some()))).collect();
        for i in ready {
            waiting.retain(|&w| w != i);
            let reply = asking.known(&papers[i].id).cloned().unwrap_or(Reply::Unknown);
            finish(&mut papers[i], reply, None);
            done += 1;
            failed.extend(lib.map(|l| write(l, &papers[i])).unwrap_or_default());
        }
        let named = if let Reply::Known(k) = &reply { k.doi.clone().filter(|d| !d.same(&papers[at].id)) } else { None };
        let second = named.map(|id| {
            let reply = asking.about(&id, &[]);
            (id, reply)
        });
        if crate::wait::stopped() {
            break;
        }
        finish(&mut papers[at], reply, second);
        done += 1;
        failed.extend(lib.map(|l| write(l, &papers[at])).unwrap_or_default());
    }
    Ok(failed)
}

/// What is now known of a paper from its own registry and the second one.
fn finish(paper: &mut Paper, reply: Reply, second: Option<(Id, Reply)>) {
    (paper.reply, paper.second) = (reply, second);
    if let Some((_, Reply::Known(k))) = &mut paper.second {
        k.notices.retain(|n| n.kind != NEWER);
        k.newest = None;
    }
    if matches!(&paper.reply, Reply::Known(k) if k.no_record) {
        let none = "PubMed Central knows this paper, but PubMed has no record of it, nor Crossref by a DOI";
        match paper.second.take() {
            Some((id, Reply::Known(k))) => paper.second = Some((id, Reply::Known(k))),
            Some((_, Reply::Silent(why, _))) => paper.reply = Reply::Silent(format!("PubMed Central knows this paper, but PubMed has no record of it, and {why}"), true),
            _ => paper.reply = Reply::Silent(none.into(), true),
        }
    }
}

// ---- comparing ----

/// Text from outside, for one line of output.
fn shown(s: &str, max: usize) -> String {
    crate::quote_context::escape_untrusted(s, max)
}

/// A title's words: each whole, and in its parts, so that `Pre-training`, `Pretraining` and `pre training` can meet, and `&` as "and".
fn words(s: &str) -> Vec<(String, Vec<String>)> {
    let s = s.replace('&', " and ");
    let split = s.split_whitespace().map(|w| {
        let w = w.to_lowercase();
        (w.chars().filter(|c| c.is_alphanumeric()).collect::<String>(), w.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).map(String::from).collect())
    });
    split.filter(|(whole, _)| !whole.is_empty()).collect()
}

/// Whether fewer than four in five of the words of `given` stand in the registered title.
fn another_title(given: &str, registered: &[String]) -> bool {
    let held: std::collections::HashSet<String> = registered.iter().flat_map(|t| words(t)).flat_map(|(whole, parts)| parts.into_iter().chain([whole])).collect();
    let given = words(given);
    let standing = given.iter().filter(|(whole, parts)| held.contains(whole) || parts.iter().all(|p| held.contains(p))).count();
    !held.is_empty() && !given.is_empty() && standing * 5 < given.len() * 4
}

/// The version a record names, in its address or as `paper` where `capture` found it on the page or in the stamp (CAP-12), or else the
/// moment the text held here was saved.
fn saved_as(record: &Record) -> (Option<u32>, Option<String>) {
    let address = record.front.text("address").map(paper_ids::of_address);
    if let Some(Named::Paper(_, Some(v))) = address {
        return (Some(v), None);
    }
    let own = |id: &Id| matches!(&address, Some(Named::Paper(a, _)) if a.same(id));
    if let Some(v) = crate::page_facts::papers_of(&record.front).into_iter().find_map(|(id, v)| v.filter(|_| own(&id))) {
        return (Some(v), None);
    }
    let front = &record.front;
    let saved = match (front.text("capture"), front.text("sha256")) {
        (_, None) => None,
        // The day of a failed capture is not the day of the text; the list has that.
        (Some("failed"), Some(sha)) => front.list("captures").iter().find_map(|c| c.strip_prefix(sha).map(|t| t.trim().to_string())),
        _ => front.text("captured").map(String::from),
    };
    (None, saved)
}

/// Whether a day or moment falls before another, as far as both are given.
fn earlier(a: &str, b: &str) -> bool {
    let n = a.len().min(b.len());
    a.get(..n) < b.get(..n)
}

/// Why the text of this record is older than the newest version, if it is.
fn older(record: &Record, newest: &(u32, String)) -> Option<String> {
    match saved_as(record) {
        (Some(v), _) if v < newest.0 => Some(format!("the source saved here is v{v}")),
        (None, Some(saved)) if earlier(&saved, &newest.1) => Some(format!("the text here was saved {}, before it", shown(saved.get(..10).unwrap_or(&saved), 20))),
        _ => None,
    }
}

fn newest_address(paper: &Paper, v: u32) -> String {
    format!("https://arxiv.org/abs/{}v{v}", paper.id.text())
}

#[derive(Debug)]
struct Note {
    kind: &'static str,
    text: String,
}

/// What there is to say about one paper as this work uses it.
fn notes(paper: &Paper, lib: Option<&Library>) -> Vec<Note> {
    let known = match &paper.reply {
        Reply::Known(known) => known,
        Reply::Unknown => return vec![Note { kind: "unknown id", text: UNKNOWN.into() }],
        Reply::Silent(..) => return vec![],
    };
    let mut out: Vec<Note> = known.notices.iter().map(|n| Note { kind: n.kind, text: n.text() }).collect();
    if let Some((id, Reply::Known(second))) = &paper.second {
        out.extend(second.notices.iter().map(|n| Note { kind: n.kind, text: format!("{} (at {}{})", n.on_record(), registry_name(id), n.by.as_ref().map(|b| format!(", from {b}")).unwrap_or_default()) }));
    }
    if let Some(newest) = known.newest.as_ref().filter(|_| known.notices.is_empty()) {
        let mut why: Vec<String> = Vec::new();
        let named: Vec<String> = paper.versions.iter().filter(|v| **v < newest.0).map(|v| format!("v{v}")).collect();
        if !named.is_empty() {
            why.push(format!("this work names {}", named.join(", ")));
        }
        let used = paper.records.iter().filter(|r| paper.cited.is_empty() || paper.cited.contains(&r.rel));
        for reason in used.filter_map(|r| older(r, newest)) {
            if !why.contains(&reason) {
                why.push(reason);
            }
        }
        if !why.is_empty() {
            out.push(Note { kind: NEWER, text: format!("a newer version is out: v{}, {}, {}; {}", newest.0, &newest.1[..10], newest_address(paper, newest.0), why.join("; ")) });
        }
    }
    let (mut saved, mut in_full) = (Vec::new(), false);
    if let Some(lib) = lib.filter(|_| paper.mentions.iter().any(|m| m.words_before.is_some())) {
        for r in &paper.records {
            if let Captured::Text(t) = lib.captured(r) {
                saved.push(crate::check::loose(&t));
                in_full |= r.front.text("address").is_some_and(|a| crate::sources::summary_of(a).is_none());
            }
        }
    }
    for m in &paper.mentions {
        let quotation = |w: &&String| {
            let w = crate::check::loose(w.trim_end_matches(['.', ',', ';', ':']));
            saved.iter().any(|t| t.contains(&w))
        };
        let title = m.link_title.as_ref().or_else(|| m.words_before.as_ref().filter(|w| (in_full || paper.listed.contains(&m.line)) && !quotation(w)));
        if let Some(title) = title.filter(|t| another_title(t, &known.titles)) {
            let registered = known.titles.first().map(|t| shown(t, 160)).unwrap_or_default();
            let text = format!("this link may lead to another paper: the work says \"{}\", registered is \"{registered}\" ({})", shown(title, 160), at_lines(&[m.line]));
            if !out.iter().any(|n| n.text == text) {
                out.push(Note { kind: "another paper", text });
            }
        }
    }
    out
}

// ---- the record of a source ----

const FOUND: &str = "found";
const NOT_KNOWN: &str = "not known";

/// What one registry said of the source itself, for its record: nothing of the work that was looked up.
fn on_record(reply: &Reply, id: &Id, record: &Record) -> Option<String> {
    match reply {
        Reply::Silent(..) => None,
        Reply::Unknown => Some(NOT_KNOWN.into()),
        Reply::Known(k) if k.no_record => None,
        Reply::Known(k) => {
            let newer = k.newest.as_ref().filter(|n| k.notices.is_empty() && older(record, n).is_some());
            let newer = newer.map(|(v, came)| format!("{NEWER}, v{v} {}, https://arxiv.org/abs/{}v{v}", &came[..10], id.text()));
            Some([FOUND.to_string()].into_iter().chain(k.notices.iter().map(Notice::on_record)).chain(newer).collect::<Vec<_>>().join("; "))
        }
    }
}

/// An entry of `registry`: whose answer, of which day, and what it says.
fn entry(line: &str) -> Option<(&str, &str, &str)> {
    let (head, said) = line.split_once(": ")?;
    let (name, day) = head.rsplit_once(' ')?;
    crate::decisions::is_real_date(day).then_some((name, day, said))
}

/// The corrections, expressions of concern, withdrawals and newer versions a source's record holds, each with who said so and when.
pub fn held(front: &crate::frontmatter::Front) -> Vec<String> {
    let mut out = Vec::new();
    for line in front.list("registry") {
        let Some((name, day, said)) = entry(&line) else { continue };
        for one in said.split("; ").filter(|s| *s != FOUND && *s != NOT_KNOWN) {
            // Text saved from arXiv since that version came out is not older than it any more. PubMed and Crossref name a paper of its own.
            let since = one.strip_prefix(NEWER).filter(|_| name == "arXiv").and_then(|r| r.split([' ', ',']).find(|w| crate::decisions::is_real_date(w)));
            let record = Record { rel: String::new(), front: front.clone(), body: String::new() };
            let version = one.strip_prefix(NEWER).and_then(|r| r.strip_prefix(", v")).and_then(|r| r.split([' ', ',']).next()?.parse::<u32>().ok());
            let known = match (since, saved_as(&record)) {
                (Some(_), (Some(v), _)) => version.is_some_and(|newer| v >= newer),
                (Some(came), (None, Some(saved))) => saved.get(..10).is_some_and(|d| crate::decisions::is_real_date(d) && d > came),
                _ => false,
            };
            if known {
                continue;
            }
            out.push(format!("{} ({name}, asked {day})", crate::status::clean(one)));
        }
    }
    out
}

/// Whether the last answer of the registry of the source's own id was that it does not know it.
pub fn unknown_at_its_own(front: &crate::frontmatter::Front) -> bool {
    let Some(Named::Paper(id, _)) = front.text("address").map(paper_ids::of_address) else { return false };
    front.list("registry").iter().filter_map(|l| entry(l)).any(|(name, _, said)| name == registry_name(&id) && said == NOT_KNOWN)
}

/// Write what was learned of a paper into the records held of it; what could not be written. A registry that did not answer leaves its
/// earlier answer as it was, and one that was not asked leaves no trace at all.
fn write(lib: &Library, paper: &Paper) -> Vec<String> {
    if matches!(paper.reply, Reply::Silent(_, false)) {
        return vec![];
    }
    let (today, now) = (crate::decisions::today(), crate::capture::now_utc());
    let licences = match (&paper.id, &paper.reply) {
        (Id::Doi(_), Reply::Known(k)) => k.licences.as_slice(),
        _ => &[],
    };
    let mut failed = Vec::new();
    for record in &paper.records {
        let own = on_record(&paper.reply, &paper.id, record).map(|said| (registry_name(&paper.id), said));
        let second = paper.second.as_ref().and_then(|(id, reply)| Some((registry_name(id), on_record(reply, id, record)?)));
        let said: Vec<(&str, String)> = own.into_iter().chain(second).collect();
        let written = crate::capture::write_registry(lib, &record.rel, |held| {
            held.registry.retain(|l| entry(l).is_some_and(|(n, _, _)| !said.iter().any(|(name, _)| *name == n)));
            held.registry.extend(said.iter().map(|(name, said)| format!("{name} {today}: {said}")));
            held.looked_up = held.registry.iter().filter_map(|l| entry(l)).map(|(_, day, _)| day.to_string()).min();
            held.last_asked = Some(now.clone());
            for stated in licences {
                held.licences.retain(|[l, from, _]| l != stated || from != "Crossref");
                held.licences.push([stated.clone(), "Crossref".into(), today.clone()]);
            }
        });
        if let Err(why) = written {
            failed.push(format!("{}: {why}", record.rel));
        }
    }
    failed
}

// ---- the command ----

/// The papers of a work, and the lines of what cannot be looked up.
#[derive(Default)]
struct Found {
    papers: Vec<Paper>,
    malformed: Vec<(String, &'static str, Vec<usize>)>,
    without: Vec<(String, Vec<usize>)>,
}

impl Found {
    fn paper(&mut self, id: Id, line: usize) -> &mut Paper {
        let at = self.papers.iter().position(|p| p.id.same(&id)).unwrap_or_else(|| {
            self.papers.push(Paper { id, mentions: vec![], versions: vec![], lines: vec![], listed: vec![], cited: vec![], records: vec![], reply: Reply::Silent(String::new(), false), second: None });
            self.papers.len() - 1
        });
        let paper = &mut self.papers[at];
        if !paper.lines.contains(&line) {
            paper.lines.push(line);
            paper.lines.sort_unstable();
        }
        paper
    }

    fn no_id(&mut self, what: String, line: usize) {
        match self.without.iter_mut().find(|(w, _)| *w == what) {
            Some((_, lines)) if lines.contains(&line) => {}
            Some((_, lines)) => lines.push(line),
            None => self.without.push((what, vec![line])),
        }
    }

    fn not_an_id(&mut self, words: String, form: &'static str, line: usize) {
        match self.malformed.iter_mut().find(|(w, f, _)| *w == words && *f == form) {
            Some((_, _, lines)) if lines.contains(&line) => {}
            Some((_, _, lines)) => lines.push(line),
            None => self.malformed.push((words, form, vec![line])),
        }
    }
}

fn is_item(line: &str) -> bool {
    let t = line.trim_start();
    let number = t.bytes().take_while(u8::is_ascii_digit).count();
    t.starts_with("- ") || t.starts_with("* ") || t.starts_with("+ ") || (number > 0 && (t[number..].starts_with(". ") || t[number..].starts_with(") ")))
}

/// The headings under which a list is a list of sources.
const FOR_SOURCES: [&str; 11] = ["sources", "references", "references and notes", "sources and notes", "bibliography", "works cited", "literature", "literature cited", "citations", "further reading", "reference list"];

/// Which lines stand in a list under a heading for sources, an item's further lines too.
fn listed(rows: &[&str]) -> Vec<bool> {
    let (mut under, mut inside) = (false, false);
    let line = |row: &&str| {
        let words = row.trim_matches(|c: char| !c.is_alphabetic()).to_lowercase();
        let named = !is_item(row) && FOR_SOURCES.contains(&words.as_str());
        if named || row.starts_with('#') || (row.starts_with("**") && row.trim_end().ends_with("**")) {
            (under, inside) = (named, false);
        } else if !row.trim().is_empty() {
            inside = under && (is_item(row) || (inside && row.starts_with([' ', '\t'])));
        }
        inside && !row.trim().is_empty()
    };
    rows.iter().map(line).collect()
}

/// Every source of the work: by its markers, by the ids and addresses in its text, and the items under a heading for sources.
fn find(known: &crate::answer::Known, rel: Option<&str>, text: &str, answer: bool) -> Found {
    let lib = known.library;
    let mut found = Found::default();
    let section = rel.and_then(library::section_of);
    // Of a source's own record only its address names a paper; an earlier answer in it names notices.
    let own = rel.and_then(library::kind_of) == Some("sources");
    let text = if own { text.split('\n').map(|l| if l.starts_with("address:") { l } else { "" }).collect::<Vec<_>>().join("\n") } else { text.to_string() };
    let report = crate::sources::read(known, rel, &text, answer);
    for (label, address, lines) in report.cited() {
        let id = label.strip_prefix("s-").filter(|_| address != Some(label));
        for &line in lines {
            match (id, address.map(paper_ids::of_address)) {
                (Some(id), Some(Named::Paper(paper, _))) => {
                    let record = lib.and_then(|l| l.source_for(section, id)).map(|r| r.rel);
                    let paper = found.paper(paper, line);
                    paper.cited.extend(record.filter(|r| !paper.cited.contains(r)));
                }
                (Some(_), Some(Named::Malformed(words, form))) => found.not_an_id(words, form, line),
                (_, Some(Named::Address(a))) => found.no_id(a, line),
                (_, None) => found.no_id(label.to_string(), line),
                // An address in the text itself is read with the text.
                _ => {}
            }
        }
    }
    let mentions = paper_ids::mentions(&text);
    let rows: Vec<&str> = text.lines().collect();
    let listed = listed(&rows);
    for m in mentions.iter().cloned() {
        let line = m.line;
        match m.named.clone() {
            Named::Paper(id, version) => {
                let paper = found.paper(id, line);
                if let Some(v) = version.filter(|v| !paper.versions.contains(v)) {
                    paper.versions.push(v);
                }
                if listed[line - 1] {
                    paper.listed.push(line);
                }
                paper.mentions.push(m);
            }
            Named::Malformed(words, form) => found.not_an_id(words, form, line),
            // One item of a list is one source: its id is enough.
            Named::Address(_) if is_item(rows[line - 1]) && mentions.iter().any(|o| o.line == line && !matches!(o.named, Named::Address(_))) => {}
            Named::Address(a) => found.no_id(a, line),
        }
    }
    for (i, row) in rows.iter().enumerate() {
        if listed[i] && is_item(row) && !mentions.iter().any(|m| m.line == i + 1) && !found.without.iter().any(|(_, l)| l.contains(&(i + 1))) && !found.papers.iter().any(|p| p.lines.contains(&(i + 1))) {
            found.no_id(row.trim().to_string(), i + 1);
        }
    }
    found
}

/// Give each paper the records the library holds of it.
fn attach(lib: &Library, papers: &mut [Paper]) {
    if papers.is_empty() {
        return;
    }
    for rel in lib.files().into_iter().filter(|f| library::kind_of(f) == Some("sources")) {
        let Some(record) = lib.read(&rel) else { continue };
        let Some(Named::Paper(id, _)) = record.front.text("address").map(paper_ids::of_address) else { continue };
        if let Some(p) = papers.iter_mut().find(|p| p.id.same(&id)) {
            p.records.push(record);
        }
    }
}

/// A length of time, for a line that says how long this will take.
fn spent(t: Duration) -> String {
    match t.as_secs().max(1) {
        s if s < 90 => count(s as usize, "second", "seconds"),
        s => count(s.div_ceil(60) as usize, "minute", "minutes"),
    }
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub fn run_with(ctx: &Ctx, registries: &Registries) -> Outcome {
    let [file] = ctx.args.as_slice() else {
        return fail(2, "lookup takes one file", "run `delphi lookup <file>`");
    };
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) => return fail(2, format!("cannot read {file}: {e}"), "give a readable file"),
    };
    let (lib, unread) = match crate::cli::library(ctx) {
        Ok(lib) => (Some(lib), None),
        Err(why) => (None, Some(shown(&why, 300))),
    };
    let rel = lib.as_ref().and_then(|l| library::path_in(&l.root, Path::new(file)));
    let Found { mut papers, malformed, without } = crate::cli::with_known(ctx, lib.as_ref(), Path::new(file), |known| find(known, rel.as_deref(), &text, crate::cli::is_answer(ctx, &text)));
    if let Some(lib) = &lib {
        attach(lib, &mut papers);
    }
    // What must never be opened is known also when the library's records cannot be read; when not even its place is, nothing is opened.
    let list = match crate::cli::library_root(ctx) {
        Ok(l) => List::read(Some(&l.root)),
        Err(why) if why == crate::cli::NO_LIBRARY => List::read(None),
        Err(why) => List::closed(format!("{}, so it is not known which sites are never opened", shown(&why, 300))),
    };
    let relied: Vec<(&Registry, Result<Purpose, String>)> = [&registries.arxiv, &registries.pubmed, &registries.crossref].map(|r| (r, list.registry(r.name, &r.base))).into();
    let left_out = |id: &Id| relied.iter().any(|(r, p)| r.name == registry_name(id) && p.is_err());
    let none_left = !papers.is_empty() && papers.iter().all(|p| left_out(&p.id));
    let mut failed = Vec::new();
    if !papers.is_empty() {
        match ask(&mut papers, registries, &list, lib.as_ref()) {
            Ok(why) => failed = why,
            Err(why) => return fail(2, why, "run the same command again"),
        }
    }
    if crate::wait::stopped() {
        return fail(2, "stopped", KEPT);
    }

    let (mut out, mut said, mut rows, mut noted) = (String::new(), String::new(), Vec::new(), 0);
    let mut silent: Vec<(&str, Vec<String>)> = Vec::new();
    let mut second_silent: Vec<(&str, Vec<String>)> = Vec::new();
    for paper in &papers {
        let (name, id) = (registry_name(&paper.id), shown(&paper.id.text(), 200));
        let mut parts = vec![format!("{name} {id}")];
        let notes = notes(paper, lib.as_ref());
        let (mut title, mut state) = (None, "looked up");
        match &paper.reply {
            Reply::Known(k) => {
                title = k.titles.first().map(|t| shown(t, 160));
                parts.extend(title.as_ref().map(|t| format!("\"{t}\"")));
                parts.extend(k.newest.as_ref().map(|(v, came)| format!("newest version v{v}, {}", &came[..10])));
                let left = paper.second.as_ref().filter(|(_, r)| matches!(r, Reply::Silent(..))).map(|(other, _)| registry_name(other));
                parts.push(match (notes.len(), left) {
                    (0, None) => "no note".into(),
                    (0, Some(_)) => format!("no note from {name}"),
                    (n, _) => count(n, "note", "notes"),
                });
                parts.extend(left.map(|other| format!("{other} not looked up")));
            }
            Reply::Unknown => {
                state = "not known there";
                parts.push("not known there".into());
            }
            Reply::Silent(why, _) => {
                state = "not looked up";
                parts.push("not looked up".into());
                match silent.iter_mut().find(|(w, _)| w == why) {
                    Some((_, ids)) => ids.push(id.clone()),
                    None => silent.push((why, vec![id.clone()])),
                }
            }
        }
        if let Some((other, Reply::Silent(why, _))) = &paper.second {
            let what = format!("{}, named by {name} {id}", shown(&other.text(), 200));
            match second_silent.iter_mut().find(|(w, _)| w == why) {
                Some((_, ids)) => ids.push(what),
                None => second_silent.push((why, vec![what])),
            }
        }
        out.push_str(&format!("{} ({})\n", parts.join("; "), at_lines(&paper.lines)));
        noted += notes.len();
        said.extend(notes.iter().map(|n| format!("note: {name} {id}: {}\n", n.text)));
        rows.push(json!({"registry": name, "id": id, "title": title, "lines": paper.lines, "state": state, "also_asked": paper.second.as_ref().map(|(other, r)| json!({"registry": registry_name(other), "id": shown(&other.text(), 200), "state": match r { Reply::Known(_) => "looked up", Reply::Unknown => "not known there", Reply::Silent(..) => "not looked up" }})), "notes": notes.iter().map(|n| json!({"kind": n.kind, "text": n.text})).collect::<Vec<_>>()}));
    }
    out.push_str(&said);
    let asked = |r: &Registry| papers.iter().any(|p| registry_name(&p.id) == r.name || p.second.as_ref().is_some_and(|(id, _)| registry_name(id) == r.name));
    let relied: Vec<(&str, &Purpose)> = relied.iter().filter(|(r, _)| asked(r)).filter_map(|(r, p)| Some((r.name, p.as_ref().ok()?))).collect();
    for (name, p) in &relied {
        out.push_str(&format!("{name} is relied on for {}; not for {}\n", p.wanted, p.not_for));
    }
    for (why, ids) in silent.iter().chain(&second_silent) {
        out.push_str(&format!("not looked up: {why}: {}\n", ids.join(", ")));
    }
    for (words, form, lines) in &malformed {
        out.push_str(&format!("not sent: \"{}\" does not have the form of {form} ({})\n", shown(words, 100), at_lines(lines)));
    }
    let cannot = malformed.len() + without.len();
    if cannot > 0 {
        let mut lines: Vec<usize> = malformed.iter().flat_map(|m| &m.2).chain(without.iter().flat_map(|w| &w.1)).copied().collect();
        lines.sort_unstable();
        lines.dedup();
        out.push_str(&format!("{} no such id and cannot be looked up ({})\n", count(cannot, "source carries", "sources carry"), at_lines(&lines)));
    }
    // Without a library no marker can be followed to its record, and no answer kept.
    let lost = if unread.is_some() { crate::markers::markers(&text).len() } else { 0 };
    if let Some(why) = &unread {
        let what = if lost > 0 { format!("{} not looked up", count(lost, "cited record was", "cited records were")) } else { "nothing was written into it".into() };
        out.push_str(&format!("the library could not be read ({why}): {what}\n"));
    }
    for why in &failed {
        out.push_str(&format!("not written into the record {why}\n"));
    }
    out.push_str(&format!("{LAST_LINE}\n"));

    let missing: usize = silent.iter().map(|(_, ids)| ids.len()).sum();
    let verdict = if papers.is_empty() {
        format!("no paper named by an id{}", if lost > 0 { ", and the library could not be read" } else { "" })
    } else {
        let left = |r: &&Registry| papers.iter().filter(|p| p.second.as_ref().is_some_and(|(id, reply)| registry_name(id) == r.name && matches!(reply, Reply::Silent(..)))).count();
        let left: String = [&registries.arxiv, &registries.pubmed, &registries.crossref].iter().filter(|r| left(r) > 0).map(|r| format!("; {} not looked up for {}", r.name, left(r))).collect();
        format!("{} of {} looked up, {}{left}", papers.len() - missing, count(papers.len(), "paper", "papers"), if noted == 0 { "nothing to note".into() } else { count(noted, "note", "notes") })
    };
    let next = match (missing + second_silent.len() > 0, noted > 0) {
        (true, _) => "run the same command again later for what was not looked up",
        (_, true) => "open the address in each note yourself; none says that a claim is wrong",
        _ => "open what a decision hangs on yourself",
    };
    let data = json!({
        "papers": rows,
        "not_looked_up": silent.iter().chain(&second_silent).map(|(why, ids)| json!({"why": why, "ids": ids})).collect::<Vec<_>>(),
        "not_sent": malformed.iter().map(|(w, form, lines)| json!({"words": shown(w, 100), "form": form, "lines": lines})).collect::<Vec<_>>(),
        "without_id": cannot,
        "not_written": failed,
        "library_not_read": unread,
        "relied_on": relied.iter().map(|(name, p)| json!({"registry": name, "for": p.wanted, "not_for": p.not_for})).collect::<Vec<_>>(),
        "reminder": LAST_LINE,
    });
    if none_left {
        return Outcome { code: 2, text: out, verdict: format!("{verdict}; no registry is left to ask"), next: "see `relied-on.md` in the library for the lines named above, or ask the registries yourself".into(), data, ..Default::default() };
    }
    Outcome { code: 0, text: out, verdict, next: next.into(), data, word: Some(if noted + missing + second_silent.len() + failed.len() > 0 || unread.is_some() { "noted" } else { "ok" }), exact: false }
}

/// `lookup <file>`.
pub fn run(ctx: &Ctx) -> Outcome {
    run_with(ctx, &Registries::default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chk_11_1_days_as_the_registries_print_them() {
        assert_eq!(moment("Wed, 02 Aug 2023 00:41:18 GMT").as_deref(), Some("2023-08-02T00:41:18Z"));
        assert_eq!(moment("yesterday"), None);
        for (printed, day) in [("Tide J. 2010 Feb 6;375(9713):445. doi: 10.5555/S0140", "2010-02-06"), ("Tide J. 2011 Nov;23(11):1082.", "2011-11"), ("Tide J. 2010;1(1):4.", "2010"), ("Tide J.", NO_DAY)] {
            assert_eq!(day_of_print(printed), day, "{printed}");
        }
    }

    #[test]
    fn chk_11_1_four_in_five_words_of_a_title() {
        let held = ["Pre-training of Deep Harbours for Tides".to_string()];
        for (given, another) in [("Pretraining of deep harbours", false), ("Pre training of Deep Harbours, for Walls", false), ("Training of Shallow Harbours", true), ("one of deep tides boats", true)] {
            assert_eq!(another_title(given, &held), another, "{given}");
        }
        assert!(!another_title("Anything", &[]), "a registry with no title says nothing about it");
    }

    #[test]
    fn chk_11_1_a_withdrawal_told_only_in_the_title() {
        let body = br#"{"message":{"title":["RETRACTED: Tides <sup>2</sup> &amp; Walls"]}}"#;
        let Some(Reply::Known(k)) = read_crossref("10.5555/a", body) else { panic!() };
        assert_eq!((k.titles[0].as_str(), k.notices[0].text().as_str()), ("RETRACTED: Tides 2 & Walls", "withdrawn, no day given, https://doi.org/10.5555/a"));
        for (title, told) in [
            ("Retracted Article: Die Thoraxdrainage", true),
            ("[Retracted]\u{a0}", true),
            ("[Retracted] Tides", true),
            ("[RETRACTED ARTICLE] Tides", true),
            ("[WITHDRAWN: Tides.]", true),
            ("RETRACTED Tides in the Harbour", true),
            ("Article retracted.", true),
            ("This article has been retracted", true),
            ("Retracted", true),
            ("Retracted articles: a survey", false),
            ("Retracted papers in nursing", false),
            ("[Withdrawn treatments in the north].", false),
            ("WITHDRAWN BEAMS IN HARBOUR WALLS", false),
            ("Withdrawal: a review", false),
        ] {
            assert_eq!(told_in_title(title), told, "{title}");
        }
    }
}
