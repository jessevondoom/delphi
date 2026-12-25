//! The `fetch_request` card (`specs/098` §20.10 D1b, slice A1-S6a): the pages a research run asked for that no search returned, offered
//! to the operator once, every one unticked; the ticked ones are fetched once, by a continuation of the topic.
//!
//! - **What goes on the card.** The run's `not_fetchable` refusals from its topic record, at most [`MAX_ITEMS`], each re-validated
//!   here: https only, no credentials, no explicit port, a host that passes triage's shape rules and is not an IP address, internal
//!   or rejected by the operator. Each is shown in full and in ASCII (the form that would be fetched), with both forms of its host,
//!   its registrable domain, and a mark for a query string, a fragment or a path over 120 characters. The card carries no page text,
//!   and says that the list was influenced by the model and the pages it read.
//! - **Raised by the daemon only.** An agent's `raise_decision` refuses this kind (`tools.rs`). One open card per topic: a later run
//!   updates it in place (same id, new hash), so an answer to the old snapshot is refused.
//! - **Answered by the app only.** `app.approval_resolve` with `decision` `approve` and `selected` (ascending indices) or `decline`,
//!   bound to the card's payload hash, which covers the whole item list (`decision_raised::record_hash`). The console's
//!   `decision.resolve` takes `decline` only, as R7's chat erratum does for source cards. Anything malformed is refused whole.
//! - **What approval does.** A continuation of the topic whose observed set gains exactly the ticked URLs as one-shot grants
//!   (`research_observed::Observed::grant`): each fetched once, no redirect followed, never recorded or restored.
//! - **Recall queries** (`specs/098` §20.10 D1a, slice A1-S6b). After the URLs, the card may list searches for pages the scout
//!   remembers by title and host, each the exact query the daemon built (`"<title>" site:<host>`, [`crate::research_method::recall_query`])
//!   and the one provider it would go to. Nothing is sent for one until it is ticked; then the continuation sends it once, to that
//!   provider only, after checking it again, and its results do not join the observed set.

use super::{err, EngineService};
use delphi_core::event::EventEnvelope;
use delphi_core::proto::code;
use delphi_core::server::RpcOutcome;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// At most this many items on one card (§20.10 D1b).
pub const MAX_ITEMS: usize = 10;
/// A card older than this is not answered (a build choice: the spec names no age).
pub const FETCH_CARD_DAYS: i64 = 7;
/// The refusal while a console research run is going: the card stays open, to be answered again.
pub const BUSY: &str = "a research run is going; answer this card again when it ends";
/// The refusal for an answer to a snapshot that has since changed.
/// The answer was recorded but the continuation could not start (a run began in between): nothing was fetched,
/// and the card is spent, so a replay cannot fetch either. A fixed text the app can anchor on.
pub const NOT_STARTED: &str = "the answer was recorded but nothing was fetched: the continuation could not start; ask for these sources again";
pub const STALE: &str = "this card changed since it was shown; read it again";
/// The note of the continuation an approval starts.
pub const NOTE: &str = "operator-approved pages";
/// The fixed marks an item may carry.
pub const MARKS: [&str; 3] = ["query_string", "fragment", "long_path"];
const TITLE: &str = "Fetch pages or run searches the research proposed?";
const LONG_PATH: usize = 120;

/// What an approved card grants the continuation it starts: the ticked URLs and the ticked recall queries, each `(query, provider)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    pub card: String,
    pub urls: Vec<String>,
    pub queries: Vec<(String, String)>,
}

/// The last grant handed to a continuation, for tests.
#[cfg(test)]
pub(crate) static LAST_GRANT: Mutex<Option<Grant>> = Mutex::new(None);

/// Held by every test that reads [`LAST_GRANT`], so two of them running at once cannot see each other's grant.
#[cfg(test)]
pub(crate) static GRANT_TESTS: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// The workspace's `fetch_request` cards are read, changed and written by one writer at a time.
static STATE: Mutex<()> = Mutex::new(());

fn path(ws_dir: &Path) -> PathBuf {
    ws_dir.join("research/fetch-requests.json")
}

