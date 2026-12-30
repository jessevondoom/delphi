//! Sites offered for the list of who we rely on (CHK-26): worked out from what our own work cited lately, shown on the Decisions page and
//! by `library relied-on --offered`, and written into `relied-on.md` only by the operator's answer. No model, no network.

use crate::cli::{fail, Ctx, Outcome};
use crate::library::Library;
use crate::map::Map;
use crate::project::Place;
use crate::relied_on::{self, List, OWN, REFUSED};
use crate::sources::{self, Kind};
use crate::status::{clean, cut};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

/// The most sites shown at once.
const MOST: usize = 12;
const DAYS: u32 = 90;
pub(crate) const COUNTS: &str = "These counts show how much we used it, not how good it is.";

/// One of the four purposes the operator can pick, in the words that go on the list.
#[derive(Debug)]
struct Ready {
    id: &'static str,
    title: &'static str,
    wanted: &'static str,
    not_for: &'static str,
    why: &'static str,
}

const READY: [Ready; 4] = [
    Ready { id: "own-documents", title: "Its own documents", wanted: "what the body that runs this site itself says, decides or sets", not_for: "whether that is right, or what it says of others", why: "it publishes these itself" },
    Ready { id: "news", title: "News reports", wanted: "that something was reported, when, and the words it quotes", not_for: "proof that it happened as told, or a study it retells", why: "it does its own reporting" },
    Ready { id: "papers", title: "Published papers", wanted: "what a paper printed there says, and its day", not_for: "whether the paper is right", why: "it is the paper's publisher" },
    Ready { id: "first-look", title: "A first look", wanted: "first orientation and finding sources", not_for: "proof, or a second witness", why: "it gathers what others wrote" },
];

impl Ready {
    fn of(id: &str) -> Option<&'static Ready> {
        READY.iter().find(|r| r.id == id)
    }

    fn words(&self) -> [String; 3] {
        [format!("For: {}", self.wanted), format!("Not for: {}", self.not_for), format!("Why: {}", self.why)]
    }
}

/// Why this site is never offered.
fn never(site: &str) -> Option<&'static str> {
    if sources::is_ending(site) {
        return Some("it is an ending that many bodies share");
    }
    match sources::kind(&format!("https://{site}/")) {
        _ if site == "github.com" => Some("anyone can publish there"),
        Kind::Points => Some("anyone can publish there"),
        Kind::Copy => Some("it holds copies or short addresses, and the original is elsewhere"),
        _ => None,
    }
}

// ---- the offer ----

#[derive(Default)]
struct Site {
    name: String,
    works: usize,
    projects: BTreeSet<String>,
    /// Its sources by address: whether each was read in full, when it is held.
    cited: BTreeMap<String, Option<bool>>,
    runs: BTreeSet<String>,
    notices: BTreeSet<String>,
}

impl Site {
    fn held(&self) -> usize {
        self.cited.values().flatten().count()
    }

    fn read(&self) -> usize {
        self.cited.values().flatten().filter(|r| **r).count()
    }

    fn json(&self) -> Value {
        json!({"site": self.name, "works": self.works, "projects": self.projects.len(), "sources": self.cited.len(), "held": self.held(), "read_in_full": self.read(), "run_by": self.runs, "notices": self.notices})
    }

    fn text(&self) -> String {
        let many = |n: usize, one: &str| format!("{n} {one}{}", if n == 1 { "" } else { "s" });
        let runs = if self.runs.is_empty() { "not known".into() } else { format!("{}, as its pages state", self.runs.iter().cloned().collect::<Vec<_>>().join("; ")) };
        let mut out = format!("{}: cited by {} in {}; {}, {} held, {} read in full; run by: {runs}\n", self.name, many(self.works, "work"), many(self.projects.len(), "project"), many(self.cited.len(), "source"), self.held(), self.read());
        self.notices.iter().for_each(|n| out.push_str(&format!("    {n}\n")));
        out
    }
}

/// The site of an address, and its host, both as a request names them.
fn site_of(address: &str) -> Option<(String, String)> {
    Some((relied_on::as_asked(&sources::site(address)?)?, relied_on::as_asked(&sources::host_and_path(address)?.0)?))
}

