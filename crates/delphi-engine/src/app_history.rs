//! The History timeline in the desktop app (`specs/138b` §19.7, amendment 138b-A8; slice V5).
//!
//! `app.history_timeline {zoom, before?, limit?, project_id?}` (`read`, no seat, no nonce) returns the workspace's **milestones**: the events of its
//! missions and host sessions that mark the project's evolution, each with its kind, its time, its chapter (the mission or host session
//! it belongs to) and a title. The title is a fixed phrase of this module chosen by the event's kind (and, for a merge's outcome or a
//! Council's venue, by a closed word of the record); no event's body, no agent's text and nothing the operator typed is ever copied
//! into the reply (§19.7 item 2, AC-31). A research run's topic, a decision's note, a setting's quote and a Council's question stay in
//! their records: they are the `private` grant's to show, through `history.view`, or nobody's.
//!
//! With `project_id` (§21.2 item 6, slice A10-S4) the chapters are that project's and those with no project, each saying which, and no
//! other project's: nor one whose project cannot be read, which is not the same as having none.
//!
//! It is a read (§2.1 rule 5, §19.10 item 3): it reads the event logs and starts and writes nothing, `app.request` included.
//!
//! `zoom` is `day`, `week` or `month`. The app groups the milestones into periods of that size in local time; the daemon checks the
//! word and takes from it the page size when `limit` is not given (100, 250, 500). `before` (RFC 3339) pages back: only milestones
//! strictly older are returned, newest first, and `next_before` names where the next page starts.

use super::{err, EngineService};
use delphi_core::event::EventEnvelope;
use delphi_core::proto::code;
use delphi_core::server::RpcOutcome;
use crate::scope::{stamp_unread, stamped_project, ProjectId};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

/// The most milestones one page returns.
pub const LIMIT_MAX: u64 = 500;
/// The most missions and host sessions read, the most recently active first.
pub const CHAPTERS_MAX: usize = 200;

/// The page size for a zoom word, or `None` for a word that is not one.
pub fn default_limit(zoom: &str) -> Option<u64> {
    match zoom {
        "day" => Some(100),
        "week" => Some(250),
        "month" => Some(500),
        _ => None,
    }
}

/// A milestone's kind and its fixed title, for an event that is one; `None` for every other event. Every title is this function's own
/// words: the only parts of a payload it reads are closed words (an outcome, a resolution, a venue), and none of them is copied out.
pub fn milestone_of(e: &EventEnvelope) -> Option<(&'static str, &'static str)> {
    let word = |k: &str| e.payload[k].as_str().unwrap_or("");
    match e.kind.as_str() {
        "merge.approved" => Some(("merge", if word("mode") == "pr" { "Pull request approved" } else { "Merge approved" })),
        "build.merge_finished" => match word("outcome") {
            "merged" => Some(("merge", "Build merged")),
            "pr_opened" => Some(("pull_request", "Pull request opened")),
            _ => None,
        },
        "council.verdict" => Some(("council_ruling", if word("venue") == "panel" { "Panel ruled" } else { "Council ruled" })),
        "decision.resolved" => Some(("decision_answered", "Decision answered")),
        "learn.proposal_resolved" if e.payload["resolution"] == "accepted" => Some(("lesson_accepted", "Lesson accepted")),
        "research.finished" => Some(("research_completed", "Research completed")),
        "ratify.applied" => Some(("ratified", "Change ratified")),
        _ => None,
    }
}

/// One milestone as read from a log: its time (Unix seconds), its sequence number, its kind, its title and its task id.
type Row = (i64, u64, &'static str, &'static str, Option<String>);
/// A milestone with its chapter: time, sequence number, chapter id, kind, title and task id.
type Placed = (i64, u64, String, &'static str, &'static str, Option<String>);

/// A task id as the daemon makes one (`t_` and digits), or `None`: nothing else of an envelope's task field is sent.
fn task_id(e: &EventEnvelope) -> Option<&str> {
    e.task_id.as_deref().filter(|t| t.strip_prefix("t_").is_some_and(|d| (1..=12).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit())))
}

