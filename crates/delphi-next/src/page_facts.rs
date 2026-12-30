//! What a source states about itself and under which licence (CAP-11, CAP-12): read from the page's own tags, its address, a PDF's stamp or a
//! licence file, in what `capture` has just read. Nothing is guessed, nothing more is fetched, and all of it is outside text.

use crate::html::{decode_entities, find_tag_end, html_attr, skip_until_close};
use crate::paper_ids::{self, Id, Named};
use crate::source_record::Block;
use crate::status::{clean, cut};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// The fields this module writes; a later capture replaces them.
pub const FIELDS: [&str; 5] = ["published", "publisher", "paper", "cut", "keywords"];
pub(crate) const LICENCE: [&str; 3] = ["licence", "licence_from", "licence_seen"];
/// Where `capture` finds a licence. One from any other place is not its own, and it leaves that as it stands.
const LINK: &str = "a licence link in the page";
const TAG: &str = "a licence tag in the page";
const ARXIV_LINK: &str = "the licence link on the arXiv page";
const ARXIV_LINE: &str = "the licence line on the arXiv page";
const FILE: &str = "the licence file";
const SPDX: &str = "an SPDX id in the file";
const OWN: [&str; 6] = [LINK, TAG, ARXIV_LINK, ARXIV_LINE, FILE, SPDX];
pub const NO_LICENCE: &str = "no licence found: the text may still state one, and this does not mean free to use";
const MOST: usize = 300;
/// How far from its start an element's end is looked for, in bytes.
const NEAR: usize = 4_000;

/// What `capture` read, as far as this module needs it.
pub struct Input<'a> {
    pub address: &'a str,
    /// The file's or page's name, for one handed over from this computer.
    pub name: &'a str,
    /// The page as it came, when it is HTML.
    pub html: Option<&'a str>,
    pub text: &'a str,
    pub reader: &'a str,
    /// Whether keywords may be taken from the title, the headings and the text.
    pub own_words: bool,
    pub cut: bool,
}

#[derive(Debug, Default)]
pub struct Facts {
    /// Each field with its values, in the order of `FIELDS`.
    pub fields: Vec<(&'static str, Vec<String>)>,
    /// Name or address as stated, and where it was found.
    pub licences: Vec<(String, &'static str)>,
    /// What the output says besides.
    pub notes: Vec<String>,
}

// ---- the page's tags ----

struct Tag<'a> {
    name: String,
    /// What stands between `<` and `>`.
    inside: &'a str,
    /// What follows the tag.
    after: &'a str,
    /// Before the page's body.
    in_head: bool,
}

impl Tag<'_> {
    fn attr(&self, name: &str) -> Option<String> {
        html_attr(self.inside, name).map(|v| line(&decode_entities(&v))).filter(|v| !v.is_empty())
    }

    /// The words up to the element's end.
    fn words(&self) -> String {
        let mut out = String::new();
        // An element that has no end nearby has no words: a page of many such would be gone through once for each.
        let mut rest = self.after.get(..NEAR.min(self.after.len())).unwrap_or_else(|| (NEAR - 3..NEAR).rev().find_map(|i| self.after.get(..i)).unwrap_or_default());
        while let Some(i) = rest.find('<') {
            out.push_str(&rest[..i]);
            out.push(' ');
            rest = &rest[i..];
            if rest.strip_prefix("</").and_then(|r| r.get(..self.name.len())).is_some_and(|n| n.eq_ignore_ascii_case(&self.name)) {
                return line(&decode_entities(&out));
            }
            rest = find_tag_end(rest).map_or("", |e| &rest[e + 1..]);
        }
        String::new()
    }
}

/// One line without control or hidden characters, of bounded length.
fn line(s: &str) -> String {
    cut(&clean(s).split_whitespace().collect::<Vec<_>>().join(" "), MOST)
}

/// Every opening tag of a page, in order, and its JSON-LD. What stands in comments, scripts, styles and templates is no tag of the page.
fn tags(html: &str) -> (Vec<Tag<'_>>, Vec<&str>) {
    let (mut out, mut data, mut rest, mut in_head) = (Vec::new(), Vec::new(), html, true);
    while let Some(i) = rest.find('<') {
        rest = &rest[i..];
        if rest.starts_with("<!--") {
            rest = rest.find("-->").map_or("", |end| &rest[end + 3..]);
            continue;
        }
        if !rest[1..].starts_with(|c: char| c.is_ascii_alphabetic()) {
            rest = &rest[1..];
            continue;
        }
        let Some(end) = find_tag_end(rest) else { break };
        let (inside, after) = (&rest[1..end], &rest[end + 1..]);
        let name = inside.split(|c: char| c.is_ascii_whitespace() || c == '/').next().unwrap_or_default().to_ascii_lowercase();
        rest = after;
        if matches!(name.as_str(), "script" | "style" | "template" | "textarea" | "noscript") {
            rest = skip_until_close(after, &name);
            if name == "script" && html_attr(inside, "type").is_some_and(|t| t.trim().eq_ignore_ascii_case("application/ld+json")) {
                let body = &after[..after.len() - rest.len()];
                data.push(body.rfind("</").map_or(body, |i| &body[..i]));
            }
            continue;
        }
        in_head = in_head && matches!(name.as_str(), "html" | "head" | "title" | "meta" | "link" | "base");
        out.push(Tag { name, inside, after, in_head });
    }
    (out, data)
}

