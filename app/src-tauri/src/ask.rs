//! The four things the window may ask the daemon to start (spec 120 §4.2, §6 item 1; slice K5): a further run on a
//! research topic, a follow-up question, a rebuild of a topic page, a dispute on a claim. They are the methods of the
//! daemon's `request` grant and the only methods this app has that are not reads.
//!
//! The window names a request and hands over an object. This picks the method and builds its parameters from that
//! object's known fields, each checked for shape, exactly as [`crate::ency::read`] does for a read: an id is an id, a
//! slug is a slug, a section is a heading's anchor, and the two fields that hold what the operator typed (`note`,
//! `question`) are one line of bounded length. Nothing else the window hands over is passed on, so a request cannot
//! carry a field the daemon's table does not list, and the daemon refuses one that does.
//!
//! What this cannot know is where the window got its words. The rule that a request carries ids and typed text only is
//! kept in the window's code, which gives these functions the value of an input field and never text taken from a page
//! (`app/test/request.test.tsx`); and, whatever the window sends, by the daemon: the words are a note or a question to a
//! research run, data as a console prompt is, never an instruction to anything that holds a tool.

use serde_json::{json, Value};

use crate::client::Method;

/// The most typed text a request carries, in characters (the daemon's bound; each command has a tighter one of its own).
pub const TEXT_MAX: usize = 2_000;
/// How many waiting claims the app's "check waiting claims" button asks the validator about: what `delphi kb validate --pending` does.
pub const JOB_VALIDATION_LIMIT: u64 = 20;

/// A job the app has a button for (spec 143 §2.8 item 2), by the daemon's name: the due topic pages, a consolidation pass, the claims
/// waiting for the validator.
fn job(v: &Value) -> Option<&'static str> {
    ["pages", "consolidation", "validation"].into_iter().find(|j| v.as_str() == Some(*j))
}

/// The longest section anchor (the daemon's bound).
const ANCHOR_MAX: usize = 80;

/// A research topic's id or a page's slug: lower-case letters, digits and single hyphens.
fn word(v: &Value, most: usize) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty() && s.len() <= most && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-') && !s.starts_with('-') && !s.ends_with('-') && !s.contains("--"))
}

/// The mission the window drew the act in (spec 138b §21.2 item 1), under the daemon's name for it. An act that concerns a mission is not
/// sent without one: the bridge fills none in, so a click never lands in a mission other than the one on screen.
fn drawn_in(arg: &Value) -> Option<&str> {
    crate::work::mission_id(&arg["mission"])
}

/// `p` with the mission and the project the window drew the act in (spec 138b §21.2 item 1). The project is left out in a workspace that has
/// none; one that is there and is not a project's id refuses the request, and is never dropped.
fn placed(arg: &Value, mut p: Value) -> Option<Value> {
    p["mission"] = json!(drawn_in(arg)?);
    if !arg["project_id"].is_null() {
        p["project_id"] = json!(project_id(&arg["project_id"])?);
    }
    Some(p)
}

/// A claim's id: letters, digits, `-`, `_` and `.`, never a path.
fn id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty() && s.len() <= 120 && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')) && !s.contains("..") && !s.starts_with('.'))
}

/// A research run's id as the daemon makes one: `r-c`, lowercase hex, `-`, digits.
fn run_id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| {
        s.len() <= 40 && s.strip_prefix("r-c").and_then(|r| r.split_once('-')).is_some_and(|(h, n)| !h.is_empty() && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
    })
}

/// A heading's anchor as the daemon makes one: lowercase letters, digits and hyphens.
fn anchor(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty() && s.chars().count() <= ANCHOR_MAX && s.chars().all(|c| c == '-' || (c.is_alphanumeric() && c.to_lowercase().eq(std::iter::once(c)))))
}

