//! Host handoffs, sessions and missions from the window (spec 138b §2.2 P3; rows 46, 34, 35, 37).
//!
//! The window names what it reads by a fixed word (`handoffs`, `handoff`, `missions`, `context`) and what it does by a fixed act
//! (`resume`, `new_session`, `open_mission`). This module builds the daemon's parameters from those words and the ids the window sends,
//! each checked for the form the daemon gives it; a body, a title, a folder or any text the window drew never goes back. Each act's
//! nonce is bound to the drawn item and the daemon's hash of it: `handoff:<handoff id>`, `session:<mission id>`, `mission:<mission id>`
//! ([`bound`]), and the bridge reads the daemon again before issuing it (`crate::nonce::ListOf::Handoff`, `ListOf::Missions`).

use serde_json::{json, Value};

use crate::client::Method;
use crate::nonce::Bound;

/// A host handoff's id as the daemon makes one: `ho_host_` and a host session's id (8 to 32 lowercase letters and digits).
pub fn handoff_id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.strip_prefix("ho_host_").is_some_and(|r| (8..=32).contains(&r.len()) && r.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())))
}

/// A mission's id as the daemon takes one (lowercase letters, digits and `-`, at most 64, not starting with `-`), never a host session's.
pub fn mission_id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| !s.is_empty() && s.len() <= 64 && !s.starts_with('-') && !s.starts_with("host-") && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'))
}

/// The ids of a resume, as sent: a list of at most 64 ids each of its form; `[]` when absent.
fn ids(v: &Value, form: fn(&Value) -> Option<&str>) -> Option<Vec<Value>> {
    match v {
        Value::Null => Some(vec![]),
        Value::Array(a) if a.len() <= 64 => a.iter().map(|x| form(x).map(|s| json!(s))).collect(),
        _ => None,
    }
}

/// A task id as the daemon makes one: `t_` and 1 to 12 digits (the daemon checks the same form).
fn task_id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.strip_prefix("t_").is_some_and(|d| (1..=12).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit())))
}

