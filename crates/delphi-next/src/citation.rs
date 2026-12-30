//! A verified citation (LIB-28): of one link from a statement to a source, whether the quote was found, the source was read far enough and a
//! reader's verdict on file stands. Each is worked out from the files; code cannot tell who wrote a reply, or whether it is right.

use crate::answer::Known;
use crate::check::{self, Finding, Level};
use crate::library::{self, Captured, Library, Record};
use crate::markers;
use crate::reading::{self, How, DIGITS};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// One statement of a work with the records it cites.
pub struct Statement {
    pub at: String,
    words: String,
    quotes: Vec<String>,
    /// `s-…` and `c-…`.
    pub cites: BTreeSet<String>,
    /// Those of them that only back up a finding, which it names with `--corroborates`; every other one is a foundation.
    backs: BTreeSet<String>,
    /// Web addresses and files it names in place of a source's id, for the map only.
    pub pointers: Vec<String>,
}

fn labels(text: &str) -> BTreeSet<String> {
    markers::markers(text).iter().map(markers::Cite::label).collect()
}

/// The statements of a claim, a finding, a page or another text that cite something.
pub fn statements(lib: &Library, rec: &Record, label: &str) -> Vec<Statement> {
    // A marker in backticks that names nothing here is an example (CHK-13).
    let known = Known { roots: vec![&lib.root], library: Some(lib), section: library::section_of(&rec.rel) };
    let front = &rec.front;
    if library::kind_of(&rec.rel) == Some("claims") {
        let words = front.text("statement").map_or_else(|| markers::norm(&rec.body), String::from);
        let id = |s: &str| format!("s-{}", s.split('#').next().unwrap_or(s).trim_start_matches("s-"));
        let cites = front.list("sources").iter().flat_map(|s| if s.contains('[') { labels(s) } else { BTreeSet::from([id(s)]) }).collect();
        return vec![Statement { at: label.into(), words, quotes: front.text("quote").map(String::from).into_iter().collect(), cites, backs: BTreeSet::new(), pointers: vec![] }];
    }
    let mut out = Vec::new();
    let part = |key: &str| labels(&front.list(key).join(" "));
    // A source named in `evidence` by a pointer, as `[source: s-id]`, is named there as much as one named by a marker.
    let by_pointer: BTreeSet<String> = pointers(&front.list("evidence").join(" ")).iter().filter(|p| p.starts_with("s-")).map(|p| p.split('#').next().unwrap_or(p).to_string()).collect();
    let only_backs: BTreeSet<String> = part("corroborates").into_iter().filter(|c| !part("evidence").contains(c) && !by_pointer.contains(c)).collect();
    let backs = |cites: &BTreeSet<String>| cites & &only_backs;
    let conclusion = front.text("conclusion").unwrap_or_default();
    if !conclusion.is_empty() {
        let evidence = [front.list("evidence"), front.list("corroborates")].concat().join(" ");
        let cites = labels(&evidence);
        out.push(Statement { at: format!("{label}, its conclusion"), words: conclusion.into(), quotes: quotes(conclusion), backs: backs(&cites), cites, pointers: pointers(&evidence) });
    }
    for u in crate::units::parse(&rec.body, &known).units {
        let said = known.without_examples(&u.text).0;
        let (cites, pointers) = (labels(&said), pointers(&said));
        // The usual body of a finding repeats its conclusion.
        if (cites.is_empty() && pointers.is_empty()) || same_words(&u.text, conclusion) {
            continue;
        }
        out.push(Statement { at: format!("{label}, line {}", u.line + front.body_line), quotes: quotes(&u.text), words: u.text, backs: backs(&cites), cites, pointers });
    }
    out.retain(|s| !s.cites.is_empty() || !s.pointers.is_empty());
    out
}

/// The addresses and files that `[source: …]` pointers name.
pub fn pointers(text: &str) -> Vec<String> {
    let inside = check::evidence_pointers(text).into_iter().filter_map(|p| p.split_once(':').filter(|(k, _)| k.eq_ignore_ascii_case("source")));
    inside.flat_map(|(_, p)| p.split([';', ','])).map(|p| p.trim().trim_matches('`').to_string()).filter(|p| !p.is_empty()).collect()
}

