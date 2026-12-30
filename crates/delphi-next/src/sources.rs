//! `check sources <file>` (CHK-20): what each statement of a work rests on, by address, with notes that fail nothing. The lists and
//! their matching come from Delphi 0.7 (`crates/delphi-engine/src/fact_sources.rs`), under this rule's names for the kinds.

use crate::answer::Known;
use crate::cli::{fail, Ctx, Outcome};
use crate::frontmatter;
use crate::library::{self, Library, Record};
use crate::markers;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

/// Shorteners, caches, mirrors and archives: the original is elsewhere.
const COPIES: [&str; 14] = [
    "bit.ly", "t.co", "tinyurl.com", "goo.gl", "ow.ly", "is.gd", "buff.ly", "webcache.googleusercontent.com", "cachedview.nl", "archive.org", "archive.ph", "archive.is", "web.archive.org", "r.jina.ai",
];
/// Wikipedia, forums, and sites where anyone can put a page up: the second line, held against the private section of the Public Suffix List of
/// 2026-12-23. The three of Google's, Neocities, Weebly and `windows.net` as a whole are not on it.
const POINTS: [&str; 78] = [
    "wikipedia.org", "wikimedia.org", "wikia.com", "fandom.com", "reddit.com", "quora.com", "stackoverflow.com", "stackexchange.com", "medium.com", "substack.com", "x.com", "twitter.com", "facebook.com", "youtube.com", "discogs.com", "musicbrainz.org", "imdb.com", "genius.com", "blogspot.com", "wordpress.com", "tumblr.com", "linkedin.com",
    "github.io", "gitlab.io", "codeberg.page", "bitbucket.io", "readthedocs.io", "gitbook.io", "pages.dev", "workers.dev", "netlify.app", "vercel.app", "web.app", "firebaseapp.com", "herokuapp.com", "neocities.org", "wixsite.com", "weebly.com", "sites.google.com", "docs.google.com", "notion.site", "hf.space",
    "githubusercontent.com", "amazonaws.com", "cloudfront.net", "googleapis.com", "appspot.com", "run.app", "windows.net", "azurewebsites.net", "azureedge.net", "digitaloceanspaces.com", "r2.dev", "onrender.com", "fly.dev", "myshopify.com",
    // Code hosts and builders where anyone opens an account and publishes under it.
    "gitlab.com", "bitbucket.org", "codeberg.org", "huggingface.co", "sr.ht", "webflow.io", "squarespace.com", "streamlit.app", "glitch.me", "replit.app", "repl.co", "surge.sh", "ghost.io", "carrd.co", "typepad.com", "livejournal.com", "hashnode.dev", "dev.to", "pythonanywhere.com", "codesandbox.io", "stackblitz.com", "itch.io",
];
const ORIGINAL: [&str; 30] = [
    "ietf.org", "rfc-editor.org", "w3.org", "whatwg.org", "ecma-international.org", "unicode.org", "iso.org", "nist.gov", "legislation.gov.uk", "europa.eu", "sec.gov", "doi.org", "pubmed.ncbi.nlm.nih.gov", "clinicaltrials.gov", "crates.io", "pypi.org", "npmjs.com", "copyright.gov", "loc.gov", "ascap.com", "bmi.com", "docs.rs", "rust-lang.org", "python.org", "kernel.org", "postgresql.org", "mozilla.org", "owasp.org", "iana.org", "anthropic.com",
];
const SECONDARY: [&str; 47] = [
    "britannica.com", "apnews.com", "reuters.com", "bbc.co.uk", "bbc.com", "nytimes.com", "theguardian.com", "washingtonpost.com", "npr.org", "annualreviews.org", "si.edu", "smithsonianmag.com", "nationalgeographic.com", "billboard.com", "allmusic.com", "nature.com", "science.org",
    "springer.com", "sciencedirect.com", "wiley.com", "tandfonline.com", "jstor.org", "cell.com", "thelancet.com", "nejm.org", "bmj.com", "pnas.org", "plos.org", "ieee.org", "acm.org", "aps.org", "academic.oup.com", "cambridge.org", "merriam-webster.com", "oed.com", "plato.stanford.edu", "worldbank.org", "who.int", "un.org", "oecd.org", "economist.com", "ft.com", "wsj.com", "bloomberg.com", "propublica.org", "ncbi.nlm.nih.gov", "europepmc.org",
];
const GOVERNMENT_ENDINGS: [&str; 3] = [".gov", ".gov.uk", ".gov.au"];
const SCHOOL_ENDINGS: [&str; 3] = [".edu", ".ac.uk", ".edu.au"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Original,
    Preprint,
    Secondary,
    Points,
    Copy,
    Unfamiliar,
    File,
}

