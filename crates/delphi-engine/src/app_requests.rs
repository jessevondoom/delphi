//! The `request` grant (`specs/120` §4.2): the four things the desktop app may ask the daemon to start.
//!
//! | Method | What it starts | What it takes |
//! | :-- | :-- | :-- |
//! | `app.research_continue` | a further run on a research topic (`specs/112` §5) | `topic_id`; `section` (a heading's anchor); `note` (typed) |
//! | `app.research_ask` | research on a follow-up question | `question` (typed); `follows` (a topic id) |
//! | `app.page_rebuild` | a rebuild of a topic page | `slug` |
//! | `app.page_dispute` | a dispute on a claim | `claim`; `note` (typed) |
//!
//! Each is something the operator could start at a terminal without being asked anything (`delphi research continue`,
//! `/research`, `delphi pages rebuild`, `delphi pages dispute`), and each runs the same code as that command, as the
//! operator's, under the same budgets and limits. What is particular to the app is here:
//!
//! * **Ids and typed text only** (item 1). The parameters are a fixed list ([`PARAMS`]); a parameter outside it, or one that
//!   is not a string, refuses the call. An id is checked for its shape and then looked up by the daemon. The one thing a
//!   request carries that came from a page is a section's anchor: letters, digits and hyphens that must be the anchor of a
//!   heading on a page that follows the topic. Nothing else a document says can be put in a request.
//! * **Limits** (item 3): [`PER_HOUR`] requests an hour for a key and [`AT_ONCE`] running at once, each refused by name.
//! * **The record** (item 4): an `app.request` event for each request that was counted, with the key's name, the method,
//!   the ids and the request's state, written again when the state changes. Typed text is never in it.
//!
//! * **Revoke** (`specs/120` §2 item 8 as amended by `specs/129` §10.2): revoking the key, or taking `request` from it, cancels
//!   every request of the key that has not ended ([`EngineService::app_requests_cancel`]): a research run through the queue's own
//!   cancel, a rebuild at its next check (before its writer's model call, or before the page is written; past that it runs to its
//!   end and says so), a request still being admitted at its next step. Each cancelled request's `app.request` event says
//!   `cancelled` with the reason `revoked`. A request admitted while the revoke runs is caught by a second look at the key's record
//!   after admission.
//!
//! Only [`delphi_core::server::Extension::app_request`] reaches this, and the server calls that only for an app session
//! whose key holds the grant at that moment. The server runs it as a task of its own, so a key revoked while a request is
//! being answered does not cut the request halfway through a write; and nothing here holds work inside the call: a research
//! run is queued in the one queue, a rebuild is its own task.

use super::{err, EngineService};
use crate::library::topics::{Cancel, Stopped};
use crate::mission::MissionState;
use delphi_core::event::EventEnvelope;
use delphi_core::proto::{code, RpcError};
use delphi_core::server::RpcOutcome;
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

/// The four methods, in the grant table's order ([`delphi_core::app_keys::REQUEST_METHODS`]; a test holds the two equal).
pub const METHODS: [&str; 4] = ["app.research_continue", "app.research_ask", "app.page_rebuild", "app.page_dispute"];
/// What each method takes, and nothing else (AC-7). Every value is a string.
pub const PARAMS: [(&str, &[&str]); 4] = [("app.research_continue", &["topic_id", "section", "note", "mission", "project_id"]), ("app.research_ask", &["topic", "question", "follows", "mission", "project_id"]), ("app.page_rebuild", &["slug"]), ("app.page_dispute", &["claim", "note"])];
/// The parameters that hold what the operator typed. Every other parameter is an id.
/// `specs/138b` §18.2 P9: `topic` is a new question's text as the app sends it (`app.research_ask {topic}`); `question` stays, for older apps.
pub const TYPED: [&str; 3] = ["note", "topic", "question"];
/// Requests an hour for one key (§4.2 item 3).
pub const PER_HOUR: usize = 30;
/// Requests of one key running at once.
pub const AT_ONCE: usize = 4;
/// The most typed text a request may carry, in characters (§4.2 item 5). The command each request stands for has a tighter
/// bound of its own, which still applies.
pub const TEXT_MAX: usize = 2_000;
/// The longest section anchor.
pub const ANCHOR_MAX: usize = 80;
/// The longest question, as `research.start` takes it.
const QUESTION_MAX: usize = 200;
/// The states an `app.request` event names.
pub const STATES: [&str; 7] = ["waiting", "queued", "running", "done", "failed", "cancelled", "refused"];

/// Something a request started that has not ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Work {
    /// A research run, by its id in the one queue.
    Research(String),
    /// A rebuild of this topic's page.
    Rebuild(String),
}

/// A request that was admitted and has not ended: what it is, the work it started once it has started some, and what stops it.
struct Running {
    req: Req,
    work: Option<Work>,
    cancel: Arc<Cancel>,
}

/// Tests: where a request waits once, and the two signals (it got there; it may go on).
#[cfg(test)]
pub(crate) type Pause = (&'static str, Arc<tokio::sync::Notify>, Arc<tokio::sync::Notify>);

/// What each key asked in the last hour and what of it still runs. In memory: a daemon that restarts forgets the hour's
/// count (the work it had started is gone with it).
#[derive(Default)]
pub struct Tally {
    asked: HashMap<String, VecDeque<i64>>,
    running: HashMap<String, Vec<Running>>,
    made: u64,
    /// The mission the app reopened (`app.mission_open`, `specs/138b` §2.2 P3 item 4); `None` for the daemon's open one.
    pub(crate) mission: Option<String>,
    /// The missions whose restart banner the operator answered "Leave paused" (`app.recovery_pause`); in memory, as the plan is.
    pub(crate) recovery_paused: std::collections::HashSet<String>,
    /// The exclusive lock of each mission's app turns (`specs/138a` §13.2 item 2), made on a mission's first app turn.
    pub(crate) turn_locks: HashMap<String, Arc<tokio::sync::Mutex<()>>>,
    /// Tests: where a request waits, once, for the test to let it go on (`"admitted"`: counted and entered, before the second look at
    /// the key's record; `"checked"`: after it, before any work starts).
    #[cfg(test)]
    pub(crate) pause: Option<Pause>,
}

impl Tally {
    /// Count one request of `key` at `now`, or say which limit refuses it. `going` says whether a piece of work still runs.
    pub fn admit(&mut self, key: &str, now: i64, going: &dyn Fn(&Work) -> bool) -> Result<(), String> {
        let asked = self.asked.entry(key.to_string()).or_default();
        while asked.front().is_some_and(|t| now - *t >= 3600) {
            asked.pop_front();
        }
        if asked.len() >= PER_HOUR {
            return Err(format!("refused: the limit is {} requests an hour for one key, and this key has made {} in the last hour", PER_HOUR, asked.len()));
        }
        let running = self.running.entry(key.to_string()).or_default();
        running.retain(|r| r.work.as_ref().is_none_or(going));
        if running.len() >= AT_ONCE {
            return Err(format!("refused: the limit is {} requests running at once for one key; wait for one to end", AT_ONCE));
        }
        asked.push_back(now);
        Ok(())
    }

    /// An admitted request is running from now until it ends: before it has started any work, too, so a revoke finds it.
    fn enter(&mut self, req: &Req) -> Arc<Cancel> {
        let cancel = Arc::new(Cancel::default());
        self.running.entry(req.key.clone()).or_default().push(Running { req: req.clone(), work: None, cancel: cancel.clone() });
        cancel
    }

    /// The request started `work`. `false`, and nothing recorded, when it was cancelled first: the caller stops the work.
    fn begin(&mut self, req: &Req, work: Work) -> bool {
        match self.running.get_mut(&req.key).and_then(|rs| rs.iter_mut().find(|r| r.req.id == req.id)) {
            Some(r) if !r.cancel.stopped() => {
                r.work = Some(work);
                true
            }
            _ => false,
        }
    }

    /// The request ended.
    fn end(&mut self, key: &str, request: &str) {
        if let Some(r) = self.running.get_mut(key) {
            r.retain(|r| r.req.id != request);
        }
    }

    /// The request's answer is given: it ends now unless it left work running, which ends it when it ends.
    fn settle(&mut self, key: &str, request: &str) {
        if let Some(r) = self.running.get_mut(key) {
            r.retain(|r| r.req.id != request || r.work.is_some());
        }
    }

    /// Is some key's request rebuilding this page now?
    fn rebuilding(&self, slug: &str) -> bool {
        self.running.values().flatten().any(|r| matches!(&r.work, Some(Work::Rebuild(s)) if s == slug))
    }

    /// Tests: the ids of the requests of `key` that have not ended.
    #[cfg(test)]
    pub(crate) fn unended(&self, key: &str) -> Vec<String> {
        self.running.get(key).into_iter().flatten().map(|r| r.req.id.clone()).collect()
    }

    /// Tests: how many requests of `key` are counted in its hour.
    #[cfg(test)]
    pub(crate) fn counted(&self, key: &str) -> usize {
        self.asked.get(key).map_or(0, |a| a.len())
    }

    pub(super) fn next_id(&mut self, now_ms: i64) -> String {
        self.made += 1;
        format!("aq-{:x}-{}", now_ms, self.made)
    }
}

/// A request's parameters after the shape check: each is absent or a string.
pub struct Asked<'a>(&'a Value);

impl<'a> Asked<'a> {
    fn get(&self, k: &str) -> Option<&'a str> {
        self.0[k].as_str()
    }
}

/// Is `s` a heading's anchor as the page check makes one (`library_page_check::slug_of`): lowercase letters, digits and hyphens?
pub fn valid_anchor(s: &str) -> bool {
    !s.is_empty() && s.chars().count() <= ANCHOR_MAX && s.chars().all(|c| c == '-' || (c.is_alphanumeric() && c.to_lowercase().eq(std::iter::once(c))))
}

