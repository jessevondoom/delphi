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

/// A timer's id as the daemon makes one: `tm_` and four to nine digits (spec 138b P6).
pub fn timer_id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.strip_prefix("tm_").is_some_and(|d| (4..=9).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit())))
}

/// A role's id as the daemon names one: a lowercase letter, then lowercase letters, digits, `_` and `-`, at most 64.
fn role_id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| (1..=64).contains(&s.len()) && s.as_bytes()[0].is_ascii_lowercase() && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-'))
}

/// The longest timer note the daemon keeps (`timers::MAX_NOTE_CHARS`), and the furthest ahead and the shortest repeat it takes.
pub const TIMER_NOTE_MAX: usize = 500;
pub const TIMER_HORIZON_SECS: i64 = 30 * 86_400;
pub const TIMER_EVERY_MIN: i64 = 60;

/// The ids of a resume, as sent: a list of at most 64 ids each of its form; `[]` when absent.
fn ids(v: &Value, form: fn(&Value) -> Option<&str>) -> Option<Vec<Value>> {
    match v {
        Value::Null => Some(vec![]),
        Value::Array(a) if a.len() <= 64 => a.iter().map(|x| form(x).map(|s| json!(s))).collect(),
        _ => None,
    }
}

/// A task id as the daemon makes one: `t_` and letters or digits, at most 64.
fn task_id(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.len() <= 64 && s.strip_prefix("t_").is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')))
}

