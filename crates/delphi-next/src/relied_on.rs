//! The list of who we rely on, and for what (CHK-25): which registries `lookup` may ask, what `check sources` says beside a source, the
//! sites that `capture` and `lookup` never open, and `library relied-on`. What is offered for the list, and written into it, is
//! `offered.rs` (CHK-26).
//!
//! The entries Delphi ships are `RELIED-ON.md`; the operator's own list is `relied-on.md` at the library's root. Sites blocked in the older
//! `.local/operator/trusted-sources.toml` stay blocked. All of it is read anew by every run, and nothing is written here.

use crate::cli::{fail, Ctx, Outcome};
use crate::map::Map;
use crate::sources::{self, Kind};
use delphi_fetch::fact_fetch::{Address, HostGate};
use delphi_fetch::research::trusted::TrustedList;
use serde_json::{json, Value};
use std::path::Path;
use std::time::{Duration, SystemTime};

const SHIPPED: &str = include_str!("../../../RELIED-ON.md");
pub(crate) const OWN: &str = "relied-on.md";
pub(crate) const OLDER: &str = ".local/operator/trusted-sources.toml";
/// The lines of an entry: the first seven it needs, the last it may have.
const KEYS: [&str; 8] = ["address", "for", "not for", "why", "since", "by", "look again", "purpose"];
const NEEDED: usize = 7;
/// The one text of an entry's `purpose` line, for a site whose own body publishes there what it says.
pub(crate) const OWN_DOCUMENTS: &str = "own documents";
/// The heading a refused site stands under (CHK-26).
pub(crate) const REFUSED: &str = "Not offered again";

/// One source: its name, where it stands, and its lines by key.
#[derive(Debug, Clone, Default)]
pub(crate) struct Entry {
    pub(crate) name: String,
    level: usize,
    /// Whether it is the operator's.
    own: bool,
    at: String,
    lines: Vec<(&'static str, String)>,
}

impl Entry {
    pub(crate) fn get(&self, key: &str) -> Option<&str> {
        self.lines.iter().find(|(k, _)| *k == key).map(|(_, v)| v.as_str()).filter(|v| !v.is_empty())
    }

    fn is_off(&self) -> bool {
        self.get("for").is_some_and(is_nothing)
    }

    /// The sites of its `address`, those that can be read.
    fn sites(&self) -> Vec<String> {
        self.get("address").unwrap_or_default().split(',').filter_map(|s| Some(site_first(s.trim())?.0)).collect()
    }

    fn purpose(&self) -> Purpose {
        Purpose { wanted: self.get("for").unwrap_or_default().into(), not_for: self.get("not for").unwrap_or_default().into() }
    }

    /// Why it is not used, or its sites.
    fn holds(&self) -> Result<Vec<String>, String> {
        if self.is_off() {
            return Err(format!("switched off in {}", self.at));
        }
        if self.level != 2 {
            return Err(format!("its entry in {}, is not under a heading with two `#`", self.at));
        }
        if let Some(key) = KEYS[..NEEDED].iter().find(|k| self.get(k).is_none()) {
            return Err(format!("its entry in {}, has no `{key}`", self.at));
        }
        if let Some(key) = ["since", "look again"].iter().find(|k| !self.get(k).is_some_and(crate::decisions::is_real_date)) {
            return Err(format!("its entry in {}, has a `{key}` that is no day", self.at));
        }
        let sites = self.sites();
        if sites.is_empty() || sites.len() < self.get("address").unwrap_or_default().split(',').filter(|s| !s.trim().is_empty()).count() {
            return Err(format!("its entry in {}, has an `address` that is no site", self.at));
        }
        Ok(sites)
    }

    /// Whether its `purpose` line holds for a page of this site, or why it does not.
    fn own_documents(&self, site: &str, address: &str) -> Result<bool, String> {
        match self.get("purpose") {
            None => Ok(false),
            Some(p) if !p.eq_ignore_ascii_case(OWN_DOCUMENTS) => Err(format!("its `purpose` in {}, is not `{OWN_DOCUMENTS}`, so that line is not used", self.at)),
            Some(_) if site == "github.com" || sources::kind(&format!("https://{site}/")) == Kind::Points || sources::kind(address) == Kind::Points => Err(format!("its `purpose` in {}, is not used: anyone can put a page up on {site}", self.at)),
            Some(_) => Ok(true),
        }
    }