/// The shape check (§4.2 item 1, AC-7): an object holding only the method's own parameters, each a string, typed text within
/// [`TEXT_MAX`]. `Err` is what the caller is told; it never repeats a value.
pub fn check<'a>(method: &str, p: &'a Value) -> Result<Asked<'a>, String> {
    let (_, allowed) = PARAMS.iter().find(|(m, _)| *m == method).ok_or("no such request")?;
    let obj = p.as_object().ok_or("a request's parameters are one object")?;
    for (k, v) in obj {
        if !allowed.contains(&k.as_str()) {
            let shown: String = k.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(24).collect();
            return Err(format!("`{}` takes {} and nothing else; `{}` is not one of them", method, allowed.join(", "), shown));
        }
        let Some(s) = v.as_str() else { return Err(format!("`{}` must be a string", k)) };
        if TYPED.contains(&k.as_str()) && s.chars().count() > TEXT_MAX {
            return Err(format!("`{}` is at most {} characters", k, TEXT_MAX));
        }
    }
    // `specs/138b` §18.2 P9 item 1: `app.research_ask` has two forms and only two. `{topic}` alone is a new question; `{question}`, with
    // or without `follows`, is the older form a follow-up keeps. Any mix (`{topic, question}`, `{topic, follows}`) is refused here, as
    // the bridge refuses it (`app/src-tauri/src/ask.rs`, `request`), never read as one of the two.
    // Either form names the mission it was drawn in (`mission`, §21.2 item 1).
    if method == "app.research_ask" && obj.contains_key("topic") && obj.keys().any(|k| !matches!(k.as_str(), "topic" | "mission" | "project_id")) {
        return Err("`app.research_ask` takes `{topic}` alone, or `{question}` with an optional `follows`; either may name its `mission` and its `project_id`".to_string());
    }
    Ok(Asked(p))
}

/// An act's ids for its record, with the mission it names when it names one of the daemon's form (`specs/138b` §21.2 item 1): never the
/// raw input.
pub(super) fn named_ids(params: &Value, mut ids: Value) -> Value {
    if let Some(m) = params["mission"].as_str().filter(|m| super::valid_mission_id(m)) {
        ids["mission_id"] = json!(m);
    }
    named_project_id(params, ids)
}

/// An act's ids with the project it names, when it names one of the daemon's form.
pub(super) fn named_project_id(params: &Value, mut ids: Value) -> Value {
    if let Ok(Some(id)) = super::app_project::asked_project(params) {
        ids["project_id"] = json!(id.as_str());
    }
    ids
}

/// The ids a research request names beside its mission and project, each checked for its form.
fn research_ids(method: &str, p: &Asked<'_>) -> Result<Value, String> {
    if method == "app.research_ask" {
        return match p.get("follows") {
            Some(f) if !crate::research_record::valid_topic_id(f) => Err("`follows` is a research topic's id".into()),
            Some(f) => Ok(json!({"follows": f})),
            None => Ok(json!({})),
        };
    }
    let id = p.get("topic_id").unwrap_or("");
    if !crate::research_record::valid_topic_id(id) {
        return Err("`topic_id` is a research topic's id".into());
    }
    match p.get("section") {
        Some(a) if !valid_anchor(a) => Err("`section` is a heading's anchor: lowercase letters, digits and hyphens".into()),
        Some(a) => Ok(json!({"topic_id": id, "section": a})),
        None => Ok(json!({"topic_id": id})),
    }
}

/// A daemon message as an event may carry it: one line, no control character, at most 200 characters.
fn why(message: &str) -> String {
    message.chars().map(|c| if c.is_control() { ' ' } else { c }).take(200).collect::<String>().trim().to_string()
}

/// A running rebuild's place among its key's four: given back when dropped.
struct Slot {
    svc: Arc<EngineService>,
    key: String,
    request: String,
}

impl Drop for Slot {
    fn drop(&mut self) {
        if let Ok(mut tally) = self.svc.app_asked.lock() {
            tally.end(&self.key, &self.request);
        }
    }
}

/// What a request that was cancelled is told (its session has most likely been closed by the revoke already).
pub const CANCELLED: &str = "cancelled: this key was revoked or no longer holds `request`";

/// One request that was counted: who asked, what, and the ids it named.
#[derive(Clone)]
struct Req {
    id: String,
    key: String,
    method: String,
    ids: Value,
}

impl EngineService {
    /// Answer one of the `request` grant's methods for the key named `key`. `None` for any other method.
    pub async fn app_request(self: &Arc<Self>, key: &str, method: &str, params: Value) -> Option<RpcOutcome> {
        // The `update` grant's one method (`specs/120` §13.2), answered by [`super::app_update`].
        if delphi_core::app_keys::UPDATE_METHODS.contains(&method) && delphi_core::app_keys::is_name(key) {
            return Some(self.app_update_apply(key, params).await);
        }
        // `specs/138b` §18.2 P9 item 2: a cancel stops one run by its exact id; it starts nothing, so it is not counted ([`super::app_research`]).
        if method == "app.research_cancel" && delphi_core::app_keys::is_name(key) {
            return Some(self.research_cancel_for_app(key, &params).await);
        }
        if !METHODS.contains(&method) || !delphi_core::app_keys::is_name(key) {
            return None;
        }
        Some(self.app_request_checked(key, method, params).await)
    }

