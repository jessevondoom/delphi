//! The search log of a research run (`specs/101` §3): what was searched, of whom, when, and how much came back, written by the
//! daemon beside the result so a reader can see the record of a search the way a systematic review shows one.
//!
//! * **One line per search**: `rung`, `source` (a closed set), `purpose`, `query`, `at`, `hits`, `kept`. `query` is the SAME
//!   redacted string that was sent (`research_plan::clean_query`, `specs/066` §6). A search withheld because its claim rests on a
//!   private source carries `withheld: "private"` and **no query text at all**.
//! * **A flow summary** after PRISMA's flow diagram. Every line balances on its own: `hits = duplicates + kept + Σ not_kept`, so the
//!   flow is a plain sum over the lines and no model is in it.
//! * **Daemon-written.** The host cannot add, edit or delete a line. A search a host ran with its own tools can be *declared*
//!   ([`SearchLog::declare`]); it is logged `declared: true`, `kept` is always 0, and it is excluded from every count.
//! * **Private by inheritance.** The log carries the strictest `private` flag of the claims it served. [`log_allowed_out`] is the library's
//!   own check (`specs/055` §10.1), so a private log is refused on every outbound channel, like a private source.
//! * **The query notice** (`specs/141` §2.5). A query the run planned while it, or the span that asked for it, had been given labelled
//!   items carries `planned_with: [marks]` on its line, and the log carries the marks once. It is a notice: nothing is withheld for it,
//!   and no branch reads it.
//! * Nothing here is read as a reason to trust, promote or permit anything (`specs/101` §12 item 6).

use crate::library::Channel;
use crate::research_plan::clean_query;
use delphi_core::redact::Redactor;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Lines kept per run. A run is bounded by its step budget (at most a few dozen searches), so this is a guard and not a limit anyone meets.
pub const MAX_LINES: usize = 200;
/// Searches a host may declare per request.
pub const MAX_DECLARED: usize = 20;
const QUERY_CHARS: usize = 200;
const ID_CHARS: usize = 40;

/// The closed list of reasons a result found by a search was not kept. Nothing else can appear in `not_kept`.
pub const NOT_KEPT: [&str; 8] = ["page_cap", "budget", "refused", "fetch_failed", "capture_failed", "lead_not_stored", "not_followed", "lead"];

/// Of whom a search was made. The ids after the colon are lower-case words from `[a-z0-9._-]`, at most 40 characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    Kb,
    Trusted,
    Host(String),
    Search(String),
    /// Reserved for slices B to D of `specs/101`; nothing in slice A produces them.
    Doi(String),
    Archive(String),
    Citation(String),
}

/// A word safe to put after a colon: lower-cased, only `[a-z0-9._-]`, never empty.
pub fn clean_id(s: &str) -> Option<String> {
    let id: String = s.trim().to_ascii_lowercase().chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-')).take(ID_CHARS).collect();
    (!id.is_empty()).then_some(id)
}

impl Source {
    pub fn as_string(&self) -> String {
        match self {
            Source::Kb => "kb".into(),
            Source::Trusted => "trusted".into(),
            Source::Host(t) => format!("host:{t}"),
            Source::Search(p) => format!("search:{p}"),
            Source::Doi(p) => format!("doi:{p}"),
            Source::Archive(p) => format!("archive:{p}"),
            Source::Citation(p) => format!("citation:{p}"),
        }
    }

    /// Parse a source name; anything outside the closed set, or an id that is not clean, is `None`.
    pub fn parse(s: &str) -> Option<Source> {
        match s {
            "kb" => return Some(Source::Kb),
            "trusted" => return Some(Source::Trusted),
            _ => {}
        }
        let (kind, id) = s.split_once(':')?;
        if clean_id(id).as_deref() != Some(id) {
            return None;
        }
        let id = id.to_string();
        Some(match kind {
            "host" => Source::Host(id),
            "search" => Source::Search(id),
            "doi" => Source::Doi(id),
            "archive" => Source::Archive(id),
            "citation" => Source::Citation(id),
            _ => return None,
        })
    }
}

/// Why a search was made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Kb,
    Topic,
    Trusted,
    Gap,
    Support,
    Contradiction,
    /// A corroboration query that was not sent because the claim rests on a private source.
    Corroboration,
    Declared,
    /// A call to the citation index for a public work's references or citing works (`specs/101` §6), or one not made because the work's
    /// claim rests on a private source.
    Chain,
    /// An operator-approved recall query (`specs/098` §20.10 D1a), or one withheld because its title named something private.
    Recall,
}