    fn whose(&self) -> &'static str {
        if self.own { "yours" } else { "Delphi's" }
    }
}

/// What an entry with `for: nothing` says.
pub(crate) fn is_nothing(text: &str) -> bool {
    text.trim_matches(|c: char| !c.is_alphanumeric()).eq_ignore_ascii_case("nothing")
}

/// What the list says of a source at one address.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Said {
    /// `for` and `not for` of the entry that counts there.
    pub(crate) relied: Option<Purpose>,
    pub(crate) own_documents: bool,
    /// What is wrong with an entry for that address, or with its `purpose` line.
    pub(crate) faults: Vec<String>,
}

impl Said {
    /// What `check sources` adds to the line of the source.
    pub(crate) fn words(&self) -> String {
        let relied = self.relied.as_ref().map(|p| format!("; relied on for {}; not for {}", p.wanted, p.not_for));
        relied.into_iter().chain(self.faults.iter().map(|f| format!("; on the list: {f}"))).collect()
    }
}

/// What a registry is relied on for, and what not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Purpose {
    pub wanted: String,
    pub not_for: String,
}

#[derive(Debug, Clone, Default)]
pub struct List {
    entries: Vec<Entry>,
    /// The sites of the shipped entries whose place one of the operator's took: they are no news to the operator.
    replaced: Vec<String>,
    /// The sites under `Not offered again`.
    refused: Vec<String>,
    /// Why a file that may hold a refused or blocked site is not known: it is there and cannot be read.
    unread: Option<String>,
    /// A site, and the place and reason of its line.
    blocked: Vec<(String, String)>,
    older: Option<(TrustedList, String)>,
    /// Why no web address may be opened at all.
    stop: Option<String>,
}

impl List {
    /// The shipped list and that of the library at `root`.
    pub fn read(root: Option<&Path>) -> List {
        let mut list = List::default();
        if let Some(root) = root {
            match text_of(&root.join(OWN)) {
                Ok(text) => list.own(&text.unwrap_or_default()),
                Err(why) => list.unread(format!("{OWN} cannot be read ({why})")),
            }
            match text_of(&root.join(OLDER)) {
                Ok(None) => {}
                Ok(Some(text)) => match TrustedList::parse("", Some(&text)) {
                    Ok(parsed) => list.older = Some((parsed, text)),
                    Err(_) => list.unread(format!("{OLDER} does not parse")),
                },
                Err(why) => list.unread(format!("{OLDER} cannot be read ({why})")),
            }
        }
        for section in sections(SHIPPED) {
            // An entry of the operator's takes the place of the shipped one, also when it is incomplete.
            match section.entry("RELIED-ON.md") {
                Some(e) if list.entry(&e.name).is_none() => list.entries.push(e),
                e => list.replaced.extend(e.iter().flat_map(Entry::sites)),
            }
        }
        list
    }

    /// A list that lets nothing be opened, for when it is not known where the operator's stands.
    pub fn closed(why: String) -> List {
        List { stop: Some(why), ..List::read(None) }
    }

    fn stop(&mut self, why: String) {
        self.stop.get_or_insert(format!("{why}, so no web address is opened until that is mended"));
    }

    fn unread(&mut self, why: String) {
        self.unread.get_or_insert(format!("{why}, so no web address is opened until that is mended"));
        self.stop(why);
    }

    fn entry(&self, name: &str) -> Option<&Entry> {
        let mut named = self.entries.iter().filter(|e| e.name.to_lowercase() == name.to_lowercase());
        let first = named.next()?;
        Some([first].into_iter().chain(named).find(|e| e.level == 2).unwrap_or(first))
    }