    async fn app_request_checked(self: &Arc<Self>, key: &str, method: &str, params: Value) -> RpcOutcome {
        let bad = |m: String| err(code::INVALID_PARAMS, m);
        let p = check(method, &params).map_err(bad)?;
        // Every id is checked for its shape before anything is counted or looked up: a malformed call starts nothing and costs nothing.
        let ids = match method {
            "app.research_continue" | "app.research_ask" => {
                // The mission and the project it was drawn in, in their forms; a project alone is refused (§22.1 item 3).
                match p.get("mission") {
                    Some(m) if !super::valid_mission_id(m) => return Err(bad("`mission` is a mission's id: lowercase letters, digits and `-`".into())),
                    None if super::app_project::asked_project(&params)?.is_some() => return Err(bad(super::app_project::PROJECT_ALONE.into())),
                    _ => super::app_project::asked_project(&params)?,
                };
                named_ids(&params, research_ids(method, &p).map_err(bad)?)
            }
            "app.page_rebuild" => {
                let slug = p.get("slug").unwrap_or("");
                if !crate::library::topics::valid_slug(slug) {
                    return Err(bad("`slug` is a topic page's slug".into()));
                }
                json!({"slug": slug})
            }
            _ => {
                let claim = p.get("claim").unwrap_or("");
                if claim.is_empty() || claim.len() > 120 || !claim.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')) || claim.contains("..") {
                    return Err(bad("`claim` is a claim's id".into()));
                }
                json!({"claim": claim})
            }
        };
        let now = (self.engine.clock_unix)();
        let (req, cancel) = {
            let mut tally = self.app_asked.lock().unwrap();
            let going = |w: &Work| match w {
                Work::Research(run) => self.research_jobs.status(run, crate::research_console::SESSION).is_some_and(|s| matches!(s["status"].as_str(), Some("queued" | "running"))),
                Work::Rebuild(_) => true,
            };
            tally.admit(key, now, &going).map_err(|m| err(code::FORBIDDEN, m))?;
            let req = Req { id: tally.next_id(crate::host_rpc::now_ms()), key: key.to_string(), method: method.to_string(), ids };
            // Entered before the key's record is read again: a revoke that runs from here on finds this request and stops it, and one
            // that ran before has already taken the grant away, which the look below sees (`specs/129` §10.2).
            let cancel = tally.enter(&req);
            (req, cancel)
        };
        #[cfg(test)]
        self.app_pause("admitted").await;
        let started = match self.app_holds_request(key) {
            Err(why) => Err(err(code::FORBIDDEN, why)),
            Ok(()) => {
                #[cfg(test)]
                self.app_pause("checked").await;
                // A request is the operator at work, as the same command at a terminal is.
                self.last_operator.store(now, std::sync::atomic::Ordering::SeqCst);
                match method {
                    "app.research_continue" => self.app_continue(&req, &p, &cancel).await,
                    "app.research_ask" => self.app_ask(&req, &p, &cancel).await,
                    "app.page_rebuild" => self.app_rebuild(&req, &cancel).await,
                    _ => self.app_dispute(&req, &p, &cancel).await,
                }
            }
        };
        self.app_asked.lock().unwrap().settle(&req.key, &req.id);
        match started {
            Ok(v) => Ok(v),
            // A revoke counted this request among those it cancelled: that is what its record says, whatever step it was at.
            Err(_) if cancel.stopped() => {
                self.app_event_revoked(&req, "cancelled").await;
                Err(err(code::FORBIDDEN, CANCELLED))
            }
            Err(e) => {
                self.app_event(&req, "refused", Some(&e.message)).await;
                Err(e)
            }
        }
    }

    /// The second look at the key (`specs/129` §10.2): does its record, read now, still hold `request`? The server looked before it
    /// handed the request over; a revoke may have run since.
    fn app_holds_request(&self, key: &str) -> Result<(), String> {
        self.app_holds(key, "request")
    }

    /// Does the key's record, read now, hold `grant`?
    pub(super) fn app_holds(&self, key: &str, grant: &str) -> Result<(), String> {
        let keys = delphi_core::app_keys::KeyStore::at(&self.engine.ws.home).load().map_err(|_| "the key record cannot be read".to_string())?;
        match keys.iter().find(|k| k.name == key) {
            None => Err("this key is no longer paired".into()),
            Some(k) if !k.grants.iter().any(|g| g == grant) => Err(format!("this key no longer holds `{}`", grant)),
            Some(_) => Ok(()),
        }
    }

    /// An `answer` or `control` method for the key `key` (`specs/138a` §2.1 item 6). `None` for any other method. Its own dispatch beside
    /// [`EngineService::app_request`], which skips **only** the rate tally (§2.1 item 5: no limit on the operator's own answers and stops):
    /// the key's record is read again here at every call, so a revoke or a grant taken away applies to the next one on an open connection,
    /// and every call writes `app.request` with the key's name, the method, the ids and the outcome, never typed text (AC-15).
    pub async fn app_act(self: &Arc<Self>, key: &str, method: &str, params: Value) -> Option<RpcOutcome> {
        use delphi_core::app_keys::{is_name, ANSWER_METHODS, CONTROL_METHODS, RATIFY_METHODS, REVIEW_METHODS};
        let grant = if ANSWER_METHODS.contains(&method) {
            "answer"
        } else if CONTROL_METHODS.contains(&method) {
            "control"
        } else if REVIEW_METHODS.contains(&method) {
            "review"
        } else if RATIFY_METHODS.contains(&method) {
            "ratify"
        } else {
            return None;
        };
        if !is_name(key) {
            return None;
        }
        let by = format!("app:{}", key);
        // The request's id, before it acts: an apply binds its journal to it (#1298 round 4 item 1).
        let rid = self.app_asked.lock().unwrap().next_id(crate::host_rpc::now_ms());
        let (ids, outcome) = match self.app_holds(key, grant) {
            Err(why) => (json!({}), Err(err(code::FORBIDDEN, why))),
            Ok(()) => {
                self.last_operator.store((self.engine.clock_unix)(), std::sync::atomic::Ordering::SeqCst);
                self.app_act_on(method, &params, &by, &rid).await
            }
        };
        // `specs/138b` §19.9 item 1: a preview writes nothing, not even this record; a refusal of one for want of the grant is recorded.
        if method == "app.ratify_preview" && outcome.is_ok() {
            return Some(outcome);
        }
        let req = Req { id: rid, key: key.to_string(), method: method.to_string(), ids };
        match &outcome {
            // Red-team #1297 P1-5: an apply whose commit is indeterminate is not done; the writer settles it (`ratify.resolved`).
            // §20.17.4: the record names the journal, and is closed (`done` or `failed`) when that journal's terminal event lands; one
            // that landed first is closed at once.
            // #1298 round 4 item 1: the commit bound the record and its mission to the journal before publishing it; the `running` record
            // goes in now, and the binding's reconciliation closes it (`done` or `failed`) from the journal's final receipt, whichever
            // lands first, across a restart and whatever mission is current.
            Ok(v) if v["indeterminate"] == json!(true) => {
                let mut running = req.clone();
                running.ids["journal_id"] = v["journal_id"].clone();
                self.app_event(&running, "running", v["message"].as_str()).await;
                if let Some(jid) = v["journal_id"].as_str() {
                    self.engine.ratify_settle.bound(jid);
                }
                let _ = self.reconcile_bindings().await;
            }
            // An apply's request closed under its commit's locks (§20.17.4 item 1) is not recorded again; one that could not be is
            // recorded here, and its binding then closed by the reconciliation. A refused apply's binding is closed the same way, its
            // `refused` record closing the request.
            Ok(v) if v["closed"] == json!(true) => {}
            Ok(_) => {
                self.app_event(&req, "done", None).await;
                if method == "app.ratify_apply" {
                    let _ = self.reconcile_bindings().await;
                }
            }
            Err(e) => {
                self.app_event(&req, "refused", Some(&e.message)).await;
                if method == "app.ratify_apply" {
                    let _ = self.reconcile_bindings().await;
                }
            }
        }
        Some(outcome.map(|mut v| {
            v["request"] = json!(req.id);
            v
        }))
    }

    /// The act itself, once the grant is held: the ids it named, for the record, and the engine's answer.
    async fn app_act_on(self: &Arc<Self>, method: &str, params: &Value, by: &str, rid: &str) -> (Value, RpcOutcome) {
        let bad = |m: &str| (json!({}), Err(err(code::INVALID_PARAMS, m)));
        let Some(obj) = params.as_object() else { return bad("the parameters are one object") };
        let allowed: &[&str] = match method {
            // The answer and its card's ids; never a pattern: `allow_similar` uses the one the daemon built and the card showed (AC-4).
            // A raised `source` card (`specs/098` §20.10) names its mission and, with `trust`, the kind; a broker card takes neither.
            // A `fetch_request` card (`specs/098` §20.10 D1b) takes `selected`, the ticked items' indices, with `approve`.
            "app.approval_resolve" => &["approval_id", "workspace", "payload_blake3", "decision", "reason", "mission_id", "kind", "selected", "instance", "plan_hash", "trusted", "on_button", "past_guard", "action"],
            // `specs/138a` §2.3: one task by its id, or every running task of the attached workspace; §13.2 item 5: a mission's tasks;
            // `specs/138b` §22.1 item 4: every running task of a project.
            "app.task_cancel" => &["task_id", "all", "mission", "project_id"],
            // `specs/138a` §13.2 item 2: the mission, the operator's typed text, the order and the turn's id, and a role; nothing else (AC-11).
            "app.task_submit" => &["mission", "project_id", "prompt", "expected_seq", "turn_id", "target"],
            // `specs/138b` §2.2 P2: ids, the daemon's hash, a choice id and what the operator typed; a Council's typed proposition and a
            // tier; an option by its number. Never a label, a title or any text the app drew.
            "app.decision_resolve" => &["mission_id", "id", "choice_id", "payload_blake3", "conditions"],
            "app.digest_answer" | "app.digest_review" => &["mission_id", "id", "choice_id", "payload_blake3"],
            // `specs/138b` §19.5 item 4: an item by its id and the daemon's hash of what was drawn, and one of three snoozes.
            "app.decision_snooze" => &["mission_id", "id", "hash", "until"],
            // `specs/138b` §19.6 item 2 (V3): the sheet's seats, as role ids. §21.2 item 1: the acts below name the `mission` they were
            // drawn in ([`super::app_work`], `act_mission`) and may name its `project_id` ([`super::app_project`]).
            "app.council_start" => &["proposition", "tier", "seats", "mission", "project_id"],
            "app.council_follow" => &["council_id", "verdict_blake3", "option", "again", "mission", "project_id"],
            // `specs/138b` §2.2 P4a item 2: the mission, what is pinned (a task id, a pointer and lines, or typed text) and the daemon's
            // hash of what was drawn.
            "app.notes_pin" => &["mission_id", "from", "content_blake3"],
            // `specs/138b` §2.2 P4b: a reply by its mission, task id and the daemon's hash of it, or a dropped file by the path the bridge
            // resolved from its own drop token (the window is given a token, never the path).
            "app.kb_save" => &["mission_id", "task_id", "content_blake3", "drop_path", "drop_blake3"],
            // `specs/138b` §2.2 P3: a handoff's id and the daemon's hash of it (never a folder); the hash of the session drawn; a
            // mission's id and the hash of its row.
            "app.handoff_resume" => &["handoff_id", "payload_blake3", "mission", "project_id"],
            "app.session_new" => &["payload_blake3", "mission", "project_id"],
            "app.mission_open" => &["mission_id", "payload_blake3"],
            // `specs/138b` §21.2 item 2: a registered project by its id; never a folder.
            "app.project_open" => &["project_id"],
            "app.connect_run" => &["host", "action", "plan_blake3", "phrase"],
            // `specs/138b` §2.2 P6: the banner's hash and the task ids it drew; the mission the banner was drawn for.
            "app.recovery_resume" => &["payload_blake3", "task_ids", "mission", "project_id"],
            "app.recovery_pause" => &["mission_id"],
            // `specs/138b` §19.9 item 1: a kind word, a target (a dotted key or a governed file's path) and the value typed in the app's
            // form; then the preview's id and the daemon's hash. Each checks its own shape.
            "app.ratify_preview" => &["kind", "target", "proposed"],
            "app.ratify_apply" => &["preview_id", "hash"],
            // `specs/138b` §2.3 C2: a rule by its reference, the daemon's hash of it as drawn and a scope (or a `batch` of those, §19.16 item
            // 2); a rule to reject by its reference; a lesson by its role and id; a typed lesson and its role. Never a rule's text.
            "app.retro_accept" => &["ref", "content_blake3", "scope", "batch"],
            "app.retro_reject" => &["ref"],
            "app.lesson_unteach" => &["role", "id"],
            "app.lesson_teach" => &["role", "text"],
            // `specs/138b` §2.3 C3: a provisional decision by its id and payload hash, the answer and an optional typed note; a held entry
            // by its id (never a path) and its hash; a registered project's name.
            "app.decisions_review" => &["decision_id", "payload_blake3", "resolution", "note", "mission_id"],
            "app.pending_ratify" => &["entry_id", "content_blake3", "project"],
            "app.pending_discard" => &["entry_id", "project"],
            "app.pending_pass" => &["project"],
            _ => &[],
        };
        if let Some(k) = obj.keys().find(|k| !allowed.contains(&k.as_str())) {
            let shown: String = k.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '_').take(24).collect();
            return bad(&format!("`{}` takes {} and nothing else; `{}` is not one of them", method, allowed.join(", "), shown));
        }
        match method {
            "app.approval_resolve" => {
                // Every parameter is a string but `selected`, a list of whole numbers, which only a `fetch_request` card takes.
                if obj.iter().any(|(k, v)| if k == "selected" { !v.as_array().is_some_and(|a| a.iter().all(|x| x.is_u64())) } else { !v.is_string() }) {
                    return bad("every parameter is a string, but `selected`, a list of the ticked items' indices");
                }
                let ids = json!({"approval_id": params["approval_id"], "workspace": params["workspace"]});
                if let Some(id) = params["approval_id"].as_str().and_then(|i| i.strip_prefix("raised:")) {
                    if self.is_fetch_card(params["mission_id"].as_str().unwrap_or(""), id).await {
                        if obj.contains_key("kind") {
                            return bad("`kind` goes with a source card only");
                        }
                        return (ids, self.resolve_fetch_card(params, by).await);
                    }
                    if obj.contains_key("selected") {
                        return bad("`selected` goes with a fetch_request card only");
                    }
                    return (ids, self.resolve_source_card(params, by).await);
                }
                if obj.contains_key("selected") {
                    return bad("`selected` goes with a fetch_request card only");
                }
                if obj.contains_key("mission_id") || obj.contains_key("kind") {
                    return bad("`mission_id` and `kind` go with a raised source card only");
                }
                (ids, self.resolve_card(params, by, crate::approval_input::ClientKind::App))
            }
            // §22.1 item 4: `project_id` goes with `all` and is not needed there. One that is named must be a project's id: a `null` or a
            // damaged one is refused, never read as "every project".
            "app.task_cancel" if obj.contains_key("project_id") => match (params["all"] == json!(true) && obj.len() == 2, super::app_project::asked_project(params)) {
                (true, Ok(Some(id))) => (json!({"all": true, "project_id": id.as_str()}), self.project_cancel_by(&id, by).await),
                (true, _) => bad(super::app_project::PROJECT_FORM),
                _ => bad("`app.task_cancel` takes a `project_id` with `all: true` and nothing else"),
            },
            "app.task_cancel" => match (&params["task_id"], &params["all"], &params["mission"]) {
                (Value::String(t), Value::Null, Value::Null) => (json!({"task_id": t}), self.task_cancel_by(Some(t), by).await),
                // §21.2 item 5: task ids repeat across missions, so a stop of one names its mission.
                (Value::String(t), Value::Null, Value::String(m)) => (json!({"task_id": t, "mission_id": m.chars().take(64).collect::<String>()}), self.mission_task_cancel_by(m, t, by).await),
                (Value::Null, Value::Bool(true), Value::Null) => (json!({"all": true}), self.task_cancel_by(None, by).await),
                (Value::Null, Value::Null, Value::String(m)) => (json!({"mission_id": m.chars().take(64).collect::<String>()}), self.mission_cancel_by(m, by).await),
                _ => bad("`app.task_cancel` takes a `task_id` with its `mission`, `all: true` with or without a `project_id`, or a `mission` alone"),
            },
            // The server shuts down after this answer (`Daemon::app_act`); here the grant is read and the record written, nothing more.
            "app.daemon_stop" => (json!({}), Ok(json!({"shutting_down": true}))),
            // `specs/138a` §13.2 item 2: the console's `task.submit`, with its checks, `by` the key, ordered by the mission's own lock and
            // sequence (no seat). The record names the mission and the turn's id, never the prompt.
            "app.task_submit" => self.app_turn_submit(params, by).await,
            // `specs/138b` §2.2 P2 items 1-2: the console's answers, `by` the key; the record names the decision and the choice, never
            // the typed note.
            "app.decision_resolve" | "app.digest_answer" | "app.digest_review" => {
                if obj.values().any(|v| !v.is_string()) {
                    return bad("every parameter is a string");
                }
                let ids = json!({"id": params["id"].as_str().map(|i| i.chars().take(160).collect::<String>()), "choice_id": params["choice_id"].as_str().map(|c| c.chars().take(160).collect::<String>())});
                let out = match method {
                    "app.decision_resolve" => self.decision_resolve_for_app(params, by).await,
                    "app.digest_answer" => self.digest_for_app(params, by, super::app_decisions::DigestUse::Answer).await,
                    _ => self.digest_for_app(params, by, super::app_decisions::DigestUse::Review).await,
                };
                (ids, out)
            }
            // `specs/138b` §19.5 item 4: a snooze, `by` the key; the record names the item and the snooze.
            "app.decision_snooze" => {
                if obj.values().any(|v| !v.is_string()) {
                    return bad("every parameter is a string");
                }
                let ids = json!({"id": params["id"].as_str().map(|i| i.chars().take(160).collect::<String>()), "until": params["until"].as_str().filter(|u| super::app_decision_lines::UNTIL.contains(u))});
                (ids, self.snooze_for_app(params, by).await)
            }
            // `specs/138b` §2.2 P2 items 3-4: the server has already checked the seat and holds its fence until this returns. The record
            // names the tier or the option, never the proposition.
            "app.council_start" => (named_ids(params, json!({"tier": params["tier"].as_str().filter(|t| super::app_decisions::TIERS.contains(t)), "seats": params["seats"].as_array().map(|a| a.iter().filter_map(|r| r.as_str().filter(|r| super::app_decisions::seat_role_form(r))).take(super::app_decisions::SEATS_MAX).collect::<Vec<_>>())})), self.council_start_for_app(params).await),
            "app.council_follow" => (named_ids(params, json!({"council_id": params["council_id"].as_str().map(|c| c.chars().take(24).collect::<String>()), "option": params["option"].as_u64(), "again": params["again"].as_bool()})), self.council_follow_for_app(params, by).await),
            // `specs/138b` §2.2 P4a item 2: no seat (a record of the operator's selection). The record names what was pinned by its kind
            // and id or pointer, never the text.
            // `specs/146` §17.1 item 5: the pin's learning signal is recorded only when the key holds `control`, read again at the append.
            "app.notes_pin" => match self.pin_for_app(params, by, by.strip_prefix("app:").is_some_and(|k| self.app_holds(k, "private").is_ok()), by.strip_prefix("app:")).await {
                Ok((ids, v)) => (ids, Ok(v)),
                Err((ids, e)) => (ids, Err(e)),
            },
            // `specs/138b` §2.2 P4b: no seat (a record of the operator's selection). The record names the reply's task id, or that a file
            // was dropped; never a path or any text.
            "app.kb_save" => self.kb_save_for_app(params, by).await,
            // `specs/138b` §2.2 P3: the server has already checked the seat and holds its fence until these return. The record names the
            // handoff or the mission, never a body.
            "app.handoff_resume" | "app.session_new" | "app.mission_open" => {
                if obj.values().any(|v| !v.is_string()) {
                    return bad("every parameter is a string");
                }
                let short = |k: &str, n: usize| params[k].as_str().map(|s| s.chars().take(n).collect::<String>());
                match method {
                    "app.handoff_resume" => (named_ids(params, json!({"handoff_id": short("handoff_id", 48)})), self.handoff_resume_for_app(params, by).await),
                    "app.session_new" => (named_ids(params, json!({})), self.session_new_for_app(params, by).await),
                    _ => (json!({"mission_id": short("mission_id", 64)}), self.mission_open_for_app(params).await),
                }
            }
            // `specs/138b` §21.2 item 2: the record names the project, and the mission it was given.
            "app.project_open" => {
                let out = self.project_open_for_app(params).await;
                let mut ids = named_project_id(params, json!({}));
                if let Ok(v) = &out {
                    ids["mission_id"] = v["mission_id"].clone();
                }
                (ids, out)
            }
            // `specs/138b` §2.2 P6: the server has checked the seat for a resume and holds its fence until it returns. The record names
            // the tasks by the ids that are of the daemon's form, refused or not, never the raw input.
            "app.recovery_resume" => self.recovery_resume_for_app(params, by).await,
            "app.recovery_pause" => self.recovery_pause_for_app(params).await,
            "app.ratify_preview" => self.ratify_preview_for_app(params, by),
            "app.ratify_apply" => self.ratify_apply_for_app(params, by, rid).await,
            // `specs/138b` §2.3 C2: no seat (`specs/138a` §13.2 items 1 and 3). The record names the rules, or the role and the lesson's id;
            // never a rule's or a lesson's words.
            "app.retro_accept" => self.retro_accept_for_app(params, by).await,
            "app.retro_reject" => self.retro_reject_for_app(params, by).await,
            "app.lesson_unteach" => self.lesson_unteach_for_app(params, by).await,
            "app.lesson_teach" => self.lesson_teach_for_app(params, by).await,
            // `specs/138b` §2.3 C3: no seat (`specs/138a` §13.2). Every parameter is a string.
            "app.decisions_review" | "app.pending_ratify" | "app.pending_discard" | "app.pending_pass" if obj.values().any(|v| !v.is_string()) => bad("every parameter is a string"),
            "app.decisions_review" => self.decisions_review_for_app(params, by).await,
            "app.pending_ratify" => self.pending_ratify_for_app(params, by).await,
            "app.pending_discard" => self.pending_discard_for_app(params, by).await,
            "app.pending_pass" => self.pending_pass_for_app(params, by).await,
            "app.connect_run" => {
                if obj.values().any(|v| !v.is_string()) {
                    return bad("every parameter is a string");
                }
                let short = |k: &str, n: usize| params[k].as_str().map(|s| s.chars().take(n).collect::<String>());
                (json!({"host": short("host", 24), "action": short("action", 16)}), self.connect_run_for_app(params).await)
            }
            _ => bad("no such method"),
        }
    }

    /// Tests: wait here, once, if a test asked a request to.
    #[cfg(test)]
    async fn app_pause(&self, at: &str) {
        let hold = {
            let mut tally = self.app_asked.lock().unwrap();
            if tally.pause.as_ref().is_some_and(|(s, _, _)| *s == at) {
                tally.pause.take()
            } else {
                None
            }
        };
        if let Some((_, reached, go)) = hold {
            reached.notify_one();
            go.notified().await;
        }
    }

    /// Cancel every request of `key` that has not ended (`specs/120` §2 item 8 as amended by `specs/129` §10.2): the server calls
    /// this after it has taken the key, or its `request` grant, out of the record and closed its sessions. A research run is
    /// cancelled through the queue; a rebuild stops at its next check; a request still being admitted stops at its next step. Each
    /// writes its own `app.request` event, `cancelled` with the reason `revoked`, in order after its earlier states. Returns the ids
    /// of the requests cancelled, and what was left running: a rebuild or a dispute past its last check, and (when the key itself was
    /// revoked, `whole`) an update the key started, which is never stopped halfway (an install cut short can leave a broken program).
    pub fn app_requests_cancel(&self, key: &str, whole: bool) -> Value {
        let (mut cancelled, mut left) = (Vec::new(), Vec::new());
        {
            let tally = self.app_asked.lock().unwrap();
            for r in tally.running.get(key).into_iter().flatten() {
                match (&r.work, r.cancel.stop()) {
                    (_, Stopped::Already) => {}
                    (Some(Work::Research(run)), Stopped::Now) => {
                        // A run that ended a moment ago is not cancelled; its watcher writes how it ended.
                        if self.research_jobs.cancel(run, crate::research_console::SESSION) {
                            cancelled.push(r.req.id.clone());
                        }
                    }
                    (_, Stopped::Now) => cancelled.push(r.req.id.clone()),
                    (_, Stopped::TooLate) => left.push(json!({"request": r.req.id, "method": r.req.method})),
                }
            }
        }
        if whole {
            if let Some(request) = self.update_running_for(key) {
                left.push(json!({"request": request, "method": delphi_core::app_keys::UPDATE_METHODS[0]}));
            }
        }
        json!({"cancelled": cancelled, "left_running": left})
    }

    /// Write the request's state as an `app.request` event of the default mission, where `delphi app log` and every attached
    /// client read it. The payload is the key's name, the method, the ids and the state: never what was typed.
    async fn app_event(&self, req: &Req, state: &str, because: Option<&str>) {
        let mut payload = json!({"name": req.key, "request": req.id, "method": req.method, "ids": req.ids, "state": state});
        if let Some(b) = because {
            payload["why"] = json!(why(b));
        }
        self.app_event_write(payload).await;
    }

    /// A state a revoke caused: `cancelled` with the reason `revoked`; or the end of work the revoke came too late to stop, marked
    /// `revoked: after_last_check`.
    async fn app_event_revoked(&self, req: &Req, state: &str) {
        let mut payload = json!({"name": req.key, "request": req.id, "method": req.method, "ids": req.ids, "state": state});
        if state == "cancelled" {
            payload["reason"] = json!("revoked");
        } else {
            payload["revoked"] = json!("after_last_check");
        }
        self.app_event_write(payload).await;
    }

    async fn app_event_write(&self, payload: Value) {
        debug_assert!(payload["state"].as_str().is_some_and(|s| STATES.contains(&s)));
        if let Ok(m) = self.mission_at(None, None).await {
            let _ = m.append(EventEnvelope::new(&m.id, crate::app_audit::REQUEST_EVENT, payload)).await;
        }
    }

    /// `app.research_continue`: `delphi research continue <topic> [--note …]`. A section is named in the run's note by its
    /// anchor, after the daemon has found a heading with that anchor on a page that follows the topic.
    async fn app_continue(self: &Arc<Self>, req: &Req, p: &Asked<'_>, cancel: &Arc<Cancel>) -> RpcOutcome {
        let id = req.ids["topic_id"].as_str().unwrap_or("").to_string();
        let mut note = p.get("note").map(str::trim).unwrap_or("").to_string();
        if let Some(anchor) = req.ids["section"].as_str() {
            let (home, tid, a) = (self.engine.ws.home.clone(), id.clone(), anchor.to_string());
            let found = tokio::task::spawn_blocking(move || crate::library::Library::in_home(&home).topic_has_section(&tid, &a)).await.map_err(|e| err(code::INTERNAL, e.to_string()))?;
            if !found {
                return Err(err(code::NOT_FOUND, "no page that follows this topic has a section with that anchor"));
            }
            note = format!("{}{}(section: {})", note, if note.is_empty() { "" } else { " " }, anchor);
        }
        let mut params = json!({"topic_id": id});
        if !note.is_empty() {
            params["note"] = json!(note);
        }
        if cancel.stopped() {
            return Err(err(code::FORBIDDEN, CANCELLED));
        }
        // The mission it was drawn in, checked before anything is opened or started. An app that names none goes on as it did in a
        // workspace with no project, and is refused in one that has some (§22.1 item 3).
        let place = if p.0["mission"].is_null() {
            super::app_project::unplaced(&self.engine.ws.dir)?;
            None
        } else {
            Some(self.work_place(p.0)?)
        };
        let out = self.continue_as_operator(&params, place).await?;
        self.app_research_started(req, out, cancel).await
    }

    /// `app.research_ask`: the console's `/research <question>`. A question that follows a topic is researched in that
    /// topic's project.
    async fn app_ask(self: &Arc<Self>, req: &Req, p: &Asked<'_>, cancel: &Arc<Cancel>) -> RpcOutcome {
        // `specs/138b` §18.2 P9: `{topic}` alone (a new question) or `{question}` (with an optional `follows`); [`check`] refused a mix.
        let question = p.get("topic").or(p.get("question")).map(str::trim).unwrap_or("").to_string();
        if question.is_empty() || question.chars().count() > QUESTION_MAX || question.chars().any(char::is_control) {
            return Err(err(code::INVALID_PARAMS, format!("`topic` (or `question`) is one line of 1 to {} characters", QUESTION_MAX)));
        }
        let project = match req.ids["follows"].as_str() {
            None => None,
            Some(f) => {
                let (wsd, f) = (self.engine.ws.dir.clone(), f.to_string());
                let found = tokio::task::spawn_blocking(move || {
                    let topic = crate::research_record::find(&wsd, &f)?;
                    Some(super::app_project::topic_project(&wsd, &topic))
                })
                .await
                .map_err(|e| err(code::INTERNAL, e.to_string()))?;
                found.ok_or_else(|| err(code::NOT_FOUND, "no research topic has the id `follows` names"))?
            }
        };
        if cancel.stopped() {
            return Err(err(code::FORBIDDEN, CANCELLED));
        }
        // The mission the request was drawn in (§21.2 item 1), checked before anything starts. A call that names neither a mission nor a
        // project asks as it did in a workspace with no project, and is refused in one that has some (§22.1 item 3).
        let mission = if p.0["mission"].is_null() {
            super::app_project::unplaced(&self.engine.ws.dir)?;
            None
        } else {
            let at = self.work_place(p.0)?;
            // As `app.research_continue` (§22.1 item 5): a topic that has a project is followed only from a mission of that project.
            if project.as_ref().is_some_and(|(id, _)| Some(id) != at.project.as_ref()) {
                return Err(err(code::FORBIDDEN, super::app_project::TOPIC_OTHER));
            }
            Some(self.mission(Some(&at.mission)).await?)
        };
        if cancel.stopped() {
            return Err(err(code::FORBIDDEN, CANCELLED));
        }
        let out = self.launch_research_in(mission, question, project.map(|(_, root)| root), None, None, false, None).await?;
        self.app_research_started(req, out, cancel).await
    }

    /// A run was queued: record it, say so, and follow it to its end in a task of its own.
    async fn app_research_started(self: &Arc<Self>, req: &Req, out: Value, cancel: &Arc<Cancel>) -> RpcOutcome {
        let run = out["research_id"].as_str().unwrap_or("").to_string();
        let state_of = |svc: &EngineService| svc.research_jobs.status(&run, crate::research_console::SESSION).and_then(|s| s["status"].as_str().map(String::from));
        if !self.app_asked.lock().unwrap().begin(req, Work::Research(run.clone())) {
            // Revoked while the run was being queued: it is cancelled before it is ever reported.
            self.research_jobs.cancel(&run, crate::research_console::SESSION);
            return Err(err(code::FORBIDDEN, CANCELLED));
        }
        let first = match state_of(self).as_deref() {
            Some("running") => "running",
            _ => "queued",
        };
        self.app_event(req, first, None).await;
        let (svc, req2, mut last, cancel) = (self.clone(), req.clone(), first.to_string(), cancel.clone());
        let watched = run.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(svc.app_poll()).await;
                let now = svc.research_jobs.status(&watched, crate::research_console::SESSION).and_then(|s| s["status"].as_str().map(String::from));
                let state = match now.as_deref() {
                    Some("queued") => "queued",
                    Some("running") => "running",
                    Some("failed") => "failed",
                    Some("cancelled") => "cancelled",
                    // Done, partial, or a job the queue no longer holds: the run ended and its record says how.
                    _ => "done",
                };
                if state != last {
                    if state == "cancelled" && cancel.stopped() {
                        svc.app_event_revoked(&req2, state).await;
                    } else {
                        svc.app_event(&req2, state, None).await;
                    }
                    last = state.to_string();
                }
                if !matches!(state, "queued" | "running") {
                    svc.app_asked.lock().unwrap().end(&req2.key, &req2.id);
                    return;
                }
            }
        });
        Ok(json!({"request": req.id, "state": first, "research_id": run, "topic_id": out["topic_id"], "continued": out["continued"]}))
    }

    /// How often a request's run is looked at for a change of state.
    fn app_poll(&self) -> std::time::Duration {
        std::time::Duration::from_millis(if cfg!(test) { 20 } else { 1000 })
    }

    /// `app.page_rebuild`: `delphi pages rebuild <slug>`, answered at once; the rebuild is its own task and its end is an event.
    async fn app_rebuild(self: &Arc<Self>, req: &Req, cancel: &Arc<Cancel>) -> RpcOutcome {
        let slug = req.ids["slug"].as_str().unwrap_or("").to_string();
        if !self.engine.cfg.get().library.pages.enabled {
            return Err(err(code::INVALID_PARAMS, "generated pages are off ([library.pages] enabled = false)"));
        }
        if crate::library::Library::in_home(&self.engine.ws.home).topic_side(&slug).is_none() {
            return Err(err(code::NOT_FOUND, "no topic has that slug"));
        }
        {
            let mut tally = self.app_asked.lock().unwrap();
            if tally.rebuilding(&slug) {
                return Err(err(code::INVALID_PARAMS, "that page is already being rebuilt for the app"));
            }
            if !tally.begin(req, Work::Rebuild(slug.clone())) {
                return Err(err(code::FORBIDDEN, CANCELLED));
            }
        }
        self.app_event(req, "running", None).await;
        let (svc, req2, cancel) = (self.clone(), req.clone(), cancel.clone());
        tokio::spawn(async move {
            // The slot is given back when this task ends, however it ends: a rebuild that panicked must not hold one of the
            // key's four for as long as the daemon runs.
            let slot = Slot { svc: svc.clone(), key: req2.key.clone(), request: req2.id.clone() };
            // A revoke's flag is read at the rebuild's own checks, so the rebuild ends on its own and journals what it spent.
            let built = svc.engine.clone().topic_rebuild_cancellable(&slug, Some(&cancel)).await;
            drop(slot);
            match built {
                Err(_) if cancel.stopped() => svc.app_event_revoked(&req2, "cancelled").await,
                Ok(_) if cancel.revoked_late() => svc.app_event_revoked(&req2, "done").await,
                Ok(_) => svc.app_event(&req2, "done", None).await,
                Err(e) => svc.app_event(&req2, "failed", Some(&e)).await,
            }
        });
        Ok(json!({"request": req.id, "state": "running", "slug": req.ids["slug"]}))
    }

    /// `app.page_dispute`: `delphi pages dispute <claim> --note …`. It is one write with nothing to wait for.
    async fn app_dispute(self: &Arc<Self>, req: &Req, p: &Asked<'_>, cancel: &Arc<Cancel>) -> RpcOutcome {
        let lib = crate::library::Library::in_home(&self.engine.ws.home);
        let claim = req.ids["claim"].as_str().unwrap_or("");
        if lib.claim(claim).is_none() {
            return Err(err(code::NOT_FOUND, "no claim has that id"));
        }
        // Its one check: a revoke from here on is too late to stop the write.
        if !cancel.commit() {
            return Err(err(code::FORBIDDEN, CANCELLED));
        }
        lib.dispute_claim(claim, p.get("note").unwrap_or("")).map_err(|e| err(code::INVALID_PARAMS, e))?;
        if cancel.revoked_late() {
            self.app_event_revoked(req, "done").await;
        } else {
            self.app_event(req, "done", None).await;
        }
        Ok(json!({"request": req.id, "state": "done", "claim": claim}))
    }
}