impl Purpose {
    pub fn as_str(self) -> &'static str {
        match self {
            Purpose::Kb => "kb",
            Purpose::Topic => "topic",
            Purpose::Trusted => "trusted",
            Purpose::Gap => "gap",
            Purpose::Support => "support",
            Purpose::Contradiction => "contradiction",
            Purpose::Corroboration => "corroboration",
            Purpose::Declared => "declared",
            Purpose::Chain => "chain",
            Purpose::Recall => "recall",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Line {
    /// `kb`, `trusted`, `close` or `web`: the rungs of `specs/098` §7.1.
    pub rung: &'static str,
    pub source: Source,
    pub purpose: Purpose,
    /// The redacted string that was sent. `None` when nothing was sent (withheld) or when a declared query had nothing usable left.
    pub query: Option<String>,
    /// `true` when the query was not sent, or not recorded, because it would have carried private text.
    pub withheld: bool,
    /// The withheld query named one of the workspace's privacy identifiers (`specs/119` §2 item 7), rather than resting on a private source.
    pub identifier: bool,
    pub at: String,
    pub hits: usize,
    pub kept: usize,
    pub duplicates: usize,
    pub not_kept: BTreeMap<&'static str, usize>,
    /// The provider that answered a trusted-list search, which has no provider of its own in `source`.
    pub via: Option<String>,
    /// One of the fixed failure words of `research_run::failure_reason` when the search itself failed.
    pub failed: Option<&'static str>,
    /// Reported by the host, not made by the daemon. Counts as nothing.
    pub declared: bool,
    /// Not a search: the addresses a local run already knew on the trusted list (`specs/119` §13.2). Nothing was sent to anyone.
    pub local: bool,
    /// Run by the host with its own search tool, for a query the run asked of it, and handed back (`specs/119` §2.1 item 4).
    pub host_run: bool,
    /// The marks of the labelled items in view when the run planned this query (`specs/141` §2.5): a notice, read by nothing.
    pub planned_with: Vec<&'static str>,
}

impl Line {
    fn new(rung: &'static str, source: Source, purpose: Purpose) -> Line {
        Line { rung, source, purpose, query: None, withheld: false, identifier: false, at: delphi_core::time::now_rfc3339(), hits: 0, kept: 0, duplicates: 0, not_kept: BTreeMap::new(), via: None, failed: None, declared: false, local: false, host_run: false, planned_with: Vec::new() }
    }

    /// Does the line account for every result it found? A declared line, a withheld one and the knowledge-base line are not searches the
    /// daemon ran against the world, so the question does not apply to them.
    pub fn balanced(&self) -> bool {
        self.declared || self.source == Source::Kb || self.hits == self.duplicates + self.kept + self.not_kept.values().sum::<usize>()
    }

    fn counts(&self) -> bool {
        !self.declared && self.source != Source::Kb
    }

    fn to_json(&self) -> Value {
        let mut o = Map::new();
        o.insert("rung".into(), json!(self.rung));
        o.insert("source".into(), json!(self.source.as_string()));
        o.insert("purpose".into(), json!(self.purpose.as_str()));
        if let Some(q) = &self.query {
            o.insert("query".into(), json!(q));
        }
        if self.withheld {
            o.insert("withheld".into(), json!(if self.identifier { "identifier" } else { "private" }));
        }
        o.insert("at".into(), json!(self.at));
        o.insert("hits".into(), json!(self.hits));
        o.insert("kept".into(), json!(self.kept));
        o.insert("duplicates".into(), json!(self.duplicates));
        o.insert("not_kept".into(), json!(self.not_kept));
        if let Some(v) = &self.via {
            o.insert("via".into(), json!(v));
        }
        if let Some(f) = self.failed {
            o.insert("failed".into(), json!(f));
        }
        if self.declared {
            o.insert("declared".into(), json!(true));
        }
        if self.local {
            o.insert("local".into(), json!(true));
        }
        if self.host_run {
            o.insert("run_by_host".into(), json!(true));
        }
        if !self.planned_with.is_empty() {
            o.insert("planned_with".into(), json!(self.planned_with));
        }
        Value::Object(o)
    }
}

/// The flow of a run, summed over the lines the daemon ran. `found = duplicates_removed + kept + Σ not_kept`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Flow {
    pub found: usize,
    pub duplicates_removed: usize,
    pub kept: usize,
    pub not_kept: BTreeMap<&'static str, usize>,
    /// Searches the daemon ran (not counting the knowledge-base line), searches withheld, and searches a host declared.
    pub searches: usize,
    pub withheld: usize,
    pub declared: usize,
}

impl Flow {
    pub fn balanced(&self) -> bool {
        self.found == self.duplicates_removed + self.kept + self.not_kept.values().sum::<usize>()
    }