/// The page's own objects in its JSON-LD: articles and pages at the top, not what they cite or belong to.
fn own_objects(data: &[&str]) -> Vec<Value> {
    const KINDS: [&str; 10] = ["Article", "Posting", "Report", "WebPage", "Book", "Chapter", "Dataset", "CreativeWork", "Thesis", "SoftwareSourceCode"];
    let mut out = Vec::new();
    for v in data.iter().filter_map(|d| serde_json::from_str::<Value>(d.trim()).ok()) {
        let mut top = if let Value::Array(all) = v { all } else { vec![v] };
        let graphs: Vec<Value> = top.iter().filter_map(|v| v["@graph"].as_array().cloned()).flatten().collect();
        top.extend(graphs);
        out.extend(top.into_iter().filter(|v| {
            let kinds: Vec<&str> = v["@type"].as_str().into_iter().chain(v["@type"].as_array().into_iter().flatten().filter_map(Value::as_str)).collect();
            kinds.iter().any(|k| KINDS.iter().any(|own| k.ends_with(own)))
        }));
    }
    // An article says more of itself than the page around it.
    out.sort_by_key(|v| v["@type"].as_str().is_some_and(|k| k.ends_with("WebPage")));
    out
}

/// A day where the statement begins with one, else the statement as it stands.
fn day(s: &str) -> String {
    let start = s.get(..10).map(|d| d.replace('/', "-")).filter(|d| crate::decisions::is_real_date(d));
    start.unwrap_or_else(|| s.to_string())
}

fn is_web(s: &str) -> bool {
    s.starts_with("https://") || s.starts_with("http://")
}

/// Two ways to write one address.
fn same_licence(a: &str, b: &str) -> bool {
    let plain = |s: &str| s.trim_start_matches("https://").trim_start_matches("http://").trim_start_matches("www.").trim_end_matches('/').to_lowercase();
    plain(a) == plain(b)
}

// ---- the paper's ids ----

fn id_kind(id: &Id) -> &'static str {
    match id {
        Id::Arxiv(_) => "arXiv",
        Id::Pubmed(_) => "PMID",
        Id::Pmc(_) => "PMCID",
        Id::Doi(_) => "doi",
    }
}

/// How `paper` writes an id: `arXiv:1706.03762v5`, `PMID:31452104`, `doi:10.1000/x`.
pub fn written(id: &Id, version: Option<u32>) -> String {
    format!("{}:{}{}", id_kind(id), id.text(), version.map(|v| format!("v{v}")).unwrap_or_default())
}

/// The id at the start of `s`, however it is written there.
fn stated_id(s: &str, label: &str) -> Option<(Id, Option<u32>)> {
    let s = s.trim();
    let whole = if is_web(s) || s.to_ascii_lowercase().starts_with(&label.to_ascii_lowercase()) { s.to_string() } else { format!("{label}:{s}") };
    match paper_ids::mentions(&whole).into_iter().next()?.named {
        Named::Paper(id, v) => Some((id, v)),
        _ => None,
    }
}

/// The version that arXiv's own words in `s` give the paper `id`.
fn version_in(s: &str, id: &str) -> Option<u32> {
    paper_ids::mentions(s).into_iter().find_map(|m| match m.named {
        Named::Paper(Id::Arxiv(i), Some(v)) if i == id => Some(v),
        _ => None,
    })
}

/// The first page of a PDF's text as the reader writes it, or all of it.
fn first_page(text: &str) -> &str {
    let start = text.split_once("## Page 1\n").map_or(text, |(_, rest)| rest);
    start.split_once("\n## Page 2\n").map_or(start, |(page, _)| page)
}

fn papers(i: &Input, tags: &[Tag], notes: &mut Vec<String>) -> Vec<String> {
    let own = match paper_ids::of_address(i.address) {
        Named::Paper(id, v) => Some((id, v)),
        _ => None,
    };
    let mut stated: Vec<(Id, &str)> = own.iter().map(|(id, _)| (id.clone(), "the address")).collect();
    let mut versions: Vec<(Id, u32, &str)> = own.iter().filter_map(|(id, v)| Some((id.clone(), (*v)?, "the address"))).collect();
    for t in tags.iter().filter(|t| t.name == "meta") {
        let Some((name, content)) = meta(t) else { continue };
        let label = match name.as_str() {
            "citation_arxiv_id" => "arXiv",
            "citation_pmid" => "PMID",
            "citation_doi" | "prism.doi" | "bepress_citation_doi" => "doi",
            "dc.identifier" | "dcterms.identifier" | "dc.identifier.doi" if content.trim_start_matches("doi:").starts_with("10.") || is_web(&content) => "doi",
            _ => continue,
        };
        if let Some((id, v)) = stated_id(&content, label) {
            versions.extend(v.map(|v| (id.clone(), v, "the page's tags")));
            stated.push((id, "the page's tags"));
        }
    }
    let mut out = Vec::new();
    for kind in ["arXiv", "PMID", "doi"] {
        let mut here: Vec<&(Id, &str)> = Vec::new();
        for s in stated.iter().filter(|(id, _)| id_kind(id) == kind) {
            if !here.iter().any(|(id, _)| id.same(&s.0)) {
                here.push(s);
            }
        }
        let id = match here.as_slice() {
            [] => continue,
            [one] => &one.0,
            [a, b, ..] => {
                notes.push(format!("the source states two different ids, so neither is noted: {} in {} and {} in {}", written(&a.0, None), a.1, written(&b.0, None), b.1));
                continue;
            }
        };
        let version = if kind == "arXiv" { arxiv_version(i, tags, id, &versions, notes) } else { None };
        out.push(written(id, version));
    }
    out
}