    fn own(&mut self, text: &str) {
        for section in sections(text) {
            let title = section.title.to_lowercase();
            let entry = section.entry(OWN).map(|e| Entry { own: true, ..e });
            if title == "never opened" {
                for (n, line) in section.lines.iter().map(|(n, l)| (n, without_mark(l))).filter(|(_, l)| !l.is_empty() && !is_rule(l)) {
                    // Every site before the first word that is none is blocked.
                    let Some(found) = sites_first(line) else {
                        self.stop(format!("{OWN}, line {n}, joins a site to something that cannot be read as one"));
                        continue;
                    };
                    match found {
                        (sites, _) if sites.is_empty() => self.stop(format!("{OWN}, line {n}, names no site that can be read")),
                        (sites, "") => self.blocked.extend(sites.into_iter().map(|site| (site, format!("{OWN}, line {n}, no reason given")))),
                        (sites, reason) => self.blocked.extend(sites.into_iter().map(|site| (site, format!("{OWN}, line {n}: {}", crate::quote_context::escape_untrusted(reason, 200))))),
                    }
                }
            } else if title == REFUSED.to_lowercase() {
                self.refused.extend(section.lines.iter().filter_map(|(_, l)| sites_first(without_mark(l))).flat_map(|(sites, _)| sites));
            } else {
                let titled = entry.is_none() && !file_first(&section.title) && (site_first(&section.title).is_some() || sites_joined(&section.title));
                if let Some(n) = titled.then_some(section.at).or_else(|| section.read().1) {
                    self.stop(format!("{OWN}, line {n}, begins with a site and does not stand under a heading `Never opened`"));
                }
            }
            self.entries.extend(entry);
        }
    }

    /// Why this host is never opened, naming the line that says so.
    pub fn refuses(&self, host: &str) -> Option<String> {
        if self.stop.is_some() {
            return self.stop.clone();
        }
        self.blocked(host)
    }

    /// The same for a list with a slip somewhere: only what it does say.
    fn blocked(&self, host: &str) -> Option<String> {
        let host = as_asked(host).unwrap_or_else(|| host.trim_end_matches('.').to_lowercase());
        if let Some((_, place)) = self.blocked.iter().find(|(site, _)| covers(site, &host)) {
            return Some(format!("{host} is never opened: {place}"));
        }
        // `*.` in that file means the subdomains alone.
        let bars = |b: &String| as_asked(b).is_some_and(|site| covers(&site, &host) && (site != host || !b.starts_with("*.")));
        let (older, text) = self.older.as_ref()?;
        let by = older.blocked_hosts().into_iter().find(bars);
        if by.is_none() && !older.blocks(&host) {
            return None;
        }
        let line = by.and_then(|b| text.lines().position(|l| l.trim_start().starts_with("host") && l.to_ascii_lowercase().contains(&b))).map(|i| format!(", line {}", i + 1));
        Some(format!("{host} is never opened: {OLDER}{}, rejected by the operator", line.unwrap_or_default()))
    }

    /// What this registry is relied on for, or why it may not be asked at `address`.
    pub fn registry(&self, name: &str, address: &str) -> Result<Purpose, String> {
        if let Some(why) = &self.stop {
            return Err(why.clone());
        }
        let e = self.entry(name).ok_or_else(|| "it is not on the list of who we rely on".to_string())?;
        let mut sites: Vec<String> = Address::parse(address).ok().and_then(|a| Some(a.host_str()?.to_string())).into_iter().collect();
        sites.extend(e.holds()?);
        match sites.iter().find_map(|s| self.refuses(s)) {
            Some(why) => Err(why),
            None => Ok(e.purpose()),
        }
    }

    /// The entries by name, one for each: what stands twice counts once.
    fn each(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter().filter(|e| self.entry(&e.name).is_some_and(|first| std::ptr::eq(first, *e)))
    }

    /// The operator's entries that hold, in the order of their file.
    pub(crate) fn own_entries(&self) -> impl Iterator<Item = &Entry> {
        self.each().filter(|e| e.own && e.holds().is_ok())
    }