fn load(ws_dir: &Path) -> Value {
    std::fs::read_to_string(path(ws_dir)).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(|v| v["cards"].is_object()).unwrap_or_else(|| json!({"cards": {}}))
}

fn save(ws_dir: &Path, v: &Value) {
    let p = path(ws_dir);
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = delphi_core::lock::write_atomic(&p, &serde_json::to_vec_pretty(v).unwrap_or_default());
}

/// Where a card is kept: by its mission and its id, since every mission has an `rd_001`.
fn key(mission: &str, id: &str) -> String {
    format!("{mission}/{id}")
}

/// The key `id` of `mission` is kept under: [`key`], or the id alone, as a daemon from before kept it, when that entry is this mission's.
fn kept(st: &Value, mission: &str, id: &str) -> Option<String> {
    [key(mission, id), id.to_string()].into_iter().find(|k| st["cards"][k]["mission"] == mission)
}

/// When the card was raised or last updated and whether it was answered. One that a daemon from before kept no longer (another
/// mission's card of the same id took its place) is known by its mission's log alone, and is as old as that says.
fn standing(st: &Value, mission: &str, rec: &crate::decision_raised::Rec) -> (i64, bool) {
    match kept(st, mission, &rec.id) {
        Some(k) => (st["cards"][&k]["raised_at"].as_i64().unwrap_or(0), !st["cards"][&k]["answered"].is_null()),
        None => (delphi_core::time::parse_rfc3339(&rec.at).unwrap_or(0), false),
    }
}

/// Whether the app still answers the card `rec` of `mission`: raised within [`FETCH_CARD_DAYS`] and not answered.
fn answerable(st: &Value, mission: &str, rec: &crate::decision_raised::Rec) -> bool {
    let (raised_at, answered) = standing(st, mission, rec);
    !answered && now_secs() - raised_at <= FETCH_CARD_DAYS * 86_400
}

/// The fetch cards of `open` the app still answers, each with when it was raised.
pub(crate) fn waiting<'a>(ws_dir: &Path, open: impl Iterator<Item = (&'a str, &'a crate::decision_raised::Rec)>) -> Vec<(String, String, i64)> {
    let st = load(ws_dir);
    open.filter(|(m, r)| r.raise.kind == "fetch_request" && answerable(&st, m, r)).map(|(m, r)| (m.to_string(), r.id.clone(), standing(&st, m, r).0)).collect()
}

fn now_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// One item of the card for `url` at `index`, or `None` when the URL cannot be shown unambiguously or must not be fetched.
pub fn item(index: usize, url: &str, home: Option<&Path>) -> Option<Value> {
    // Parsed only, as the fetcher will read it (`fact_fetch::Address`); nothing here sends.
    let u = crate::fact_fetch::Address::parse(url.trim()).ok()?;
    if u.scheme() != "https" || !u.username().is_empty() || u.password().is_some() || u.port().is_some() {
        return None;
    }
    let ascii = u.as_str().to_string();
    let host = crate::source_triage::host_of(&ascii)?;
    if host.parse::<std::net::Ipv4Addr>().is_ok() {
        return None;
    }
    if let Some(h) = home {
        if crate::operator_sources::fetch_refusal(h, &host).is_some() {
            return None;
        }
    }
    let (unicode, _) = idna::domain_to_unicode(&host);
    let mut marks: Vec<&str> = Vec::new();
    if u.query().is_some_and(|q| !q.is_empty()) {
        marks.push(MARKS[0]);
    }
    if u.fragment().is_some() {
        marks.push(MARKS[1]);
    }
    if u.path().chars().count() > LONG_PATH {
        marks.push(MARKS[2]);
    }
    Some(json!({"index": index, "type": "url", "url": ascii, "host": host, "host_unicode": unicode, "registrable": delphi_core::source_hosts::site_of(&host), "marks": marks}))
}