/// The sites on offer, the most used first; empty in a separate project, whose own page shows none of them.
fn offer(library: &Library, list: &List) -> Result<Vec<Site>, String> {
    if list.unreadable().is_some() || crate::project::is_separate(&library.root, &library.current)? {
        return Ok(Vec::new());
    }
    let (since, map) = (relied_on::days_ago(DAYS), Map::read(library));
    let mut found: BTreeMap<String, Site> = BTreeMap::new();
    for work in map.cited().into_iter().filter(|w| w.day >= since) {
        let mut here = BTreeSet::new();
        for (address, held) in work.sources {
            // A page anyone can put up on a host of a body's says nothing of that body: `docs.google.com` is not Google's word.
            let Some((site, host)) = site_of(&address).filter(|_| !matches!(sources::kind(&address), Kind::Points | Kind::Copy)) else { continue };
            // A name of this computer or its network is no site others can look at.
            if !site.contains('.') || host.parse::<std::net::IpAddr>().is_ok() || never(&site).is_some() || list.settled(&host).is_some() || list.settled(&site).is_some() {
                continue;
            }
            let one = found.entry(site.clone()).or_insert_with(|| Site { name: site.clone(), ..Site::default() });
            if let Some((record, state)) = held {
                one.runs.extend(record.front.text("publisher").map(|p| cut(&clean(p), 80)));
                let word = |n: &String| !n.starts_with(crate::lookup::NEWER);
                one.notices.extend(crate::lookup::held(&record.front).into_iter().filter(word).map(|n| cut(&format!("{}: {n}", clean(&record.title())), 240)));
                *one.cited.entry(address).or_default() = Some(state.how == crate::reading::How::Full);
            } else {
                one.cited.entry(address).or_default();
            }
            here.insert(site);
        }
        for site in here {
            let one = found.get_mut(&site).expect("it was just put in");
            one.works += 1;
            one.projects.insert(work.project.to_string());
        }
    }
    let mut all: Vec<Site> = found.into_values().filter(|s| s.works > 1).collect();
    all.sort_by(|a, b| (b.projects.len(), b.works, &a.name).cmp(&(a.projects.len(), a.works, &b.name)));
    Ok(all)
}

/// How many of the sites at these addresses are on offer.
pub(crate) fn among<'a>(ctx: &Ctx, addresses: impl Iterator<Item = &'a str>) -> usize {
    let Ok(library) = crate::cli::library(ctx) else { return 0 };
    let list = List::read(Some(&library.root));
    // The same pages that count for an offer: no page anyone can put up, and no site that is settled.
    let sites: BTreeSet<String> = addresses.filter(|a| !matches!(sources::kind(a), Kind::Points | Kind::Copy)).filter_map(|a| site_of(a).filter(|(site, host)| list.settled(host).is_none() && list.settled(site).is_none())).map(|(site, _)| site).collect();
    if sites.is_empty() {
        return 0;
    }
    offer(&library, &list).unwrap_or_default().iter().take(MOST).filter(|s| sites.contains(&s.name)).count()
}

/// What the Decisions page shows below the questions, or why it shows nothing.
pub(crate) fn page_data(library: &Library) -> Value {
    let list = List::read(Some(&library.root));
    let offered = offer(library, &list);
    let fault = list.unreadable().map(String::from).or(offered.as_ref().err().cloned());
    let mut own: Vec<_> = list.own_entries().collect();
    // Of one day, the one that stands last in the file was written last.
    own.reverse();
    own.sort_by(|a, b| b.get("since").cmp(&a.get("since")));
    json!({
        "offer": offered.unwrap_or_default().iter().map(Site::json).collect::<Vec<_>>(),
        "most": MOST, "counts": COUNTS, "fault": fault,
        "ready": READY.iter().map(|r| json!({"id": r.id, "title": r.title, "words": r.words()})).collect::<Vec<_>>(),
        "own": own.iter().map(|e| json!({"name": e.name, "address": e.get("address"), "for": e.get("for"), "not_for": e.get("not for"), "since": e.get("since"), "by": e.get("by")})).collect::<Vec<_>>(),
        "settled": list.settled_sites(),
    })
}

// ---- an answer ----