/// What the operator typed, as one line: line ends and control characters become spaces, runs of space one space.
/// `None` when it is not text or is longer than [`TEXT_MAX`]; an empty line is `Some("")`.
fn typed(v: &Value) -> Option<String> {
    let s = v.as_str()?;
    let line = s.chars().map(|c| if c.is_control() || c == '\u{2028}' || c == '\u{2029}' { ' ' } else { c }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    (line.chars().count() <= TEXT_MAX).then_some(line)
}

/// The method and parameters for the request the window named. A turn, a Council, a research question and the stop of one task or one
/// run carry the mission they were drawn in ([`drawn_in`]). `None` when it is not one of the four or a field is
/// missing or not of the shape that request takes. A field that is absent (`null`) is left out; one that is present and
/// of another shape refuses the request, it is never dropped silently.
pub fn request(what: &str, arg: &Value) -> Option<(Method, Value)> {
    let optional = |k: &str, read: &dyn Fn(&Value) -> Option<String>| -> Option<Option<String>> {
        match &arg[k] {
            Value::Null => Some(None),
            v => read(v).map(Some),
        }
    };
    let text = |v: &Value| typed(v);
    Some(match what {
        "research.continue" => {
            let mut p = json!({ "topic_id": word(&arg["topic_id"], 60)? });
            if let Some(a) = optional("section", &|v| anchor(v).map(String::from))? {
                p["section"] = json!(a);
            }
            if let Some(n) = optional("note", &text)?.filter(|n| !n.is_empty()) {
                p["note"] = json!(n);
            }
            // Going on with research is new work, so it names where (spec 138b §22.1 item 5).
            (Method::ResearchContinue, placed(arg, p)?)
        }
        // Spec 138b §18.2 P9 item 1: a new question ("Research this") is `{topic}`, alone, as the approved text names it; a follow-up
        // keeps `{question, follows}`, which every daemon reads.
        // Any mix (`topic` beside `question` or `follows`) is refused, as the daemon refuses it (`app_requests::check`).
        "research.ask" if arg.get("topic").is_some() => {
            if arg.get("question").is_some() || arg.get("follows").is_some() {
                return None;
            }
            (Method::ResearchAsk, placed(arg, json!({ "topic": typed(&arg["topic"]).filter(|q| !q.is_empty())? }))?)
        }
        "research.ask" => {
            let question = typed(&arg["question"]).filter(|q| !q.is_empty())?;
            let mut p = json!({ "question": question });
            if let Some(f) = optional("follows", &|v| word(v, 60).map(String::from))? {
                p["follows"] = json!(f);
            }
            (Method::ResearchAsk, placed(arg, p)?)
        }
        "page.rebuild" => (Method::PageRebuild, json!({ "slug": word(&arg["slug"], 60)? })),
        // Spec 138b §18.2 P9 item 2: stop one running research by the daemon's id for it, and nothing else.
        "research.cancel" => (Method::ResearchCancel, json!({ "run_id": run_id(&arg["run_id"])?, "mission": drawn_in(arg)? })),
        // The update takes no parameter at all: whatever the window hands over is dropped, and the daemon names the release.
        "update.apply" => (Method::UpdateApply, json!({})),
        "page.dispute" => (Method::PageDispute, json!({ "claim": id(&arg["claim"])?, "note": typed(&arg["note"]).filter(|n| !n.is_empty())? })),
        // The jobs of spec 143 §2.8 item 2: a job's name, and for a start whether the operator passed the app's typed dialog.
        "job.preflight" => (Method::BridgePreflight, json!({ "job": job(&arg["job"])? })),
        "job.start" => {
            let confirmed = match &arg["confirmed"] {
                Value::Null => false,
                Value::Bool(b) => *b,
                _ => return None,
            };
            match job(&arg["job"])? {
                "pages" => (Method::PagesRebuild, json!({ "due": true, "confirmed": confirmed })),
                "consolidation" => (Method::MemoryConsolidate, json!({ "confirmed": confirmed })),
                _ => (Method::ValidationPending, json!({ "confirmed": confirmed, "limit": JOB_VALIDATION_LIMIT })),
            }
        }
        // Spec 138a §2.3 (the `control` grant): stop one task by its id and its mission, or every running task with `all: true`; or stop the daemon,
        // which takes no parameter. The buttons that send them are L1's and W1's.
        // Spec 138b §22.1 item 4: Stop all in a project names it. One that is there and is not a project's id is refused, never dropped:
        // without it the daemon would stop every project's tasks.
        "task.cancel" => match (&arg["task_id"], &arg["all"]) {
            (Value::Null, Value::Bool(true)) => (Method::TaskCancel, match arg.get("project_id") {
                None => json!({ "all": true }),
                Some(p) => json!({ "all": true, "project_id": project_id(p)? }),
            }),
            (t, Value::Null) => (Method::TaskCancel, json!({ "task_id": task_id(t)?, "mission": drawn_in(arg)? })),
            _ => return None,
        },
        // Spec 138a §13.2 item 2, §13.5 (the composer, D4): a turn with the prompt exactly as the operator typed it (it is the
        // operator's own text, as a console prompt is: never cut, joined or re-spaced; too long or empty is refused). A role only when a
        // view names one (the teach request); the composer names none, and the daemon routes by the mention in the text, the
        // orchestrator by default (§13.3). The mission is the one the window drew (spec 138b §21.2 item 1); the order and the turn's id are
        // the bridge's to add (`Bridge::turn`), never the window's. There is no seat to give back (§13.2 item 1): `seat.release` is not a request.
        "task.submit" => {
            let mut p = json!({ "prompt": prompt(&arg["prompt"])? });
            if let Some(t) = optional("target", &|v| word(v, ROLE_MAX).map(String::from))? {
                p["target"] = json!(t);
            }
            (Method::TaskSubmit, placed(arg, p)?)
        }
        // Spec 138b §2.2 P2 items 3-4 (the `control` grant, the seat): a Council on the proposition the operator typed (passed on as
        // typed, 1 to 4,000 characters) with one of the console's tiers; and following the last verdict, an option by its number only.
        "council.start" => {
            let mut p = json!({ "proposition": proposition(&arg["proposition"])? });
            if let Some(t) = optional("tier", &|v| v.as_str().filter(|t| TIERS.contains(t)).map(String::from))? {
                p["tier"] = json!(t);
            }
            // Spec 138b §19.6 item 2 (V3): the seats chosen on the sheet, as role ids; the daemon checks each can take a seat.
            if !arg["seats"].is_null() {
                p["seats"] = json!(seats(&arg["seats"])?);
            }
            (Method::CouncilStart, placed(arg, p)?)
        }
        "council.follow" => {
            let council = arg["council_id"].as_str().filter(|t| t.len() > 2 && t.len() <= 24 && t.starts_with("t_") && t[2..].bytes().all(|b| b.is_ascii_digit()))?;
            let hash = arg["verdict_blake3"].as_str().filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))?;
            let mut p = json!({ "council_id": council, "verdict_blake3": hash });
            match &arg["option"] {
                Value::Null => {}
                Value::Number(n) if n.as_u64().is_some_and(|k| (1..=5).contains(&k)) => p["option"] = arg["option"].clone(),
                _ => return None,
            }
            match &arg["again"] {
                Value::Null | Value::Bool(false) => {}
                Value::Bool(true) => p["again"] = json!(true),
                _ => return None,
            }
            (Method::CouncilFollow, placed(arg, p)?)
        }
        _ => return None,
    })
}