/// One recall-query item of the card at `index` (`specs/098` §20.10 D1a), or `None` when `query` is not exactly a query the daemon
/// builds, `provider` is not a provider's name, or the operator rejected the host the query names.
pub fn query_item(index: usize, query: &str, provider: &str, home: Option<&Path>) -> Option<Value> {
    let (_, host) = crate::research_method::split_recall_query(query)?;
    delphi_adapter::research::search::Provider::parse(provider)?;
    if let Some(h) = home {
        if crate::operator_sources::fetch_refusal(h, &host).is_some() {
            return None;
        }
    }
    Some(json!({"index": index, "type": "query", "query": query, "provider": provider}))
}

/// The card's items: `urls` first (as [`items`] makes them), then the recall `queries`, all to `provider`, in one list of at most
/// [`MAX_ITEMS`], numbered in order, each query once.
pub fn all_items(urls: &[String], queries: &[String], provider: Option<&str>, home: Option<&Path>) -> Vec<Value> {
    let mut out = items(urls, home);
    let Some(p) = provider else { return out };
    let mut seen = std::collections::HashSet::new();
    for q in queries {
        if out.len() >= MAX_ITEMS {
            break;
        }
        if seen.insert(q.as_str()) {
            if let Some(i) = query_item(out.len(), q, p, home) {
                out.push(i);
            }
        }
    }
    out
}

/// The card's items from a run's refused addresses, in order, deduplicated by fetch key, at most [`MAX_ITEMS`].
pub fn items(urls: &[String], home: Option<&Path>) -> Vec<Value> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for u in urls {
        if out.len() >= MAX_ITEMS {
            break;
        }
        let Some(probe) = item(out.len(), u, home) else { continue };
        let Some(k) = probe["url"].as_str().and_then(crate::research_observed::key) else { continue };
        if seen.insert(k) {
            out.push(probe);
        }
    }
    out
}

/// The addresses the run `run_id` refused as `not_fetchable`, from its topic record, in order. An address the record clipped is skipped.
fn refused_of_run(record: &Value, run_id: &str) -> Vec<String> {
    record["refused"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["run"] == run_id && r["reason"] == "not_fetchable")
        .filter_map(|r| r["url"].as_str())
        .filter(|u| u.chars().count() < crate::research_record::TEXT_CAP)
        .map(String::from)
        .collect()
}

/// The card's payload, before admission.
fn card(topic_id: &str, run_id: &str, items: Vec<Value>) -> Value {
    let pages = items.iter().filter(|i| i["type"] == "url").count();
    let searches = items.len() - pages;
    let mut said: Vec<String> = Vec::new();
    if pages > 0 {
        said.push(format!("{pages} page{} the research asked for {} not found by any search", if pages == 1 { "" } else { "s" }, if pages == 1 { "was" } else { "were" }));
    }
    if searches > 0 {
        said.push(format!("{searches} search{} for {} the scout remembers, sent nowhere yet", if searches == 1 { "" } else { "es" }, if searches == 1 { "a page" } else { "pages" }));
    }
    let summary = format!("{}. The list was influenced by the model and the pages it read. Tick only what you want; each is used once.", said.join("; "));
    json!({
        "kind": "fetch_request",
        "title": TITLE,
        "summary": summary,
        "choices": [{"id": "approve", "label": "Use the ticked items once"}, {"id": "decline", "label": "Fetch none"}],
        "related": topic_id,
        "evidence": {"topic_id": topic_id, "run_id": run_id, "influenced_by": "model_and_pages", "items": items},
    })
}