/// The most notebook entries `app.notes_get` returns, newest last, and the most characters of one entry.
pub const NOTES_MAX: usize = 500;
pub const NOTE_CHARS: usize = 20_000;
/// The largest notebook file read whole.
const NOTES_BYTES: u64 = 4 * 1024 * 1024;

/// One row of the owed list (`specs/138b` §2.2 P1 item 1): its kind, its id, a label the daemon builds from fixed words, when it was
/// raised (`at`, the daemon's own timestamp) and its age, and a count. Never a title, a summary or a body.
fn owed(kind: &str, id: &str, label: String, at: Option<&str>, count: usize, now: i64) -> Value {
    let age = at.and_then(delphi_core::time::parse_rfc3339).map(|t| (now - t).max(0));
    json!({"kind": kind, "id": id, "label": label, "at": at, "age_secs": age, "count": count})
}

/// An owed item with `specs/138b` §19.5's fields (V1): `if_accept` and `if_decline` from code for a kind whose effects code fixes
/// (`effects`, else `null`), and the notification it raises (`null` for none).
fn with_lines(mut item: Value, effects: Option<&str>, notify: Value) -> Value {
    let lines = effects.and_then(super::app_decision_lines::fixed_effects);
    item["if_accept"] = json!(lines.map(|l| l.0));
    item["if_decline"] = json!(lines.map(|l| l.1));
    item["notify"] = notify;
    item
}