    /// What is said of a source at this address: by the entry with the longest site; of two for one site, by the operator's, else the first.
    /// Where the longest is one the operator switched off, nothing is.
    pub(crate) fn at(&self, address: &str) -> Said {
        let Some((host, path)) = sources::host_and_path(address).filter(|(h, _)| self.blocked(h).is_none()) else { return Said::default() };
        let host = as_asked(&host).unwrap_or(host);
        // The shipped entries are not claimed while the operator's list, which may switch them off or block them, cannot be read.
        if let Some(why) = &self.unread {
            return Said { faults: vec![why.clone()], ..Said::default() };
        }
        // A page of one person on a host of a body's says nothing of that body: `docs.google.com`, `/~student/`.
        let user_page = path.contains("/~");
        let shared = matches!(sources::kind(address), Kind::Points | Kind::Copy);
        let mut said = Said::default();
        let mut best: Option<(&str, &Entry)> = None;
        let held: Vec<(&Entry, Vec<String>)> = self.each().map(|e| (e, e.sites().into_iter().filter(|s| covers(s, &host)).collect())).collect();
        for (e, sites) in &held {
            let Some(site) = sites.iter().max_by_key(|s| s.len()) else { continue };
            match e.holds() {
                Ok(_) if best.is_none_or(|(b, _)| site.len() > b.len()) => best = Some((site, e)),
                Err(why) if !e.is_off() => said.faults.push(format!("{why}, so it is not used")),
                _ => {}
            }
        }
        let off = held.iter().filter(|(e, _)| e.is_off()).flat_map(|(_, sites)| sites).map(String::len).max().unwrap_or(0);
        if let Some((site, e)) = best.filter(|(site, _)| site.len() > off).filter(|(site, _)| !user_page && !(shared && *site != host && !matches!(sources::kind(&format!("https://{site}/")), Kind::Points | Kind::Copy))) {
            said.relied = Some(e.purpose());
            match e.own_documents(site, address) {
                Ok(own) => said.own_documents = own,
                Err(why) => said.faults.push(why),
            }
        }
        said
    }

    /// Why nothing more is to be asked about this site: it is on the list, blocked, or was refused.
    pub(crate) fn settled(&self, site: &str) -> Option<String> {
        // A line that names `www.` of a site is about the site.
        if let Some(why) = self.blocked(site).or_else(|| self.blocked(&format!("www.{site}"))) {
            return Some(why);
        }
        if let Some(e) = self.entries.iter().find(|e| e.name.eq_ignore_ascii_case(site) || e.sites().iter().any(|s| covers(s, site) || s == &format!("www.{site}"))) {
            return Some(format!("it is on the list already: {} ({})", e.name, e.at));
        }
        if self.replaced.iter().any(|s| covers(s, site) || s == &format!("www.{site}")) {
            return Some(format!("{OWN} says what holds for it"));
        }
        self.refused.iter().any(|s| covers(s, site) || s == &format!("www.{site}")).then(|| format!("it stands under `{REFUSED}` in {OWN}; take that line out to have it offered again"))
    }

    /// Every site that is settled, for the page: a site of its own or its subdomains.
    pub(crate) fn settled_sites(&self) -> Vec<String> {
        let blocked = self.blocked.iter().map(|(s, _)| s.clone());
        let older = self.older.iter().flat_map(|(l, _)| l.blocked_hosts()).filter(|b| !b.starts_with("*.")).filter_map(|b| as_asked(&b));
        let listed = self.entries.iter().flat_map(|e| e.sites().into_iter().chain(as_asked(&e.name).filter(|n| n.contains('.'))));
        let mut all: Vec<String> = listed.chain(self.replaced.iter().cloned()).chain(self.refused.iter().cloned()).chain(blocked).chain(older).collect();
        all.sort();
        all.dedup();
        all
    }

    /// Why nothing can be offered: what was refused is not known.
    pub(crate) fn unreadable(&self) -> Option<&str> {
        self.unread.as_deref()
    }

    /// The same for the guarded fetcher, which asks before each request and each redirect.
    pub fn gate(self) -> HostGate {
        HostGate::new(move |host| self.refuses(host))
    }
}

/// The text of a file, or none when it is not there. A link that leads nowhere is there and cannot be read.
pub(crate) fn text_of(path: &Path) -> Result<Option<String>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && path.symlink_metadata().is_err() => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// A heading and the numbered lines under it.
#[derive(Default)]
struct Section<'a> {
    level: usize,
    title: String,
    at: usize,
    /// Its last line: one further than `at` for a heading with a line drawn under it.
    end: usize,
    lines: Vec<(usize, &'a str)>,
}