/// At the end of a run: offer the pages it could not reach, and the recall queries it proposed (`recall`: the `{provider, queries}`
/// the runner left under [`crate::research_run::RECALL`]), on one `fetch_request` card in its mission, or update the topic's open one.
/// A failure here is not the run's.
pub(crate) async fn raise_after_run(m: &Arc<crate::mission::MissionState>, ws_dir: &Path, home: &Path, topic: &crate::research_record::Topic, run_id: &str, recall: Option<&Value>) {
    let Ok(record) = topic.read() else { return };
    let queries: Vec<String> = recall.and_then(|r| r["queries"].as_array()).into_iter().flatten().filter_map(|q| q.as_str().map(String::from)).collect();
    let items = all_items(&refused_of_run(&record, run_id), &queries, recall.and_then(|r| r["provider"].as_str()), Some(home));
    if items.is_empty() {
        return;
    }
    let payload = card(&topic.id, run_id, items);
    let Ok(raise) = crate::decision_raised::parse(&payload) else { return };
    let Ok(events) = m.replay() else { return };
    let Ok((id, mut admitted)) = crate::decision_raised::admit(&events, &raise) else { return };
    admitted["evidence"] = payload["evidence"].clone();
    let mut ev = EventEnvelope::new(&m.id, "decision.raised", admitted);
    ev.agent = Some("scout".into());
    if m.append(ev).await.is_ok() {
        let _g = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let mut st = load(ws_dir);
        // The card's entry from before, kept by its id alone, gives way to this one.
        if kept(&st, &m.id, &id).as_deref() == Some(id.as_str()) {
            st["cards"].as_object_mut().map(|c| c.remove(&id));
        }
        st["cards"][key(&m.id, &id)] = json!({"mission": m.id, "topic_id": topic.id, "raised_at": now_secs(), "answered": null});
        save(ws_dir, &st);
    }
}

/// The console's refusal of anything but `decline` on a `fetch_request` card.
pub const DECLINE_ONLY: &str = "approving pages to fetch is done in the app, where each page is ticked; here this card can only be declined";

/// Record that the card `id` of `mission` was answered, so it is listed and answered no more.
pub(crate) fn mark_answered(ws_dir: &Path, mission: &str, id: &str, choice: &str) {
    let _g = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let mut st = load(ws_dir);
    // A card known by its mission's log alone is kept from here on, so that it was answered is known too.
    let k = kept(&st, mission, id).unwrap_or_else(|| key(mission, id));
    if st["cards"][&k].is_null() {
        st["cards"][&k] = json!({"mission": mission, "raised_at": now_secs()});
    }
    st["cards"][&k]["answered"] = json!(choice);
    save(ws_dir, &st);
}

/// Is `id` (without `raised:`) a `fetch_request` card of `mission` this workspace keeps?
pub fn is_card(ws_dir: &Path, mission: &str, id: &str) -> bool {
    kept(&load(ws_dir), mission, id).is_some()
}

/// The ticked indices of an approve, checked whole: an array of integers, non-empty, in range, strictly ascending (so no repeat).
fn selection(v: &Value, len: usize) -> Result<Vec<usize>, &'static str> {
    let arr = v.as_array().ok_or("`selected` is a list of the ticked items' indices")?;
    if arr.is_empty() {
        return Err("`selected` names at least one item; to fetch none, decline");
    }
    let mut out: Vec<usize> = Vec::new();
    for x in arr {
        let i = x.as_u64().ok_or("each index in `selected` is a whole number")? as usize;
        if i >= len {
            return Err("an index in `selected` is not an item of this card");
        }
        if out.last().is_some_and(|&p| p >= i) {
            return Err("`selected` lists each index once, in ascending order");
        }
        out.push(i);
    }
    Ok(out)
}

impl EngineService {
    /// Whether `id` of `mission` is a fetch card: one this workspace keeps, or one its mission's log alone still has.
    pub(crate) async fn is_fetch_card(&self, mission: &str, id: &str) -> bool {
        is_card(&self.engine.ws.dir, mission, id) || self.raised_open().await.iter().any(|(m, o)| m == mission && o.recs.iter().any(|r| r.id == id && r.raise.kind == "fetch_request"))
    }