impl Kind {
    pub fn words(self) -> &'static str {
        match self {
            Kind::Original => "original or official",
            Kind::Preprint => "a preprint",
            Kind::Secondary => "known secondary",
            Kind::Points => "points to sources",
            Kind::Copy => "a copy or short address",
            Kind::Unfamiliar => "unfamiliar",
            Kind::File => "a file",
        }
    }
}

/// The host, in lower case, and the path of a web address.
pub(crate) fn host_and_path(address: &str) -> Option<(String, &str)> {
    let (scheme, rest) = address.trim().split_once("://")?;
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return None;
    }
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = rest[..end].rsplit('@').next()?.split(':').next()?.trim_end_matches('.').to_ascii_lowercase();
    let path = rest[end..].split(['?', '#']).next().unwrap_or_default();
    (!host.is_empty()).then_some((host, path))
}

fn on(host: &str, list: &[&str]) -> bool {
    list.iter().any(|d| host == *d || host.strip_suffix(d).is_some_and(|h| h.ends_with('.')))
}

/// The kind of the page at an address, from the address alone.
pub fn kind(address: &str) -> Kind {
    let Some((host, path)) = host_and_path(address) else {
        return if address.contains("://") && !address.starts_with("file:") { Kind::Unfamiliar } else { Kind::File };
    };
    if on(&host, &COPIES) {
        return Kind::Copy;
    }
    // A repository is the original only at a fixed version; an issue or a moving branch is not.
    let fixed = |r: &str| (r.len() == 40 && r.bytes().all(|b| b.is_ascii_hexdigit())) || r.strip_prefix('v').unwrap_or(r).starts_with(|c: char| c.is_ascii_digit());
    // `/<owner>/<repo>/<version>/<file>`, or `/<owner>/<repo>/refs/tags/<version>/<file>`; a branch is a moving page.
    let raw: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    if host == "raw.githubusercontent.com" && ((raw.len() > 3 && fixed(raw[2])) || (raw.len() > 5 && raw[2] == "refs" && raw[3] == "tags" && fixed(raw[4]))) {
        return Kind::Original;
    }
    // The pages of these hosts about their own products are no one's repository or account.
    if matches!(host.as_str(), "docs.github.com" | "docs.gitlab.com") || (host == "huggingface.co" && (path == "/docs" || path.starts_with("/docs/"))) {
        return Kind::Original;
    }
    if on(&host, &POINTS) || path.contains("/~") {
        return Kind::Points;
    }
    if on(&host, &["github.com"]) {
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        return if parts.len() > 3 && matches!(parts[2], "blob" | "tree") && fixed(parts[3]) { Kind::Original } else { Kind::Points };
    }
    if on(&host, &["arxiv.org"]) {
        return Kind::Preprint;
    }
    if on(&host, &ORIGINAL) || GOVERNMENT_ENDINGS.iter().any(|e| host.ends_with(e)) {
        return Kind::Original;
    }
    if on(&host, &SECONDARY) || SCHOOL_ENDINGS.iter().any(|e| host.ends_with(e)) {
        return Kind::Secondary;
    }
    Kind::Unfamiliar
}

/// The site a host belongs to: `news.harbour.co.uk` and `harbour.co.uk` are one.
pub(crate) fn site(address: &str) -> Option<String> {
    let host = host_and_path(address)?.0;
    let labels: Vec<&str> = host.split('.').collect();
    if labels.iter().all(|l| l.bytes().all(|b| b.is_ascii_digit())) {
        return Some(host);
    }
    // The labels of the ending that many bodies share, and one more is the site.
    let ending = if labels.len() > 3 && is_country_ending(&labels[labels.len() - 3..]) { 3 } else if labels.len() > 2 && is_country_ending(&labels[labels.len() - 2..]) { 2 } else { 1 };
    Some(labels[labels.len().saturating_sub(ending + 1)..].join("."))
}