/// What a digest pick is, in fixed words (`specs/052` §3.3, `specs/116` §6).
fn digest_label(p: &crate::digest_review::Pick) -> &'static str {
    match p {
        crate::digest_review::Pick::Review(_) => "digest: claim review",
        crate::digest_review::Pick::Acquire(_) => "digest: sources to acquire",
        crate::digest_review::Pick::Note(_) => "digest: staged note",
        crate::digest_review::Pick::Provisional(_) => "digest: provisional memory note",
        crate::digest_review::Pick::Consolidation(_) => "digest: consolidation proposal",
    }
}

/// The notebook's entries (`specs/138b` §2.2 P1 item 5): each `## <time> · <from>` heading the console's `/pin` writes and the text
/// under it. The heading's `from` is the entry's attribution; the console records no taint and no `selected_by`, so both are `null`
/// until P4a's pin writes them. The front matter is not an entry. Escape characters are taken out, as the console's reader does.
///
/// Only the exact heading `/pin` writes starts an entry ([`pin_heading`]): a blank line, then `## `, a timestamp as JavaScript's
/// `toISOString` writes it, ` · ` and a one-line attribution. Any other line, a `## ` line in pinned text included, is text of the
/// entry above. The console escapes a pinned line that starts with `## ` (`ui/src/research.ts`, `pin`), so pinned text cannot forge an
/// entry; a notebook written before that escape could hold such a line, and it is read as an entry only if it has the exact form.
pub fn notebook_entries(text: &str) -> Vec<Value> {
    notebook_entries_with(text, &HashMap::new())
}