fn hash(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

/// The reads that answer for one mission: each is sent with the mission the window shows (spec 138b §21.2 item 1), as `mission_id`, the
/// name these reads take it by. The bridge fills none in: without one the daemon answers for the mission it holds for the app, and says
/// which.
const OF_MISSION: [&str; 8] = ["handoffs", "handoff", "missions", "context", "settings", "research_running", "councils", "timeline"];

/// Those of [`OF_MISSION`] that also name the project the window shows.
const OF_PROJECT: [&str; 5] = ["handoffs", "handoff", "context", "missions", "timeline"];
/// Those of [`OF_PROJECT`] that need no mission: History, the missions and the handoffs of a project (spec 138b §21.2 items 2 and 6).
const OF_PROJECT_ALONE: [&str; 4] = ["handoffs", "handoff", "missions", "timeline"];

/// The parameters of a read, with the window's `mission` and `project_id` when it names them. `None` for a read the bridge does not make,
/// or a mission or a project that is not of its form.
pub fn read_params(what: &str, arg: &Value) -> Option<(Method, Value)> {
    let (method, mut params) = read_named(what, arg)?;
    if OF_MISSION.contains(&what) && !arg["mission"].is_null() {
        params["mission_id"] = json!(mission_id(&arg["mission"])?);
    }
    let of_project = if arg["mission"].is_null() { &OF_PROJECT_ALONE[..] } else { &OF_PROJECT[..] };
    if of_project.contains(&what) && !arg["project_id"].is_null() {
        params["project_id"] = json!(crate::ask::project_id(&arg["project_id"])?);
    }
    Some((method, params))
}

/// The method and parameters of a read the window names by `what`: the handoffs waiting and the missions (`read`); one handoff's body
/// by its id, and the session's context, the text only with `full` (`private`). `None` for any other word or an id not of its form.
fn read_named(what: &str, arg: &Value) -> Option<(Method, Value)> {
    match what {
        "handoffs" => Some((Method::HandoffList, json!({}))),
        "missions" => Some((Method::MissionsList, json!({}))),
        // Spec 138b §2.2 P7: the organization, read-only; it takes no parameter.
        "org" => Some((Method::OrgView, json!({}))),
        // Spec 138b §18.2 P8: what `/settings` shows, proposals as a count; it takes no parameter.
        "settings" => Some((Method::SettingsGet, json!({}))),
        // Spec 138b §18.2 P9: the running research, with no topic; it takes no parameter.
        "research_running" => Some((Method::ResearchRunning, json!({}))),
        // Spec 138b §19.6 (V3): every Council across missions (no parameter), and the start sheet's estimate for the seats asked, as
        // 3 to 5 distinct role ids (the daemon checks that each can take a seat), or none for the console's default seats.
        "councils" => Some((Method::CouncilsList, json!({}))),
        "council_estimate" => match &arg["seats"] {
            Value::Null => Some((Method::CouncilEstimate, json!({}))),
            v => Some((Method::CouncilEstimate, json!({"seats": crate::ask::seats(v)?}))),
        },
        // Spec 138b §19.7 item 2 (V5): the History timeline's milestones, by a zoom word, an optional time to page back from and an
        // optional page size; each checked for its form here, and nothing else the window sends is passed on.
        "timeline" => Some((Method::HistoryTimeline, timeline_params(arg)?)),
        // Spec 152 AC-1: what connecting or updating one host would do. It writes nothing.
        "connect_plan" => connect_of(arg).map(|(host, action)| (Method::ConnectPlan, json!({"host": host, "action": action}))),
        "handoff" => Some((Method::HandoffGet, json!({"handoff_id": handoff_id(&arg["id"])?}))),
        // Spec 138b §2.3 C2: the proposed rules and the accepted lessons (`private`); it takes no parameter.
        "rules" => Some((Method::RulesList, json!({}))),
        // Spec 138b §2.3 C3: the held research (`private`), of the workspace or of a registered project by its name.
        "held" => match &arg["project"] {
            Value::Null => Some((Method::PendingList, json!({}))),
            Value::String(p) if !p.is_empty() && p.len() <= 64 && p.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-')) => Some((Method::PendingList, json!({"project": p}))),
            _ => None,
        },
        "context" => match &arg["full"] {
            Value::Null | Value::Bool(false) => Some((Method::SessionContext, json!({}))),
            Value::Bool(true) => Some((Method::SessionContext, json!({"full": true}))),
            _ => None,
        },
        _ => None,
    }
}

/// The hosts `delphi connect` knows (`specs/152` §2.1; the daemon's `CONNECT_HOSTS`), and what this app offers for each: to connect it or to
/// update it (spec 151 §17.2 item 6). Removing one stays at a terminal.
const CONNECT_HOSTS: [&str; 5] = ["claude-code", "agy", "copilot", "codex", "gemini"];
const CONNECT_ACTIONS: [&str; 2] = ["connect", "update"];

/// The host and the action a plan or a run names, each one of those words and nothing else.
fn connect_of(arg: &Value) -> Option<(&'static str, &'static str)> {
    let one = |from: &[&'static str], v: &Value| from.iter().copied().find(|w| v.as_str() == Some(w));
    Some((one(&CONNECT_HOSTS, &arg["host"])?, one(&CONNECT_ACTIONS, &arg["action"])?))
}

/// `connect_run {host, action, plan_blake3, phrase}` (`specs/152` AC-2): the daemon's hash of the plan drawn, and the phrase the operator
/// typed, which is the action and the host. The daemon checks both against the plan it holds, once.
fn connect_params(arg: &Value) -> Option<(&'static [&'static str], Value)> {
    let (host, action) = connect_of(arg)?;
    let phrase = arg["phrase"].as_str().filter(|p| *p == format!("{action} {host}"))?;
    Some((&["act", "host", "action", "plan_blake3", "phrase"][..], json!({"host": host, "action": action, "plan_blake3": hash(&arg["plan_blake3"])?, "phrase": phrase})))
}

/// The parameters of the timeline read: `zoom` (`day`, `week` or `month`), `before` (an RFC 3339 time of at most 40 characters, digits,
/// `-`, `:`, `.`, `T`, `Z` and `+` only) and `limit` (1 to 500). `None` when one is not of its form.
fn timeline_params(arg: &Value) -> Option<Value> {
    let zoom = arg["zoom"].as_str().filter(|z| matches!(*z, "day" | "week" | "month"))?;
    let mut out = json!({ "zoom": zoom });
    match &arg["before"] {
        Value::Null => {}
        Value::String(t) if !t.is_empty() && t.len() <= 40 && t.bytes().all(|b| b.is_ascii_digit() || b"-:.TZ+".contains(&b)) => out["before"] = json!(t),
        _ => return None,
    }
    match &arg["limit"] {
        Value::Null => {}
        v => out["limit"] = json!(v.as_u64().filter(|n| (1..=500).contains(n))?),
    }
    Some(out)
}

/// The acts, by the word the window names them with, and the daemon's method for each.
pub const ACTS: [(&str, Method); 6] = [
    ("resume", Method::HandoffResume),
    ("new_session", Method::SessionNew),
    ("open_mission", Method::MissionOpen),
    // Spec 138b §2.2 P6: the restart banner's two answers.
    ("recovery_resume", Method::RecoveryResume),
    ("recovery_pause", Method::RecoveryPause),
    // Spec 152 AC-2, AC-3: Run on the connect card (`control`).
    ("connect_run", Method::ConnectRun),
];

/// The acts that start nothing and take no nonce (spec 138b §3: "Leave paused"; no seat either). A nonce sent with one is taken out
/// and never reaches the daemon.
pub const UNBOUND: [&str; 1] = ["recovery_pause"];

/// The item an act's arguments name, as they came (not yet checked for shape): what its nonce is spent against before the parameters
/// are built, so a malformed act uses its nonce up too. An unknown act is bound to no item the bridge ever issues a nonce for.
/// `None` for an act of [`UNBOUND`]: it spends no nonce. Spec 138b P6: Resume after a restart is bound to `recovery:<mission id>` and the
/// daemon's hash of the banner drawn. Spec 152: a connect is typed into a form, so it is bound to `settings`; its plan's hash goes to the
/// daemon, which holds the plan.
pub fn bound(arg: &Value) -> Option<Bound> {
    let s = |k: &str| arg[k].as_str().unwrap_or_default().to_string();
    let id = match arg["act"].as_str() {
        Some(a) if UNBOUND.contains(&a) => return None,
        Some("connect_run") => return Some(Bound::Form("settings")),
        Some("resume") => format!("handoff:{}", s("handoff_id")),
        Some("new_session") => format!("session:{}", s("mission_id")),
        Some("open_mission") => format!("mission:{}", s("mission_id")),
        Some("recovery_resume") => format!("recovery:{}", s("mission_id")),
        _ => String::new(),
    };
    Some(Bound::Item { id, hash: s("payload_blake3"), sel: None })
}

/// The method and parameters of an act (spec 138b §2.2 P3), from the window's `{act, handoff_id?, mission_id, payload_blake3}`:
/// `resume` a handoff by its id and the daemon's hash (never a folder: the daemon uses the mission's own project); `new_session` with the
/// hash of the session drawn; both in the mission they were drawn in, sent as `mission` (§21.2 item 1); `open_mission` by its id and the hash of its row. `None` when a field is missing or not of its shape, or one is sent that the act does
/// not take.
pub fn act_params(arg: &Value) -> Option<(Method, Value)> {
    let mut o = arg.as_object()?.clone();
    // The project the act was drawn in (§21.2 item 1), for the acts that start work: sent beside the mission, refused when it is no
    // project's id, and never dropped.
    let project = o.remove("project_id").filter(|p| !p.is_null());
    let (method, mut params) = act_of(&Value::Object(o))?;
    if let Some(p) = project {
        if !matches!(method, Method::HandoffResume | Method::SessionNew | Method::RecoveryResume) {
            return None;
        }
        params["project_id"] = json!(crate::ask::project_id(&p)?);
    }
    Some((method, params))
}

fn act_of(arg: &Value) -> Option<(Method, Value)> {
    let o = arg.as_object()?;
    let act = arg["act"].as_str()?;
    let method = ACTS.iter().find(|(a, _)| *a == act).map(|(_, m)| *m)?;
    if let Some(p) = p6_params(method, arg) {
        let (takes, params) = p?;
        return if o.keys().any(|k| !takes.contains(&k.as_str())) { None } else { Some((method, params)) };
    }
    let h = hash(&arg["payload_blake3"])?;
    let (takes, params): (&[&str], Value) = match method {
        Method::HandoffResume => (&["act", "handoff_id", "mission_id", "payload_blake3"], json!({"handoff_id": handoff_id(&arg["handoff_id"])?, "payload_blake3": h, "mission": mission_id(&arg["mission_id"])?})),
        Method::SessionNew => (&["act", "mission_id", "payload_blake3"], json!({"payload_blake3": h, "mission": mission_id(&arg["mission_id"])?})),
        _ => (&["act", "mission_id", "payload_blake3"], json!({"mission_id": mission_id(&arg["mission_id"])?, "payload_blake3": h})),
    };
    if o.keys().any(|k| !takes.contains(&k.as_str())) {
        return None;
    }
    Some((method, params))
}

/// The `work_act` command's body, after the window check: take the nonce out and spend it on the item the arguments name (spec 138b P6:
/// "Leave paused" spends none, [`UNBOUND`]), then build the parameters and `send` them. A missing, early, reused or wrong-item nonce, or a
/// malformed act, never reaches `send`.
pub fn act(nonces: &crate::nonce::Nonces, mut arg: Value, now: std::time::Instant, send: impl FnOnce(Method, Value) -> Result<Value, String>) -> Result<Value, String> {
    // Spec 138b §2.3 C2: `/retro`'s answers, unteach and the typed lesson, each with its own nonces (`crate::review`).
    if crate::review::is_act(&arg) {
        return crate::review::act(nonces, arg, now, send);
    }
    let presented = crate::nonce::strip(&mut arg);
    if let Some(bound) = bound(&arg) {
        nonces.take(presented.as_deref(), &bound, now).map_err(|r| r.words().to_string())?;
    }
    let Some((method, params)) = act_params(&arg) else {
        return Err("that is not an act this app sends, or one of its fields is not of the shape it takes".into());
    };
    send(method, params)
}

/// Spec 138b §2.2 P6's acts and spec 152's run: `Some(None)` when the act is one of them and a field is missing or not of its shape; `None` for any other act.
/// - `recovery_resume {mission_id, payload_blake3, task_ids}`: the banner's hash, the task ids it drew, at least one, and the mission it was
///   drawn in, which also names the nonce's item (sent as `mission`, §21.2 item 1);
/// - `recovery_pause {mission_id}`: the mission the banner was drawn for.
///
/// Resume names every task the banner drew (the daemon refuses a subset), so the nonce's hash, which covers every row drawn, binds the
/// exact selection.
#[allow(clippy::type_complexity)]
fn p6_params(method: Method, arg: &Value) -> Option<Option<(&'static [&'static str], Value)>> {
    let p: Option<(&'static [&'static str], Value)> = match method {
        Method::RecoveryResume => (|| {
            let mission = mission_id(&arg["mission_id"])?;
            let tasks = ids(&arg["task_ids"], task_id)?;
            if tasks.is_empty() {
                return None;
            }
            Some((&["act", "mission_id", "payload_blake3", "task_ids"][..], json!({"payload_blake3": hash(&arg["payload_blake3"])?, "task_ids": tasks, "mission": mission})))
        })(),
        Method::ConnectRun => connect_params(arg),
        Method::RecoveryPause => mission_id(&arg["mission_id"]).map(|m| (&["act", "mission_id"][..], json!({"mission_id": m}))),
        _ => return None,
    };
    Some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

    /// Spec 138b AC-8 (the bridge's half): an act is ids and the daemon's hash, never a folder, a body or a "latest"; the nonce's item is
    /// the drawn handoff, session or mission.
    #[test]
    fn spec_138b_ac_8_an_act_is_an_id_and_a_hash() {
        let resume = json!({"act": "resume", "handoff_id": "ho_host_abcdef0123456789", "mission_id": "m-tides", "payload_blake3": H});
        assert_eq!(act_params(&resume), Some((Method::HandoffResume, json!({"handoff_id": "ho_host_abcdef0123456789", "payload_blake3": H, "mission": "m-tides"}))));
        assert!(bound(&resume) == Some(Bound::Item { id: "handoff:ho_host_abcdef0123456789".into(), hash: H.into(), sel: None }));
        let new = json!({"act": "new_session", "mission_id": "m-tides", "payload_blake3": H});
        assert_eq!(act_params(&new), Some((Method::SessionNew, json!({"payload_blake3": H, "mission": "m-tides"}))));
        assert!(bound(&new) == Some(Bound::Item { id: "session:m-tides".into(), hash: H.into(), sel: None }));
        let open = json!({"act": "open_mission", "mission_id": "m-earlier", "payload_blake3": H});
        assert_eq!(act_params(&open), Some((Method::MissionOpen, json!({"mission_id": "m-earlier", "payload_blake3": H}))));
        assert!(bound(&open) == Some(Bound::Item { id: "mission:m-earlier".into(), hash: H.into(), sel: None }));
        for bad in [
            json!({"act": "resume", "mission_id": "m-tides", "payload_blake3": H}),
            // §21.2 item 1: no act of a mission goes out without the one it was drawn in.
            json!({"act": "resume", "handoff_id": "ho_host_abcdef0123456789", "payload_blake3": H}),
            json!({"act": "resume", "mission_id": "m-tides", "handoff_id": "latest", "payload_blake3": H}),
            json!({"act": "resume", "mission_id": "m-tides", "handoff_id": "ho_host_abcdef0123456789", "payload_blake3": H, "cwd": "/tmp"}),
            json!({"act": "resume", "mission_id": "m-tides", "handoff_id": "ho_host_abcdef0123456789", "payload_blake3": H, "body": "Objective: x"}),
            json!({"act": "resume", "mission_id": "m-tides", "handoff_id": "ho_host_ABCDEF0123456789", "payload_blake3": H}),
            json!({"act": "resume", "mission_id": "m-tides", "handoff_id": "ho_host_abcdef0123456789", "payload_blake3": "00"}),
            json!({"act": "open_mission", "mission_id": "host-abcdef0123456789", "payload_blake3": H}),
            json!({"act": "open_mission", "mission_id": "../x", "payload_blake3": H}),
            json!({"act": "open_mission", "mission_id": "m-1", "payload_blake3": H, "title": "x"}),
            json!({"act": "new_session", "payload_blake3": H}),
            json!({"act": "build", "mission_id": "m-1", "payload_blake3": H}),
            json!("resume"),
        ] {
            assert_eq!(act_params(&bad), None, "{bad}");
        }
        assert!(bound(&json!({"act": "x"})) == Some(Bound::Item { id: String::new(), hash: String::new(), sel: None }));
        // The reads: fixed words, a handoff by its id only, the context's text only on `full: true`.
        assert_eq!(read_params("handoff", &json!({"id": "ho_host_abcdef0123456789"})), Some((Method::HandoffGet, json!({"handoff_id": "ho_host_abcdef0123456789"}))));
        assert_eq!(read_params("context", &json!({"full": true})), Some((Method::SessionContext, json!({"full": true}))));
        assert_eq!(read_params("context", &json!({})), Some((Method::SessionContext, json!({}))));
        // Spec 138b P7: the organization by its word alone; whatever else the window sends is not passed on.
        assert_eq!(read_params("org", &json!({"name": "acme/plat", "action": "remove"})), Some((Method::OrgView, json!({}))));
        assert!(!Method::OrgView.asks() && Method::OrgView.paired_only());
        // Spec 138b §18.2 P8: the settings by their word alone; a key, a value or an id the window sends is not passed on.
        assert_eq!(read_params("settings", &json!({"key": "role_tier.builder", "value": "frontier", "id": "sg_1"})), Some((Method::SettingsGet, json!({}))));
        assert!(!Method::SettingsGet.asks() && Method::SettingsGet.paired_only() && !Method::PRIVATE.contains(&Method::SettingsGet));
        assert_eq!(read_params("research_running", &json!({"topic": "x", "run_id": "r-c1-0"})), Some((Method::ResearchRunning, json!({}))));
        assert!(!Method::ResearchRunning.asks() && Method::ResearchRunning.paired_only() && Method::ResearchCancel.asks());
        // Spec 138b §19.6 (V3): the Councils and the estimate are paired-only reads; the estimate takes role ids and nothing else.
        assert_eq!(read_params("councils", &json!({"mission": "m"})), Some((Method::CouncilsList, json!({"mission_id": "m"}))));
        assert_eq!(read_params("council_estimate", &json!({})), Some((Method::CouncilEstimate, json!({}))));
        assert_eq!(read_params("council_estimate", &json!({"seats": ["architect", "red-team", "strategist"], "proposition": "x"})), Some((Method::CouncilEstimate, json!({"seats": ["architect", "red-team", "strategist"]}))));
        for bad in [json!(["architect"]), json!(["a", "a", "b"]), json!(["Architect", "b", "c"]), json!("architect"), json!(["a", "b", "c", "d", "e", "f"])] {
            assert_eq!(read_params("council_estimate", &json!({"seats": bad})), None, "{bad}");
        }
        for m in [Method::CouncilsList, Method::CouncilEstimate] {
            assert!(!m.asks() && m.paired_only() && !Method::PRIVATE.contains(&m));
        }
        // Spec 138b §19.7 (V5): the timeline by its zoom word, a time and a page size, each of its form; anything else is not passed on.
        assert_eq!(read_params("timeline", &json!({"zoom": "week", "mission": "m1", "text": "x"})), Some((Method::HistoryTimeline, json!({"zoom": "week", "mission_id": "m1"}))));
        assert_eq!(read_params("timeline", &json!({"zoom": "day", "before": "2026-12-14T10:00:00.000Z", "limit": 50})), Some((Method::HistoryTimeline, json!({"zoom": "day", "before": "2026-12-14T10:00:00.000Z", "limit": 50}))));
        for bad in [json!({}), json!({"zoom": "year"}), json!({"zoom": "day", "before": "yesterday"}), json!({"zoom": "day", "before": 5}), json!({"zoom": "day", "limit": 0}), json!({"zoom": "day", "limit": 501}), json!({"zoom": "day", "limit": "9"})] {
            assert_eq!(read_params("timeline", &bad), None, "{bad}");
        }
        assert!(!Method::HistoryTimeline.asks() && Method::HistoryTimeline.paired_only() && !Method::PRIVATE.contains(&Method::HistoryTimeline));
        for (w, a) in [("handoff", json!({"id": "latest"})), ("handoff", json!({})), ("context", json!({"full": "yes"})), ("history", json!({})), ("notes", json!({})), ("org.action", json!({})), ("bundle", json!({})), ("settings.set", json!({})), ("settings.accept", json!({}))] {
            assert_eq!(read_params(w, &a), None, "{w} {a}");
        }
    }

    /// Spec 138b §21.2 item 1: each read of a mission carries the mission the window shows; one not of its form asks nothing; the bridge
    /// names none itself.
    #[test]
    fn spec_138b_a10_a_read_names_the_mission_the_window_shows_and_the_bridge_adds_none() {
        for (what, extra) in [("handoffs", json!({})), ("handoff", json!({"id": "ho_host_abcdef0123456789"})), ("missions", json!({})), ("context", json!({"full": true})), ("settings", json!({})), ("research_running", json!({})), ("councils", json!({})), ("timeline", json!({"zoom": "day"}))] {
            let mut arg = extra.clone();
            assert!(read_params(what, &arg).unwrap().1.get("mission_id").is_none(), "{what}: none is filled in");
            arg["mission"] = json!("m-tides");
            assert_eq!(read_params(what, &arg).unwrap().1["mission_id"], "m-tides", "{what}");
            for bad in [json!("../m"), json!("host-abcdef01"), json!(7), json!("")] {
                arg["mission"] = bad.clone();
                assert!(read_params(what, &arg).is_none(), "{what} {bad}");
            }
        }
        // A read of the whole workspace takes none.
        assert_eq!(read_params("org", &json!({"mission": "m-tides"})).unwrap().1, json!({}));
    }

    /// Spec 138b §21.2 item 1: the acts that start work, and the reads the daemon holds to a project, carry the project they were
    /// drawn in; one that is no project's id sends nothing, and an act that takes none is refused with one.
    #[test]
    fn spec_151_s13_an_act_and_a_read_name_the_project_they_were_drawn_in() {
        let p = "a".repeat(32);
        let with = |v: &Value, p: Value| { let mut v = v.clone(); v["project_id"] = p; v };
        let acts = [
            json!({"act": "resume", "mission_id": "m-tides", "handoff_id": "ho_host_abcdef0123456789", "payload_blake3": H}),
            json!({"act": "new_session", "mission_id": "m-tides", "payload_blake3": H}),
            json!({"act": "recovery_resume", "mission_id": "m-tides", "payload_blake3": H, "task_ids": ["t_0001"]}),
        ];
        for act in &acts {
            let (_, sent) = act_params(&with(act, json!(p))).unwrap();
            assert_eq!((sent["mission"].as_str(), sent["project_id"].as_str()), (Some("m-tides"), Some(p.as_str())), "{act}");
            assert!(act_params(act).unwrap().1.get("project_id").is_none());
            for bad in [json!("alpha"), json!(""), json!(7), json!("A".repeat(32))] {
                assert!(act_params(&with(act, bad.clone())).is_none(), "{act} {bad}");
            }
        }
        assert!(act_params(&with(&json!({"act": "recovery_pause", "mission_id": "m-tides"}), json!(p))).is_none());
        for (what, arg) in [("handoffs", json!({})), ("handoff", json!({"id": "ho_host_abcdef0123456789"})), ("context", json!({})), ("missions", json!({})), ("timeline", json!({"zoom": "day"}))] {
            let arg = with(&arg, json!(p));
            // Spec 138b §21.2 items 2 and 6 (A10-S4): a list of a project, and one of its handoffs, need no mission.
            let alone = read_params(what, &arg).unwrap().1;
            assert_eq!((alone.get("project_id").is_some(), alone.get("mission_id")), (what != "context", None), "{what}");
            let mut arg = arg;
            arg["mission"] = json!("m-tides");
            assert_eq!(read_params(what, &arg).unwrap().1["project_id"], json!(p), "{what}");
            assert!(read_params(what, &with(&arg, json!("alpha"))).is_none(), "{what}");
        }
    }

    /// Spec 138b AC-10, AC-17 and AC-2 (the bridge's half of P6): Resume is the banner's hash and the task ids it drew, bound to the
    /// banner's nonce; "Leave paused" spends no nonce. No timer act, mission, path or label is ever passed on.
    #[test]
    fn spec_138b_p6_acts_are_ids_and_a_hash() {
        let resume = json!({"act": "recovery_resume", "mission_id": "m-tides", "payload_blake3": H, "task_ids": ["t_0001"]});
        assert_eq!(act_params(&resume), Some((Method::RecoveryResume, json!({"payload_blake3": H, "task_ids": ["t_0001"], "mission": "m-tides"}))));
        assert!(bound(&resume) == Some(Bound::Item { id: "recovery:m-tides".into(), hash: H.into(), sel: None }));
        let pause = json!({"act": "recovery_pause", "mission_id": "m-tides"});
        assert_eq!(act_params(&pause), Some((Method::RecoveryPause, json!({"mission_id": "m-tides"}))));
        assert!(bound(&pause).is_none());
        for bad in [
            json!({"act": "recovery_resume", "mission_id": "m-tides", "payload_blake3": H}),
            json!({"act": "recovery_resume", "mission_id": "m-tides", "payload_blake3": H, "task_ids": []}),
            json!({"act": "recovery_resume", "mission_id": "m-tides", "payload_blake3": "00", "task_ids": ["t_0001"]}),
            json!({"act": "recovery_resume", "mission_id": "m-tides", "payload_blake3": H, "task_ids": ["$(rm -rf ~)"]}),
            json!({"act": "recovery_resume", "mission_id": "m-tides", "payload_blake3": H, "task_ids": ["t_0001"], "timer_ids": ["tm_0001"]}),
            json!({"act": "recovery_resume", "payload_blake3": H, "task_ids": ["t_0001"]}),
            json!({"act": "recovery_resume", "mission_id": "m-tides", "payload_blake3": H, "task_ids": ["t_0001"], "cwd": "/tmp"}),
            json!({"act": "recovery_resume", "mission_id": "m-tides", "payload_blake3": H, "task_ids": ["t_abc"]}),
            json!({"act": "recovery_resume", "mission_id": "m-tides", "payload_blake3": H, "task_ids": ["t_1234567890123"]}),
            json!({"act": "recovery_resume", "mission_id": "m-tides", "payload_blake3": H, "task_ids": vec!["t_1"; 65]}),
            json!({"act": "recovery_pause"}),
            json!({"act": "recovery_pause", "mission_id": "../m"}),
            json!({"act": "recovery_pause", "mission_id": "m-tides", "task_ids": ["t_0001"]}),
            json!({"act": "timer_set", "target": "orchestrator", "note": "x", "in_secs": 60}),
            json!({"act": "timer_cancel", "id": "tm_0001"}),
        ] {
            assert_eq!(act_params(&bad), None, "{bad}");
        }
        assert_eq!(read_params("timers", &json!({})), None, "no timer read");
        assert_eq!(read_params("timer", &json!({"id": "tm_0001"})), None, "no timer read");
    }

    /// Spec 151 §17.2 item 6 and spec 152 AC-1 to AC-3 (the bridge's half): a plan names one known host, to connect or to update; a run adds
    /// the plan's hash and the typed phrase, needs `control`, and spends the settings form's nonce, at least 500 ms old, first.
    #[test]
    fn spec_152_ac_3_a_connect_is_a_known_host_a_plans_hash_and_the_typed_phrase() {
        use std::time::{Duration, Instant};
        let ask = json!({"host": "codex", "action": "connect"});
        assert_eq!(read_params("connect_plan", &ask), Some((Method::ConnectPlan, ask.clone())));
        assert!(Method::ConnectPlan.paired_only() && !Method::ConnectPlan.asks() && Method::ConnectRun.grant() == "control");
        for bad in [json!({}), json!({"host": "vim", "action": "connect"}), json!({"host": "codex", "action": "remove"}), json!({"host": "codex; ls", "action": "connect"}), json!({"host": "codex"}), json!({"host": 1, "action": "connect"})] {
            assert_eq!(read_params("connect_plan", &bad), None, "{bad}");
        }
        let daemons = include_str!("../../../crates/delphi-engine/src/app_connect.rs");
        assert!(daemons.contains(&format!("pub const CONNECT_HOSTS: [&str; 5] = {CONNECT_HOSTS:?};")), "the daemon's hosts are these");
        let run = json!({"act": "connect_run", "host": "codex", "action": "update", "plan_blake3": H, "phrase": "update codex"});
        assert_eq!(act_params(&run), Some((Method::ConnectRun, json!({"host": "codex", "action": "update", "plan_blake3": H, "phrase": "update codex"}))));
        for (k, v) in [("host", json!("vim")), ("action", json!("remove")), ("action", json!("connect")), ("plan_blake3", json!("00")), ("phrase", json!("update")), ("phrase", Value::Null), ("argv", json!(["sh"]))] {
            let mut bad = run.clone();
            bad[k] = v;
            assert_eq!(act_params(&bad), None, "{bad}");
        }
        let (nonces, t0) = (crate::nonce::Nonces::new(), Instant::now());
        let form = json!({"form": "settings"});
        let fresh = |at: Instant| crate::nonce::issue_for(&nonces, &form, false, |_| unreachable!("a form is read from nowhere"), &|| at).unwrap();
        let sent = std::cell::RefCell::new(Vec::new());
        let go = |nonce: Option<String>, at: Instant| {
            let mut arg = run.clone();
            if let Some(n) = nonce {
                arg["nonce"] = json!(n);
            }
            act(&nonces, arg, at, |m, p| { sent.borrow_mut().push((m, p)); Ok(json!({"ok": true})) })
        };
        assert!(go(None, t0).is_err());
        assert!(go(Some(fresh(t0)), t0 + Duration::from_millis(499)).is_err());
        assert!(sent.borrow().is_empty());
        let n = fresh(t0);
        go(Some(n.clone()), t0 + Duration::from_millis(600)).unwrap();
        assert!(go(Some(n), t0 + Duration::from_secs(2)).is_err(), "used once");
        assert_eq!(sent.borrow().len(), 1);
        assert!(sent.borrow()[0].1.get("nonce").is_none());
    }
}