fn is_country_ending(labels: &[&str]) -> bool {
    match labels {
        ["co" | "com" | "org" | "net" | "ac" | "edu" | "gov" | "go" | "or" | "ne" | "nhs" | "gouv" | "govt" | "gob" | "gub" | "mil" | "police" | "sch", last] => last.len() == 2,
        ["gc", "ca"] | ["gv", "at"] | ["admin", "ch"] => true,
        // Research bodies, personal names, associations and the like under a country, where each name is a body of its own.
        ["res" | "nic" | "gen" | "firm" | "ind" | "ernet", "in"] | ["me" | "plc" | "ltd", "uk"] | ["ad" | "ed" | "gr" | "lg", "jp"] | ["re" | "pe" | "hs" | "ms" | "es" | "sc", "kr"] | ["asso" | "nom" | "tm" | "cci" | "presse", "fr"] => true,
        ["id" | "asn", "au"] | ["gen" | "geek" | "iwi" | "maori" | "kiwi" | "school" | "health", "nz"] | ["idv", "tw"] | ["web" | "law" | "school", "za"] => true,
        // Names anyone may take a subdomain of, such as `eu.org` and `uk.com`.
        ["eu" | "za" | "ae" | "us", "org"] | ["uk" | "us" | "eu" | "de" | "gb" | "se" | "hu" | "no" | "qc" | "ru" | "sa" | "za" | "br" | "cn" | "jpn" | "kr" | "uy" | "ar" | "gr", "com"] | ["gb" | "uk" | "se" | "in" | "jp" | "za" | "hu", "net"] => true,
        // Schools of a state, as in `k12.ca.us`.
        ["k12" | "cc" | "lib", state, "us"] => state.len() == 2,
        // The states and provinces, whose offices share an ending each, as in `ca.us` and `on.ca`.
        [part, "us"] => part.len() == 2,
        [part, "ca"] => ["ab", "bc", "mb", "nb", "nl", "ns", "nt", "nu", "on", "pe", "qc", "sk", "yk"].contains(part),
        _ => false,
    }
}

/// Whether a site is no more than an ending that many bodies share, such as `gov` or `gov.uk`.
pub(crate) fn is_ending(site: &str) -> bool {
    let labels: Vec<&str> = site.strip_prefix("www.").unwrap_or(site).split('.').collect();
    labels.len() == 1 || is_country_ending(&labels)
}

/// The paper a summary page is about, when the address is one: arXiv's and PubMed's, and no others.
pub(crate) fn summary_of(address: &str) -> Option<String> {
    let (host, path) = host_and_path(address)?;
    let path = path.trim_matches('/');
    if on(&host, &["arxiv.org"]) {
        return path.strip_prefix("abs/").map(|id| format!("arxiv {}", unversioned(id)));
    }
    (host == "pubmed.ncbi.nlm.nih.gov" && !path.is_empty() && path.bytes().all(|b| b.is_ascii_digit())).then(|| format!("pubmed {path}"))
}

fn full_text_of(address: &str) -> Option<String> {
    let (_, path) = host_and_path(address).filter(|(host, _)| on(host, &["arxiv.org"]))?;
    let id = ["pdf/", "html/", "src/", "e-print/"].iter().find_map(|k| path.trim_matches('/').strip_prefix(k))?;
    Some(format!("arxiv {}", unversioned(id.strip_suffix(".pdf").unwrap_or(id))))
}

fn unversioned(id: &str) -> &str {
    id.rsplit_once('v').filter(|(paper, n)| !paper.is_empty() && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).map_or(id, |(paper, _)| paper)
}

#[derive(Debug, Clone)]
struct Source {
    /// As the work names it: `s-tide`, or a path.
    label: String,
    title: Option<String>,
    address: Option<String>,
    saved: Option<String>,
    text: Option<String>,
    held: bool,
    lines: Vec<usize>,
    /// In a finding: that it only backs up what stands already (LIB-27).
    backs: bool,
    /// The oldest day a registry last answered about it, and what the registries have on record (CHK-11).
    looked_up: Option<String>,
    registry: Vec<String>,
    /// The registry of its own id does not know it.
    not_known: bool,
    /// Its record here, however the work names it.
    record: Option<Record>,
    /// For a document of the project: that it is one, and what there is to say when it was not read far enough as it stands (LIB-27).
    file: Option<Option<String>>,
    /// What the list of who we rely on says of its address (CHK-25).
    said: crate::relied_on::Said,
}

impl Source {
    fn same(&self, other: &Source) -> bool {
        let sites = |s: &Source| s.address.as_deref().and_then(site);
        self.label == other.label || (self.text.is_some() && self.text == other.text) || (sites(self).is_some() && sites(self) == sites(other))
    }

    fn line(&self) -> String {
        let mut parts = vec![self.label.clone()];
        parts.extend(self.title.as_deref().map(|t| format!("\"{}\"", crate::status::cut(&crate::status::clean(t), 80))));
        match self.address.as_deref() {
            Some(a) if kind(a) == Kind::File => parts.push(Kind::File.words().into()),
            Some(a) => {
                if a != self.label {
                    parts.push(crate::status::clean(a));
                }
                let kind = kind(a);
                parts.push(format!("{}, by its address only", kind.words()));
                // Anyone can put a file there; which project it is the original for is for a reader to judge.
                if kind == Kind::Original && host_and_path(a).is_some_and(|(h, _)| on(&h, &["github.com", "raw.githubusercontent.com"]) && h != "docs.github.com") {
                    parts.push("original only for facts about that project, support for anything else".into());
                }
            }
            None if self.held => parts.push("no address on record".into()),
            None => parts.push("not held in this library".into()),
        }
        parts.push(match self.saved.as_deref() {
            Some(crate::import::DAY_UNKNOWN) => format!("saved, {}", crate::import::DAY_UNKNOWN),
            Some(day) => format!("saved {}", day.get(..10).unwrap_or(day)),
            None => "not saved".into(),
        });
        format!("{} ({}){}", parts.join("; "), at_lines(&self.lines), self.said.words())
    }
}