fn quotes(text: &str) -> Vec<String> {
    markers::quotes_of(text).into_iter().map(|(q, _)| q).collect()
}

/// The words of a statement as they are compared: without its markers and brackets, and in the form of CHK-4.
fn key(words: &str) -> String {
    let plain = markers::norm(&check::loose(&markers::strip_markers(words)).replace(['(', ')', '|'], " "));
    [" .", " ,", " ;", " :"].iter().fold(plain, |s, p| s.replace(p, &p[1..])).trim_matches([' ', '.', ',', ';', ':', '|']).to_string()
}

fn same_words(a: &str, b: &str) -> bool {
    !b.is_empty() && key(a) == key(b)
}

/// The claim of a list's item and the sources that stand with it: `… [s-tide]`, `… (s-tide, s-gauge)`, `Sources: s-tide`. The claim is
/// the first paragraph; its sources may stand further on, up to the next number or a heading.
fn asked(item: &str) -> (String, BTreeSet<String>) {
    let lines: Vec<&str> = item.lines().skip_while(|l| l.trim_matches(['*', '#', ':', '|', ' ']).is_empty()).collect();
    let end = lines.iter().skip(1).position(|l| l.starts_with('#')).map_or(lines.len(), |i| i + 1);
    let (claim, below) = lines[..end].split_at(lines[..end].iter().position(|l| l.trim().is_empty()).unwrap_or(end));
    let (words, mut cites) = words_and_sources(&claim.join("\n"));
    cites.extend(words_and_sources(&below.join("\n")).1);
    (key(&words), cites)
}

fn words_and_sources(text: &str) -> (String, BTreeSet<String>) {
    let mut cites = labels(text);
    let plain = markers::strip_markers(text);
    let is_id = |t: &str| markers::with_lines(t).is_some_and(|(t, _)| (t.starts_with("s-") || t.starts_with("c-")) && t.len() > 2 && t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')));
    let mut words: Vec<&str> = Vec::new();
    for part in plain.split(['|', '(', ')', '\n']) {
        // What follows "Source:" or "Sources:" names records, and is no part of the claim.
        let label = ["source: ", "sources: "].iter().find_map(|w| part.to_ascii_lowercase().rfind(w).map(|i| (i, i + w.len())));
        for (piece, after_label) in label.map_or(vec![(part, false)], |(i, after)| vec![(&part[..i], false), (&part[after..], true)]) {
            let ids: Vec<&str> = piece.split([' ', ',', ';', '`', '*', '[', ']']).map(|t| t.trim_end_matches('.')).filter(|t| !t.is_empty()).collect();
            if ids.iter().all(|t| is_id(t)) && (after_label || !ids.is_empty()) {
                cites.extend(ids.iter().map(|t| t.split('#').next().unwrap_or(t).to_string()));
            } else {
                words.push(piece);
            }
        }
    }
    (words.join(" "), cites)
}

/// The `Source: <source id> <first 16 hex digits>` lines of a reply. An id given twice keeps both.
pub(crate) fn named_texts(reply: &str) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in reply.lines() {
        let line = line.trim_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '*' | '`' | '|'));
        let Some(rest) = line.get(..7).filter(|p| p.eq_ignore_ascii_case("source:")).map(|_| &line[7..]) else { continue };
        let mut words = rest.split_whitespace().map(|w| w.trim_matches(['[', ']', '`', '*', ',', ';', '.', '(', ')']));
        let (Some(id), Some(digits)) = (words.next(), words.find(|w| w.len() >= DIGITS)) else { continue };
        if digits.len() <= 64 && digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            out.entry(format!("s-{}", id.trim_start_matches("s-"))).or_default().push(digits[..DIGITS].to_ascii_lowercase());
        }
    }
    out
}

struct Reply {
    /// To the microsecond, or only a day where it was filed before that was kept: such a one is the earlier of two.
    filed: String,
    day: String,
    /// Each claim on its list: its words, its sources and the verdicts it got.
    claims: Vec<(String, BTreeSet<String>, Vec<&'static str>)>,
    texts: BTreeMap<String, Vec<String>>,
}

/// Every reply on file in the projects this library view may read.
pub struct Replies(Vec<Reply>);

impl Replies {
    pub fn read(lib: &Library) -> Replies {
        let one = |r: crate::reply::Reply| {
            let claims = r.claims().into_iter().map(|c| { let (words, cites) = asked(&c.item); (words, cites, c.given) });
            Reply { claims: claims.collect(), texts: named_texts(&r.text), filed: r.filed, day: r.day }
        };
        Replies(crate::reply::on_file(lib).into_iter().map(one).collect())
    }
}

/// Which text a verdict is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum About {
    Now,
    /// Another text of a source than the one saved now.
    Stale,
    Unnamed,
}