impl Section<'_> {
    /// The lines with a key, and the first line that begins with a site and belongs to none of them: it may be meant as blocked.
    fn read(&self) -> (Vec<(&'static str, String)>, Option<usize>) {
        let (mut keys, mut stray) = (Vec::<(&'static str, String)>::new(), None);
        let mut inside = false;
        for (n, raw) in &self.lines {
            let line = without_mark(raw);
            let marked = line != raw.trim();
            if let Some(found) = key(line) {
                keys.push(found);
                inside = true;
                continue;
            }
            // Directly below an `address:`, lines that hold only sites are more of its addresses.
            let address = keys.last_mut().filter(|(k, _)| inside && *k == "address");
            let sites = line.trim_end_matches(',').split(',').all(|s| matches!(site_first(s.trim()), Some((_, ""))));
            if let (Some((_, text)), true) = (address, sites) {
                text.push_str(&format!(", {line}"));
                continue;
            }
            // Indented and with no mark, a line goes on with the text above it.
            if inside && !marked && raw.starts_with(char::is_whitespace) && !line.is_empty() {
                continue;
            }
            inside = false;
            if stray.is_none() && (((marked || !file_first(line)) && site_first(line).is_some()) || sites_joined(line)) {
                stray = Some(*n);
            }
        }
        (keys, stray)
    }

    /// The entry this is: a heading with at least one of those lines.
    fn entry(&self, file: &str) -> Option<Entry> {
        let lines = self.read().0;
        (self.level > 0 && !lines.is_empty()).then(|| Entry { name: self.title.clone(), level: self.level, own: false, at: format!("{file}, line {}", self.at), lines })
    }
}

/// One of the keys and its text, when the line begins with one.
fn key(line: &str) -> Option<(&'static str, String)> {
    let (key, text) = line.split_once(':')?;
    let key = key.trim().trim_matches(['*', '`']).to_lowercase();
    KEYS.iter().find(|k| **k == key).map(|k| (*k, crate::status::clean(text.trim().trim_start_matches("**").trim())))
}

/// A line across the page.
fn is_rule(line: &str) -> bool {
    line.len() > 2 && ['-', '*', '_', '='].iter().any(|m| line.chars().all(|c| c == *m))
}

/// The headings of a Markdown text with what stands under each. What stands before the first is a section with no title.
fn sections(text: &str) -> Vec<Section<'_>> {
    let mut out = vec![Section::default()];
    let rows: Vec<&str> = text.trim_start_matches('\u{feff}').lines().collect();
    let mut i = 0;
    while i < rows.len() {
        let row = rows[i].trim();
        let level = row.bytes().take_while(|b| *b == b'#').count();
        let under = rows.get(i + 1).map(|r| r.trim()).filter(|r| r.len() > 1 && (r.bytes().all(|b| b == b'=') || r.bytes().all(|b| b == b'-')));
        let titled = |level, title: &str, at, end| Section { end, level, title: title.trim_matches(|c: char| c.is_whitespace() || "#:*_`".contains(c)).to_string(), at, lines: vec![] };
        if level > 0 {
            out.push(titled(level, row, i + 1, i + 1));
        } else if let Some(line) = under.filter(|_| !row.is_empty() && !is_rule(row) && without_mark(row) == row && site_first(row).is_none() && key(row).is_none()) {
            out.push(titled(if line.starts_with('=') { 1 } else { 2 }, row, i + 1, i + 2));
            i += 1;
        } else if let Some(last) = out.last_mut() {
            last.lines.push((i + 1, rows[i]));
        }
        i += 1;
    }
    out
}

/// Where a line goes that is to stand last under the first heading of this title: right after its last line with words.
pub(crate) fn end_of(text: &str, title: &str) -> Option<usize> {
    let found = sections(text).into_iter().find(|s| s.level > 0 && s.title.eq_ignore_ascii_case(title))?;
    let last = found.lines.iter().rev().find(|(_, l)| !l.trim().is_empty()).map_or(found.end, |(n, _)| *n);
    Some(text.split_inclusive('\n').take(last).map(str::len).sum())
}

/// A line without its list mark.
fn without_mark(line: &str) -> &str {
    let line = line.trim();
    let number = line.bytes().take_while(u8::is_ascii_digit).count();
    let rest = if number > 0 { line[number..].strip_prefix(['.', ')']) } else { line.strip_prefix(['-', '*', '+']) };
    match rest {
        Some(r) if r.is_empty() || r.starts_with(char::is_whitespace) => r.trim_start(),
        _ => line,
    }
}

/// Whether a line begins with the bare name of a file, as in "notes.md says more".
fn file_first(line: &str) -> bool {
    line.split_whitespace().next().is_some_and(|w| !w.contains('/') && crate::paper_ids::ends_like(w, &crate::paper_ids::DOCUMENTS))
}

/// The site a line begins with, as a request names it, and the words after it.
pub(crate) fn site_first(line: &str) -> Option<(String, &str)> {
    let end = line.find(char::is_whitespace).unwrap_or(line.len());
    let word = line[..end].trim_matches(|c: char| "`*_<>\"'()[],;:".contains(c)).trim_start_matches('.');
    // `[bad.example](https://bad.example)`
    let word = word.split("](").next().unwrap_or(word);
    let host = as_asked(word)?;
    let last = host.rsplit('.').next().unwrap_or_default();
    let named = host.contains('.') && last.len() > 1 && (last.starts_with("xn--") || last.bytes().all(|b| b.is_ascii_alphabetic()));
    let number = host.starts_with('[') || host.parse::<std::net::IpAddr>().is_ok();
    (named || number || host == "localhost").then(|| (host, line[end..].trim_start_matches(|c: char| c.is_whitespace() || ",;:-\u{2013}\u{2014}".contains(c)).trim()))
}

/// The sites a line begins with, one after the other, and the words after the last. None when a site is joined, with no space, to
/// something that is none: which was meant cannot be told.
fn sites_first(line: &str) -> Option<(Vec<String>, &str)> {
    let (mut sites, mut rest) = (Vec::new(), line.trim());
    let mut more = true;
    while more {
        let word = rest.split(char::is_whitespace).next().unwrap_or_default();
        if site_first(rest).is_none() && !(word.contains([',', ';']) && word.split([',', ';']).any(|part| meant_as_site(part).is_some())) {
            break;
        }
        sites.extend(joined(word)?);
        let after = rest[word.len()..].trim_start_matches(|c: char| c.is_whitespace() || ",;:-\u{2013}\u{2014}".contains(c)).trim();
        // A further site follows after a comma that ends the word or stands behind it; a reason may begin with a site.
        let end = word.trim_end_matches(|c: char| AROUND.contains(c)).len();
        more = rest[end..rest.len() - after.len()].contains(',');
        rest = after;
    }
    Some((sites, rest))
}

/// What may stand around a site.
const AROUND: &str = "`*_<>\"'()[],;:";

/// The sites of one word, parted by commas or semicolons. In the path of an address these signs may be its own, so there only a part
/// that is clearly a site counts as one.
fn joined(word: &str) -> Option<Vec<String>> {
    let (mut sites, mut path) = (Vec::new(), false);
    for part in word.split([',', ';']).filter(|p| !p.trim_matches(|c: char| AROUND.contains(c)).is_empty()) {
        if path {
            sites.extend(meant_as_site(part));
        } else {
            sites.push(site_first(part)?.0);
            path = part.split_once("://").map_or(part, |(_, r)| r).trim_end_matches('/').contains('/');
        }
    }
    Some(sites)
}

/// Whether the first word of a line is two or more sites with no space between them.
fn sites_joined(line: &str) -> bool {
    line.split_whitespace().next().is_some_and(|word| word.split([',', ';']).filter_map(meant_as_site).count() > 1)
}

/// The site a part of a word is, unless it is a number or the name of a document.
fn meant_as_site(part: &str) -> Option<String> {
    let bare = part.trim_matches(|c: char| AROUND.contains(c));
    let site = bare.contains('.') && bare.contains(|c: char| c.is_alphabetic()) && !crate::paper_ids::ends_like(bare, &crate::paper_ids::DOCUMENTS);
    site.then(|| site_first(bare)).flatten().map(|(site, _)| site)
}

/// A host, or the one of a web address, in the form a request uses, with no capitals and no final dot.
pub(crate) fn as_asked(site: &str) -> Option<String> {
    let site = site.trim().trim_start_matches("*.");
    let address = if site.contains("://") { site.to_string() } else { format!("https://{site}") };
    let host = Address::parse(&address).ok()?.host_str()?.trim_end_matches('.').to_lowercase();
    (!host.is_empty()).then_some(host)
}

fn covers(site: &str, host: &str) -> bool {
    host.strip_suffix(site).is_some_and(|h| h.is_empty() || h.ends_with('.'))
}

// ---- the command ----

const DAY: Duration = Duration::from_secs(86_400);

/// The day so many days ago.
pub(crate) fn days_ago(n: u32) -> String {
    crate::status::format_date(SystemTime::now() - DAY * n)
}

/// `library relied-on`: both parts as one list, and what there is to say about it. With `--offered`, `--rely` or `--refuse` it is about
/// the sites on offer (CHK-26).
pub fn run(ctx: &Ctx) -> Outcome {
    if ctx.args.len() > 1 {
        return fail(2, "library relied-on takes no words", "run `delphi help library`");
    }
    if ctx.offered || ctx.rely.is_some() || ctx.refuse.is_some() || ctx.as_id.is_some() || ctx.for_task.is_some() {
        return crate::offered::run(ctx);
    }
    let lib = match crate::cli::library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "configure the library"),
    };
    let list = List::read(Some(&lib.root));
    let (mut text, mut entries, mut faults) = (String::new(), Vec::new(), Vec::new());
    let mut used = 0;
    for e in list.each() {
        let holds = e.holds();
        match &holds {
            Ok(sites) => {
                used += 1;
                text.push_str(&format!("{} ({}): {}; for {}\n", e.name, e.whose(), sites.join(", "), e.purpose().wanted));
                if let Some(why) = sites.iter().find_map(|s| list.blocked(s)) {
                    faults.push(format!("{}: {why}", e.name));
                }
                faults.extend(sites.iter().filter_map(|s| e.own_documents(s, &format!("https://{s}/")).err()).take(1).map(|why| format!("{}: {why}", e.name)));
            }
            Err(why) if e.is_off() => text.push_str(&format!("{} ({}): {why}\n", e.name, e.whose())),
            Err(why) => faults.push(format!("{}: {why}, so it is not used", e.name)),
        }
        entries.push(json!({"name": e.name, "whose": e.whose(), "at": e.at, "used": holds.is_ok(), "why_not": holds.as_ref().err(), "address": holds.as_ref().ok(),
            "for": e.get("for"), "not_for": e.get("not for"), "why": e.get("why"), "since": e.get("since"), "by": e.get("by"), "look_again": e.get("look again"), "purpose": e.get("purpose")}));
    }
    let today = crate::decisions::today();
    let past: Vec<&Entry> = list.each().filter(|e| e.holds().is_ok() && e.get("look again").is_some_and(|d| *d < *today)).collect();
    past.iter().for_each(|e| text.push_str(&format!("look at it again: {}, since {} (still used)\n", e.name, e.get("look again").unwrap_or_default())));
    let since = days_ago(90);
    let old: Vec<&Entry> = list.own_entries().filter(|e| e.get("since").is_some_and(|d| *d < *since)).collect();
    let cited: Vec<String> = if old.is_empty() { Vec::new() } else { Map::read(&lib).cited().into_iter().filter(|w| w.day >= since).flat_map(|w| w.sources).filter_map(|(a, _)| { let h = sources::host_and_path(&a)?.0; Some(as_asked(&h).unwrap_or(h)) }).collect() };
    let unused: Vec<&Entry> = old.into_iter().filter(|e| !cited.iter().any(|h| e.sites().iter().any(|s| covers(s, h)))).collect();
    unused.iter().for_each(|e| text.push_str(&format!("not cited in the last 90 days: {}\n", e.name)));
    faults.extend(list.stop.clone());
    let mut blocked: Vec<(String, String)> = list.blocked.clone();
    if let Some((older, _)) = &list.older {
        blocked.extend(older.blocked_hosts().into_iter().map(|h| (h, OLDER.to_string())));
        if !older.is_empty() {
            let n = older.len();
            text.push_str(&format!("{OLDER}: {n} site{} trusted in Delphi 0.7 count{} for nothing here until you say what for\n", if n == 1 { "" } else { "s" }, if n == 1 { "s" } else { "" }));
        }
    }
    blocked.iter().for_each(|(site, place)| text.push_str(&format!("never opened: {} ({place})\n", crate::status::clean(site))));
    faults.iter().for_each(|f| text.push_str(&format!("note: {f}\n")));
    let names = |all: &[&Entry]| all.iter().map(|e| json!(e.name)).collect::<Vec<Value>>();
    Outcome {
        verdict: format!("{used} relied on, {} never opened{}", blocked.len(), if faults.is_empty() { String::new() } else { format!(", {} to mend", faults.len()) }),
        next: format!("change your own in `{}`; `delphi library relied-on --offered` shows sites you may want to add", lib.root.join(OWN).display()),
        data: json!({"entries": entries, "past_their_day": names(&past), "not_cited": names(&unused), "never_opened": blocked.iter().map(|(s, p)| json!({"site": s, "at": p})).collect::<Vec<_>>(), "faults": faults}),
        word: (!faults.is_empty()).then_some("noted"),
        text,
        ..Default::default()
    }
}