    pub fn to_json(&self) -> Value {
        json!({"found": self.found, "duplicates_removed": self.duplicates_removed, "kept": self.kept, "not_kept": self.not_kept,
               "searches": self.searches, "withheld": self.withheld, "declared": self.declared})
    }
}

/// A search the host says it ran. Only these three fields are read; any other field the host sends is ignored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostSearch {
    pub tool: String,
    pub query: String,
    pub hits: usize,
}

/// Read the optional `host_searches` array of a request: at most [`MAX_DECLARED`] objects, each with a `tool` word, a `query`
/// string and a `hits` count. A malformed entry is dropped; `kept`, `source`, `at`, `rung` and anything else is never read.
pub fn parse_declared(v: &Value) -> Vec<HostSearch> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let tool = clean_id(e["tool"].as_str()?)?;
            let query: String = e["query"].as_str()?.chars().take(QUERY_CHARS * 2).collect();
            let hits = e["hits"].as_u64().unwrap_or(0).min(1000) as usize;
            Some(HostSearch { tool, query, hits })
        })
        .take(MAX_DECLARED)
        .collect()
}

#[derive(Debug, Default)]
pub struct SearchLog {
    lines: Vec<Line>,
    /// The strictest `private` flag of the claims this run produced (`specs/101` §3 item 3).
    pub private: bool,
    /// The marks every query planned from now on carries (`specs/141` §2.5), set by the run before its first query. Empty: none.
    planned_with: Vec<&'static str>,
}