/// One chapter's milestones and its first and last event times (Unix seconds), from its event log.
fn chapter_of(dir: &Path) -> (Vec<Row>, Option<i64>, Option<i64>) {
    // The log's own read-only replay; a log it refuses (a gap, another schema) gives this chapter no milestone rather than a guess.
    let Ok(events) = delphi_core::log::replay(dir) else { return (Vec::new(), None, None) };
    let times: Vec<i64> = events.iter().filter_map(|e| delphi_core::time::parse_rfc3339(&e.timestamp)).collect();
    let rows = events
        .iter()
        .filter_map(|e| {
            let (kind, title) = milestone_of(e)?;
            let at = delphi_core::time::parse_rfc3339(&e.timestamp)?;
            Some((at, e.seq, kind, title, task_id(e).map(String::from)))
        })
        .collect();
    (rows, times.iter().min().copied(), times.iter().max().copied())
}

fn at_text(secs: i64) -> String {
    delphi_core::time::format_unix_millis(secs, 0)
}

/// The timeline of the workspace at `ws`: the reply of `app.history_timeline` for already-checked parameters. `current` is the app's
/// mission, if one is asked for, and `open` the missions this daemon holds open. `project`: only its chapters and those of none.
pub fn timeline(ws: &Path, zoom: &str, before: Option<i64>, limit: u64, current: Option<&str>, open: &[String], project: Option<&ProjectId>) -> Value {
    let mut of: BTreeMap<String, Option<ProjectId>> = BTreeMap::new();
    let mut dirs: Vec<(String, std::path::PathBuf, Option<std::time::SystemTime>)> = delphi_core::sessions::dirs(ws)
        .into_iter()
        .filter(|(id, _)| super::valid_mission_id(id))
        .filter(|(id, dir)| {
            let Some(asked) = project else { return true };
            let stamped = stamped_project(dir);
            let shown = stamped.as_ref().map_or_else(|| !stamp_unread(dir), |p| p == asked);
            of.insert(id.clone(), stamped);
            shown
        })
        .map(|(id, dir)| {
            let newest = std::fs::read_dir(dir.join("events")).ok().and_then(|r| r.flatten().filter_map(|e| e.metadata().and_then(|m| m.modified()).ok()).max());
            (id, dir, newest)
        })
        .collect();
    dirs.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| b.0.cmp(&a.0)));
    dirs.truncate(CHAPTERS_MAX);
    let mut all: Vec<Placed> = Vec::new();
    let mut chapters: Vec<(String, Option<i64>, Option<i64>)> = Vec::new();
    for (id, dir, _) in dirs {
        let (rows, first, last) = chapter_of(&dir);
        for (at, seq, kind, title, task) in rows {
            if before.is_none_or(|b| at < b) {
                all.push((at, seq, id.clone(), kind, title, task));
            }
        }
        chapters.push((id, first, last));
    }
    // Newest first; at one second, the later event of a log first, then by chapter id, so a page boundary is stable.
    all.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)).then_with(|| a.2.cmp(&b.2)));
    let more = all.len() as u64 > limit;
    // A page ends on a whole second, so the next page (strictly older than `next_before`) misses nothing: when the first milestone left
    // out shares the last shown one's second, that second moves to the next page whole, unless it would leave this page empty.
    let mut next_before = None;
    if more {
        let cut = all[limit as usize].0;
        all.truncate(limit as usize);
        let whole: Vec<_> = all.iter().filter(|r| r.0 != cut).cloned().collect();
        if all.last().map(|r| r.0) == Some(cut) && !whole.is_empty() {
            all = whole;
            next_before = Some(at_text(cut + 1));
        } else {
            next_before = all.last().map(|r| at_text(r.0));
        }
    }
    let used: std::collections::BTreeSet<&str> = all.iter().map(|r| r.2.as_str()).collect();
    let chapters: Vec<Value> = chapters
        .iter()
        .filter(|(id, _, _)| used.contains(id.as_str()) || current == Some(id.as_str()))
        .map(|(id, first, last)| {
            let mut row = json!({
                "id": id,
                "kind": if id.starts_with("host-") { "host_session" } else { "mission" },
                "started": first.map(at_text),
                "last": last.map(at_text),
                "current": current == Some(id.as_str()),
                "open": open.contains(id),
            });
            if project.is_some() {
                row["project_id"] = json!(of.get(id).and_then(|p| p.as_ref()).map(ProjectId::as_str));
            }
            row
        })
        .collect();
    let milestones: Vec<Value> = all
        .into_iter()
        .map(|(at, seq, chapter, kind, title, task)| json!({"kind": kind, "at": at_text(at), "chapter": chapter, "title": title, "seq": seq, "task_id": task}))
        .collect();
    json!({"zoom": zoom, "milestones": milestones, "chapters": chapters, "more": more, "next_before": next_before})
}