pub(crate) fn at_lines(lines: &[usize]) -> String {
    let all: Vec<String> = lines.iter().map(usize::to_string).collect();
    format!("line{} {}", if all.len() == 1 { "" } else { "s" }, all.join(", "))
}

/// What a work's statements rest on, and what there is to say about it.
#[derive(Debug, Default)]
pub struct Report {
    sources: Vec<Source>,
    /// Lines of the statements that rest on one source, with why when they name more.
    single: Vec<(usize, Option<String>)>,
    /// Lines of the statements whose only source is a site listed for its body's own documents (CHK-25).
    own_documents: Vec<usize>,
    /// Lines of the statements that rest only on pages that point to sources, however many.
    only_points: Vec<usize>,
    /// Lines of the statements that rest only on our own notes (LIB-27).
    own_notes: Vec<usize>,
    /// What our own files and findings among the sources lack themselves (LIB-27).
    behind: Vec<String>,
    past: Vec<String>,
    unreadable_days: Vec<String>,
    summaries: Vec<String>,
    /// Sources not read as far as LIB-27 asks of a foundation, each with a note of how far (LIB-25).
    unread: Vec<(String, String)>,
    /// How many of the sites it cites are on offer for the list (CHK-26).
    offered: usize,
}

/// How many sources are held only as a summary, and how many others were not read far enough, a line for each when there are any.
pub(crate) fn short_of_full(summaries: usize, unread: usize) -> String {
    let say = |n: usize, one: &str, many: &str| if n == 0 { String::new() } else { format!("{n} of the sources {}.\n", if n == 1 { one } else { many }) };
    say(summaries, "is held only as a summary", "are held only as a summary") + &say(unread, "was not read far enough", "were not read far enough")
}

impl Report {
    pub(crate) fn summaries(&self) -> &[String] {
        &self.summaries
    }

    /// The sources that were not read far enough, one held only as a summary aside.
    pub(crate) fn unread(&self) -> impl ExactSizeIterator<Item = &String> {
        self.unread.iter().map(|(source, _)| source)
    }

    pub(crate) fn behind(&self) -> &[String] {
        &self.behind
    }

    /// Each source of this library that the work names, however it names it, with the first digits of the text saved now.
    pub(crate) fn texts_now(&self) -> BTreeMap<String, String> {
        let one = |r: &Record| Some((format!("s-{}", crate::reading::id_of(r)), crate::reading::digits_of(&r.front)?));
        self.sources.iter().filter_map(|s| one(s.record.as_ref()?)).collect()
    }

    /// Each source as the work names it, with its address and the lines that cite it.
    pub(crate) fn cited(&self) -> impl Iterator<Item = (&str, Option<&str>, &[usize])> {
        self.sources.iter().map(|s| (s.label.as_str(), s.address.as_deref(), s.lines.as_slice()))
    }

    /// What is known of the registries (CHK-11): it always stands last.
    fn registries(&self, file: &str) -> String {
        let asked: Vec<&str> = self.sources.iter().filter_map(|s| s.looked_up.as_deref()).collect();
        let command = format!("`delphi lookup {}`", shell_word(file));
        let Some(oldest) = asked.iter().min() else { return format!("Retractions: not looked up. Run {command}.\n") };
        let mut out = String::new();
        for s in &self.sources {
            s.registry.iter().for_each(|r| out.push_str(&format!("note: {}: {r}\n", s.label)));
        }
        let month_ago = crate::status::format_date(std::time::SystemTime::now() - std::time::Duration::from_secs(30 * 86_400));
        let old = if *oldest < month_ago.as_str() { format!(", and this one is: {command}") } else { format!(", with {command}") };
        let n = self.sources.len();
        out + &format!("Registries: {} of {n} source{} an answer, {} of them not known to their own registry, the oldest answer from {oldest}; an answer older than 30 days should be asked for again{old}.\n", asked.len(), if n == 1 { " has" } else { "s have" }, self.sources.iter().filter(|s| s.not_known).count())
    }