struct Verdict {
    word: &'static str,
    day: String,
    filed: String,
    about: About,
}

impl Verdict {
    fn holds(&self) -> bool {
        self.word.starts_with("holds")
    }

    fn words(&self) -> String {
        match self.about {
            About::Now => format!("\"{}\" on {}", self.word, self.day),
            About::Stale => format!("\"{}\" on {} about another text than the one saved now, which counts neither for nor against", self.word, self.day),
            About::Unnamed if self.holds() => format!("\"{}\" on {} in a reply that does not name the text, which settles nothing", self.word, self.day),
            About::Unnamed => format!("\"{}\" on {} in a reply that does not name the text", self.word, self.day),
        }
    }
}

/// What is known of one link from a statement to a source.
pub struct Citation {
    pub at: String,
    quote: Result<(), &'static str>,
    read: String,
    /// Read as far as LIB-27 asks of its part; for one that only backs a finding up, a very long text or data that is its passage.
    far: bool,
    all_of_it: bool,
    verdicts: Vec<Verdict>,
}

impl Citation {
    /// A verdict that counts against it: one about the text saved now, or one that names no text and was followed by no better one.
    fn against(&self) -> Vec<&Verdict> {
        let later = |v: &Verdict| self.verdicts.iter().any(|o| o.about == About::Now && o.holds() && o.filed > v.filed);
        self.verdicts.iter().filter(|v| !v.holds() && (v.about == About::Now || (v.about == About::Unnamed && !later(v)))).collect()
    }

    fn missing(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        if self.quote.is_err() {
            out.push("the quote");
        }
        if !self.far {
            out.push(if self.all_of_it { "a full read" } else { "a read of the passage it quotes" });
        }
        if !self.verdicts.iter().any(|v| v.about == About::Now && v.holds()) {
            out.push("a reader's verdict on the text saved now that it holds");
        }
        out
    }

    pub fn verified(&self) -> bool {
        self.missing().is_empty() && self.against().is_empty()
    }

    pub fn words(&self) -> String {
        let quote = self.quote.err().unwrap_or("quote found");
        let verdicts = if self.verdicts.is_empty() { "no reader's verdict on file".into() } else { format!("a reader said {}", self.verdicts.iter().map(Verdict::words).collect::<Vec<_>>().join(", ")) };
        let facts = format!("{quote}; read {}; {verdicts}", self.read);
        if self.verified() {
            return format!("{}: citation verified ({facts})", self.at);
        }
        let mut why = Vec::new();
        if !self.missing().is_empty() {
            why.push(format!("missing: {}", self.missing().join(", ")));
        }
        if !self.against().is_empty() {
            why.push("a verdict counts against it".into());
        }
        format!("{}: citation not verified; {} ({facts})", self.at, why.join("; "))
    }

    pub fn json(&self) -> Value {
        let verdicts: Vec<Value> = self.verdicts.iter().map(|v| json!({"verdict": v.word, "day": v.day, "text": match v.about { About::Now => "now", About::Stale => "stale", About::Unnamed => "not named" }})).collect();
        json!({"at": self.at, "verified": self.verified(), "quote_found": self.quote.is_ok(), "read": self.read, "read_far_enough": self.far, "verdicts": verdicts, "missing": self.missing(), "against": self.against().len()})
    }
}

/// The library and its replies, with each text read once.
pub struct Facts<'a> {
    lib: &'a Library,
    replies: Replies,
    texts: HashMap<String, Option<String>>,
    ground: crate::ground::Ground<'a>,
}