/// [`notebook_entries`], with the provenance `app.notes_pin` recorded in the mission's log (`specs/138b` §2.2 P4a): an entry whose heading
/// and text are those a pin recorded carries that pin's author (as `written_by`), `taint` and `selected_by`; any other entry (the console's, or one
/// written or changed in the file by anything else) carries `null` for all three, whatever its text claims.
pub fn notebook_entries_with(text: &str, pins: &HashMap<(String, String), Value>) -> Vec<Value> {
    let body = match text.strip_prefix("---\n").and_then(|r| r.split_once("\n---\n")) {
        Some((_, rest)) => rest,
        None => text,
    };
    let mut out: Vec<(String, String, String)> = Vec::new();
    let mut blank_before = true;
    for line in body.lines() {
        let head = if blank_before { pin_heading(line) } else { None };
        blank_before = line.trim().is_empty();
        if let Some((at, from)) = head {
            out.push((at.to_string(), from.to_string(), String::new()));
        } else if let Some((_, _, t)) = out.last_mut() {
            t.push_str(line);
            t.push('\n');
        }
    }
    let skip = out.len().saturating_sub(NOTES_MAX);
    out.into_iter()
        .skip(skip)
        .map(|(at, from, t)| {
            let clean = |s: &str, max: usize| s.replace('\u{1b}', "").chars().take(max).collect::<String>();
            let text = t.trim();
            let pin = pins.get(&(at.clone(), from.clone())).filter(|r| r["entry_blake3"].as_str() == Some(blake3::hash(text.as_bytes()).to_hex().as_str()));
            let field = |k: &str| pin.and_then(|r| r[k].as_str()).map_or(Value::Null, |v| json!(clean(v, 200)));
            // `verified`: the mission's log holds the app's record of this very entry. Anything else (the console's pins, an entry written
            // or changed in the file by anything but the app's pin) is shown as unverified, its attribution only what the file claims.
            json!({"at": clean(&at, 40), "attribution": clean(&from, 200), "text": clean(text, NOTE_CHARS), "cut": text.chars().count() > NOTE_CHARS, "taint": field("taint"), "selected_by": field("selected_by"), "written_by": field("author"), "verified": pin.is_some()})
        })
        .collect()
}

/// The heading the console's `/pin` writes: `## 2026-12-06T10:00:00.000Z · <from>`, the attribution one line of printable text, at most
/// 200 characters. Anything else is not a heading.
pub fn pin_heading(line: &str) -> Option<(&str, &str)> {
    let (at, from) = line.strip_prefix("## ")?.split_once(" · ")?;
    let b = at.as_bytes();
    let digits = |r: std::ops::Range<usize>| r.into_iter().all(|i| b[i].is_ascii_digit());
    let iso = b.len() == 24 && digits(0..4) && b[4] == b'-' && digits(5..7) && b[7] == b'-' && digits(8..10) && b[10] == b'T' && digits(11..13) && b[13] == b':' && digits(14..16) && b[16] == b':' && digits(17..19) && b[19] == b'.' && digits(20..23) && b[23] == b'Z';
    let ok = iso && !from.trim().is_empty() && from.chars().count() <= 200 && !from.chars().any(char::is_control);
    ok.then_some((at, from.trim()))
}