fn on_arxiv(address: &str) -> bool {
    crate::sources::host_and_path(address).is_some_and(|(host, _)| host == "arxiv.org" || host.ends_with(".arxiv.org"))
}

/// The version of an arXiv paper that its address, arXiv's own page or its PDF's stamp states.
fn arxiv_version(i: &Input, tags: &[Tag], id: &Id, stated: &[(Id, u32, &str)], notes: &mut Vec<String>) -> Option<u32> {
    let Id::Arxiv(number) = id else { return None };
    let mut found: Vec<(u32, &str)> = stated.iter().filter(|(of, ..)| of == id).map(|(_, v, from)| (*v, *from)).collect();
    if on_arxiv(i.address) {
        // "(or arXiv:1706.03762v5 [cs.CL] for this version)" on the summary page, the line at the side of the HTML view.
        for t in tags.iter().filter(|t| t.attr("class").is_some_and(|c| c.split(' ').any(|c| c == "arxividv")) || t.attr("id").as_deref() == Some("watermark-tr")) {
            found.extend(version_in(&t.words(), number).map(|v| (v, "arXiv's page")));
        }
        if i.reader == "pdf" {
            // The stamp: an id with a version and, after it, a subject in square brackets.
            let page = first_page(i.text);
            for (at, _) in page.match_indices("arXiv:") {
                let rest: String = page[at..].chars().take(80).collect();
                let stamp = rest.split_once('[').map(|(before, _)| before).filter(|b| b.split_whitespace().count() == 1);
                let Some((other, v)) = stamp.and_then(|s| stated_id(s, "arXiv")) else { continue };
                match v {
                    Some(v) if other == *id => found.push((v, "the stamp on the first page")),
                    _ if other != *id => notes.push(format!("the stamp on the first page names another paper, {}, so no version is taken from it", written(&other, v))),
                    _ => {}
                }
            }
        }
    }
    if let Some((v, from)) = found.first() {
        if let Some((other, at)) = found.iter().find(|(o, _)| o != v) {
            notes.push(format!("two versions of {} are stated, so none is noted: v{v} in {from} and v{other} in {at}", written(id, None)));
            return None;
        }
        return Some(*v);
    }
    if i.reader == "pdf" && on_arxiv(i.address) {
        notes.push(format!("the version of {} was not found; an address of the form https://arxiv.org/pdf/{number}v<n> states it", written(id, None)));
    }
    None
}

/// The name of a `meta` tag in small letters, and what it says.
fn meta(t: &Tag) -> Option<(String, String)> {
    // An `itemprop` further down says something of a review, a picture or another thing on the page.
    let name = t.attr("name").or_else(|| t.attr("property")).or_else(|| t.attr("itemprop").filter(|_| t.in_head))?;
    Some((name.to_ascii_lowercase(), t.attr("content")?))
}

// ---- keywords ----

/// Words that say nothing of a text's subject. A run never holds one.
const COMMON: &str = "a able about above across after again against all almost alone along already also although always am among an and another any anyone anything are around as at away back be became because become been before began behind being below best better between both but by called came can cannot come could did different do does doing done down during each early either else end enough even ever every few find finds first five for found four from full further gave get give given go goes going good got great had has have having he help her here hers high him his home how however i if important in indeed instead into is it its itself just keep kept know known large last late later least less let like little long look low made main make making many may me mean means might more most much must my near need never new next no nor not nothing now number of off often old on once one only onto or other others our out over own page part people per perhaps place point put quite rather really said same say says second see seem seen several shall she should show shown side since six small so some something soon still such take taken than that the their them then there these they thing things think this those though three through thus time to today together too took toward two under until up upon us use used using usual very via want was way we well went were what when where whether which while who whole whom whose why will with within without work would year years yes yet you your introduction abstract conclusion conclusions discussion results methods method references acknowledgements acknowledgments appendix contents summary overview background related table figure section chapter article paper home menu search share contact";