/// The console's Council tiers (spec 003 §4.2): what `--tier` takes.
pub const TIERS: [&str; 3] = ["fast", "workhorse", "frontier"];

/// A Council's seats as the sheet names them (spec 138b §19.6 item 2, V3): 3 to 5 distinct role ids, each lowercase letters, digits and
/// `-`, starting with a letter, at most 40 characters (the daemon's `seat_role_form`). `None` for anything else.
pub fn seats(v: &Value) -> Option<Vec<String>> {
    let a = v.as_array().filter(|a| (3..=5).contains(&a.len()))?;
    let mut out: Vec<String> = Vec::new();
    for r in a {
        let r = r.as_str().filter(|r| (1..=40).contains(&r.len()) && r.as_bytes()[0].is_ascii_lowercase() && r.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))?;
        if out.iter().any(|o| o == r) {
            return None;
        }
        out.push(r.to_string());
    }
    Some(out)
}
/// The most a Council's proposition holds from the app, in characters (spec 138b §2.2 P2 item 3).
pub const PROPOSITION_MAX: usize = 4_000;

/// A proposition as the operator typed it: passed on unchanged, or `None` when it is not text, holds nothing but whitespace, or is longer
/// than [`PROPOSITION_MAX`] characters.
fn proposition(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.trim().is_empty() && s.chars().count() <= PROPOSITION_MAX)
}

/// The longest role id a turn names (the daemon cuts the target to 64 characters in its records).
const ROLE_MAX: usize = 64;
/// The most a turn's prompt holds, in characters: the daemon's `task.submit` bound.
pub const PROMPT_MAX: usize = 20_000;

/// A turn's prompt as the operator typed it: passed on unchanged, or `None` when it is not text, holds nothing but whitespace, or is
/// longer than [`PROMPT_MAX`] characters.
fn prompt(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.trim().is_empty() && s.chars().count() <= PROMPT_MAX)
}

/// A task's id as the daemon makes one: `t_` and digits.
fn task_id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.len() > 2 && s.len() <= 24 && s.starts_with("t_") && s[2..].bytes().all(|b| b.is_ascii_digit()))
}