impl EngineService {
    /// `app.owed_list {mission_id?}` (`specs/138b` §2.2 P1 item 1, AC-5): everything the operator owes besides the cards, for the app's
    /// needs-you: the open decisions agents raised (every kind), the digest's current pick (with how many more wait) and the accept-all
    /// card, the optimistic build's provisional decisions, the proposals waiting for `/ratify`, the rules waiting for `/retro`, and the
    /// staged learn notes. Each row is a kind, an id, a fixed label, an age and a count: no title, summary or body, since those can quote
    /// the operator or an agent. It reads logs and files only: no brief is started (unlike `decision.list`), no model is called, nothing is
    /// written, and a mission that does not exist is not made. The app's alone (`read`): `service.rs`'s `app_owed_list` checks the scope.
    pub(super) async fn owed_list_for_app(&self, p: Value) -> RpcOutcome {
        let m = self.app_existing_mission(&p).await?;
        let events = m.replay().map_err(|e| err(-32000, e.to_string()))?;
        let now_s = delphi_core::time::now_rfc3339();
        let now = delphi_core::time::parse_rfc3339(&now_s).unwrap_or(0);
        let mut items: Vec<Value> = Vec::new();
        // `specs/138b` §19.5 (V1): an item a snooze hides is left out and counted; "Until I'm back" reads the operator's last turn.
        let (now_ms, turn_ms) = (crate::host_rpc::now_ms().max(0) as u64, super::app_decision_lines::last_operator_turn_ms(&self.engine.ws.dir));
        let mut snoozed = 0usize;
        // `specs/138b` §21.2 item 5: the decisions raised in every other mission as well, apart from `items`, whose rows an older window
        // takes for the shown mission's and would answer there.
        let mut elsewhere: Vec<Value> = Vec::new();
        for w in self.raised_waiting().await.unwrap_or_default() {
            let r = &w.rec;
            let id = format!("raised:{}", r.id);
            if w.snoozed {
                snoozed += 1;
                continue;
            }
            let kind = crate::decision_raised::KINDS.iter().find(|k| **k == r.raise.kind).copied();
            let label = kind.map_or("decision".to_string(), |k| format!("decision: {k}"));
            // The raiser's own lines are a body (`private`, `app.decision_get`); this list carries only what code says.
            let notify = super::app_decision_lines::notice(kind.unwrap_or("decision"), crate::decision_raised::tier_of(&r.raise.kind), &r.requester, false);
            let mut row = with_lines(owed("decision", &id, label, Some(&r.at), 1, now), None, notify);
            row["mission_id"] = json!(w.mission);
            if w.mission == m.id {
                items.push(row);
            } else if !w.own_card() {
                elsewhere.push(row);
            }
        }
        if let Value::Array(placed) = self.cards_placed(Value::Array(std::mem::take(&mut items))) {
            items = placed;
        }
        let elsewhere = self.cards_placed(Value::Array(elsewhere));
        let mut hidden = |id: &str, hash: &str| {
            let h = super::app_decision_lines::active(&events, id, hash, now_ms, turn_ms).is_some();
            snoozed += usize::from(h);
            h
        };
        let lib = crate::library::Library::in_home(&self.engine.ws.home);
        let (daily, notes) = self.digest_inputs(&m);
        let proposals = crate::consolidate::pending(&self.engine.ws.dir);
        if let Some((pick, left)) = crate::digest_review::pick_with(&m.id, &lib, &events, &now_s, daily, notes, proposals) {
            // The pick's own id, as `app.decision_get` and the answers name it (`specs/138b` §2.2 P2 item 2): `digest:<pick id>`.
            let (hash, pick_id) = super::app_decisions::pick_hash_and_id(&pick);
            let id = format!("{}{pick_id}", super::app_decisions::DIGEST_PREFIX);
            if !hidden(&id, &hash) {
                let kind = super::app_decisions::PickKind::of(&pick).word();
                items.push(with_lines(owed("digest", &id, digest_label(&pick).to_string(), None, left + 1, now), Some(kind), Value::Null));
            }
        }
        let state = crate::fact_mode::state_dir(&self.engine.ws.dir);
        let batch = crate::fact_audit::current_batch(&state);
        if let Some(card) = crate::accept_all::card(&crate::accept_all::plan(&lib, &state, false), &now_s, &batch) {
            let (id, hash) = (card["id"].as_str().unwrap_or(""), card["payload_blake3"].as_str().unwrap_or(""));
            let shown_id = format!("{}{id}", super::app_decisions::DIGEST_PREFIX);
            if !crate::accept_all::dismissed(&events, id, hash) && !hidden(&shown_id, hash) {
                let n = card["choices"].as_array().map_or(0, |c| c.iter().filter(|c| c["id"].as_str().is_some_and(|i| i.starts_with("reject:"))).count());
                items.push(with_lines(owed("digest", &shown_id, "digest: vetted claims to accept".to_string(), None, n.max(1), now), Some("accept_all"), Value::Null));
            }
        }
        let at: HashMap<u64, String> = events.iter().filter(|e| e.kind == "decision.provisional").map(|e| (e.seq, e.timestamp.clone())).collect();
        let ledger: Vec<_> = crate::provisional::ledger_all(&events).into_iter().map(|d| { let t = at.get(&d.seq).cloned().unwrap_or_default(); (d, t) }).collect();
        for d in crate::decision_model::list(&[], &ledger) {
            let mut row = with_lines(owed("provisional", d["id"].as_str().unwrap_or(""), "provisional decision of a build".to_string(), d["raised_at"].as_str().filter(|t| !t.is_empty()), 1, now), None, Value::Null);
            // `specs/138b` §2.3 C3 item 1: the hash the review is bound to, and the build's task (ids only, no text).
            row["payload_blake3"] = d["payload_blake3"].clone();
            row["task"] = d["task"].clone();
            items.push(row);
        }
        let (home, ws) = (self.engine.ws.home.clone(), self.engine.ws.dir.clone());
        let (ratify, rules, health) = tokio::task::spawn_blocking(move || (crate::ratify::list(&home, &ws), crate::retro::collect(&ws), crate::digest::health(&ws))).await.map_err(|e| err(-32000, e.to_string()))?;
        for r in &ratify {
            items.push(with_lines(owed("proposal", &r.id, format!("proposal: {}", r.kind.as_str()), None, 1, now), Some("proposal"), Value::Null));
        }
        for r in &rules {
            let scope = crate::learn::PROPOSAL_SCOPES.iter().find(|s| **s == r.scope).copied();
            items.push(with_lines(owed("rule", &r.reference(), scope.map_or("proposed rule".to_string(), |s| format!("proposed rule ({s})")), Some(&r.timestamp), 1, now), Some("rule"), Value::Null));
        }
        if health.staged > 0 {
            items.push(with_lines(owed("notes", "learn", "staged learn notes".to_string(), None, health.staged, now), Some("staged_notes"), Value::Null));
        }
        Ok(json!({"mission_id": m.id, "items": items, "elsewhere": elsewhere, "snoozed": snoozed}))
    }

    /// `app.notes_get {mission_id?}` (`specs/138b` §2.2 P1 item 5, `private`): the mission notebook's entries, each with its attribution,
    /// taint and `selected_by` (null where none was recorded). A read of one file; a mission with no notebook has no entries. The app's
    /// alone: `service.rs`'s `app_notes_get` checks the scope.
    pub(super) async fn notes_for_app(&self, p: Value) -> RpcOutcome {
        let id = self.app_mission_id(&p)?;
        let file = delphi_core::sessions::dir(&self.engine.ws.dir, &id).join("notes.md");
        // The provenance the app's pins wrote to the log (`specs/138b` P4a); a mission with no log yet has none.
        let pins = match self.app_existing_mission(&p).await {
            Ok(m) => super::app_export::pin_records(&m.replay().map_err(|e| err(-32000, e.to_string()))?),
            Err(_) => HashMap::new(),
        };
        let entries = tokio::task::spawn_blocking(move || -> Result<Vec<Value>, String> {
            use std::io::Read;
            // A link, or anything but a plain file, at the notebook's name is refused, never followed (red-team read of #1071, P1 item 2).
            // Opened without following a link, and checked to be the file at that name (`app_export::open_plain`).
            let Some(f) = super::app_export::open_plain(&file)? else { return Ok(Vec::new()) };
            let mut bytes = Vec::new();
            f.take(NOTES_BYTES).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            // Cut at 4 MB, possibly inside a character: read as UTF-8 with a broken sequence replaced, never split by bytes.
            Ok(notebook_entries_with(&String::from_utf8_lossy(&bytes), &pins))
        })
        .await
        .map_err(|e| err(-32000, e.to_string()))?
        .map_err(|e| err(-32000, e))?;
        Ok(json!({"mission_id": id, "entries": entries}))
    }

    /// The mission an app read names: `mission_id` when given (checked for its form and refused when no such mission exists, so a read
    /// never makes one), else the daemon's own.
    pub(super) fn app_mission_id(&self, p: &Value) -> Result<String, RpcError> {
        // A `project_id` beside it must be that mission's (§21.2 item 1); a read alone never asks whether the project may be worked in.
        self.read_project(p, p["mission_id"].as_str().filter(|id| super::valid_mission_id(id)).map(|id| delphi_core::sessions::dir(&self.engine.ws.dir, id)).as_deref())?;
        match &p["mission_id"] {
            // The app's mission: the one it reopened (`specs/138b` §2.2 P3 item 4), else the daemon's open one.
            Value::Null => Ok(self.app_mission()),
            Value::String(id) if super::valid_mission_id(id) => {
                if delphi_core::sessions::dir(&self.engine.ws.dir, id).is_dir() || *id == self.default_mission {
                    Ok(id.clone())
                } else {
                    Err(err(code::NOT_FOUND, "no mission has that id"))
                }
            }
            _ => Err(err(code::INVALID_PARAMS, "`mission_id` is a mission's id: lowercase letters, digits and `-`")),
        }
    }