/// Words in small letters, and `None` where a mark ends a run.
fn tokens(s: &str) -> Vec<Option<String>> {
    let mut out: Vec<Option<String>> = Vec::new();
    let mut word = String::new();
    for c in s.chars().chain(std::iter::once('\n')) {
        let joins = matches!(c, '-' | '\'' | '’' | '\u{2010}' | '\u{2011}') && !word.is_empty();
        if c.is_alphanumeric() || joins {
            word.extend(c.to_lowercase().map(|c| match c { '’' => '\'', '\u{2010}' | '\u{2011}' => '-', c => c }));
            continue;
        }
        let whole = word.trim_end_matches(['-', '\'']).to_string();
        if !whole.is_empty() {
            out.push(Some(whole));
        }
        word.clear();
        // A single line end inside a sentence is only where the line broke.
        if !c.is_whitespace() {
            out.push(None);
        }
    }
    out.push(None);
    out
}

/// The runs of one to three words that say something, each at the place it starts.
fn runs(tokens: &[Option<String>], common: &HashSet<&str>) -> Vec<String> {
    let says = |t: &Option<String>| t.as_deref().filter(|w| !common.contains(w) && w.chars().count() > 1).map(String::from);
    let mut out = Vec::new();
    for i in 0..tokens.len() {
        let mut run = String::new();
        for t in tokens.iter().skip(i).take(3) {
            let Some(w) = says(t) else { break };
            if !run.is_empty() {
                run.push(' ');
            }
            run.push_str(&w);
            // One short word or a bare number is no subject.
            if run.contains(' ') || (run.chars().count() > 2 && run.chars().any(char::is_alphabetic)) {
                out.push(run.clone());
            }
        }
    }
    out
}

fn keywords(declared: Vec<String>, headings: &[String], text: &str, from_text: bool) -> Vec<String> {
    const LIMIT: usize = 12;
    let mut out: Vec<String> = Vec::new();
    let add = |out: &mut Vec<String>, word: &str| {
        let word = cut(&line(word), 60);
        if out.len() < LIMIT && !word.is_empty() && !out.iter().any(|w| w.eq_ignore_ascii_case(&word)) {
            out.push(word);
        }
    };
    declared.iter().flat_map(|d| d.split([',', ';'])).for_each(|w| add(&mut out, w));
    if !from_text || out.len() == LIMIT {
        return out;
    }
    let common: HashSet<&str> = COMMON.split(' ').collect();
    let mut counts: HashMap<String, usize> = headings.iter().take(500).flat_map(|h| runs(&tokens(h), &common)).map(|r| (r, 0)).collect();
    for run in runs(&tokens(text), &common) {
        if let Some(n) = counts.get_mut(&run) {
            *n += 1;
        }
    }
    let words = |r: &str| r.split(' ').count();
    let mut often: Vec<(String, usize)> = counts.into_iter().filter(|(_, n)| *n >= 3).collect();
    // The most frequent first, the longer first among equals, then by letter: the same on every run.
    often.sort_by(|(a, n), (b, m)| m.cmp(n).then(words(b).cmp(&words(a))).then(a.cmp(b)));
    // A run that never stands without a longer one says nothing more than that one.
    let inside = |r: &str, n: usize| often.iter().any(|(l, m)| *m == n && words(l) > words(r) && format!(" {l} ").contains(&format!(" {r} ")));
    often.iter().filter(|(r, n)| !inside(r, *n)).for_each(|(r, _)| add(&mut out, r));
    out
}

// ---- the licence ----

fn last_part(address: &str) -> &str {
    address.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/').rsplit('/').next().unwrap_or_default()
}