impl<'a> Facts<'a> {
    pub fn new(lib: &'a Library) -> Facts<'a> {
        Facts { lib, replies: Replies::read(lib), texts: HashMap::new(), ground: crate::ground::Ground::new(lib, &lib.current, None) }
    }

    fn text(&mut self, rec: &Record) -> Option<String> {
        let lib = self.lib;
        self.texts.entry(rec.rel.clone()).or_insert_with(|| if let Captured::Text(t) = lib.captured(rec) { Some(check::loose(&t)) } else { None }).clone()
    }

    /// What is known of the link from `statement`, which stands in `section`, to the source `of`. `backs`: the whole record it stands in only
    /// backs up the finding that is asked about.
    pub fn of(&mut self, statement: &Statement, section: Option<&str>, of: &Record, backs: bool) -> Citation {
        let sources: Vec<(String, Option<Record>)> = statement.cites.iter().filter_map(|c| Some((c.clone(), self.lib.source_for(section, c.strip_prefix("s-")?)))).collect();
        let quotes: Vec<String> = statement.quotes.iter().map(|q| check::loose(q).trim_end_matches([',', '.', ';']).to_string()).filter(|q| !q.is_empty()).collect();
        let here = self.text(of);
        let all: Vec<String> = sources.iter().filter_map(|(_, r)| r.as_ref()).filter_map(|r| self.text(r)).collect();
        let quote = match &here {
            _ if quotes.is_empty() => Err("no quote given"),
            None => Err("no text is held here to find the quote in"),
            Some(t) if !quotes.iter().any(|q| t.contains(q.as_str())) => Err("quote not found in it"),
            Some(_) if !quotes.iter().all(|q| all.iter().any(|t| t.contains(q.as_str()))) => Err("a quotation of the statement is in none of its sources"),
            Some(_) => Ok(()),
        };
        let state = self.ground.state(of);
        let data = crate::ground::is_data_source(of);
        let text = if let (true, Captured::Text(t)) = (state.how != How::Full, self.lib.captured(of)) { t.to_string() } else { String::new() };
        let backs = backs || statement.backs.contains(&format!("s-{}", reading::id_of(of)));
        let summary = self.ground.marked(of).is_some();
        let all_of_it = summary || !(backs || data || reading::is_long(&text));
        let passage = reading::Passage { quotes: statement.quotes.clone(), ..Default::default() };
        let far = !summary && (state.how == How::Full || (!all_of_it && !matches!(reading::reach(&text, &of.title(), &state, &passage, backs, data), reading::Reach::Not(_))));
        let by_another = if summary && state.how == How::Full { ", but another record of the same text says that it is only a summary" } else { "" };
        let now: BTreeMap<&str, Option<String>> = sources.iter().map(|(id, r)| (id.as_str(), r.as_ref().and_then(|r| reading::digits_of(&r.front)))).collect();
        let words = key(&statement.words);
        let mut verdicts: Vec<Verdict> = Vec::new();
        for r in &self.replies.0 {
            for (_, _, given) in r.claims.iter().filter(|(w, cites, _)| *w == words && *cites == statement.cites) {
                let named = |id: &str| r.texts.get(id);
                let about = if now.iter().any(|(id, d)| named(id).is_some_and(|n| n.iter().any(|n| Some(n) != d.as_ref()))) {
                    About::Stale
                } else if now.keys().any(|id| named(id).is_none()) {
                    About::Unnamed
                } else {
                    About::Now
                };
                verdicts.extend(given.iter().map(|word| Verdict { word, day: r.day.clone(), filed: r.filed.clone(), about }));
            }
        }
        verdicts.sort_by(|a, b| a.filed.cmp(&b.filed).then(a.word.cmp(b.word)));
        Citation { at: statement.at.clone(), quote, read: state.words() + by_another, far, all_of_it, verdicts }
    }

    /// How many citations of a claim are verified, those of one site or one text counting as one (CHK-20).
    pub fn count(&mut self, claim: &Record) -> usize {
        let section = library::section_of(&claim.rel);
        let mut one: Vec<Vec<(Option<String>, Option<String>)>> = Vec::new();
        for s in statements(self.lib, claim, "") {
            for id in &s.cites {
                let Some(rec) = id.strip_prefix("s-").and_then(|id| self.lib.source_for(section, id)) else { continue };
                if !self.of(&s, section, &rec, false).verified() {
                    continue;
                }
                let own = (rec.front.text("address").and_then(crate::sources::site), reading::digits_of(&rec.front));
                let same = |o: &(Option<String>, Option<String>)| (own.0.is_some() && o.0 == own.0) || (own.1.is_some() && o.1 == own.1);
                // A source can join two groups that were apart.
                let (joined, mut rest): (Vec<_>, Vec<_>) = one.into_iter().partition(|g| g.iter().any(same));
                rest.push(joined.into_iter().flatten().chain([own.clone()]).collect());
                one = rest;
            }
        }
        one.len()
    }
}

/// `check reply`: each claim on the list that names no source, and each source on it for which the reply does not name the text now saved.
pub fn unnamed(lib: &Library, list: &str, reply: &str, path: &str) -> Vec<Finding> {
    let texts = named_texts(reply);
    let (mut listed, mut without): (BTreeSet<String>, Vec<usize>) = Default::default();
    for (n, _, words) in crate::reply::items(list) {
        let sources: Vec<String> = asked(&words).1.into_iter().filter(|c| c.starts_with("s-")).collect();
        if sources.is_empty() {
            without.push(n);
        }
        listed.extend(sources);
    }
    let mut out = Vec::new();
    if !without.is_empty() {
        let numbers = without.iter().map(usize::to_string).collect::<Vec<_>>().join(", ");
        let reason = format!("claim{} {numbers} on the list name{} no source (`s-…`), so no verdict on {} verifies a citation", if without.len() == 1 { "" } else { "s" }, if without.len() == 1 { "s" } else { "" }, if without.len() == 1 { "it" } else { "them" });
        out.push(Finding { path: path.into(), line: 1, rule: "LIB-28", level: Level::Noted, reason });
    }
    for id in listed {
        let now = lib.source_for(None, &id[2..]).and_then(|r| reading::digits_of(&r.front));
        let reason = match (texts.get(&id), &now) {
            (None, _) => format!("{id} has no line `Source: {id} <first 16 digits of the text that was read>`, so no verdict on it verifies a citation"),
            (Some(_), None) => format!("no text of {id} is saved here, so the digits given for it cannot be compared"),
            (Some(given), Some(now)) if given.iter().any(|g| g != now) => format!("the digits given for {id} are not those of the text saved now, {now}: the reader read another text"),
            _ => continue,
        };
        out.push(Finding { path: path.into(), line: 1, rule: "LIB-28", level: Level::Noted, reason });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lib_28_a_list_names_a_claim_and_its_sources_in_the_ways_people_write_them() {
        let want: BTreeSet<String> = ["s-gauge", "s-tide"].iter().map(|s| s.to_string()).collect();
        for item in ["The tide turns 62 minutes later [s-tide] [s-gauge].", "The tide turns 62 minutes later. [s-tide, s-gauge]", "The tide turns **62 minutes** later. Sources: s-tide, s-gauge", "The tide turns 62 minutes later (s-tide, s-gauge).", "The tide turns 62 minutes later. | s-tide; s-gauge |", "The tide turns\n62 minutes later.\nSources: [s-gauge], [s-tide]\n\nMore about it."] {
            assert_eq!(asked(item), ("the tide turns 62 minutes later".into(), want.clone()), "{item}");
        }
        for item in ["The tide turns 62 minutes later.\n\nSources: s-tide, s-gauge\n", "The tide turns 62 minutes later. [s-tide]\n\nMore on it.\n\n[s-gauge]"] {
            assert_eq!(asked(item), ("the tide turns 62 minutes later".into(), want.clone()), "{item}");
        }
        assert_eq!(asked("An s-curve (as they say) bends [s-tide]").0, "an s-curve as they say bends");
        assert_ne!(asked("The lag is 6.2 minutes [s-tide]").0, asked("The lag is 62 minutes [s-tide]").0);
    }

    #[test]
    fn lib_28_a_source_line_is_read_with_its_digits() {
        let texts = named_texts("Read: 0123456789abcdef\nSource: s-tide 00112233445566AA\n- `Source: [s-gauge] 00112233445566bb00112233`\nSource: s-none\nThe source: s-x 00112233445566aa\nSource: s-short 0011");
        assert_eq!(texts.keys().collect::<Vec<_>>(), ["s-gauge", "s-tide"]);
        assert_eq!(texts["s-tide"], ["00112233445566aa"]);
    }
}