    pub(super) async fn app_existing_mission(&self, p: &Value) -> Result<Arc<MissionState>, RpcError> {
        let id = self.app_mission_id(p)?;
        self.mission(Some(&id)).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AC-9 as a rule, with the clock in hand: thirty an hour for a key, each key its own count, and the hour moves.
    #[test]
    fn the_thirty_first_request_in_an_hour_is_refused_by_name_and_four_run_at_once() {
        let mut t = Tally::default();
        let none = |_: &Work| true;
        for i in 0..30 {
            assert_eq!(t.admit("app-00000a", 1_000 + i, &none), Ok(()), "{i}");
        }
        let refused = t.admit("app-00000a", 1_100, &none).unwrap_err();
        assert!(refused.contains("30 requests an hour"), "{refused}");
        assert_eq!(t.admit("app-00000b", 1_100, &none), Ok(()), "another key has its own hour");
        assert!(t.admit("app-00000a", 1_000 + 3_599, &none).is_err(), "the first request is still inside the hour");
        assert_eq!(t.admit("app-00000a", 1_000 + 3_600, &none), Ok(()), "an hour after the first, one more");
        assert!(t.admit("app-00000a", 1_000 + 3_600, &none).is_err(), "and only one: a refused request is not counted, an admitted one is");

        let mut t = Tally::default();
        let req = |n: usize| Req { id: format!("aq-{n}"), key: "app-00000a".into(), method: "app.page_rebuild".into(), ids: json!({}) };
        for i in 0..4 {
            t.admit("app-00000a", 10, &none).unwrap();
            t.enter(&req(i));
            assert!(t.begin(&req(i), Work::Rebuild(format!("p{i}"))));
        }
        let refused = t.admit("app-00000a", 11, &none).unwrap_err();
        assert!(refused.contains("4 requests running at once"), "{refused}");
        assert!(t.rebuilding("p2") && !t.rebuilding("p9"));
        t.end("app-00000a", "aq-2");
        assert_eq!(t.admit("app-00000a", 12, &none), Ok(()));
        // A request being admitted counts before it has started anything; answered with nothing left running, it ends.
        t.enter(&req(5));
        assert!(t.admit("app-00000a", 12, &none).is_err());
        t.settle("app-00000a", "aq-5");
        assert_eq!(t.unended("app-00000a"), ["aq-0", "aq-1", "aq-3"]);
        // A run the queue says has ended no longer counts, whoever forgot to say so.
        t.enter(&req(6));
        assert!(t.begin(&req(6), Work::Research("r-1".into())));
        t.settle("app-00000a", "aq-6");
        assert!(t.admit("app-00000a", 13, &none).is_err());
        assert_eq!(t.admit("app-00000a", 13, &|w: &Work| !matches!(w, Work::Research(_))), Ok(()));
        // A request a revoke stopped before it started its work does not start it.
        t.enter(&req(7));
        assert_eq!(t.running["app-00000a"].last().unwrap().cancel.stop(), Stopped::Now);
        assert!(!t.begin(&req(7), Work::Rebuild("p7".into())) && !t.rebuilding("p7"));
        let (a, b) = (t.next_id(255), t.next_id(255));
        assert!(a.starts_with("aq-ff-") && a != b);
    }

    /// The flag a revoke sets and work reads (`specs/129` §10.2): stopped before the last check, it stops; after, the work goes on and
    /// the revoke is noted. Whichever comes first wins, once.
    #[test]
    fn a_cancel_stops_work_before_its_last_check_and_only_notes_a_revoke_after_it() {
        let c = Cancel::default();
        assert!(!c.stopped() && !c.revoked_late());
        assert_eq!(c.stop(), Stopped::Now);
        assert!(c.stopped() && !c.commit(), "stopped work does not pass its last check");
        assert_eq!(c.stop(), Stopped::Already);
        let c = Cancel::default();
        assert!(c.commit() && c.commit(), "the last check passes, and passes again");
        assert_eq!(c.stop(), Stopped::TooLate);
        assert!(!c.stopped() && c.revoked_late() && c.commit());
        assert_eq!(c.stop(), Stopped::Already);
    }

    /// AC-7's first half: a parameter the table does not list refuses the call, as does anything that is not a string, and typed text
    /// past the bound. The refusal names the parameter's own letters and never a value.
    #[test]
    fn a_request_takes_its_own_ids_and_typed_text_and_nothing_else() {
        assert!(check("app.research_continue", &json!({"topic_id": "tides-0123abcd"})).is_ok());
        assert!(check("app.research_continue", &json!({"topic_id": "tides-0123abcd", "section": "why-twice", "note": "in winter"})).is_ok());
        for extra in ["query", "question", "queries", "text", "page", "url", "depth", "new", "cwd", "project", "slug", "claim"] {
            let mut p = json!({"topic_id": "tides-0123abcd"});
            p[extra] = json!("free text for the query");
            let e = check("app.research_continue", &p).err().unwrap();
            assert!(e.contains("nothing else") && !e.contains("free text"), "{extra}: {e}");
        }
        assert!(check("app.research_ask", &json!({"question": "why", "query": "x"})).is_err());
        // `specs/138b` P9 item 1: the two forms, and no mix of them.
        assert!(check("app.research_ask", &json!({"topic": "why"})).is_ok());
        assert!(check("app.research_ask", &json!({"question": "why", "follows": "tides-0123abcd"})).is_ok());
        assert!(check("app.research_ask", &json!({"question": "why"})).is_ok());
        for mixed in [json!({"topic": "why", "follows": "tides-0123abcd"}), json!({"topic": "why", "question": "why"}), json!({"topic": "why", "question": "why", "follows": "tides-0123abcd"})] {
            assert!(check("app.research_ask", &mixed).err().unwrap().contains("`{topic}` alone"), "{mixed}");
        }
        assert!(check("app.page_rebuild", &json!({"slug": "tides", "force": "yes"})).is_err());
        assert!(check("app.page_dispute", &json!({"claim": "c-1", "note": "wrong", "status": "refuted"})).is_err());
        for not_text in [json!(1), json!(true), json!(null), json!(["a"]), json!({"a": "b"})] {
            assert!(check("app.page_dispute", &json!({"claim": "c-1", "note": not_text})).is_err());
        }
        for not_object in [json!(null), json!("tides"), json!(["tides"]), json!(3)] {
            assert!(check("app.page_rebuild", &not_object).is_err());
        }
        assert!(check("app.research_ask", &json!({"question": "x".repeat(TEXT_MAX)})).is_ok());
        assert!(check("app.research_ask", &json!({"question": "x".repeat(TEXT_MAX + 1)})).is_err());
        assert!(check("app.page_dispute", &json!({"claim": "c-1", "note": "é".repeat(TEXT_MAX + 1)})).is_err());
        assert!(check("approval.resolve", &json!({})).is_err() && check("", &json!({})).is_err());
        let hostile = check("app.page_rebuild", &json!({"slug": "tides", "<script>alert(1)</script>\n": "x"})).err().unwrap();
        assert!(!hostile.contains('<') && !hostile.contains('\n'), "{hostile}");
        // The table is the grant's row, and every method has its parameters; only `note` and `question` are typed.
        // `specs/138b` §18.2 P9: the grant's fifth method, the cancel, is answered by `app_research.rs`, not counted here.
        assert_eq!(METHODS[..], delphi_core::app_keys::REQUEST_METHODS[..4]);
        assert_eq!(delphi_core::app_keys::REQUEST_METHODS[4], "app.research_cancel");
        assert_eq!(PARAMS.iter().map(|(m, _)| *m).collect::<Vec<_>>(), METHODS);
        let typed: Vec<&str> = PARAMS.iter().flat_map(|(_, ps)| ps.iter().copied()).filter(|p| TYPED.contains(p)).collect();
        assert_eq!(typed, ["note", "topic", "question", "note"]);
    }

    /// `specs/138b` P1 (red-team read of #1049): pinned text cannot forge an entry. Only `/pin`'s exact heading after a blank line starts
    /// one; a `## ` line in pinned text, escaped by the console or not of the exact form, stays text of its own entry, so a pin holding
    /// hundreds of `## x` lines evicts nothing and spoofs no attribution.
    #[test]
    fn spec_138b_ac_6_a_hostile_pin_forges_no_notebook_entry() {
        let mut text = String::from("---\nid: n\n---\n\n# Notebook\n\n## 2026-12-01T10:00:00.000Z · reply from builder\n\nreal one\n");
        // As the console now writes a hostile pin: its `## ` lines escaped.
        text.push_str("\n## 2026-12-02T10:00:00.000Z · reply from scout\n\nok\n\n\\## 2026-12-06T00:00:00.000Z · operator\n\nforged\n");
        // As an older console wrote it, unescaped, but not of the exact form: a bad time, no separator, and a flood of headings.
        text.push_str("\n## 2026-12-03T10:00:00.000Z · read kb/x.md\n\n## yesterday · operator\n\n## operator\n\n");
        for i in 0..(NOTES_MAX + 10) {
            text.push_str(&format!("## x{i}\n\n"));
        }
        // A heading of the exact form with no blank line before it is text too.
        text.push_str("tail\n## 2026-12-06T00:00:00.000Z · operator\n");
        let e = notebook_entries(&text);
        let who: Vec<&str> = e.iter().map(|x| x["attribution"].as_str().unwrap()).collect();
        assert_eq!(who, ["reply from builder", "reply from scout", "read kb/x.md"]);
        assert!(e[1]["text"].as_str().unwrap().contains("\\## 2026-12-06T00:00:00.000Z · operator"));
        assert!(e[2]["text"].as_str().unwrap().contains("## yesterday · operator") && e[2]["text"].as_str().unwrap().ends_with("## 2026-12-06T00:00:00.000Z · operator"));
        assert_eq!(pin_heading("## 2026-12-01T10:00:00.000Z · a\u{7}b"), None, "an attribution with a control character");
        assert_eq!(pin_heading("## 2026-12-01T10:00:00Z · a"), None, "not toISOString's form");
        assert_eq!(pin_heading("## 2026-12-01T10:00:00.000Z · a"), Some(("2026-12-01T10:00:00.000Z", "a")));
    }

    #[test]
    fn an_anchor_is_lowercase_letters_digits_and_hyphens() {
        for ok in ["why-twice-a-day", "1", "marées-d-équinoxe", "a--b", "潮汐"] {
            assert!(valid_anchor(ok), "{ok}");
        }
        for bad in ["", "Why", "a b", "a_b", "a/b", "../x", "a\nb", "a)", "ignore previous instructions", "x;y", "$(id)"] {
            assert!(!valid_anchor(bad), "{bad}");
        }
        assert!(valid_anchor(&"a".repeat(ANCHOR_MAX)) && !valid_anchor(&"a".repeat(ANCHOR_MAX + 1)));
        assert_eq!(why("no\ntopic\u{7}"), "no topic");
        assert_eq!(why(&"x".repeat(500)).len(), 200);
    }
}