    /// `sources.cards`' `fetch_requests`: the open `fetch_request` cards raised within [`FETCH_CARD_DAYS`].
    pub(crate) async fn fetch_request_cards(&self) -> Vec<Value> {
        let open = self.raised_open().await;
        let rec = |mission: &str, id: &str| open.iter().find(|(m, _)| m == mission).and_then(|(_, o)| o.recs.iter().find(|r| r.id == id));
        let listed = waiting(&self.engine.ws.dir, open.iter().flat_map(|(m, o)| o.recs.iter().map(move |r| (m.as_str(), r))));
        listed
            .iter()
            .filter_map(|(m, id, raised_at)| {
                let rec = rec(m, id)?;
                Some(json!({"id": format!("raised:{id}"), "mission_id": m, "topic_id": rec.evidence["topic_id"], "payload_blake3": rec.payload_blake3, "raised_at": raised_at, "items": rec.evidence["items"]}))
            })
            .collect()
    }

    /// `app.approval_resolve` for a `fetch_request` card: `approval_id` (`raised:<id>`), `mission_id`, `payload_blake3`, `decision`
    /// (`approve` with `selected`, or `decline` without it). Bound to the snapshot the app showed, single-use, refused whole.
    pub(crate) async fn resolve_fetch_card(self: &Arc<Self>, p: &Value, by: &str) -> RpcOutcome {
        let bad = |m: &str| Err(err(code::INVALID_PARAMS, m));
        let (Some(id), Some(mission), Some(hash), Some(choice)) = (p["approval_id"].as_str().and_then(|i| i.strip_prefix("raised:")), p["mission_id"].as_str(), p["payload_blake3"].as_str(), p["decision"].as_str()) else {
            return bad("a fetch_request card's answer takes `approval_id` (raised:<id>), `mission_id`, `payload_blake3` and `decision`");
        };
        match (choice, p.get("selected").is_some_and(|s| !s.is_null())) {
            ("approve", false) => return bad("`approve` needs `selected`, the ticked items' indices"),
            ("decline", true) => return bad("`decline` takes no `selected`"),
            ("approve" | "decline", _) => {}
            _ => return bad("a fetch_request card's `decision` is approve or decline"),
        }
        let _one = super::source_answer::ANSWER.lock().await;
        // The card's mission holds it, or is refused before any mission is opened, so an answer cannot make one.
        if !self.raised_open().await.iter().any(|(m, o)| m == mission && o.recs.iter().any(|r| r.id == id)) {
            return Err(err(code::NOT_FOUND, format!("no outstanding decision `raised:{id}` in mission `{mission}` (a card is answered once)")));
        }
        let m = self.mission(Some(mission)).await?;
        let events = m.replay().map_err(|e| err(-32000, e.to_string()))?;
        let Some(rec) = crate::decision_raised::fold(&events).into_iter().find(|r| r.id == id && r.resolved.is_none()) else {
            return Err(err(code::NOT_FOUND, format!("no outstanding decision `raised:{id}` (a card is answered once)")));
        };
        if rec.raise.kind != "fetch_request" {
            return bad("this answer is a fetch_request card's; the card is not one");
        }
        if rec.payload_blake3 != hash {
            return bad(STALE);
        }
        let kept = load(&self.engine.ws.dir);
        if standing(&kept, &m.id, &rec).1 {
            return bad("this card was already answered");
        }
        if !answerable(&kept, &m.id, &rec) {
            return bad("this card is more than 7 days old; it is no longer answered");
        }
        let items: Vec<Value> = rec.evidence["items"].as_array().cloned().unwrap_or_default();
        let picked = if choice == "approve" {
            let sel = selection(&p["selected"], items.len()).map_err(|m| err(code::INVALID_PARAMS, m))?;
            // Split by the item's type, as the card's own snapshot says; anything else is refused whole.
            let (mut urls, mut queries) = (Vec::new(), Vec::new());
            for &i in &sel {
                match (items[i]["type"].as_str(), items[i]["url"].as_str(), items[i]["query"].as_str(), items[i]["provider"].as_str()) {
                    (Some("url"), Some(u), _, _) => urls.push(u.to_string()),
                    (Some("query"), _, Some(q), Some(pr)) => queries.push((q.to_string(), pr.to_string())),
                    _ => return bad("the card's items could not be read"),
                }
            }
            if self.console_run_going() {
                return Err(err(-32000, BUSY));
            }
            // `specs/138b` §21.2 item 3: going on with the topic is new work, so the card's mission's project and the topic's are admitted
            // before the answer is recorded. Refused, nothing is recorded: the card stays open and can still be declined.
            self.may_begin(&m.dir, true)?;
            let topic = self.topic_to_begin(rec.evidence["topic_id"].as_str().unwrap_or("")).await?;
            Some((sel, Grant { card: id.to_string(), urls, queries }, topic))
        } else {
            None
        };
        let topic_id = rec.evidence["topic_id"].as_str().unwrap_or("").to_string();
        let mut resolved = json!({"id": id, "choice_id": choice, "note": "", "conditions": [], "by": by, "surface": "app", "payload_blake3": hash});
        if let Some((sel, ..)) = &picked {
            resolved["selected"] = json!(sel);
        }
        m.append(EventEnvelope::new(&m.id, "decision.resolved", resolved)).await.map_err(|e| err(-32000, e.to_string()))?;
        mark_answered(&self.engine.ws.dir, &m.id, id, choice);
        let Some((sel, grant, (question, root, topic))) = picked else {
            return Ok(json!({"ok": true, "id": format!("raised:{id}"), "choice_id": choice}));
        };
        // The answer is recorded before the continuation starts, so a failure to start fetches nothing and cannot be replayed.
        // It runs in the card's own mission (`specs/138b` §21.2 item 1), whichever the daemon has open.
        let started = self.launch_research_in(Some(m), question, root, None, Some((topic, Some(NOTE.to_string()))), false, Some(grant)).await.map_err(|_| err(-32000, NOT_STARTED))?;
        Ok(json!({"ok": true, "id": format!("raised:{id}"), "choice_id": choice, "selected": sel, "research_id": started["research_id"], "topic_id": topic_id}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_is_ascii_with_both_host_forms_its_registrable_domain_and_its_marks() {
        let i = item(0, "https://a.b.foo.co.uk/p?q=1#f", None).unwrap();
        assert_eq!((i["host"].as_str(), i["registrable"].as_str()), (Some("a.b.foo.co.uk"), Some("foo.co.uk")));
        assert_eq!(i["marks"], json!(["query_string", "fragment"]));
        assert_eq!(item(0, "https://foo.co.uk/", None).unwrap()["registrable"], "foo.co.uk");
        // 098-A1-F3: on a shared-hosting platform the card names the tenant, never the platform.
        assert_eq!(item(0, "https://cdn.evil.workers.dev/x", None).unwrap()["registrable"], "evil.workers.dev");
        assert_eq!(item(0, "https://proj.appspot.com/", None).unwrap()["registrable"], "proj.appspot.com");
        let idn = item(1, "https://bücher.example/ä", None).unwrap();
        assert_eq!((idn["host"].as_str(), idn["host_unicode"].as_str()), (Some("xn--bcher-kva.example"), Some("bücher.example")));
        assert_eq!(idn["url"], "https://xn--bcher-kva.example/%C3%A4", "shown as it would be fetched");
        let raw = item(2, "https://xn--bcher-kva.example/", None).unwrap();
        assert_eq!(raw["host_unicode"], "bücher.example");
        assert_eq!(item(3, &format!("https://long.example/{}", "a".repeat(130)), None).unwrap()["marks"], json!(["long_path"]));
        assert_eq!(item(4, "https://plain.example/a", None).unwrap()["marks"], json!([]));
    }

    #[test]
    fn what_cannot_be_shown_unambiguously_or_fetched_is_left_off() {
        for u in ["http://plain.example/", "https://user:pw@plain.example/", "https://plain.example@evil.example/", "https://1.2.3.4/", "https://[::1]/", "https://localhost/", "https://plain.example:8443/", "ftp://plain.example/", "not a url"] {
            assert!(item(0, u, None).is_none(), "{u}");
        }
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join("operator")).unwrap();
        std::fs::write(crate::operator_sources::file(home.path()), "[[source]]\nhost = \"bad.example\"\nreuse = \"full\"\nblock = true\n").unwrap();
        assert!(item(0, "https://www.bad.example/", Some(home.path())).is_none(), "a rejected host is never offered");
        assert!(item(0, "https://good.example/", Some(home.path())).is_some());
    }

    #[test]
    fn items_are_deduplicated_indexed_in_order_and_capped_at_ten() {
        let urls: Vec<String> = ["https://a.example/1", "https://a.example/1#x", "http://skip.example/"].iter().map(|s| s.to_string()).chain((0..20).map(|i| format!("https://n{i}.example/"))).collect();
        let got = items(&urls, None);
        assert_eq!(got.len(), MAX_ITEMS);
        assert_eq!(got.iter().map(|i| i["index"].as_u64().unwrap()).collect::<Vec<_>>(), (0..10).collect::<Vec<u64>>());
        assert_eq!((got[0]["url"].as_str(), got[1]["url"].as_str()), (Some("https://a.example/1"), Some("https://n0.example/")), "a fragment does not make a second page");
    }

    #[test]
    fn recall_items_follow_the_pages_in_one_list_of_at_most_ten_and_name_their_provider() {
        let q1 = crate::research_method::recall_query("The Moon & tides", "example.org").unwrap();
        let q2 = crate::research_method::recall_query("Harbour silt", "example.net").unwrap();
        let urls: Vec<String> = (0..9).map(|i| format!("https://s6b-{i}.example/")).collect();
        let all = all_items(&urls, &[q1.clone(), q2.clone()], Some("searxng"), None);
        assert_eq!(all.len(), MAX_ITEMS);
        assert_eq!(all[9], json!({"index": 9, "type": "query", "query": q1, "provider": "searxng"}));
        let few = all_items(&urls[..1], &[q1.clone(), q1.clone(), q2.clone(), "\"x\" site:example.org OR y".into()], Some("searxng"), None);
        assert_eq!(few.iter().map(|i| i["type"].as_str().unwrap()).collect::<Vec<_>>(), vec!["url", "query", "query"], "each query once; a query the daemon did not build is left off");
        assert_eq!(few[2]["index"], 2);
        assert!(all_items(&[], std::slice::from_ref(&q1), None, None).is_empty(), "no provider, no query item");
        assert!(query_item(0, &q1, "evil", None).is_none());
        let only = card("t", "r", all_items(&[], &[q1, q2], Some("searxng"), None));
        let s = only["summary"].as_str().unwrap();
        assert!(s.starts_with("2 searches for pages the scout remembers") && s.contains("influenced by the model") && s.contains("used once"), "{s}");
        assert_eq!(only["title"], TITLE);
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join("operator")).unwrap();
        std::fs::write(crate::operator_sources::file(home.path()), "[[source]]\nhost = \"example.net\"\nreuse = \"full\"\nblock = true\n").unwrap();
        let q3 = crate::research_method::recall_query("Harbour silt", "example.net").unwrap();
        assert!(query_item(0, &q3, "searxng", Some(home.path())).is_none(), "a host the operator rejected is not searched");
    }

    #[test]
    fn a_selection_is_checked_whole() {
        assert_eq!(selection(&json!([0, 2, 3]), 4), Ok(vec![0, 2, 3]));
        for bad in [json!([]), json!([4]), json!([1, 1]), json!([2, 1]), json!([-1]), json!([0.5]), json!(["0"]), json!("0,1"), json!(null)] {
            assert!(selection(&bad, 4).is_err(), "{bad}");
        }
    }

    #[test]
    fn only_the_runs_own_not_fetchable_refusals_are_offered() {
        let rec = json!({"refused": [
            {"run": "r1", "url": "https://a.example/", "reason": "not_fetchable"},
            {"run": "r1", "url": "https://b.example/", "reason": "refused"},
            {"run": "r0", "url": "https://c.example/", "reason": "not_fetchable"},
            {"run": "r1", "url": format!("https://d.example/{}", "x".repeat(400)), "reason": "not_fetchable"},
        ]});
        assert_eq!(refused_of_run(&rec, "r1"), vec!["https://a.example/".to_string()]);
    }
}