fn licences(i: &Input, tags: &[Tag], objects: &[Value]) -> Vec<(String, &'static str)> {
    let mut out: Vec<(String, &'static str)> = Vec::new();
    let mut add = |what: &str, from| {
        let what = line(what);
        if !what.is_empty() && !out.iter().any(|(w, _)| same_licence(w, &what)) {
            out.push((what, from));
        }
    };
    if i.html.is_none() {
        let mut lines = i.text.lines().map(str::trim).filter(|l| !l.is_empty());
        let name = if is_web(i.address) { last_part(i.address) } else { i.name }.to_ascii_uppercase();
        let stem = ["LICENSE", "LICENCE", "COPYING"].iter().find_map(|s| name.strip_prefix(s));
        if stem.is_some_and(|rest| matches!(rest, "" | ".MD" | ".TXT" | ".RST") || rest.starts_with('-')) {
            // Some files open with the copyright line, or with the terms themselves; only a line that names a licence is a name.
            let names = |l: &str| ["licen", "public domain", "copying"].iter().any(|w| l.to_lowercase().contains(w)) && !l.to_lowercase().starts_with("copyright") && l.chars().count() < 100;
            let first = lines.by_ref().take(3).find(|l| names(l)).unwrap_or_default().trim_matches(['#', '=', '*', ' ']).to_string();
            // Apache's and GNU's texts name the version on the next line.
            let version = lines.next().filter(|l| !first.is_empty() && l.to_ascii_lowercase().starts_with("version ")).map(|l| format!(", {l}")).unwrap_or_default();
            add(&(first + &version), FILE);
        }
        // A fenced block shows an example, whose licence is not the file's.
        let blocks = crate::markers::code_blocks(i.text);
        for (_, l) in i.text.lines().take(40).enumerate().filter(|(n, _)| !blocks.iter().any(|b| (b.first..=b.last).contains(n))) {
            if let Some(id) = l.trim_start_matches(|c: char| !c.is_alphanumeric()).strip_prefix("SPDX-License-Identifier:") {
                add(id.trim().trim_end_matches("*/").trim_end_matches("-->"), SPDX);
            }
        }
        return out;
    }
    let arxiv = on_arxiv(i.address);
    for (at, t) in tags.iter().enumerate() {
        let is_licence = |rel: String| rel.split(' ').any(|r| r.eq_ignore_ascii_case("license") || r.eq_ignore_ascii_case("licence"));
        let href = || t.attr("href").filter(|h| !h.starts_with('#') && !h.to_ascii_lowercase().starts_with("javascript:"));
        if matches!(t.name.as_str(), "a" | "link" | "area") && t.attr("rel").is_some_and(is_licence) {
            href().iter().for_each(|h| add(h, LINK));
        } else if arxiv && t.name == "div" && t.attr("class").is_some_and(|c| c.split(' ').any(|c| c == "abs-license")) {
            tags.get(at + 1).filter(|n| n.name == "a").and_then(|n| n.attr("href")).iter().for_each(|h| add(h, ARXIV_LINK));
        } else if arxiv && t.attr("id").as_deref() == Some("license-tr") {
            // The HTML view links to a page about licences and names the paper's own in words.
            t.words().strip_prefix("License:").iter().for_each(|w| add(w, ARXIV_LINE));
        } else if let Some((name, content)) = (t.name == "meta").then(|| meta(t)).flatten() {
            let named = matches!(name.as_str(), "dcterms.license" | "dc.license" | "dcterms.rights.license" | "license" | "citation_license");
            // `dc.rights` often holds a copyright line, which is no licence.
            if named || (matches!(name.as_str(), "dc.rights" | "dcterms.rights") && is_web(&content)) {
                add(&content, TAG);
            }
        }
    }
    // As for the day: a page that lists several articles has a licence only where all that state one agree.
    let stated = objects.iter().map(|o| {
        let l = &o["license"];
        let all = l.as_array().map_or(vec![l], |all| all.iter().collect());
        all.into_iter().filter_map(|l| l.as_str().or(l["url"].as_str()).or(l["name"].as_str())).map(decode_entities).filter(|l| !l.trim().is_empty()).collect::<Vec<_>>()
    });
    let stated: Vec<Vec<String>> = stated.filter(|all| !all.is_empty()).collect();
    let within = |a: &[String], b: &[String]| a.iter().all(|l| b.iter().any(|m| same_licence(l.trim(), m.trim())));
    if let Some(first) = stated.first().filter(|first| stated.iter().all(|other| within(first, other) && within(other, first))) {
        first.iter().for_each(|l| add(l, TAG));
    }
    out
}

/// Everything `capture` notes of what it read.
pub fn read(i: &Input) -> Facts {
    let mut out = Facts::default();
    let (tags, data) = i.html.map(tags).unwrap_or_default();
    let objects = own_objects(&data);
    let metas: Vec<(String, String)> = tags.iter().filter(|t| t.name == "meta").filter_map(meta).collect();
    let tag = |names: &[&str]| names.iter().find_map(|n| metas.iter().find(|(m, _)| m == n)).map(|(_, v)| v.clone());
    // A page that lists several articles states a day or a publisher of its own only where they all agree.
    let said = |f: &dyn Fn(&Value) -> Option<String>| {
        let all: BTreeSet<String> = objects.iter().filter_map(f).map(|s| line(&decode_entities(&s))).filter(|s| !s.is_empty()).collect();
        all.first().filter(|_| all.len() == 1).cloned()
    };

    let published = tag(&["citation_publication_date", "citation_date", "article:published_time", "dcterms.issued", "dc.date.issued", "dc.date", "datepublished"]).or_else(|| said(&|o| o["datePublished"].as_str().map(day)));
    let publisher = tag(&["citation_publisher", "dc.publisher", "dcterms.publisher"]).or_else(|| said(&|o| o["publisher"].as_str().or(o["publisher"]["name"].as_str()).map(String::from)));
    let papers = papers(i, &tags, &mut out.notes);

    let mut declared: Vec<String> = metas.iter().filter(|(n, _)| matches!(n.as_str(), "keywords" | "news_keywords" | "citation_keywords" | "article:tag")).map(|(_, v)| v.clone()).collect();
    for o in &objects {
        let k = &o["keywords"];
        declared.extend(k.as_str().into_iter().chain(k.as_array().into_iter().flatten().filter_map(Value::as_str)).map(decode_entities));
    }
    let language = tags.iter().find(|t| t.name == "html").and_then(|t| t.attr("lang").or_else(|| t.attr("xml:lang")));
    let markdown = i.reader == "docx" || [last_part(i.address), i.name].iter().any(|n| n.to_ascii_lowercase().ends_with(".md") || n.to_ascii_lowercase().ends_with(".markdown"));
    let headings: Vec<String> = match i.html {
        Some(_) => tags.iter().filter(|t| t.name == "title" || (t.name.len() == 2 && t.name.starts_with('h') && ('1'..='6').contains(&t.name.chars().last().unwrap_or(' ')))).take(500).map(Tag::words).collect(),
        None if markdown => i.text.lines().filter(|l| l.starts_with('#')).map(|l| l.trim_start_matches('#').to_string()).collect(),
        None => Vec::new(),
    };
    let english = language.is_none_or(|l| l.to_ascii_lowercase().split(['-', '_']).next() == Some("en"));
    let keywords = keywords(declared, &headings, i.text, english && i.own_words);

    let values = [published.map(|p| vec![day(&p)]).unwrap_or_default(), publisher.into_iter().collect(), papers, if i.cut { vec!["yes".into()] } else { Vec::new() }, keywords];
    out.fields = FIELDS.into_iter().zip(values).filter(|(_, v)| !v.is_empty()).collect();
    out.licences = licences(i, &tags, &objects);
    out
}

fn quoted(v: &str) -> String {
    crate::capture::yaml(&line(v))
}

/// The licences a record holds: the name, where it was found and the day.
pub fn licences_of(front: &crate::frontmatter::Front) -> Vec<[String; 3]> {
    let [what, from, day] = LICENCE.map(|k| front.list(k));
    what.into_iter().enumerate().map(|(i, w)| [w, from.get(i).cloned().unwrap_or_default(), day.get(i).cloned().unwrap_or_default()]).collect()
}

/// Put what was found into the record's fields. What an earlier capture found is replaced where something was found now; a licence from
/// elsewhere, as from Crossref, stays (CAP-12). The lines for the output come back.
pub(crate) fn put(facts: &Facts, fields: &mut Vec<Block>, before: &[[String; 3]]) -> Vec<String> {
    let mut said = Vec::new();
    fields.retain(|b| !FIELDS.contains(&b.key.as_str()));
    for (key, values) in &facts.fields {
        let plain = *key == "cut";
        let lines: Vec<String> = values.iter().map(|v| if plain { v.clone() } else { quoted(v) }).collect();
        fields.push(Block::new(key, &lines));
        said.push(format!("{key}: {}", values.join(", ")));
    }
    let own = |l: &[String; 3]| OWN.contains(&l[1].as_str());
    let today = crate::decisions::today();
    if !facts.licences.is_empty() {
        let mut now: Vec<[String; 3]> = facts.licences.iter().map(|(w, from)| [w.clone(), from.to_string(), today.clone()]).collect();
        let gone: Vec<&[String; 3]> = before.iter().filter(|l| own(l) && !now.iter().any(|n| same_licence(&n[0], &l[0]))).collect();
        if !gone.is_empty() {
            let names = |all: Vec<&str>| all.join(", ");
            said.push(format!("the licence has changed: it was {} on {}, it is now {}", names(gone.iter().map(|l| l[0].as_str()).collect()), gone[0][2], names(facts.licences.iter().map(|(w, _)| w.as_str()).collect())));
        }
        now.extend(before.iter().filter(|l| !own(l)).cloned());
        let at = fields.iter().position(|b| LICENCE.contains(&b.key.as_str())).unwrap_or(fields.len());
        fields.retain(|b| !LICENCE.contains(&b.key.as_str()));
        for (n, key) in LICENCE.iter().enumerate() {
            fields.insert((at + n).min(fields.len()), Block::new(key, &now.iter().map(|l| quoted(&l[n])).collect::<Vec<_>>()));
        }
        said.extend(facts.licences.iter().map(|(w, from)| format!("licence: {w} ({from}); it may cover only part of the page")));
    } else {
        said.push(NO_LICENCE.into());
        said.extend(before.iter().map(|l| format!("the record keeps the licence seen on {}: {} ({})", l[2], l[0], l[1])));
    }
    said.extend(facts.notes.iter().map(|n| format!("note: {n}")));
    said
}

/// The line that says whose word an original is.
pub const ORIGINAL_FROM: &str = "the caller's word";

/// Note in the record at `rel` what a press article or a summary goes back to.
pub fn note_original(lib: &crate::library::Library, rel: &str, address: &str) -> Result<(), String> {
    let _hold = crate::wait::hold();
    let id = std::path::Path::new(rel).file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    let lock = crate::capture::SourceLock::acquire(lib, id)?;
    crate::source_record::change(lib, rel, |_, fields| {
        fields.retain(|b| b.key != "original" && b.key != "original_from");
        fields.push(Block::new("original", &[quoted(address)]));
        fields.push(Block::new("original_from", &[quoted(ORIGINAL_FROM)]));
        Ok(())
    })?;
    lock.release()
}

/// Mark the source at `rel` as one of which only a summary is held, or take that mark off (CAP-1). Every capture keeps it.
pub fn note_summary(lib: &crate::library::Library, rel: &str, summary: bool) -> Result<(), String> {
    let _hold = crate::wait::hold();
    let id = std::path::Path::new(rel).file_stem().and_then(|s| s.to_str()).unwrap_or_default();
    let lock = crate::capture::SourceLock::acquire(lib, id)?;
    crate::source_record::change(lib, rel, |_, fields| {
        fields.retain(|b| b.key != "summary_only");
        // `no` is kept, so that a mark on another record of the same text does not put it back.
        fields.push(Block::new("summary_only", &[if summary { "yes" } else { "no" }.into()]));
        Ok(())
    })?;
    lock.release()
}

/// The papers a source record is about: those it states, and the one its address names.
pub fn papers_of(front: &crate::frontmatter::Front) -> Vec<(Id, Option<u32>)> {
    let mut out: BTreeMap<String, (Id, Option<u32>)> = BTreeMap::new();
    for said in front.list("paper") {
        if let Some((id, v)) = stated_id(&said, "doi") {
            out.insert(written(&id, None).to_lowercase(), (id, v));
        }
    }
    if let Some(Named::Paper(id, v)) = front.text("address").map(paper_ids::of_address) {
        out.entry(written(&id, None).to_lowercase()).or_insert((id, v));
    }
    out.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page<'a>(address: &'a str, html: &'a str, text: &'a str) -> Input<'a> {
        Input { address, name: "page.html", html: Some(html), text, reader: "html", own_words: true, cut: false }
    }

    fn field(f: &Facts, key: &str) -> String {
        f.fields.iter().find(|(k, _)| *k == key).map(|(_, v)| v.join("|")).unwrap_or_default()
    }

    #[test]
    fn cap_12_1_day_and_publisher_come_from_the_pages_own_tags_only() {
        let html = r#"<html lang="en"><head><!-- <meta name="citation_publisher" content="In a comment"> -->
            <script type="application/ld+json">{"@graph":[{"@type":"Organization","name":"The Site"},{"@type":"NewsArticle","datePublished":"2031-04-05T10:00:00Z","publisher":{"@type":"Organization","name":"The Quay &amp; Post"},"citation":{"@type":"ScholarlyArticle","datePublished":"1999-01-01"}}]}</script>
            <meta property="og:site_name" content="Not a publisher"></head><body><p>x</p></body></html>"#;
        let f = read(&page("https://quay.example/a", html, "x"));
        assert_eq!((field(&f, "published").as_str(), field(&f, "publisher").as_str()), ("2031-04-05", "The Quay & Post"));
        let f = read(&page("https://quay.example/a", "<html><head><title>x</title><meta property='og:site_name' content='Site'></head></html>", "Published 5 April 2031 by the Quay Post"));
        assert!(f.fields.is_empty(), "{f:?}");
        let f = read(&page("https://quay.example/a", "<meta name=citation_date content='2017/06/12'><meta name=DC.publisher content='Quay &quot;Press&quot;\n x'>", ""));
        assert_eq!((field(&f, "published").as_str(), field(&f, "publisher").as_str()), ("2017-06-12", "Quay \"Press\" x"));
    }

    #[test]
    fn cap_12_1_what_a_page_says_of_a_review_or_a_picture_is_not_its_own() {
        let inside = r#"<div itemprop="review" itemscope><meta itemprop="datePublished" content="2019-01-01"></div><div itemscope itemtype="https://schema.org/ImageObject"><meta itemprop="license" content="https://a.example/picture"></div>"#;
        let f = read(&page("https://quay.example/a", &format!("<html><head><title>x</title></head><body>{inside}</body></html>"), "x"));
        assert!(f.fields.is_empty() && f.licences.is_empty(), "{f:?}");
        let f = read(&page("https://quay.example/a", &inside.replace("<div", "<p"), "x"));
        assert!(f.fields.is_empty() && f.licences.is_empty(), "with no head at all: {f:?}");
        let f = read(&page("https://quay.example/a", &format!("<html><head><meta itemprop=datePublished content=2031-04-05><meta itemprop=license content=https://a.example/own></head><body>{inside}</body></html>"), "x"));
        assert_eq!((field(&f, "published").as_str(), f.licences.len()), ("2031-04-05", 1));
    }

    #[test]
    fn cap_12_1_a_list_of_articles_has_no_day_or_publisher_of_its_own() {
        let list = |second: &str| format!(r#"<script type="application/ld+json">[{{"@type":"NewsArticle","datePublished":"2031-04-05T10:00:00Z","publisher":{{"name":"The Quay"}}}},{second}]</script>"#);
        let of = |html: &str| { let f = read(&page("https://quay.example/a", html, "x")); (field(&f, "published"), field(&f, "publisher")) };
        assert_eq!(of(&list(r#"{"@type":"NewsArticle","datePublished":"2030-01-01","publisher":"The Port"}"#)), (String::new(), String::new()));
        assert_eq!(of(&list(r#"{"@type":"NewsArticle","datePublished":"2030-01-01","publisher":"The Quay"}"#)), (String::new(), "The Quay".into()));
        assert_eq!(of(&list(r#"{"@type":"WebPage","datePublished":"2031-04-05T12:00:00Z"}"#)), ("2031-04-05".into(), "The Quay".into()));
    }

    #[test]
    fn cap_11_a_list_of_articles_has_a_licence_only_where_they_agree() {
        let of = |second: &str| {
            let html = format!(r#"<script type="application/ld+json">[{{"@type":"NewsArticle","license":"https://l.example/one"}},{{"@type":"NewsArticle","license":{second}}}]</script>"#);
            read(&page("https://quay.example/a", &html, "x")).licences.into_iter().map(|(l, _)| l).collect::<Vec<_>>()
        };
        assert!(of(r#""https://l.example/two""#).is_empty(), "{:?}", of(r#""https://l.example/two""#));
        assert_eq!(of(r#"{"url":"http://l.example/one/"}"#), ["https://l.example/one"]);
        // One article may stand under two.
        let html = r#"<script type="application/ld+json">{"@type":"Article","license":["https://l.example/one","https://l.example/two"]}</script>"#;
        assert_eq!(read(&page("https://quay.example/a", html, "x")).licences.len(), 2);
    }

    #[test]
    fn cap_12_a_page_of_many_headings_is_read_in_good_time() {
        let html = "<h2>The tide gauge".repeat(40_000);
        let start = std::time::Instant::now();
        read(&page("https://quay.example/a", &html, "The tide gauge."));
        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
    }

    #[test]
    fn cap_11_a_licence_line_in_an_example_is_not_the_files_own() {
        let file = |text| read(&Input { address: "https://quay.example/README.md", name: "README.md", html: None, text, reader: "text", own_words: true, cut: false }).licences.len();
        assert_eq!(file("# How to\n\n```c\n// SPDX-License-Identifier: MIT\n```\n"), 0);
        assert_eq!(file("~~~\nSPDX-License-Identifier: MIT\n~~~\nSPDX-License-Identifier: 0BSD\n"), 1);
        assert_eq!(file("<!-- SPDX-License-Identifier: MIT -->\n# How to\n"), 1);
    }

    #[test]
    fn cap_12_3_keywords_are_declared_then_frequent_and_never_common() {
        let text = "The tide gauge at the quay. A tide gauge is a pipe. Our tide gauge failed. The sea wall held; the sea wall is old, and the sea wall is long. What we found. What we found. What we found. Quay.";
        let html = "<html><title>Tide gauge and sea wall</title><meta name=keywords content='Harbours, tides; harbours'><h2>What we found at the quay</h2></html>";
        let f = read(&page("https://quay.example/a", html, text));
        assert_eq!(field(&f, "keywords"), "Harbours|tides|sea wall|tide gauge");
        for _ in 0..20 {
            assert_eq!(field(&read(&page("https://quay.example/a", html, text)), "keywords"), field(&f, "keywords"));
        }
        let f = read(&page("https://quay.example/a", &html.replace("<html>", "<html lang='de-CH'>"), text));
        assert_eq!(field(&f, "keywords"), "Harbours|tides", "another language: only the declared ones");
    }

    #[test]
    fn cap_11_1_to_4_where_a_licence_is_found_and_where_not() {
        let found = |i: Input| read(&i).licences.iter().map(|(w, _)| w.clone()).collect::<Vec<_>>().join("|");
        let at = "https://quay.example/a";
        assert_eq!(found(page(at, "<p>x <a class=x rel='nofollow license' href='https://creativecommons.org/licenses/by/4.0/'>CC</a><link rel=license href='http://creativecommons.org/licenses/by/4.0'>", "x")), "https://creativecommons.org/licenses/by/4.0/");
        assert_eq!(found(page(at, "<p>Released under the MIT License.</p><a href='https://opensource.org/license/mit'>MIT</a><meta name=dc.rights content='© Quay'>", "Released under the MIT License.")), "");
        assert_eq!(found(page(at, "<link rel=license href=https://a.example/one><meta name=dcterms.license content=https://a.example/two>", "x")), "https://a.example/one|https://a.example/two");
        assert_eq!(found(page("https://arxiv.org/abs/2101.00001", "<div class=\"abs-license\"><a href=\"http://arxiv.org/licenses/nonexclusive-distrib/1.0/\">view license</a></div>", "x")), "http://arxiv.org/licenses/nonexclusive-distrib/1.0/");
        assert_eq!(found(page("https://arxiv.org/html/2101.00001v1", "<a id=\"license-tr\" href=\"https://info.arxiv.org/help/license/\">\n License: CC BY 4.0\n</a>", "x")), "CC BY 4.0");
        let file = |address, text| Input { address, name: "x", html: None, text, reader: "text", own_words: true, cut: false };
        assert_eq!(found(file("https://raw.githubusercontent.com/o/r/main/LICENSE", "\n     Apache License\n   Version 2.0, January 2004\n")), "Apache License, Version 2.0, January 2004");
        assert_eq!(found(file("https://raw.githubusercontent.com/o/r/main/LICENSE-MIT", "Copyright (c) The Harbour\n\nPermission is hereby granted, free of charge, to any\nperson obtaining a copy\n")), "", "it names no licence");
        assert_eq!(found(file("https://raw.githubusercontent.com/o/r/main/LICENSE.md", "# MIT License\n\nCopyright (c) The Harbour\n")), "MIT License");
        assert_eq!(found(file("https://raw.githubusercontent.com/o/r/main/a.rs", "// SPDX-License-Identifier: MIT OR Apache-2.0\nfn main() {}\n")), "MIT OR Apache-2.0");
        assert_eq!(found(file("https://quay.example/LICENSES-of-the-port.txt", "The port lends boats\n")), "");
    }
}
