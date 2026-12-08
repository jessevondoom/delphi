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
pub const ACTS: [(&str, Method); 3] = [("resume", Method::HandoffResume), ("new_session", Method::SessionNew), ("open_mission", Method::MissionOpen)];

/// The item an act's arguments name, as they came (not yet checked for shape): what its nonce is spent against before the parameters
/// are built, so a malformed act uses its nonce up too. An unknown act is bound to no item the bridge ever issues a nonce for.
pub fn bound(arg: &Value) -> Bound {
    let s = |k: &str| arg[k].as_str().unwrap_or_default().to_string();
    let id = match arg["act"].as_str() {
        Some("resume") => format!("handoff:{}", s("handoff_id")),
        Some("new_session") => format!("session:{}", s("mission_id")),
        Some("open_mission") => format!("mission:{}", s("mission_id")),
        _ => String::new(),
    };
    Bound::Item { id, hash: s("payload_blake3"), sel: None }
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
        assert!(bound(&resume) == Bound::Item { id: "handoff:ho_host_abcdef0123456789".into(), hash: H.into(), sel: None });
        let new = json!({"act": "new_session", "mission_id": "m-tides", "payload_blake3": H});
        assert_eq!(act_params(&new), Some((Method::SessionNew, json!({"payload_blake3": H}))));
        assert!(bound(&new) == Bound::Item { id: "session:m-tides".into(), hash: H.into(), sel: None });
        let open = json!({"act": "open_mission", "mission_id": "m-earlier", "payload_blake3": H});
        assert_eq!(act_params(&open), Some((Method::MissionOpen, json!({"mission_id": "m-earlier", "payload_blake3": H}))));
        assert!(bound(&open) == Bound::Item { id: "mission:m-earlier".into(), hash: H.into(), sel: None });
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
        assert!(bound(&json!({"act": "x"})) == Bound::Item { id: String::new(), hash: String::new(), sel: None });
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
}