impl EngineService {
    /// `app.history_timeline {zoom, before?, limit?, mission_id?, project_id?}` (`read`): the workspace's milestones, newest first, with no body and no operator
    /// text. The app scope's alone; it writes nothing.
    pub(super) async fn history_timeline_for_app(&self, p: &Value) -> RpcOutcome {
        let Some(zoom) = p["zoom"].as_str().filter(|z| default_limit(z).is_some()).map(String::from) else {
            return Err(err(code::INVALID_PARAMS, "`zoom` is `day`, `week` or `month`"));
        };
        let before = match &p["before"] {
            Value::Null => None,
            Value::String(s) => Some(delphi_core::time::parse_rfc3339(s).ok_or_else(|| err(code::INVALID_PARAMS, "`before` is an RFC 3339 time"))?),
            _ => return Err(err(code::INVALID_PARAMS, "`before` is an RFC 3339 time")),
        };
        let limit = match &p["limit"] {
            Value::Null => default_limit(&zoom).unwrap_or(100),
            v => v.as_u64().filter(|n| (1..=LIMIT_MAX).contains(n)).ok_or_else(|| err(code::INVALID_PARAMS, "`limit` is a whole number from 1 to 500"))?,
        };
        let project = super::app_project::asked_project(p)?;
        let current = if self.listed_project(p)?.is_some() { None } else { Some(self.listing_mission(p).await?.id.clone()) };
        let open: Vec<String> = self.missions.lock().unwrap().keys().cloned().collect();
        let ws = self.engine.ws.dir.clone();
        tokio::task::spawn_blocking(move || timeline(&ws, &zoom, before, limit, current.as_deref(), &open, project.as_ref())).await.map_err(|e| err(-32000, e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{events_of, setup};
    use delphi_core::proto::Scope;
    use delphi_core::server::CallContext;
    use std::sync::Arc;

    const MARK_TOPIC: &str = "MARK-v5-operator-research-topic";
    const MARK_NOTE: &str = "MARK-v5-operator-decision-note";
    const MARK_BODY: &str = "MARK-v5-council-body";
    const MARK_PROMPT: &str = "MARK-v5-operator-prompt";

    fn ev(mission: &str, seq: u64, at: &str, kind: &str, payload: Value, task: Option<&str>) -> EventEnvelope {
        let mut e = EventEnvelope::new(mission, kind, payload);
        e.seq = seq;
        e.timestamp = at.into();
        e.task_id = task.map(String::from);
        e
    }

    /// A mission's log written as the engine's segments are, so its times are the test's.
    fn write_log(ws: &Path, mission: &str, events: &[EventEnvelope]) {
        let dir = delphi_core::sessions::dir(ws, mission).join("events");
        std::fs::create_dir_all(&dir).unwrap();
        let text: String = events.iter().map(|e| format!("{}\n", serde_json::to_string(e).unwrap())).collect();
        std::fs::write(dir.join("000001.jsonl"), text).unwrap();
    }

    /// Every milestone kind, each payload carrying a marker where an operator's or an agent's words would be, and events that are no
    /// milestone (a prompt, a refused merge, a rejected lesson).
    fn fixture(m: &str) -> Vec<EventEnvelope> {
        vec![
            ev(m, 1, "2026-12-01T09:00:00.000Z", "task.created", json!({"prompt": MARK_PROMPT}), Some("t_1")),
            ev(m, 2, "2026-12-01T10:00:00.000Z", "research.finished", json!({"topic": MARK_TOPIC, "by": "architect", "new": 3, "outcome": "done"}), None),
            ev(m, 3, "2026-12-02T10:00:00.000Z", "decision.resolved", json!({"id": "rd_1", "choice_id": "a", "note": MARK_NOTE, "by": "operator"}), None),
            ev(m, 4, "2026-12-03T10:00:00.000Z", "council.verdict", json!({"venue": "panel", "decision": MARK_BODY, "claims": [{"claim": MARK_BODY}]}), Some("t_2")),
            ev(m, 5, "2026-12-04T10:00:00.000Z", "merge.approved", json!({"sha": "MARKSHA0123", "mode": "merge"}), Some("t_3")),
            ev(m, 6, "2026-12-05T10:00:00.000Z", "build.merge_finished", json!({"outcome": "refused", "detail": MARK_BODY}), Some("t_3")),
            ev(m, 7, "2026-12-05T11:00:00.000Z", "build.merge_finished", json!({"outcome": "pr_opened", "detail": MARK_BODY}), Some("t_4")),
            ev(m, 8, "2026-12-06T10:00:00.000Z", "learn.proposal_resolved", json!({"id": "lp_1", "resolution": "accepted", "detail": {"reason": MARK_NOTE}}), None),
            ev(m, 9, "2026-12-06T11:00:00.000Z", "learn.proposal_resolved", json!({"id": "lp_2", "resolution": "rejected", "detail": {"reason": MARK_NOTE}}), None),
            ev(m, 10, "2026-12-07T10:00:00.000Z", "ratify.applied", json!({"id": "GOVERNANCE.md", "by": MARK_NOTE}), None),
            ev(m, 11, "2026-12-07T11:00:00.000Z", "setting.changed", json!({"key": "pace", "quote": MARK_PROMPT}), None),
        ]
    }

    async fn call(svc: &Arc<EngineService>, p: Value, scope: Scope) -> RpcOutcome {
        svc.extension().call("app.history_timeline", p, CallContext { scope, client_id: 7 }).await.expect("handled")
    }

    /// `specs/138b` AC-31 and §19.7 item 2: the timeline returns each milestone's kind, time, chapter and a fixed title, and no operator
    /// text and no body (a byte check against fixture markers); the read writes nothing, `app.request` included.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_31_the_timeline_returns_milestones_with_no_operator_text_and_no_body_and_writes_nothing() {
        let f = setup(vec![], 5.0, |_| {});
        let ws = f.engine.ws.dir.clone();
        write_log(&ws, "m-earlier", &fixture("m-earlier"));
        write_log(&ws, "host-abcdef0123456789", &[ev("host-abcdef0123456789", 1, "2026-12-08T10:00:00.000Z", "council.verdict", json!({"venue": "daemon", "decision": MARK_BODY}), Some("t_9"))]);
        let svc = Arc::new(EngineService::new(f.engine.clone(), "m1"));
        svc.adopt(f.m.clone());
        let before = f.m.replay().unwrap().len();
        let v = call(&svc, json!({"zoom": "week"}), Scope::App).await.unwrap();
        assert_eq!(f.m.replay().unwrap().len(), before, "a read writes nothing to the log");
        assert_eq!(events_of(&f, "app.request").len(), 0, "a read leaves no request record");
        let text = v.to_string();
        for mark in [MARK_TOPIC, MARK_NOTE, MARK_BODY, MARK_PROMPT, "GOVERNANCE.md", "rd_1", "lp_1", "MARKSHA0123"] {
            assert!(!text.contains(mark), "the reply carries {mark}: {text}");
        }
        let kinds: Vec<(&str, &str, &str)> = v["milestones"].as_array().unwrap().iter().map(|m| (m["kind"].as_str().unwrap(), m["title"].as_str().unwrap(), m["chapter"].as_str().unwrap())).collect();
        assert_eq!(
            kinds,
            [
                ("council_ruling", "Council ruled", "host-abcdef0123456789"),
                ("ratified", "Change ratified", "m-earlier"),
                ("lesson_accepted", "Lesson accepted", "m-earlier"),
                ("pull_request", "Pull request opened", "m-earlier"),
                ("merge", "Merge approved", "m-earlier"),
                ("council_ruling", "Panel ruled", "m-earlier"),
                ("decision_answered", "Decision answered", "m-earlier"),
                ("research_completed", "Research completed", "m-earlier"),
            ],
            "newest first; a refused merge, a rejected lesson, a prompt and a setting change are no milestone"
        );
        assert_eq!(v["milestones"][0]["task_id"], "t_9");
        assert_eq!(v["milestones"][0]["at"], "2026-12-08T10:00:00.000Z");
        let chapters: Vec<(&str, &str, bool)> = v["chapters"].as_array().unwrap().iter().map(|c| (c["id"].as_str().unwrap(), c["kind"].as_str().unwrap(), c["current"].as_bool().unwrap())).collect();
        assert!(chapters.contains(&("m-earlier", "mission", false)) && chapters.contains(&("host-abcdef0123456789", "host_session", false)), "{chapters:?}");
        assert!(chapters.contains(&(f.m.id.as_str(), "mission", true)), "the app's mission is a chapter even with no milestone yet: {chapters:?}");
        assert_eq!((v["more"].as_bool(), v["zoom"].as_str()), (Some(false), Some("week")));
        // Only the app scope is answered.
        for scope in [Scope::Console, Scope::Narrator, Scope::Relay, Scope::Host] {
            assert_eq!(call(&svc, json!({"zoom": "week"}), scope).await.unwrap_err().code, code::FORBIDDEN, "{scope:?}");
        }
    }

    /// `before` pages back, `limit` cuts the page and names where the next starts, and a malformed parameter is refused.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_v5_the_timeline_pages_back_by_before_and_limit_and_checks_its_words() {
        let f = setup(vec![], 5.0, |_| {});
        write_log(&f.engine.ws.dir, "m-earlier", &fixture("m-earlier"));
        let svc = Arc::new(EngineService::new(f.engine.clone(), "m1"));
        svc.adopt(f.m.clone());
        let v = call(&svc, json!({"zoom": "day", "limit": 3}), Scope::App).await.unwrap();
        assert_eq!(v["milestones"].as_array().unwrap().len(), 3);
        assert_eq!((v["more"].as_bool(), v["next_before"].as_str()), (Some(true), Some("2026-12-05T11:00:00.000Z")));
        let next = call(&svc, json!({"zoom": "day", "limit": 3, "before": v["next_before"]}), Scope::App).await.unwrap();
        let ats: Vec<&str> = next["milestones"].as_array().unwrap().iter().map(|m| m["at"].as_str().unwrap()).collect();
        assert_eq!(ats, ["2026-12-04T10:00:00.000Z", "2026-12-03T10:00:00.000Z", "2026-12-02T10:00:00.000Z"]);
        let last = call(&svc, json!({"zoom": "month", "before": "2026-12-02T10:00:00Z"}), Scope::App).await.unwrap();
        assert_eq!((last["milestones"].as_array().unwrap().len(), last["more"].as_bool(), last["next_before"].clone()), (1, Some(false), Value::Null));
        for bad in [json!({}), json!({"zoom": "year"}), json!({"zoom": "day", "before": "yesterday"}), json!({"zoom": "day", "before": 5}), json!({"zoom": "day", "limit": 0}), json!({"zoom": "day", "limit": 501}), json!({"zoom": "day", "limit": "9"})] {
            assert_eq!(call(&svc, bad.clone(), Scope::App).await.unwrap_err().code, code::INVALID_PARAMS, "{bad}");
        }
    }

    /// A page never splits one second: the milestones of the second at the cut move to the next page together.
    #[test]
    fn a_page_ends_on_a_whole_second() {
        let t = tempfile::tempdir().unwrap();
        let s = "2026-12-03T10:00:00.000Z";
        let log = [
            ev("m-a", 1, s, "decision.resolved", json!({}), None),
            ev("m-a", 2, s, "decision.resolved", json!({}), None),
            ev("m-a", 3, "2026-12-04T10:00:00.000Z", "decision.resolved", json!({}), None),
        ];
        write_log(t.path(), "m-a", &log);
        let v = timeline(t.path(), "day", None, 2, Some("m-a"), &[], None);
        assert_eq!(v["milestones"].as_array().unwrap().len(), 1, "{v}");
        assert_eq!(v["next_before"], "2026-12-03T10:00:01.000Z");
        let next = timeline(t.path(), "day", delphi_core::time::parse_rfc3339(v["next_before"].as_str().unwrap()), 2, Some("m-a"), &[], None);
        assert_eq!((next["milestones"].as_array().unwrap().len(), next["more"].as_bool()), (2, Some(false)));
    }

    #[test]
    fn every_milestone_title_is_this_module_s_own_words() {
        for (kind, payload) in [("merge.approved", json!({"mode": "pr"})), ("council.verdict", json!({"venue": MARK_BODY})), ("build.merge_finished", json!({"outcome": MARK_BODY}))] {
            let e = EventEnvelope::new("m", kind, payload);
            if let Some((_, title)) = milestone_of(&e) {
                assert!(!title.contains("MARK"), "{title}");
            }
        }
        assert_eq!(milestone_of(&EventEnvelope::new("m", "merge.approved", json!({"mode": "pr"}))), Some(("merge", "Pull request approved")));
        assert_eq!(milestone_of(&EventEnvelope::new("m", "build.merge_finished", json!({"outcome": MARK_BODY}))), None);
    }
}