    /// The counts of the notes, in words, when there are any.
    pub fn counts(&self) -> Option<String> {
        let say = |n: usize, one: &str, many: &str| (n > 0).then(|| if n == 1 { format!("1 {one}") } else { format!("{n} {many}") });
        let all: Vec<String> = [
            say(self.single.len(), "statement rests on one source", "statements rest on one source"),
            say(self.own_documents.len(), "statement cites only a site listed for its body's own documents", "statements cite only a site listed for its body's own documents"),
            say(self.only_points.len(), "statement rests only on pages that point to sources", "statements rest only on pages that point to sources"),
            say(self.own_notes.len(), "statement rests only on our own notes", "statements rest only on our own notes"),
            say(self.behind.len(), "note on what our own files rest on", "notes on what our own files rest on"),
            say(self.past.len(), "claim is past its day", "claims are past their day"),
            say(self.unreadable_days.len(), "claim has a day that cannot be read", "claims have a day that cannot be read"),
            say(self.summaries.len(), "source is held as a summary only", "sources are held as a summary only"),
            say(self.unread.len(), "source was not read far enough", "sources were not read far enough"),
            say(self.sources.iter().filter(|s| !s.said.faults.is_empty()).count(), "source has a fault in the list of who we rely on", "sources have a fault in the list of who we rely on"),
            say(self.sources.iter().filter(|s| !s.registry.is_empty()).count(), "source has a notice or a newer version on record", "sources have a notice or a newer version on record"),
        ]
        .into_iter()
        .flatten()
        .collect();
        (!all.is_empty()).then(|| all.join(", "))
    }

    fn text(&self, file: &str) -> String {
        let mut out: String = self.sources.iter().map(|s| s.line() + "\n").collect();
        let plain: Vec<usize> = self.single.iter().filter(|(_, why)| why.is_none()).map(|(l, _)| *l).collect();
        if !plain.is_empty() {
            out.push_str(&format!("note: one source each: {}\n", at_lines(&plain)));
        }
        for (line, why) in self.single.iter().filter_map(|(l, why)| why.as_ref().map(|w| (l, w))) {
            out.push_str(&format!("note: line {line} rests on one source: {why}\n"));
        }
        if !self.only_points.is_empty() {
            out.push_str(&format!("note: only pages that point to sources: {}. Such a page can support a better source, not replace one.\n", at_lines(&self.only_points)));
        }
        if !self.own_notes.is_empty() {
            out.push_str(&format!("note: only our own notes: {}. They prove nothing by themselves; name what they rest on.\n", at_lines(&self.own_notes)));
        }
        for note in self.behind.iter().chain(&self.past).chain(&self.unreadable_days).chain(&self.summaries).chain(self.unread.iter().map(|(_, note)| note)) {
            out.push_str(&format!("note: {note}\n"));
        }
        if !self.own_documents.is_empty() {
            let n = self.own_documents.len();
            out.push_str(&format!("{n} statement{} only a site listed for its body's own documents. That is enough where the document is the body's own and the statement is about what it says or decided; otherwise find a second source. ({})\n", if n == 1 { " cites" } else { "s cite" }, at_lines(&self.own_documents)));
        }
        if self.offered > 0 {
            out.push_str(&format!("{} on offer for the list of who you rely on: `delphi library relied-on --offered`\n", if self.offered == 1 { "1 site cited here is".into() } else { format!("{} sites cited here are", self.offered) }));
        }
        out + &self.registries(file)
    }

    fn json(&self) -> Value {
        let source = |s: &Source| json!({"source": s.label, "title": s.title, "address": s.address, "kind": s.address.as_deref().map(|a| kind(a).words()), "saved": s.saved, "held": s.held, "lines": s.lines, "looked_up": s.looked_up, "registry": s.registry, "not_known_to_its_registry": s.not_known,
            "relied_on_for": s.said.relied.as_ref().map(|p| &p.wanted), "not_for": s.said.relied.as_ref().map(|p| &p.not_for), "list_faults": s.said.faults});
        json!({
            "sources": self.sources.iter().map(source).collect::<Vec<_>>(),
            "one_source": self.single.iter().map(|(l, why)| json!({"line": l, "why": why})).collect::<Vec<_>>(),
            "only_own_documents": self.own_documents,
            "sites_on_offer": self.offered,
            "only_points": self.only_points,
            "only_own_notes": self.own_notes,
            "behind_our_own": self.behind,
            "past_their_day": self.past,
            "unreadable_days": self.unreadable_days,
            "summary_only": self.summaries,
            "not_read_far_enough": self.unread.iter().map(|(_, note)| note).collect::<Vec<_>>(),
            "retractions": if self.sources.iter().any(|s| s.looked_up.is_some()) { "looked up" } else { "not looked up" },
        })
    }
}