#[derive(Debug)]
enum Say {
    Ready(&'static Ready),
    Words(String),
    Refuse,
}

#[derive(Debug)]
struct Pick {
    site: String,
    say: Say,
}

/// The line a text of picks opens with.
pub(crate) const OPENING: &str = "Sites to rely on, answered on the Decisions page of the operator dashboard";

/// The picks in a text the page gave, copied or submitted; the project it names must be this one.
fn picks(text: &str, project: &str) -> Result<Vec<Pick>, String> {
    let text = text.replace("\r\n", "\n");
    let mut lines = text.split('\n').skip_while(|l| l.trim_end() != OPENING).skip(1);
    if !lines.next().is_some_and(|l| l.trim_end().starts_with("Project: ") && l.trim_end().ends_with(&format!(" ({project})"))) {
        return Err("the text is from the Decisions page of another project".into());
    }
    let mut out: Vec<(String, String, Vec<String>)> = Vec::new();
    for line in lines.filter(|l| !l.trim().is_empty()) {
        if let (Some(words), Some(last)) = (line.strip_prefix('>'), out.last_mut()) {
            last.2.push(words.trim().to_string());
            continue;
        }
        let read = || {
            let (site, pick) = line.trim_end().split_once(": ")?;
            Some(site.to_string()).filter(|s| relied_on::as_asked(s).as_ref() == Some(s)).map(|s| (s, pick.to_string(), Vec::new()))
        };
        let one = read().ok_or_else(|| format!("a line of the text cannot be read: {:?}", cut(line, 80)))?;
        if out.iter().any(|(s, ..)| *s == one.0) {
            return Err(format!("{} is answered twice in the text", one.0));
        }
        out.push(one);
    }
    if out.is_empty() {
        return Err("the text holds no pick".into());
    }
    let read = |(site, pick, words): (String, String, Vec<String>)| {
        let say = match pick.as_str() {
            "own words" => Say::Words(words.join(" ")),
            "do not offer again" => Say::Refuse,
            id => match Ready::of(id) {
                Some(r) if r.words().as_slice() == words.as_slice() => Say::Ready(r),
                // What goes on the list is what the operator had before them.
                Some(_) => return Err(format!("the purpose picked for {site} was shown in other words than those there are now")),
                None => return Err(format!("no purpose is called {:?}", cut(id, 40))),
            },
        };
        Ok(Pick { site, say })
    };
    out.into_iter().map(read).collect()
}

/// What an answer changed: a line for each site, and how many were written.
pub(crate) struct Filed {
    pub(crate) text: String,
    pub(crate) written: usize,
    left: usize,
}

impl Filed {
    /// What the page says once a text was filed.
    pub(crate) fn page(&self) -> String {
        let say = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let left: String = self.text.lines().filter(|l| l.contains(LEFT)).map(|l| format!(" {l}.")).collect();
        match (self.written, self.left) {
            (0, _) => format!("No changes.{left}"),
            (n, _) => format!("Received. {} filed.{left}", say(n, "site is", "sites are")),
        }
    }
}

const LEFT: &str = ": left as it is, ";

/// Write picks into `relied-on.md`, in one write. A site that is settled by now, or is never offered, is named and left as it is.
fn write(library: &Library, picks: &[Pick]) -> Result<Filed, String> {
    let root = &library.root;
    crate::library_ignore::ensure(root).map_err(|e| format!("cannot prepare library {}: {e}", root.display()))?;
    let _lock = crate::decisions::lock(root, "waiting for another session to finish with the list")?;
    let path = root.join(OWN);
    let before = relied_on::text_of(&path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let list = List::read(Some(root));
    // What is blocked is not known while a list that may say so cannot be read.
    if let Some(why) = list.unreadable() {
        return Err(why.into());
    }
    let today = crate::decisions::today();
    let (mut entries, mut refused, mut filed) = (String::new(), String::new(), Filed { text: String::new(), written: 0, left: 0 });
    for Pick { site, say } in picks {
        // Joined into one line, so nothing in it can be a line or a heading of its own.
        let words = if let Say::Words(w) = say { clean(w).split_whitespace().collect::<Vec<_>>().join(" ") } else { String::new() };
        let why = never(site).map(|w| format!("{w}; write such an entry by hand if you want one")).or_else(|| list.settled(site)).or_else(|| match say {
            Say::Words(_) if !words.contains(char::is_alphanumeric) => Some("no words were given".into()),
            Say::Words(_) if relied_on::is_nothing(&words) => Some("`nothing` would switch an entry off; refuse the site instead".into()),
            _ => None,
        });
        if let Some(why) = why {
            filed.left += 1;
            filed.text.push_str(&format!("{site}{LEFT}{why}\n"));
            continue;
        }
        filed.written += 1;
        let (wanted, not_for, why) = match say {
            Say::Refuse => {
                refused.push_str(&format!("- {site}, {today}\n"));
                filed.text.push_str(&format!("{site}: not offered again\n"));
                continue;
            }
            Say::Ready(r) => (r.wanted, r.not_for, r.why),
            Say::Words(_) => (words.as_str(), "anything else", "the operator's word"),
        };
        let own = if matches!(say, Say::Ready(r) if r.id == "own-documents") { format!("- purpose: {}\n", relied_on::OWN_DOCUMENTS) } else { String::new() };
        entries.push_str(&format!("\n## {site}\n- address: {site}\n- for: {wanted}\n- not for: {not_for}\n- why: {why}\n- since: {today}\n- by: the operator\n- look again: {}\n{own}", a_year_after(&today)));
        filed.text.push_str(&format!("{site}: relied on for {wanted}\n"));
    }
    if filed.written == 0 {
        return Ok(filed);
    }
    if std::fs::metadata(&path).is_ok_and(|m| m.permissions().readonly()) {
        return Err(format!("cannot write {}: it is read-only", path.display()));
    }
    let mut text = before.clone().filter(|t| !t.trim().is_empty()).unwrap_or_else(|| NEW.into());
    if !text.ends_with('\n') {
        text.push('\n');
    }
    if !refused.is_empty() {
        match relied_on::end_of(&text, REFUSED) {
            Some(at) => text.insert_str(at, &refused),
            None => text.push_str(&format!("\n## {REFUSED}\n\n{refused}")),
        }
    }
    text.push_str(&entries);
    save(&path, &before, &text, || {})?;
    Ok(filed)
}

/// Write the list. An editor takes no lock: what the operator saved while this ran is not written over, and the text is compared once
/// more just before the new file takes the place of the old. `between` runs right before that.
fn save(path: &std::path::Path, before: &Option<String>, text: &str, between: impl FnOnce()) -> Result<(), String> {
    // A list the operator keeps elsewhere, by a link, stays there.
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    crate::project::atomic_write_if(&target, text.as_bytes(), || {
        between();
        if relied_on::text_of(path).ok().as_ref() != Some(before) {
            return Err(format!("{} was changed by hand while this ran", path.display()));
        }
        Ok(())
    })
}

const NEW: &str = "# Who you rely on, and for what\n\nYou can edit this file by hand. Each entry is a heading with its lines below. No site under a heading `Never opened` is opened by `delphi capture` or `delphi lookup`.\n";

fn a_year_after(day: &str) -> String {
    let (year, rest) = day.split_at(4);
    let next = format!("{}{rest}", year.parse::<u32>().unwrap_or(0) + 1);
    if crate::decisions::is_real_date(&next) { next } else { next.replace("-02-29", "-02-28") }
}

/// File a text of picks from the Decisions page: `Err` when it does not fit, with 1, or could not be written, with 2.
pub(crate) fn file_text(library: &Library, place: &Place, text: &str) -> Result<Filed, (i32, String)> {
    write(library, &picks(text, place.section_id()).map_err(|e| (1, e))?).map_err(|e| (2, e))
}

// ---- the command ----

/// `library relied-on --offered`, `--rely <site>` and `--refuse <site>`.
pub fn run(ctx: &Ctx) -> Outcome {
    let forms = "run `delphi library relied-on --offered`, `--rely <site> --as <own-documents|news|papers|first-look>`, `--rely <site> --for \"<the operator's words>\"` or `--refuse <site>`";
    let say = match (ctx.offered, &ctx.rely, &ctx.refuse, &ctx.as_id, &ctx.for_task) {
        (true, None, None, None, None) => None,
        (false, Some(site), None, Some(id), None) => match Ready::of(id) {
            Some(r) => Some((site, Say::Ready(r))),
            None => return fail(2, format!("no purpose is called `{}`; there are own-documents, news, papers and first-look", clean(id)), forms),
        },
        (false, Some(site), None, None, Some(words)) => Some((site, Say::Words(words.clone()))),
        (false, None, Some(site), None, None) => Some((site, Say::Refuse)),
        _ => return fail(2, "these options do not go together", forms),
    };
    let here = ctx.repo.clone().or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
    let (library, place) = match crate::cli::library_and_place(ctx, &here) {
        Ok(pair) => pair,
        Err(e) => return fail(2, e, "configure the library or fix `.local/projects.toml`"),
    };
    if place.is_unsettled() {
        return fail(2, place.status_line(), place.next());
    }
    let Some((site, say)) = say else { return offered(ctx, &library, &place) };
    // `www.` is no part of the site: it is offered, and cited, without it. A name that cannot be read back from the list is no site.
    let named = relied_on::as_asked(site).filter(|s| !s.contains(':') && !s.starts_with('[')).map(|s| s.strip_prefix("www.").filter(|r| r.contains('.')).map_or(s.clone(), String::from));
    let Some(site) = named.filter(|s| relied_on::site_first(s).is_some_and(|(read, rest)| read == *s && rest.is_empty())) else {
        return fail(2, format!("`{}` is no site", clean(site)), "give one such as harbour.org");
    };
    match write(&library, &[Pick { site, say }]) {
        Err(e) => fail(2, format!("{e}; nothing was changed"), "run the same command again"),
        Ok(filed) if filed.written == 0 => Outcome { code: 1, text: filed.text, verdict: "nothing was changed".into(), next: format!("an entry that is there is changed in `{}` itself", library.root.join(OWN).display()), ..Default::default() },
        Ok(filed) => {
            let mut text = filed.text;
            if let Err(e) = crate::review::refresh(ctx, &library, &place, false) {
                text.push_str(&format!("the operator dashboard was not made: {e}\n"));
            }
            Outcome { text, verdict: format!("written into {OWN}"), next: "say it back to the operator in one line; `delphi library relied-on` shows the whole list".into(), ..Default::default() }
        }
    }
}

fn offered(ctx: &Ctx, library: &Library, place: &Place) -> Outcome {
    let list = List::read(Some(&library.root));
    let all = match list.unreadable().map_or_else(|| offer(library, &list), |why| Err(why.to_string())) {
        Ok(all) => all,
        Err(e) => return fail(2, e, "mend that, then run the same command again"),
    };
    let separate = library.order.first().is_some_and(|c| crate::project::is_separate(&library.root, c).unwrap_or(true));
    let shown = all.len().min(MOST);
    let mut text: String = all.iter().take(MOST).map(Site::text).collect();
    if all.len() > MOST {
        text.push_str(&format!("{} more on offer once some of these are answered\n", all.len() - MOST));
    }
    if separate {
        text.push_str("this project is separate, so nothing is offered here\n");
    }
    if shown > 0 {
        text.push_str(&format!("{COUNTS}\nWhat a site can be relied on for:\n"));
        READY.iter().for_each(|r| text.push_str(&format!("  {} ({}). {}.\n", r.title, r.id, r.words().join(". "))));
    }
    let page = crate::review::make(ctx, library, place);
    match &page {
        Ok(p) => text.push_str(&format!("dashboard: {}\n", p.display())),
        Err(e) => text.push_str(&format!("the operator dashboard was not made: {e}\n")),
    }
    Outcome {
        verdict: format!("{shown} site{} on offer", if shown == 1 { "" } else { "s" }),
        next: if shown == 0 { "nothing: sites are offered once two works cited them in the last 90 days".into() } else { "give the operator the page, and run `delphi spec review --wait` in the background once, where your host can; only their answer puts a site on the list".into() },
        data: json!({"offer": all.iter().take(MOST).map(Site::json).collect::<Vec<_>>(), "more": all.len() - shown, "dashboard": page.ok()}),
        text,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chk_26_a_hand_edit_saved_while_the_new_file_is_written_is_not_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(OWN);
        std::fs::write(&path, "# mine\n").unwrap();
        let before = Some("# mine\n".to_string());
        // The operator saves right after the new text was written to its temporary file, and before it takes the place of the old.
        let said = save(&path, &before, "# mine\n\n## a.example\n", || std::fs::write(&path, "# mine, edited\n").unwrap());
        assert!(said.is_err_and(|e| e.contains("changed by hand")));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# mine, edited\n");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1, "no temporary file stays");
        save(&path, &Some("# mine, edited\n".into()), "# new\n", || {}).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# new\n");
    }
}