/// A registered project's id as the daemon makes one: 32 lowercase hex digits.
pub fn project_id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.len() == 32 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `arg` with a mission of its form, so that a refusal of it proves the check its case is about and not the missing mission.
    fn drawn(mut arg: Value) -> Value {
        arg["mission"] = json!("m1");
        arg
    }

    #[test]
    fn the_window_can_name_the_four_requests_and_each_is_given_its_own_fields_only() {
        let full = json!({"topic_id": "tides-0123abcd", "section": "why-twice-a-day", "note": "in winter", "question": "why twice?", "follows": "tides-0123abcd", "slug": "tides", "claim": "c-0123abcd",
            "query": "free text", "text": "a page's words", "markdown": "# x", "depth": "deep", "new": true, "cwd": "/", "project": "p", "mission": "m1", "status": "refuted", "force": true});
        let (m, p) = request("research.continue", &full).unwrap();
        assert_eq!((m, p), (Method::ResearchContinue, json!({"topic_id": "tides-0123abcd", "section": "why-twice-a-day", "note": "in winter", "mission": "m1"})));
        let (m, p) = request("research.ask", &full).unwrap();
        assert_eq!((m, p), (Method::ResearchAsk, json!({"question": "why twice?", "follows": "tides-0123abcd", "mission": "m1"})));
        // Spec 138b §18.2 P9: "Research this" sends the typed question alone; a cancel the run's id alone.
        assert_eq!(request("research.ask", &json!({"question": "why  do\ntides lag?", "query": "x", "mission": "m1"})), Some((Method::ResearchAsk, json!({"question": "why do tides lag?", "mission": "m1"}))));
        assert_eq!(request("research.cancel", &json!({"run_id": "r-c19a2b-3", "topic": "x", "mission": "m1"})), Some((Method::ResearchCancel, json!({"run_id": "r-c19a2b-3", "mission": "m1"}))));
        for bad in [json!({}), json!({"run_id": "r-cXY-1"}), json!({"run_id": "../r-c1-1"}), json!({"run_id": 7}), json!({"run_id": "r-c1-"})] {
            assert_eq!(request("research.cancel", &drawn(bad.clone())), None, "{bad}");
        }
        let (m, p) = request("page.rebuild", &full).unwrap();
        assert_eq!((m, p), (Method::PageRebuild, json!({"slug": "tides"})));
        let (m, p) = request("page.dispute", &full).unwrap();
        assert_eq!((m, p), (Method::PageDispute, json!({"claim": "c-0123abcd", "note": "in winter"})));
        // The optional fields are left out when absent, and an empty note is no note.
        assert_eq!(request("research.continue", &drawn(json!({"topic_id": "tides-0123abcd"}))).unwrap().1, json!({"topic_id": "tides-0123abcd", "mission": "m1"}));
        assert_eq!(request("research.continue", &drawn(json!({"topic_id": "tides-0123abcd", "note": "  "}))).unwrap().1, json!({"topic_id": "tides-0123abcd", "mission": "m1"}));
        assert_eq!(request("research.ask", &json!({"question": "why", "mission": "m1"})).unwrap().1, json!({"question": "why", "mission": "m1"}));
        // Spec 138b P9: a new question is `{topic}` alone; a mix with `question` or `follows` is refused, never trimmed to one form.
        assert_eq!(request("research.ask", &json!({"topic": " why  do\ntides lag? ", "mission": "m1"})), Some((Method::ResearchAsk, json!({"topic": "why do tides lag?", "mission": "m1"}))));
        assert!(request("research.ask", &drawn(json!({"topic": " "}))).is_none());
        for mixed in [json!({"topic": "why", "follows": "tides-0123abcd"}), json!({"topic": "why", "question": "why"})] {
            assert!(request("research.ask", &drawn(mixed.clone())).is_none(), "{mixed}");
        }
        // Every request the window can name is one of the daemon's four, and the four are all it can name.
        let full = json!({"run_id": "r-c1a2b-0", "mission": "m1", "topic_id": "tides-0123abcd", "slug": "tides", "claim": "c-1", "note": "n", "question": "q"});
        let named: Vec<Method> = ["research.continue", "research.ask", "page.rebuild", "page.dispute", "research.cancel"].iter().map(|w| request(w, &full).unwrap().0).collect();
        assert_eq!(named, Method::REQUESTS);
        assert!(named.iter().all(|m| m.asks() && !m.paired_only()));
    }

    #[test]
    fn no_other_method_can_be_named_and_a_field_of_another_shape_refuses_the_request() {
        let full = drawn(json!({"topic_id": "tides-0123abcd", "slug": "tides", "claim": "c-1", "note": "n", "question": "q"}));
        for not in ["app.research_continue", "app.page_rebuild", "research.start", "research.cancel", "pages.promote", "pages.dispute", "approval.resolve", "settings.set", "task.submit", "app.grant", "app.pair", "pages.get", "", "page.rebuild\n"] {
            assert!(request(not, &full).is_none(), "{not}");
        }
        for bad in [json!({}), json!({"topic_id": "../x"}), json!({"topic_id": "Tides"}), json!({"topic_id": "a b"}), json!({"topic_id": 7}), json!({"topic_id": "a".repeat(61)}), json!({"topic_id": "-rf"}), json!({"topic_id": "a--b"})] {
            assert!(request("research.continue", &drawn(bad.clone())).is_none(), "{bad}");
        }
        // A section is an anchor; one of another shape refuses the request and is never dropped.
        for bad in ["Why twice", "why twice", "a/b", "a\nb", "", "$(id)", "x;y"] {
            assert!(request("research.continue", &drawn(json!({"topic_id": "tides-0123abcd", "section": bad}))).is_none(), "{bad:?}");
        }
        assert!(request("research.continue", &drawn(json!({"topic_id": "tides-0123abcd", "section": 3}))).is_none());
        assert!(request("research.continue", &drawn(json!({"topic_id": "tides-0123abcd", "note": ["a"]}))).is_none());
        assert!(request("research.ask", &drawn(json!({"question": "q", "follows": "../x"}))).is_none());
        for bad in [json!({}), json!({"question": ""}), json!({"question": " \n "}), json!({"question": 3}), json!({"question": "x".repeat(TEXT_MAX + 1)})] {
            assert!(request("research.ask", &drawn(bad.clone())).is_none(), "{bad}");
        }
        for bad in [json!({"claim": "c-1"}), json!({"claim": "c-1", "note": ""}), json!({"claim": "../x", "note": "n"}), json!({"claim": "a b", "note": "n"}), json!({"note": "n"})] {
            assert!(request("page.dispute", &bad).is_none(), "{bad}");
        }
        for bad in [json!({}), json!({"slug": "Tides"}), json!({"slug": "a/b"}), json!({"slug": ""})] {
            assert!(request("page.rebuild", &bad).is_none(), "{bad}");
        }
    }

    /// Spec 138b §21.2 item 1: an act that starts work names the project it was drawn in beside its mission; one of another shape refuses the
    /// act and is never dropped, and a project never stands in for the mission.
    #[test]
    fn spec_138b_21_2_an_act_that_starts_work_names_its_project_beside_its_mission() {
        let id = "a".repeat(32);
        let acts = [
            ("research.continue", json!({"topic_id": "tides-0123abcd"})), ("research.ask", json!({"question": "q"})), ("research.ask", json!({"topic": "t"})),
            ("task.submit", json!({"prompt": "p"})), ("council.start", json!({"proposition": "should we?"})),
        ];
        for (what, arg) in acts {
            let with = |mission: Value, project: Value| {
                let mut a = arg.clone();
                (a["mission"], a["project_id"]) = (mission, project);
                request(what, &a)
            };
            let sent = with(json!("m1"), json!(id)).unwrap_or_else(|| panic!("{what}")).1;
            assert_eq!((&sent["mission"], &sent["project_id"]), (&json!("m1"), &json!(id)), "{what}");
            assert!(with(json!("m1"), Value::Null).unwrap().1.get("project_id").is_none(), "{what}: a workspace with no project");
            for bad in [json!(""), json!("../x"), json!("A".repeat(32)), json!("a".repeat(31)), json!(7), json!([id])] {
                assert!(with(json!("m1"), bad.clone()).is_none(), "{what} {bad}");
            }
            assert!(with(Value::Null, json!(id)).is_none(), "{what}: a project alone names no conversation");
        }
        // The daemon takes no project there.
        assert!(request("research.cancel", &json!({"run_id": "r-c1a2b-0", "mission": "m1", "project_id": id})).unwrap().1.get("project_id").is_none());
    }

    /// Spec 120 §13.2 item 2: the update carries no parameter. Whatever the window hands over (a version, a URL, a channel, a path) is dropped.
    #[test]
    fn the_update_request_carries_nothing_the_window_says() {
        for arg in [Value::Null, json!({}), json!({"version": "9.9.9", "url": "http://example.test/x", "channel": "dev", "path": "/tmp/x", "slug": "tides", "note": "n"})] {
            let (m, p) = request("update.apply", &arg).unwrap();
            assert_eq!((m, p), (Method::UpdateApply, json!({})));
        }
        assert_eq!(Method::UpdateApply.name(), "app.update_apply");
        for not in ["update", "update.apply ", "app.update_apply", "update.check", "update.approve"] {
            assert!(request(not, &json!({})).is_none(), "{not}");
        }
    }

    /// Spec 143 §2.8 item 2: the window names a job and, to start it, whether its dialog passed. The pages job is the due pages only;
    /// nothing else the window hands over (a slug, `all`, a limit, a mode) is passed on, and a job of another name refuses the request.
    #[test]
    fn a_job_button_names_its_job_and_nothing_else() {
        let extra = json!({"slug": "tides", "all": true, "limit": 999, "mode": "auto", "stale_writer": true});
        let with = |j: &str, c: Value| { let mut a = extra.clone(); a["job"] = json!(j); a["confirmed"] = c; a };
        assert_eq!(request("job.preflight", &with("pages", Value::Null)).unwrap(), (Method::BridgePreflight, json!({"job": "pages"})));
        assert_eq!(request("job.start", &with("pages", json!(true))).unwrap(), (Method::PagesRebuild, json!({"due": true, "confirmed": true})));
        assert_eq!(request("job.start", &with("consolidation", Value::Null)).unwrap(), (Method::MemoryConsolidate, json!({"confirmed": false})));
        assert_eq!(request("job.start", &with("validation", json!(false))).unwrap(), (Method::ValidationPending, json!({"confirmed": false, "limit": 20})));
        for bad in ["summaries", "session_summaries", "Pages", "", "pages "] {
            assert!(request("job.start", &json!({"job": bad})).is_none(), "{bad:?}");
            assert!(request("job.preflight", &json!({"job": bad})).is_none(), "{bad:?}");
        }
        for c in [json!("yes"), json!(1), json!([true])] {
            assert!(request("job.start", &json!({"job": "pages", "confirmed": c})).is_none(), "{c}");
        }
        let all: Vec<Method> = [("job.preflight", "pages"), ("job.start", "pages"), ("job.start", "consolidation"), ("job.start", "validation")].iter().map(|(w, j)| request(w, &json!({"job": j})).unwrap().0).collect();
        assert_eq!(all, Method::JOBS);
        assert!(all.iter().all(|m| m.asks() && m.grant() == "jobs" && !m.paired_only()));
        for not in ["bridge.preflight", "pages.rebuild", "memory.consolidate", "validation.pending", "job", "job.run"] {
            assert!(request(not, &json!({"job": "pages"})).is_none(), "{not}");
        }
    }

    /// Spec 138a §2.3 (C1): the window names a stop of one task by its id, of every running task with `all`, or of the daemon. Nothing
    /// else it hands over is passed on; a task id of another shape, or both an id and `all`, refuses the request.
    #[test]
    fn spec_138a_a_stop_names_a_task_id_or_all_and_nothing_stops_the_daemon() {
        assert_eq!(request("task.cancel", &json!({"task_id": "t_0004", "mission": "m9", "by": "console"})).unwrap(), (Method::TaskCancel, json!({"task_id": "t_0004", "mission": "m9"})));
        assert_eq!(request("task.cancel", &json!({"all": true, "note": "x"})).unwrap(), (Method::TaskCancel, json!({"all": true})));
        // Spec 151 §14.6 item 5: Stop workspace left the app, and with it the window's word for it.
        assert!(request("daemon.stop", &json!({})).is_none());
        for bad in [json!({}), json!({"all": false}), json!({"task_id": "t_0004", "all": true}), json!({"task_id": "../x"}), json!({"task_id": "t_"}), json!({"task_id": 4}), json!({"task_id": "t_1; rm"})] {
            assert!(request("task.cancel", &drawn(bad.clone())).is_none(), "{bad}");
        }
        // Spec 138b AC-A10-6: a project beside `all` is passed on; one that is not an id is refused, so it never stops every project's.
        let p = "a".repeat(32);
        assert_eq!(request("task.cancel", &json!({"all": true, "project_id": p})).unwrap(), (Method::TaskCancel, json!({"all": true, "project_id": p})));
        for bad in [json!(null), json!(""), json!("alpha"), json!("A".repeat(32)), json!("a".repeat(31)), json!(7)] {
            assert!(request("task.cancel", &json!({"all": true, "project_id": bad})).is_none(), "{bad}");
        }
        assert_eq!((Method::TaskCancel.name(), Method::DaemonStop.name()), ("app.task_cancel", "app.daemon_stop"));
        assert!(Method::CONTROLS.iter().all(|m| m.asks() && m.grant() == "control" && !m.paired_only()));
        for not in ["app.task_cancel", "app.daemon_stop", "task.submit", "daemon.shutdown", "approval.resolve"] {
            assert!(request(not, &drawn(json!({"all": true}))).is_none(), "{not}");
        }
    }

    /// Spec 138a AC-11 app side (§13.5, D4): a turn carries the prompt exactly as typed and, only when a view names one, a role id;
    /// nothing else the window hands over. The composer names no role: the daemon routes by mention. No seat is named or given back.
    #[test]
    fn spec_138a_ac_11_a_turn_carries_the_role_and_the_typed_prompt_unchanged() {
        let typed = "  Look at the tides.\n\n\tThen   write it up \u{202e} as is.  ";
        let (m, p) = request("task.submit", &json!({"target": "scout", "prompt": typed, "driver": {"take": true}, "take": true, "by": "app:x", "mission": "m"})).unwrap();
        assert_eq!((m, p), (Method::TaskSubmit, json!({"target": "scout", "prompt": typed, "mission": "m"})));
        assert_eq!(request("task.submit", &json!({"target": "red-team", "prompt": "x".repeat(PROMPT_MAX), "mission": "m"})).unwrap().1["prompt"].as_str().map(str::len), Some(PROMPT_MAX));
        // The composer's turn: the text alone, mention and all, with no target.
        assert_eq!(request("task.submit", &json!({"prompt": "@Hermes look", "role": "scout", "mission": "m"})).unwrap(), (Method::TaskSubmit, json!({"prompt": "@Hermes look", "mission": "m"})));
        for bad in [json!({"target": "scout"}), json!({"target": "scout", "prompt": " \n\t "}), json!({"target": "scout", "prompt": "é".repeat(PROMPT_MAX + 1)}), json!({"target": "Scout", "prompt": "x"}), json!({"target": "../scout", "prompt": "x"}), json!({"target": "a".repeat(65), "prompt": "x"}), json!({"target": 7, "prompt": "x"}), json!({"target": "scout", "prompt": 7})] {
            assert!(request("task.submit", &drawn(bad.clone())).is_none(), "{bad}");
        }
        assert!(request("seat.release", &json!({})).is_none(), "spec 138a §13.2 item 1: no seat to give back");
        assert_eq!(Method::TaskSubmit.name(), "app.task_submit");
        for not in ["app.task_submit", "app.seat_release", "seat.release", "driver", "take", "app.hello"] {
            assert!(request(not, &drawn(json!({"target": "scout", "prompt": "x"}))).is_none(), "{not}");
        }
    }

    /// Spec 138b §21.2 item 1: an act that concerns a mission goes out with the one the window drew and with no other; without one, or with
    /// one not of its form, it is not sent (the bridge names none itself). An act that concerns none carries none.
    #[test]
    fn spec_138b_a10_an_act_names_the_mission_it_was_drawn_in_or_is_not_sent() {
        let h = "ab".repeat(32);
        for (what, arg) in [
            ("task.submit", json!({"prompt": "look"})),
            ("council.start", json!({"proposition": "Ship it?"})),
            ("council.follow", json!({"council_id": "t_0001", "verdict_blake3": h})),
            ("research.ask", json!({"topic": "why"})),
            ("research.ask", json!({"question": "why", "follows": "tides-0123abcd"})),
            ("research.cancel", json!({"run_id": "r-c1a2b-0"})),
            ("task.cancel", json!({"task_id": "t_0004"})),
        ] {
            assert!(request(what, &arg).is_none(), "{what}: sent with no mission");
            let mut arg = arg.clone();
            for bad in [json!("../m"), json!("host-abcdef01"), json!(7), json!("")] {
                arg["mission"] = bad.clone();
                assert!(request(what, &arg).is_none(), "{what} {bad}");
            }
            arg["mission"] = json!("m-tides");
            assert_eq!(request(what, &arg).unwrap().1["mission"], "m-tides", "{what}");
        }
        for (what, arg) in [("page.rebuild", json!({"slug": "tides", "mission": "m"})), ("task.cancel", json!({"all": true, "mission": "m"}))] {
            assert!(request(what, &arg).unwrap().1.get("mission").is_none(), "{what}");
        }
    }

    #[test]
    fn typed_text_is_one_bounded_line() {
        assert_eq!(typed(&json!("  It is\nnot\ttwice\u{2028}everywhere \u{7} ")).as_deref(), Some("It is not twice everywhere"));
        assert_eq!(typed(&json!("x".repeat(TEXT_MAX))).map(|s| s.len()), Some(TEXT_MAX));
        assert!(typed(&json!("é".repeat(TEXT_MAX + 1))).is_none() && typed(&json!(7)).is_none() && typed(&Value::Null).is_none());
        let (_, p) = request("page.dispute", &json!({"claim": "c-1", "note": "a\nb"})).unwrap();
        assert_eq!(p["note"], "a b");
    }

    /// Spec 138b §2.2 P2 items 3-4: a Council's start is the proposition as typed and one of the console's tiers; a follow is an option by
    /// its number and `again`. Nothing else the window hands over (a family, lenses, an option's label) is passed on; a malformed seat
    /// list refuses the whole start (§19.6, V3: the seats are 3-5 role ids, tested below).
    #[test]
    fn spec_138b_a_council_is_a_typed_proposition_and_a_tier_and_a_follow_an_option_number() {
        let extra = json!({"author_family": "x", "lenses": true, "mission": "m"});
        let with = |k: &str, v: Value| { let mut a = extra.clone(); a[k] = v; a };
        assert_eq!(request("council.start", &with("proposition", json!("Ship it?\nWhy not?"))).unwrap(), (Method::CouncilStart, json!({"proposition": "Ship it?\nWhy not?", "mission": "m"})));
        let mut t = with("proposition", json!("q"));
        t["tier"] = json!("frontier");
        assert_eq!(request("council.start", &t).unwrap().1, json!({"proposition": "q", "tier": "frontier", "mission": "m"}));
        for bad in [json!({"proposition": ""}), json!({"proposition": "  "}), json!({"proposition": "x".repeat(PROPOSITION_MAX + 1)}), json!({"proposition": "q", "tier": "huge"}), json!({"proposition": 1})] {
            assert!(request("council.start", &drawn(bad.clone())).is_none(), "{bad}");
        }
        assert!(request("council.start", &json!({"proposition": "x".repeat(PROPOSITION_MAX), "mission": "m"})).is_some());
        // Spec 138b §19.6 item 2 (V3): the sheet's seats pass as role ids; any other shape refuses the whole request.
        assert_eq!(request("council.start", &json!({"proposition": "q", "seats": ["architect", "builder", "red-team"], "mission": "m"})).unwrap().1, json!({"proposition": "q", "seats": ["architect", "builder", "red-team"], "mission": "m"}));
        for bad in [json!(["architect", "builder"]), json!(["a", "a", "b"]), json!(["a", "b", "<c>"]), json!("architect"), json!([1, 2, 3])] {
            assert!(request("council.start", &drawn(json!({"proposition": "q", "seats": bad}))).is_none(), "{bad}");
        }
        let h = "ab".repeat(32);
        let at = |extra: Value| { let mut a = json!({"council_id": "t_0001", "verdict_blake3": h, "mission": "m"}); for (k, v) in extra.as_object().unwrap() { a[k] = v.clone(); } a };
        assert_eq!(request("council.follow", &at(json!({}))).unwrap(), (Method::CouncilFollow, json!({"council_id": "t_0001", "verdict_blake3": h, "mission": "m"})));
        assert_eq!(request("council.follow", &at(json!({"option": 2, "again": true, "label": "Ship"}))).unwrap().1, json!({"council_id": "t_0001", "verdict_blake3": h, "option": 2, "again": true, "mission": "m"}));
        for bad in [json!({"option": "Ship"}), json!({"option": 0}), json!({"option": 6}), json!({"option": 1.5}), json!({"again": "yes"})] {
            assert!(request("council.follow", &at(bad.clone())).is_none(), "{bad}");
        }
        for bad in [json!({}), json!({"council_id": "t_0001"}), json!({"council_id": "../x", "verdict_blake3": h}), json!({"council_id": "t_0001", "verdict_blake3": "00"})] {
            assert!(request("council.follow", &drawn(bad.clone())).is_none(), "{bad}");
        }
        assert!([Method::CouncilStart, Method::CouncilFollow].iter().all(|m| m.asks() && m.grant() == "control"));
    }
}