/// The statements of a work, each with its line: a page's units as `check` counts them, an answer's lines, and a claim's own
/// sources.
fn statements(known: &Known, text: &str, answer: bool, claim: bool) -> Vec<(usize, String)> {
    let (front, body) = frontmatter::split(text);
    if claim {
        return vec![(1, front.list("sources").iter().map(|id| format!("[s-{}]", id.trim_start_matches("s-"))).collect::<Vec<_>>().join(" "))];
    }
    if answer {
        let blocks = markers::code_blocks(text);
        let inside = |i: &usize| blocks.iter().any(|b| (b.first..=b.last).contains(i));
        return text.lines().enumerate().filter(|(i, _)| !inside(i)).map(|(i, l)| (i + 1, l.to_string())).collect();
    }
    let units = crate::units::parse(body, known).units.into_iter().filter(|u| u.kind != crate::units::UnitKind::Heading);
    units.map(|u| (u.line + front.body_line, u.text)).collect()
}

/// The day and the findings of the last lookup in a source's record. A day that is none is no lookup.
fn registry_of(record: Option<&Record>) -> (Option<String>, Vec<String>, bool) {
    let day = record.and_then(|r| r.front.text("looked_up")).filter(|d| crate::decisions::is_real_date(d)).map(String::from);
    let found = record.filter(|_| day.is_some()).map(|r| crate::lookup::held(&r.front)).unwrap_or_default();
    let not_known = record.is_some_and(|r| day.is_some() && crate::lookup::unknown_at_its_own(&r.front));
    (day, found, not_known)
}

fn from_record(lib: &Library, section: Option<&str>, id: &str) -> Source {
    let record = lib.source_for(section, id);
    let front = |key: &str| record.as_ref().and_then(|r| r.front.text(key)).map(String::from);
    let (looked_up, registry, not_known) = registry_of(record.as_ref());
    Source { backs: false, looked_up, registry, not_known, label: format!("s-{id}"), title: record.as_ref().map(Record::title), address: front("address"), saved: front("captured"), text: front("sha256"), held: record.is_some(), lines: vec![], record, file: None, said: Default::default() }
}