impl SearchLog {
    pub fn new() -> SearchLog {
        SearchLog::default()
    }

    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    /// The marks of the labelled items the run had in view when it planned its queries (`specs/141` §2.5). Only a mark's code name
    /// is kept, once each, in a fixed order; a word that is not a mark is dropped. Lines begun after this carry them.
    pub fn planned_with(&mut self, marks: &[&'static str]) {
        let mut m: Vec<&'static str> = marks.iter().copied().filter(|w| MARKS.contains(w)).collect();
        m.sort_by_key(|w| MARKS.iter().position(|x| x == w));
        m.dedup();
        self.planned_with = m;
    }

    /// How many queries the run planned with labelled items in view (`specs/141` §2.5): the lines that carry `planned_with`.
    pub fn planned_with_queries(&self) -> usize {
        self.lines.iter().filter(|l| !l.planned_with.is_empty()).count()
    }

    fn push(&mut self, l: Line) -> usize {
        if self.lines.len() >= MAX_LINES {
            return usize::MAX;
        }
        self.lines.push(l);
        self.lines.len() - 1
    }

    fn at(&mut self, i: usize) -> Option<&mut Line> {
        self.lines.get_mut(i)
    }

    /// A search the daemon ran. `query` is the string that was sent. The line starts empty; set its results with [`rows`](Self::rows).
    pub fn begin(&mut self, rung: &'static str, source: Source, purpose: Purpose, query: &str, via: Option<&str>) -> usize {
        let mut l = Line::new(rung, source, purpose);
        l.query = Some(query.chars().take(QUERY_CHARS).collect());
        l.via = via.and_then(clean_id);
        l.planned_with = self.planned_with.clone();
        self.push(l)
    }

    /// A search the daemon did not send because its claim rests on a private source: no query text is recorded.
    pub fn withheld(&mut self, source: Source, purpose: Purpose) -> usize {
        let mut l = Line::new("web", source, purpose);
        l.withheld = true;
        self.push(l)
    }

    /// A search the daemon did not send because the query named one of the workspace's privacy identifiers and too little was left
    /// without it (`specs/119` §2 item 7): no query text is recorded.
    pub fn withheld_identifier(&mut self, rung: &'static str, source: Source, purpose: Purpose) -> usize {
        let mut l = Line::new(rung, source, purpose);
        l.withheld = true;
        l.identifier = true;
        self.push(l)
    }

    /// A search the host ran for the run and handed back (`specs/119` §2.1 item 4): the query as the run asked it, and how many
    /// results came back. The line is marked as run by the host. It counts as a search: its results on the trusted list are read.
    pub fn host_ran(&mut self, rung: &'static str, tool: &str, purpose: Purpose, query: &str, hits: usize) -> usize {
        let mut l = Line::new(rung, Source::Host(clean_id(tool).unwrap_or_else(|| "host".into())), purpose);
        l.query = Some(query.chars().take(QUERY_CHARS).collect());
        l.host_run = true;
        l.hits = hits;
        l.planned_with = self.planned_with.clone();
        self.push(l)
    }

    /// The line of a local run (`specs/119` §13.2): `hits` addresses on the trusted list that Delphi already knew for the question, read
    /// with no query sent to anyone. It carries no query text and is not counted as a search; what was read of it is in the flow.
    /// The pages the operator ticked on a `fetch_request` card (`specs/098` §20.10 D1b): no query, read before the run's searches.
    pub fn operator_approved(&mut self, hits: usize) -> usize {
        let mut l = Line::new("operator", Source::Host("operator".into()), Purpose::Declared);
        l.hits = hits;
        self.push(l)
    }

    pub fn local(&mut self, hits: usize) -> usize {
        let mut l = Line::new("trusted", Source::Trusted, Purpose::Trusted);
        l.local = true;
        l.hits = hits;
        self.push(l)
    }

    pub fn rows(&mut self, i: usize, hits: usize) {
        if let Some(l) = self.at(i) {
            l.hits = hits;
        }
    }

    pub fn failed(&mut self, i: usize, why: &'static str) {
        if let Some(l) = self.at(i) {
            l.failed = Some(why);
        }
    }

    pub fn kept(&mut self, i: usize) {
        if let Some(l) = self.at(i) {
            l.kept += 1;
        }
    }

    pub fn duplicate(&mut self, i: usize) {
        if let Some(l) = self.at(i) {
            l.duplicates += 1;
        }
    }

    /// Results that were found and not kept, `n` of them, for a reason from [`NOT_KEPT`]. A reason outside the list is a programming
    /// error and is counted as `refused`, so the flow still balances.
    pub fn dropped(&mut self, i: usize, reason: &'static str, n: usize) {
        if n == 0 {
            return;
        }
        let reason = NOT_KEPT.iter().copied().find(|r| *r == reason).unwrap_or("refused");
        if let Some(l) = self.at(i) {
            *l.not_kept.entry(reason).or_insert(0) += n;
        }
    }

    /// The knowledge-base line, placed first: the claims the run found the library already held. It is shown, and it is not part of the flow.
    pub fn kb(&mut self, query: Option<&str>, hits: usize) {
        let mut l = Line::new("kb", Source::Kb, Purpose::Kb);
        l.query = query.map(|q| q.chars().take(QUERY_CHARS).collect());
        l.hits = hits;
        l.kept = hits;
        self.lines.insert(0, l);
    }

    /// Record a search the host says it ran. The query is cleaned the way a daemon query is; if nothing usable is left, the line
    /// says `withheld` and carries no query. The line is `declared`, its `kept` is 0, and it is excluded from the flow.
    pub fn declare(&mut self, h: &HostSearch, redactor: &Redactor) {
        let mut l = Line::new("web", Source::Host(h.tool.clone()), Purpose::Declared);
        match clean_query(&h.query, redactor) {
            Some(q) => l.query = Some(q),
            None => l.withheld = true,
        }
        l.declared = true;
        l.hits = h.hits;
        self.push(l);
    }

    pub fn flow(&self) -> Flow {
        let mut f = Flow::default();
        for l in &self.lines {
            if l.declared {
                f.declared += 1;
            }
            if l.withheld && !l.declared {
                f.withheld += 1;
            }
            if !l.counts() {
                continue;
            }
            if !l.withheld && !l.local {
                f.searches += 1;
            }
            f.found += l.hits;
            f.duplicates_removed += l.duplicates;
            f.kept += l.kept;
            for (r, n) in &l.not_kept {
                *f.not_kept.entry(r).or_insert(0) += n;
            }
        }
        f
    }

    pub fn to_json(&self) -> Value {
        let mut v = json!({"version": 1, "private": self.private, "lines": self.lines.iter().map(Line::to_json).collect::<Vec<_>>(), "flow": self.flow().to_json()});
        if !self.planned_with.is_empty() {
            v["planned_with"] = json!(self.planned_with);
            v["planned_with_queries"] = json!(self.planned_with_queries());
        }
        v
    }
}

/// The marks a `planned_with` may name (`specs/141` §2.1), in the order a notice lists them: the visible line's order (`specs/121` §8
/// item 4: confidential, then private, then internal), the library's two marks placed as in the line.
pub const MARKS: [&str; 5] = ["confidential", "personal", "library_private", "internal", "text_held"];

/// How many lines of a kept log (its JSON) carry `planned_with` (`specs/141` §2.5): what `delphi handling status` counts.
pub fn planned_with_in(log: &Value) -> usize {
    log["lines"].as_array().into_iter().flatten().filter(|l| l["planned_with"].as_array().is_some_and(|a| !a.is_empty())).count()
}

/// May this log go out through `channel`? The shared egress check (`specs/098` §12 item 16), on the log's `private` flag: a private
/// log is refused everywhere.
pub fn log_allowed_out(log: &Value, channel: Channel) -> Result<(), String> {
    crate::egress::check(log, channel).map_err(|_| format!("a private search log never leaves the install ({:?})", channel))
}

fn id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Where a run's log was kept before `specs/112`: `<workspace>/research/search-logs/<research_id>.json`. A run now keeps its log in its
/// topic's folder (`research/topics/<topic-id>/search-log.json`, written by `research_record`); nothing new is written here, and a log
/// that is already here is still read ([`read`]).
pub fn path(ws: &Path, research_id: &str) -> Option<PathBuf> {
    id_ok(research_id).then(|| ws.join("research").join("search-logs").join(format!("{research_id}.json")))
}

/// Keep a log at the older place (mode 0600 on Unix, written whole then moved into place). The daemon no longer calls it (`specs/112`
/// §2.3 moved the log into the topic's folder); it is what wrote the logs [`read`] still finds there.
pub fn persist(ws: &Path, research_id: &str, log: &Value) -> Result<(), String> {
    let p = path(ws, research_id).ok_or_else(|| "not a research id".to_string())?;
    let dir = p.parent().ok_or("no parent")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = dir.join(format!(".{research_id}.tmp"));
    let bytes = serde_json::to_vec_pretty(log).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&tmp).map_err(|e| e.to_string())?;
        f.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    #[cfg(not(unix))]
    std::fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

/// The search log for `id`, for `delphi research log <id>`. `id` is a topic id or a research id: the log is read from the topic's
/// folder (`specs/112` §2.3), and for a job that finished before the log moved there, from the older place.
pub fn read(ws: &Path, id: &str) -> Result<Value, String> {
    let topic = crate::research_record::find(ws, id).or_else(|| crate::research_record::find_run_for_operator(ws, id));
    if let Some(log) = topic.and_then(|t| t.search_log()) {
        return Ok(log);
    }
    let research_id = id;
    let p = path(ws, research_id).ok_or_else(|| format!("`{research_id}` is not a research id"))?;
    let text = std::fs::read_to_string(&p).map_err(|_| format!("no search log for `{research_id}`: it is written only for a research job that has finished"))?;
    serde_json::from_str(&text).map_err(|e| format!("the search log for `{research_id}` is not readable: {e}"))
}

/// The log as text, for `delphi research log <id>`.
pub fn render(log: &Value, research_id: &str) -> String {
    let mut out = format!("search log for {research_id}{}\n", if log["private"] == true { "  (private: it stays on this machine)" } else { "" });
    let lines = log["lines"].as_array().cloned().unwrap_or_default();
    if lines.is_empty() {
        out.push_str("  no searches were recorded\n");
    }
    for l in &lines {
        let src = l["source"].as_str().unwrap_or("?");
        let what = match (l["query"].as_str(), l["withheld"].as_str()) {
            (Some(q), _) => format!("\"{q}\""),
            (None, Some("identifier")) => "(withheld: it named a private identifier; nothing was sent)".to_string(),
            (None, Some(_)) => "(withheld: private; nothing was sent)".to_string(),
            (None, None) if l["local"] == true => "(no query: addresses Delphi already knew, read locally; nothing was sent)".to_string(),
            (None, None) => "(no query)".to_string(),
        };
        let tag = if l["declared"] == true {
            "  [declared by the host; counts as nothing]"
        } else if l["run_by_host"] == true {
            "  [run by the host]"
        } else {
            ""
        };
        let failed = l["failed"].as_str().map(|f| format!("  failed: {f}")).unwrap_or_default();
        out.push_str(&format!("  {} {:<22} {:<13} {}  hits {} kept {}{}{}\n", l["at"].as_str().unwrap_or("").get(..19).unwrap_or(""), src, l["purpose"].as_str().unwrap_or(""), what, l["hits"], l["kept"], failed, tag));
    }
    let f = &log["flow"];
    out.push_str(&format!("  flow: {} found, {} duplicates removed, {} kept as noted", f["found"], f["duplicates_removed"], f["kept"]));
    if let Some(nk) = f["not_kept"].as_object().filter(|m| !m.is_empty()) {
        out.push_str(&format!(", not kept: {}", nk.iter().map(|(k, v)| format!("{k} {v}")).collect::<Vec<_>>().join(", ")));
    }
    out.push_str(&format!("\n  {} searches, {} withheld, {} declared by the host\n", f["searches"], f["withheld"], f["declared"]));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn red() -> Redactor {
        Redactor::new()
    }

    #[test]
    fn the_source_set_is_closed_and_ids_are_clean() {
        for ok in ["kb", "trusted", "host:grep", "search:brave", "doi:crossref", "archive:ia", "citation:opencitations"] {
            assert_eq!(Source::parse(ok).map(|s| s.as_string()).as_deref(), Some(ok));
        }
        for bad in ["", "web", "search", "search:", "search:Brave", "search:a b", "host:../x", "mail:smtp", "kb:x", "search:a:b"] {
            assert!(Source::parse(bad).is_none(), "{bad:?} is outside the set");
        }
        assert_eq!(clean_id("  Web Search!  ").as_deref(), Some("websearch"));
        assert_eq!(clean_id("!!!"), None);
        assert!(clean_id(&"a".repeat(100)).unwrap().len() <= ID_CHARS);
    }

    /// A small run: a trusted search with three rows, one web search with four, one that failed.
    fn run() -> SearchLog {
        let mut log = SearchLog::new();
        let t = log.begin("trusted", Source::Trusted, Purpose::Trusted, "postgres index bloat site:postgresql.org", Some("Brave"));
        log.rows(t, 3);
        log.kept(t);
        log.kept(t);
        log.duplicate(t);
        let w = log.begin("web", Source::Search("brave".into()), Purpose::Topic, "postgres index bloat", Some("brave"));
        log.rows(w, 4);
        log.kept(w);
        log.dropped(w, "fetch_failed", 1);
        log.dropped(w, "budget", 2);
        let f = log.begin("web", Source::Search("unknown".into()), Purpose::Gap, "postgres index bloat criticism", None);
        log.failed(f, "no_results");
        log.kb(Some("postgres index bloat"), 2);
        log
    }

    #[test]
    fn every_line_balances_and_the_flow_is_a_plain_sum() {
        let log = run();
        assert!(log.lines().iter().all(|l| l.balanced()), "{:?}", log.lines());
        let f = log.flow();
        assert_eq!((f.found, f.duplicates_removed, f.kept), (7, 1, 3));
        assert_eq!(f.not_kept.get("fetch_failed"), Some(&1));
        assert_eq!(f.not_kept.get("budget"), Some(&2));
        assert!(f.balanced(), "found = duplicates + kept + not kept: {f:?}");
        assert_eq!((f.searches, f.withheld, f.declared), (3, 0, 0), "the knowledge-base line is not a search of the world");
        assert_eq!(log.lines()[0].source, Source::Kb, "the knowledge base is first");
    }

    #[test]
    fn a_reason_outside_the_list_still_balances_as_refused() {
        let mut log = SearchLog::new();
        let i = log.begin("web", Source::Search("x".into()), Purpose::Topic, "q", None);
        log.rows(i, 2);
        log.dropped(i, "because I said so", 2);
        assert_eq!(log.flow().not_kept.get("refused"), Some(&2));
        assert!(log.flow().balanced());
        assert!(NOT_KEPT.contains(&"page_cap") && NOT_KEPT.contains(&"lead") && NOT_KEPT.len() == 8);
    }

    // specs/119 §2 item 7: a query withheld for a privacy identifier is listed as withheld, says why, and carries no text.
    #[test]
    fn a_search_withheld_for_an_identifier_is_listed_as_withheld_without_text_and_is_not_counted_as_run() {
        let mut log = SearchLog::new();
        log.withheld_identifier("web", Source::Search("brave".into()), Purpose::Topic);
        let j = log.to_json();
        let line = &j["lines"][0];
        assert_eq!(line["withheld"], "identifier");
        assert!(line.get("query").is_none(), "no text: {line}");
        assert_eq!((j["flow"]["withheld"].as_u64(), j["flow"]["searches"].as_u64()), (Some(1), Some(0)));
        assert!(!log.private, "a withheld identifier does not make the log private: it holds none of it");
        assert!(render(&j, "r-1").contains("(withheld: it named a private identifier; nothing was sent)"));
    }

    #[test]
    fn the_query_is_the_redacted_string_and_a_withheld_search_carries_none() {
        let mut log = SearchLog::new();
        log.withheld(Source::Search("brave".into()), Purpose::Corroboration);
        let j = log.to_json();
        let line = &j["lines"][0];
        assert_eq!(line["withheld"], "private");
        assert!(line.get("query").is_none(), "no query text at all: {line}");
        assert_eq!(j["flow"]["withheld"], 1);
        assert_eq!(j["flow"]["searches"], 0, "a withheld search was not run");
        let text = serde_json::to_string(&j).unwrap();
        assert!(!text.contains("secret"), "{text}");
    }

    #[test]
    fn a_host_declared_search_counts_as_nothing() {
        let mut log = run();
        let before = log.flow();
        let h = HostSearch { tool: "slack".into(), query: "what did we decide about index bloat".into(), hits: 12 };
        log.declare(&h, &red());
        let after = log.flow();
        assert_eq!((after.found, after.kept, after.duplicates_removed, after.searches), (before.found, before.kept, before.duplicates_removed, before.searches), "unchanged");
        assert_eq!(after.declared, 1);
        let l = log.lines().last().unwrap();
        assert!(l.declared && l.kept == 0 && l.hits == 12);
        assert_eq!(l.source, Source::Host("slack".into()));
        assert!(log.to_json()["lines"].as_array().unwrap().last().unwrap()["declared"] == true);
    }

    #[test]
    fn a_declared_query_with_private_text_is_not_recorded() {
        let mut log = SearchLog::new();
        log.declare(&HostSearch { tool: "grep".into(), query: "/srv/team/secrets/project/notes.md".into(), hits: 1 }, &red());
        let l = &log.lines()[0];
        assert!(l.withheld && l.query.is_none(), "{l:?}");
    }

    #[test]
    fn the_host_sets_only_tool_query_and_hits() {
        let v = json!([
            {"tool": "Slack Search", "query": "q1", "hits": 3, "kept": 99, "source": "kb", "at": "1999-01-01T00:00:00Z", "rung": "kb", "declared": false, "withheld": "no"},
            {"tool": "", "query": "no tool"},
            {"query": "no tool at all"},
            {"tool": "x", "hits": 1},
            "not an object",
            {"tool": "ok", "query": "q2", "hits": 5000}
        ]);
        let got = parse_declared(&v);
        assert_eq!(got, vec![HostSearch { tool: "slacksearch".into(), query: "q1".into(), hits: 3 }, HostSearch { tool: "ok".into(), query: "q2".into(), hits: 1000 }]);
        // and what comes out of a declaration cannot claim a kept result or another source
        let mut log = SearchLog::new();
        for h in &got {
            log.declare(h, &red());
        }
        for l in log.lines() {
            assert!(l.declared && l.kept == 0 && l.duplicates == 0 && l.not_kept.is_empty(), "{l:?}");
            assert!(matches!(l.source, Source::Host(_)));
            assert_ne!(l.at, "1999-01-01T00:00:00Z", "the daemon stamps the time");
        }
        assert_eq!(parse_declared(&json!((0..40).map(|i| json!({"tool": "t", "query": format!("q{i}")})).collect::<Vec<_>>())).len(), MAX_DECLARED);
        assert!(parse_declared(&json!("nope")).is_empty() && parse_declared(&Value::Null).is_empty());
    }

    #[test]
    fn a_private_log_is_refused_on_every_outbound_channel_and_a_public_one_is_not_changed() {
        let mut log = run();
        for ch in Channel::ALL {
            assert!(log_allowed_out(&log.to_json(), ch).is_ok(), "{ch:?}");
        }
        log.private = true;
        for ch in Channel::ALL {
            let e = log_allowed_out(&log.to_json(), ch).unwrap_err();
            assert!(e.contains("private search log"), "{ch:?}: {e}");
        }
    }

    #[test]
    fn the_log_is_kept_whole_read_back_and_named_only_by_a_clean_id() {
        let d = tempfile::tempdir().unwrap();
        let log = run().to_json();
        persist(d.path(), "r-t-0007", &log).unwrap();
        assert_eq!(read(d.path(), "r-t-0007").unwrap(), log);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(path(d.path(), "r-t-0007").unwrap()).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "it may be private");
        }
        for bad in ["", "../x", "a/b", "a b", &"x".repeat(65)] {
            assert!(path(d.path(), bad).is_none(), "{bad:?}");
            assert!(persist(d.path(), bad, &log).is_err());
            assert!(read(d.path(), bad).is_err());
        }
        assert!(read(d.path(), "r-none").unwrap_err().contains("no search log"));
    }

    #[test]
    fn the_text_view_names_what_was_searched_withheld_and_declared() {
        let mut log = run();
        log.withheld(Source::Search("brave".into()), Purpose::Corroboration);
        log.declare(&HostSearch { tool: "slack".into(), query: "index bloat thread".into(), hits: 2 }, &red());
        log.private = true;
        let t = render(&log.to_json(), "r-1");
        for needle in ["search log for r-1", "(private", "search:brave", "\"postgres index bloat\"", "withheld: private", "declared by the host", "flow: 7 found, 1 duplicates removed, 3 kept", "budget 2", "failed: no_results"] {
            assert!(t.contains(needle), "{needle}\n{t}");
        }
    }

    // `specs/098` §12 item 16 (the exempt fetch path): a search the host says it ran is a tool word, a query string and a count. It has no
    // URL field, a `url` or `urls` it carries is never read, and this module cannot reach the observed set at all.
    #[test]
    fn a_host_declared_search_carries_no_url_and_never_touches_the_observed_set() {
        let v = serde_json::json!([{"tool": "slack", "query": "index bloat", "hits": 3, "url": "https://evil.example/x", "urls": ["https://evil.example/y"], "results": [{"url": "https://evil.example/z"}]}]);
        let got = parse_declared(&v);
        assert_eq!(got.len(), 1);
        let shown = format!("{:?}", got[0]);
        assert!(!shown.contains("evil.example"), "{shown}");
        let src = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/search_log.rs")).unwrap();
        let prod = &src[..src.rfind("\nmod tests").or_else(|| src.rfind("#[cfg(test)]")).unwrap_or(src.len())];
        for needle in ["Observed", "research_observed", "fact_fetch", "LiveWeb"] {
            assert!(!prod.contains(needle), "the search log module must not reach the fetcher or the observed set: `{needle}`");
        }
    }

    /// `specs/141` §2.5: once the run sets its notice, each query it sends or hands a host carries `planned_with`; a declared search,
    /// a withheld one and the knowledge-base line do not (the run planned none of them). A word that is not a mark is dropped, and
    /// the marks are listed once each in the notice's order. Nothing is withheld and the flow is unchanged.
    #[test]
    fn a_query_begun_after_the_notice_carries_planned_with_and_nothing_else_changes() {
        let r = Redactor::new();
        let build = |with: &[&'static str]| {
            let mut log = SearchLog::new();
            log.declare(&HostSearch { tool: "codex".into(), query: "aspirin".into(), hits: 2 }, &r);
            log.planned_with(with);
            let i = log.begin("web", Source::Search("brave".into()), Purpose::Gap, "aspirin fever adults", None);
            log.rows(i, 1);
            log.kept(i);
            log.host_ran("web", "codex", Purpose::Support, "aspirin fever children", 0);
            log.withheld_identifier("web", Source::Search("brave".into()), Purpose::Contradiction);
            log.kb(Some("aspirin fever"), 0);
            log
        };
        let log = build(&["internal", "nonsense", "confidential", "internal"]);
        let v = log.to_json();
        let with = json!(["confidential", "internal"]);
        assert_eq!((v["planned_with"].clone(), v["planned_with_queries"].as_u64()), (with.clone(), Some(2)), "{v}");
        let lines = v["lines"].as_array().unwrap();
        let carry: Vec<&str> = lines.iter().filter(|l| l["planned_with"] == with).map(|l| l["purpose"].as_str().unwrap()).collect();
        assert_eq!(carry, ["gap", "support"], "{lines:?}");
        assert!(lines.iter().filter(|l| l["purpose"] != "gap" && l["purpose"] != "support").all(|l| l.get("planned_with").is_none()), "{lines:?}");
        assert_eq!(planned_with_in(&v), 2);
        let plain = build(&[]).to_json();
        assert_eq!(plain["flow"], v["flow"], "the notice changes no count");
        assert!(plain.get("planned_with").is_none() && planned_with_in(&plain) == 0);
    }
}