fn hash(v: &Value) -> Option<&str> {
    v.as_str().filter(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

/// The method and parameters of a read the window names by `what`: the handoffs waiting and the missions (`read`); one handoff's body
/// by its id, and the session's context, the text only with `full` (`private`). `None` for any other word or an id not of its form.
pub fn read_params(what: &str, arg: &Value) -> Option<(Method, Value)> {
    match what {
        "handoffs" => Some((Method::HandoffList, json!({}))),
        "missions" => Some((Method::MissionsList, json!({}))),
        // Spec 138b §2.2 P7: the organization, read-only; it takes no parameter.
        "org" => Some((Method::OrgView, json!({}))),
        // Spec 138b §2.2 P6 item 2: the timers (`read`; the daemon strips each prompt), and one timer's prompt by its id (`private`).
        "timers" => Some((Method::TimerList, json!({}))),
        "timer" => Some((Method::TimerGet, json!({"id": timer_id(&arg["id"])?}))),
        "handoff" => Some((Method::HandoffGet, json!({"handoff_id": handoff_id(&arg["id"])?}))),
        "context" => match &arg["full"] {
            Value::Null | Value::Bool(false) => Some((Method::SessionContext, json!({}))),
            Value::Bool(true) => Some((Method::SessionContext, json!({"full": true}))),
            _ => None,
        },
        _ => None,
    }
}

/// The acts, by the word the window names them with, and the daemon's method for each.
pub const ACTS: [(&str, Method); 7] = [
    ("resume", Method::HandoffResume),
    ("new_session", Method::SessionNew),
    ("open_mission", Method::MissionOpen),
    // Spec 138b §2.2 P6: the restart banner's two answers, and the timers panel's set and cancel.
    ("recovery_resume", Method::RecoveryResume),
    ("recovery_pause", Method::RecoveryPause),
    ("timer_set", Method::TimerSet),
    ("timer_cancel", Method::TimerCancel),
];

/// The acts that stop or narrow work and take no nonce (spec 138b §3: "Leave paused" and a timer's Cancel; no seat either). A nonce sent
/// with one is taken out and never reaches the daemon.
pub const UNBOUND: [&str; 2] = ["recovery_pause", "timer_cancel"];

/// The item an act's arguments name, as they came (not yet checked for shape): what its nonce is spent against before the parameters
/// are built, so a malformed act uses its nonce up too. An unknown act is bound to no item the bridge ever issues a nonce for.
/// `None` for an act of [`UNBOUND`]: it spends no nonce. Spec 138b P6: Resume after a restart is bound to `recovery:<mission id>` and the
/// daemon's hash of the banner drawn; a timer is set from the `timer` form.
pub fn bound(arg: &Value) -> Option<Bound> {
    let s = |k: &str| arg[k].as_str().unwrap_or_default().to_string();
    let id = match arg["act"].as_str() {
        Some(a) if UNBOUND.contains(&a) => return None,
        Some("timer_set") => return Some(Bound::Form("timer")),
        Some("resume") => format!("handoff:{}", s("handoff_id")),
        Some("new_session") => format!("session:{}", s("mission_id")),
        Some("open_mission") => format!("mission:{}", s("mission_id")),
        Some("recovery_resume") => format!("recovery:{}", s("mission_id")),
        _ => String::new(),
    };
    Some(Bound::Item { id, hash: s("payload_blake3"), sel: None })
}

/// The method and parameters of an act (spec 138b §2.2 P3), from the window's `{act, handoff_id | mission_id, payload_blake3}`:
/// `resume` a handoff by its id and the daemon's hash (never a folder: the daemon uses the mission's own project); `new_session` with the
/// hash of the session drawn (the mission id only names the nonce's item and is not sent: the daemon holds the app's mission);
/// `open_mission` by its id and the hash of its row. `None` when a field is missing or not of its shape, or one is sent that the act does
/// not take.
pub fn act_params(arg: &Value) -> Option<(Method, Value)> {
    let o = arg.as_object()?;
    let act = arg["act"].as_str()?;
    let method = ACTS.iter().find(|(a, _)| *a == act).map(|(_, m)| *m)?;
    if let Some(p) = p6_params(method, arg) {
        let (takes, params) = p?;
        return if o.keys().any(|k| !takes.contains(&k.as_str())) { None } else { Some((method, params)) };
    }
    let h = hash(&arg["payload_blake3"])?;
    let (takes, params): (&[&str], Value) = match method {
        Method::HandoffResume => (&["act", "handoff_id", "payload_blake3"], json!({"handoff_id": handoff_id(&arg["handoff_id"])?, "payload_blake3": h})),
        Method::SessionNew => {
            mission_id(&arg["mission_id"])?;
            (&["act", "mission_id", "payload_blake3"], json!({"payload_blake3": h}))
        }
        _ => (&["act", "mission_id", "payload_blake3"], json!({"mission_id": mission_id(&arg["mission_id"])?, "payload_blake3": h})),
    };
    if o.keys().any(|k| !takes.contains(&k.as_str())) {
        return None;
    }
    Some((method, params))
}

/// Spec 138b §2.2 P6's acts: `Some(None)` when the act is P6's and a field is missing or not of its shape; `None` for any other act.
/// - `recovery_resume {mission_id, payload_blake3, task_ids?, timer_ids?}`: the banner's hash and the ids it drew (the mission id only
///   names the nonce's item and is not sent: the daemon holds the app's mission);
/// - `recovery_pause {}`; `timer_cancel {id}`;
/// - `timer_set {target, note, in_secs, every_secs?}`: a role's id, the note the operator typed (1 to 500 characters), and whole seconds
///   within the daemon's limits. Never a time of day, a mission or a path.
#[allow(clippy::type_complexity)]
fn p6_params(method: Method, arg: &Value) -> Option<Option<(&'static [&'static str], Value)>> {
    let p: Option<(&'static [&'static str], Value)> = match method {
        Method::RecoveryResume => (|| {
            mission_id(&arg["mission_id"])?;
            let (tasks, timers) = (ids(&arg["task_ids"], task_id)?, ids(&arg["timer_ids"], timer_id)?);
            if tasks.is_empty() && timers.is_empty() {
                return None;
            }
            Some((&["act", "mission_id", "payload_blake3", "task_ids", "timer_ids"][..], json!({"payload_blake3": hash(&arg["payload_blake3"])?, "task_ids": tasks, "timer_ids": timers})))
        })(),
        Method::RecoveryPause => Some((&["act"][..], json!({}))),
        Method::TimerCancel => timer_id(&arg["id"]).map(|id| (&["act", "id"][..], json!({"id": id}))),
        Method::TimerSet => (|| {
            let note = arg["note"].as_str().map(str::trim).filter(|n| !n.is_empty() && n.chars().count() <= TIMER_NOTE_MAX)?;
            let in_secs = arg["in_secs"].as_i64().filter(|s| (1..=TIMER_HORIZON_SECS).contains(s))?;
            let mut params = json!({"target": role_id(&arg["target"])?, "note": note, "in_secs": in_secs});
            match &arg["every_secs"] {
                Value::Null => {}
                v => params["every_secs"] = json!(v.as_i64().filter(|e| (TIMER_EVERY_MIN..=TIMER_HORIZON_SECS).contains(e))?),
            }
            Some((&["act", "target", "note", "in_secs", "every_secs"][..], params))
        })(),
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
        let resume = json!({"act": "resume", "handoff_id": "ho_host_abcdef0123456789", "payload_blake3": H});
        assert_eq!(act_params(&resume), Some((Method::HandoffResume, json!({"handoff_id": "ho_host_abcdef0123456789", "payload_blake3": H}))));
        assert!(bound(&resume) == Some(Bound::Item { id: "handoff:ho_host_abcdef0123456789".into(), hash: H.into(), sel: None }));
        let new = json!({"act": "new_session", "mission_id": "m-tides", "payload_blake3": H});
        assert_eq!(act_params(&new), Some((Method::SessionNew, json!({"payload_blake3": H}))));
        assert!(bound(&new) == Some(Bound::Item { id: "session:m-tides".into(), hash: H.into(), sel: None }));
        let open = json!({"act": "open_mission", "mission_id": "m-earlier", "payload_blake3": H});
        assert_eq!(act_params(&open), Some((Method::MissionOpen, json!({"mission_id": "m-earlier", "payload_blake3": H}))));
        assert!(bound(&open) == Some(Bound::Item { id: "mission:m-earlier".into(), hash: H.into(), sel: None }));
        for bad in [
            json!({"act": "resume", "payload_blake3": H}),
            json!({"act": "resume", "handoff_id": "latest", "payload_blake3": H}),
            json!({"act": "resume", "handoff_id": "ho_host_abcdef0123456789", "payload_blake3": H, "cwd": "/tmp"}),
            json!({"act": "resume", "handoff_id": "ho_host_abcdef0123456789", "payload_blake3": H, "body": "Objective: x"}),
            json!({"act": "resume", "handoff_id": "ho_host_ABCDEF0123456789", "payload_blake3": H}),
            json!({"act": "resume", "handoff_id": "ho_host_abcdef0123456789", "payload_blake3": "00"}),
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
        for (w, a) in [("handoff", json!({"id": "latest"})), ("handoff", json!({})), ("context", json!({"full": "yes"})), ("history", json!({})), ("notes", json!({})), ("org.action", json!({})), ("bundle", json!({}))] {
            assert_eq!(read_params(w, &a), None, "{w} {a}");
        }
    }

    /// Spec 138b AC-10, AC-17 and AC-2 (the bridge's half of P6): Resume is the banner's hash and the ids it drew, bound to the banner's
    /// nonce; a timer is a role, the typed note and whole seconds, from the `timer` form; "Leave paused" and Cancel spend no nonce. No
    /// time of day, mission, path or label is ever passed on.
    #[test]
    fn spec_138b_p6_acts_are_ids_a_hash_and_typed_words() {
        let resume = json!({"act": "recovery_resume", "mission_id": "m-tides", "payload_blake3": H, "task_ids": ["t_0001"], "timer_ids": ["tm_0003"]});
        assert_eq!(act_params(&resume), Some((Method::RecoveryResume, json!({"payload_blake3": H, "task_ids": ["t_0001"], "timer_ids": ["tm_0003"]}))));
        assert!(bound(&resume) == Some(Bound::Item { id: "recovery:m-tides".into(), hash: H.into(), sel: None }));
        let set = json!({"act": "timer_set", "target": "orchestrator", "note": "  look at CI  ", "in_secs": 600});
        assert_eq!(act_params(&set), Some((Method::TimerSet, json!({"target": "orchestrator", "note": "look at CI", "in_secs": 600}))));
        assert!(bound(&set) == Some(Bound::Form("timer")));
        assert_eq!(act_params(&json!({"act": "recovery_pause"})), Some((Method::RecoveryPause, json!({}))));
        assert_eq!(act_params(&json!({"act": "timer_cancel", "id": "tm_0003"})), Some((Method::TimerCancel, json!({"id": "tm_0003"}))));
        assert!(bound(&json!({"act": "recovery_pause"})).is_none() && bound(&json!({"act": "timer_cancel", "id": "tm_0003"})).is_none());
        for bad in [
            json!({"act": "recovery_resume", "mission_id": "m-tides", "payload_blake3": H}),
            json!({"act": "recovery_resume", "mission_id": "m-tides", "payload_blake3": "00", "task_ids": ["t_0001"]}),
            json!({"act": "recovery_resume", "mission_id": "m-tides", "payload_blake3": H, "task_ids": ["$(rm -rf ~)"]}),
            json!({"act": "recovery_resume", "mission_id": "m-tides", "payload_blake3": H, "timer_ids": ["tm_1"]}),
            json!({"act": "recovery_resume", "payload_blake3": H, "task_ids": ["t_0001"]}),
            json!({"act": "recovery_resume", "mission_id": "m-tides", "payload_blake3": H, "task_ids": ["t_0001"], "cwd": "/tmp"}),
            json!({"act": "recovery_pause", "mission_id": "m-tides"}),
            json!({"act": "timer_cancel", "id": "../tm_0001"}),
            json!({"act": "timer_cancel"}),
            json!({"act": "timer_set", "target": "orchestrator", "note": "", "in_secs": 60}),
            json!({"act": "timer_set", "target": "orchestrator", "note": "x".repeat(501), "in_secs": 60}),
            json!({"act": "timer_set", "target": "Orchestrator <b>", "note": "x", "in_secs": 60}),
            json!({"act": "timer_set", "target": "orchestrator", "note": "x", "in_secs": 0}),
            json!({"act": "timer_set", "target": "orchestrator", "note": "x", "in_secs": 60, "every_secs": 5}),
            json!({"act": "timer_set", "target": "orchestrator", "note": "x", "in_secs": 60, "at": "2027-01-01T00:00:00Z"}),
            json!({"act": "timer_set", "target": "orchestrator", "note": "x", "in_secs": 60, "mission_id": "m-1"}),
        ] {
            assert_eq!(act_params(&bad), None, "{bad}");
        }
        assert_eq!(read_params("timers", &json!({"id": "tm_0001"})), Some((Method::TimerList, json!({}))));
        assert_eq!(read_params("timer", &json!({"id": "tm_0001"})), Some((Method::TimerGet, json!({"id": "tm_0001"}))));
        assert_eq!(read_params("timer", &json!({"id": "latest"})), None);
    }
}