/// What `text` rests on. `rel` is its path in the library, when it stands there.
pub(crate) fn read(known: &Known, rel: Option<&str>, text: &str, answer: bool) -> Report {
    let (lib, section) = (known.library, known.section);
    let claim = rel.and_then(library::kind_of) == Some("claims");
    let mut report = Report::default();
    let mut days_seen: Vec<String> = Vec::new();
    let mut day_of = |report: &mut Report, label: &str, record: &Record| {
        let Some(day) = record.last_day().filter(|_| !days_seen.iter().any(|l| l == label)) else { return };
        days_seen.push(label.into());
        match day {
            library::LastDay::NoDay(_) => report.unreadable_days.push(day.to_string().replacen("`valid_until`", &format!("the `valid_until` of {label}"), 1)),
            library::LastDay::Passed(day) => report.past.push(format!("{label} was valid until {day}")),
            library::LastDay::Holds(_) => {}
        }
    };
    if claim {
        let (front, body) = frontmatter::split(text);
        day_of(&mut report, "this claim", &Record { rel: String::new(), front, body: body.into() });
    }
    let list = crate::relied_on::List::read(lib.map(|l| l.root.as_path()));
    let mut passages: BTreeMap<String, crate::reading::Passage> = Default::default();
    let ground = lib.map(|l| crate::ground::Ground::new(l, section.unwrap_or(&l.current), known.roots.iter().find(|r| **r != l.root).copied()));
    // A finding is read as `finding save` reads it: each source with its part and its passage (LIB-27).
    let as_finding = |g: &crate::ground::Ground| {
        let (front, body) = frontmatter::split(text);
        let rel = rel.filter(|r| library::kind_of(r) == Some("findings")).map_or_else(|| format!("projects/{}/findings/this.md", section.unwrap_or(crate::project::UNFILED)), String::from);
        front.text("conclusion").is_some().then(|| g.named_by(&Record { rel, front, body: body.into() }))
    };
    let finding = ground.as_ref().and_then(as_finding);
    let all = match &finding {
        Some(named) => vec![(1, named.pointers.iter().map(|p| format!("[{p}]")).collect::<Vec<_>>().join(" "))],
        None => statements(known, text, answer, claim),
    };
    for (line, statement) in all {
        let mut rest = known.without_examples(&statement).0;
        let mut quoted: Vec<String> = markers::quotes_of(&rest).into_iter().map(|(q, _)| q).collect();
        if claim {
            quoted.extend(frontmatter::split(text).0.text("quote").map(String::from));
        }
        if let Some(g) = &ground {
            let named = finding.clone().unwrap_or_else(|| g.named(&rest));
            if crate::ground::only_own(&g.lines(named.clone(), rel.unwrap_or_default())) {
                report.own_notes.push(line);
            } else {
                let new: Vec<String> = g.behind(named, rel.unwrap_or_default()).into_iter().filter(|n| !report.behind.contains(n)).collect();
                report.behind.extend(new);
            }
        }
        let mut here: Vec<Source> = Vec::new();
        while let Some((s, e, inner)) = crate::answer::source_span(&rest) {
            let folder = known.roots.iter().find(|r| lib.is_none_or(|l| **r != l.root)).copied().unwrap_or(Path::new("/nonexistent-delphi-folder"));
            for (part, place) in crate::ground::parts(folder, &inner) {
                let web = part.contains("://");
                let (backs, passage) = finding.as_ref().map_or_else(
                    || (false, crate::reading::Passage { lines: place.iter().map(|(_, a, b)| (*a, *b)).collect(), quotes: quoted.clone(), ..Default::default() }),
                    |f| f.part(place.as_ref().map_or(&part, |p| &p.0)),
                );
                let file = if web { None } else { ground.as_ref().and_then(|g| g.standing(&part, place.as_ref(), passage.clone(), backs)) };
                let said = || place.is_none() && lib.is_some_and(|l| matches!(crate::operators_words::find(l, section.unwrap_or(&l.current), &part), Some(Ok(_))));
                let name = if web || (place.is_none() && file.is_some()) || said() { part } else if let Some(place) = place { crate::answer::clean_path(&place.0) } else { continue };
                let record = match &file {
                    Some((record, _)) => record.clone(),
                    None => lib.filter(|_| web).and_then(|l| l.source_for(section, &crate::capture::source_id(&crate::capture::recorded_address(&name)))),
                };
                if finding.is_some() {
                    passages.insert(name.clone(), passage);
                }
                let (looked_up, registry, not_known) = registry_of(record.as_ref());
                here.push(Source { backs, looked_up, registry, not_known, label: name.clone(), title: None, address: Some(name), saved: None, text: None, held: true, lines: vec![], record, file: file.map(|(_, note)| note), said: Default::default() });
            }
            rest.replace_range(s..e, "");
        }
        for (label, lines) in markers::scan(&rest).into_iter().flat_map(|(_, _, c)| c).filter_map(|c| Some((c.label(), c.lines?))) {
            passages.entry(label).or_default().lines.push(lines);
        }
        for cite in markers::markers(&rest) {
            let Some(lib) = lib else { continue };
            if cite.source {
                let mut source = from_record(lib, section, &cite.id);
                if let Some((backs, passage)) = finding.as_ref().map(|f| f.part(&source.label)) {
                    source.backs = backs;
                    passages.insert(source.label.clone(), passage);
                }
                here.push(source);
            } else if let Some(claim) = lib.claim_for(section, cite.id.trim_start_matches("c-")) {
                day_of(&mut report, &cite.id, &claim);
                let backs = finding.as_ref().is_some_and(|f| f.part(&cite.id).0);
                let of = library::section_of(&claim.rel).map(String::from);
                for id in claim.front.list("sources") {
                    let source = from_record(lib, of.as_deref().or(section), id.trim_start_matches("s-"));
                    passages.entry(source.label.clone()).or_default().quotes.extend(claim.front.text("quote").map(String::from));
                    here.push(Source { backs, ..source });
                }
            }
        }
        here.iter_mut().for_each(|s| s.said = s.address.as_deref().map(|a| list.at(a)).unwrap_or_default());
        if !here.is_empty() && here.iter().all(|s| s.address.as_deref().is_some_and(|a| kind(a) == Kind::Points)) {
            report.only_points.push(line);
        } else if let Some(first) = here.first() {
            // Copies and pages of one site are one, also when only a third source joins two of them.
            let mut one = vec![first.clone()];
            while let Some(next) = here.iter().find(|s| !one.iter().any(|o| o.label == s.label) && one.iter().any(|o| o.same(s))) {
                one.push(next.clone());
            }
            if here.iter().all(|s| one.iter().any(|o| o.label == s.label)) {
                let why = (one.len() > 1).then(|| {
                    let names = one.iter().map(|s| s.label.as_str()).collect::<Vec<_>>().join(", ");
                    let sites: std::collections::BTreeSet<_> = one.iter().map(|s| s.address.as_deref().and_then(site)).collect();
                    match sites.into_iter().collect::<Vec<_>>().as_slice() {
                        [Some(site)] => format!("{names} are pages of {site}"),
                        _ => format!("{names} hold one text or come from one site"),
                    }
                });
                if here.iter().all(|s| s.said.own_documents) {
                    report.own_documents.push(line);
                } else {
                    report.single.push((line, why));
                }
            }
        }
        for source in here {
            passages.entry(source.label.clone()).or_default().quotes.extend(quoted.iter().cloned());
            match report.sources.iter_mut().find(|s| s.label == source.label && s.address == source.address) {
                Some(known) => {
                    if !known.lines.contains(&line) {
                        known.lines.push(line);
                    }
                    known.backs &= source.backs;
                    // One statement may rest on lines that were read, and the next on others.
                    if let (Some(note @ None), Some(new)) = (&mut known.file, source.file) {
                        *note = new;
                    }
                }
                None => report.sources.push(Source { lines: vec![line], ..source }),
            }
        }
    }
    // One source is one, also when the work names it by its id here and by its address there.
    let one = |s: &Source| s.record.as_ref().map_or_else(|| s.label.clone(), |r| format!("s-{}", crate::reading::id_of(r)));
    let mut done: std::collections::BTreeSet<String> = Default::default();
    let mut full: Option<Vec<(String, bool)>> = None;
    for source in &report.sources {
        let label = one(source);
        if !done.insert(label.clone()) {
            continue;
        }
        if let Some((address, paper)) = source.address.as_deref().and_then(|a| Some((a, summary_of(a)?))) {
            let held = full.get_or_insert_with(|| {
                let sources = lib.map(Library::files).unwrap_or_default().into_iter().filter(|f| library::kind_of(f) == Some("sources"));
                sources.filter_map(|f| lib?.read(&f)).filter_map(|r| Some((full_text_of(r.front.text("address")?)?, crate::reading::state(lib?, &r).how == crate::reading::How::Full))).collect()
            });
            if !held.iter().any(|(p, _)| *p == paper) {
                report.summaries.push(format!("{label} is the summary page of a paper, and its full text is not held: {address}"));
                continue;
            }
            // The paper was read where its full text was, whatever became of this page of it.
            if held.iter().any(|(p, read)| *p == paper && *read) {
                continue;
            }
        }
        if let Some(note) = &source.file {
            report.unread.extend(note.clone().map(|n| (label, n)));
            continue;
        }
        let Some((lib, rec)) = lib.zip(source.record.as_ref()) else { continue };
        let other = ground.as_ref().and_then(|g| g.marked(rec)).filter(|m| m.rel != rec.rel);
        if rec.front.text("summary_only") == Some("yes") {
            report.summaries.push(format!("{label} holds only a summary, by the word of whoever saved it"));
        } else if let Some(mark) = other {
            report.summaries.push(format!("{label} holds only a summary: s-{}, a record of the same text, says so", crate::reading::id_of(&mark)));
        } else {
            let mut passage = crate::reading::Passage::default();
            for p in report.sources.iter().filter(|s| one(s) == label).filter_map(|s| passages.get(&s.label)) {
                passage.lines.extend(&p.lines);
                passage.quotes.extend(p.quotes.iter().cloned());
            }
            let backs = report.sources.iter().filter(|s| one(s) == label).all(|s| s.backs);
            report.unread.extend(crate::reading::note_for(lib, rec, &passage, backs).map(|n| (label, n)));
        }
    }
    report
}

fn shell_word(file: &str) -> String {
    if file.contains(' ') { crate::capture::shell_quote(file) } else { file.into() }
}

/// The line `check <file>` adds when there is anything to note.
pub fn line(report: &Report, file: &str) -> Option<String> {
    Some(format!("Sources: {}. See `delphi check sources {}`.\n", report.counts()?, shell_word(file)))
}

/// Read a work the way `check` does: the library where there is one, and the section the work stands in.
pub fn of_file(ctx: &Ctx, path: &Path, text: &str) -> Report {
    let lib = crate::cli::library(ctx).ok();
    let rel = lib.as_ref().and_then(|l| library::path_in(&l.root, path));
    crate::cli::with_known(ctx, lib.as_ref(), path, |known| read(known, rel.as_deref(), text, crate::cli::is_answer(ctx, text)))
}

/// `check sources <file>`.
pub fn run(ctx: &Ctx) -> Outcome {
    let [_, file] = ctx.args.as_slice() else {
        return fail(2, "check sources takes one file", "run `delphi check sources <file>`");
    };
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) => return fail(2, format!("cannot read {file}: {e}"), "give a readable file"),
    };
    let mut report = of_file(ctx, Path::new(file), &text);
    report.offered = crate::offered::among(ctx, report.sources.iter().filter_map(|s| s.address.as_deref()));
    let n = report.sources.len();
    let verdict = format!("{n} source{}, {}", if n == 1 { "" } else { "s" }, report.counts().unwrap_or_else(|| "nothing to note".into()));
    let word = if report.counts().is_some() { "noted" } else { "ok" };
    Outcome { code: 0, text: report.text(file), verdict, next: "open what a decision hangs on yourself; nothing here says that a source is right".into(), data: report.json(), word: Some(word), exact: false }
}
