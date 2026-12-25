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
        // Spec 152 AC-1, spec 151 §18.2: what `delphi connect <host> --status` says of each host. Its answer goes to the window only as
        // [`connect_status`] reduces it. It takes no parameter and writes nothing.
        "connect_status" => Some((Method::ConnectStatus, json!({}))),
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

/// Spec 151 §18.2: `app.connect_status`'s answer as the window gets it. The method's text can hold paths and words from a tool's own files,
/// so none of it passes here, a refusal's included: each host is one tag of six, with the needed parts that are missing or old.
pub fn connect_status(answer: Result<Value, String>) -> Result<Value, String> {
    let answer = answer.map_err(|_| "the status of the tools could not be read".to_string())?;
    let rows = answer["hosts"].as_array().map(Vec::as_slice).unwrap_or_default();
    let hosts: Vec<Value> = CONNECT_HOSTS
        .iter()
        .map(|host| {
            let mut mine = rows.iter().filter(|r| r["host"].as_str() == Some(host));
            let text = match (mine.next(), mine.next()) {
                (Some(r), None) if r["ok"] == true => r["output"].as_str(),
                _ => None,
            };
            let (tag, missing, old) = text.and_then(|t| parts_of(host, t)).map_or(("unknown", vec![], vec![]), |p| tag_of(&p));
            json!({"host": host, "tag": tag, "missing": missing, "old": old})
        })
        .collect();
    Ok(json!({ "hosts": hosts }))
}

/// What a needed part is reported as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Part {
    Good,
    Old,
    Missing,
    Incompatible,
}

/// The needed parts of one host, read from the lines `delphi connect <host> --status` prints (`crates/delphi/src/connect_cmd.rs`,
/// `connect_files.rs`). `None` when a line or a word is not one this app knows, a needed part has no line or two, or the text does not say
/// that a part is current: then nothing is claimed.
fn parts_of(host: &str, text: &str) -> Option<Vec<(&'static str, Part)>> {
    let plugin = matches!(host, "claude-code" | "copilot");
    let needed: [&'static str; 2] = if plugin { ["plugin", "launch"] } else { ["server", "section"] };
    let mut found: [Option<Part>; 2] = [None; 2];
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let Some(said) = line.strip_prefix(host).and_then(|l| l.strip_prefix(": ")) else {
            // The lines of a plugin host that name no host: what to do next, and this folder's push check.
            if plugin && ["next: ", "or: ", "pre-push label check: "].iter().any(|p| line.starts_with(p)) {
                continue;
            }
            return None;
        };
        let (label, rest) = said.split_once(": ")?;
        let (at, part) = if plugin {
            match label {
                "launch path" | "source" | "channel" => continue,
                "hooks file" if host == "copilot" => continue,
                "launchable" => (1, match rest.split(' ').next()? { "yes" => Part::Good, "no" => Part::Missing, _ => return None }),
                // Copilot's installed copy may record no release: then the plugin is there, and nothing says that it is current.
                "configured" if compared(rest) => (0, Part::Good),
                "stale" => (0, Part::Old),
                "missing" => (0, Part::Missing),
                "incompatible" => (0, Part::Incompatible),
                _ => return None,
            }
        } else {
            let word = rest.split(':').next()?;
            match (label, word) {
                // Not needed parts; their words are the same four.
                ("role files" | "hooks", "current" | "installed" | "stale" | "absent") => continue,
                // `installed`: the server's entry is the tool's own and runs `delphi mcp`; it carries no release to compare.
                ("server", "current" | "installed") => (0, Part::Good),
                ("instruction section", "current") => (1, Part::Good),
                ("server", "stale") => (0, Part::Old),
                ("instruction section", "stale") => (1, Part::Old),
                ("server", "absent") => (0, Part::Missing),
                ("instruction section", "absent") => (1, Part::Missing),
                _ => return None,
            }
        };
        if found[at].replace(part).is_some() {
            return None;
        }
    }
    Some(vec![(needed[0], found[0]?), (needed[1], found[1]?)])
}

/// Whether a `configured` plugin was compared with this release: "plugin 1.2.3 is installed and enabled", whole.
fn compared(detail: &str) -> bool {
    detail.strip_prefix("plugin ").and_then(|d| d.strip_suffix(" is installed and enabled")).is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
}

/// The tag of §18.2 item 1 for the parts found, with the names of the missing and the old ones. Being able to start Delphi is asked of a
/// plugin that is there; with no plugin the tool is not connected, whatever else is on this computer.
fn tag_of(parts: &[(&'static str, Part)]) -> (&'static str, Vec<&'static str>, Vec<&'static str>) {
    let named = |p: Part| parts.iter().filter(|(_, x)| *x == p).map(|(n, _)| *n).collect::<Vec<_>>();
    let (missing, old) = (named(Part::Missing), named(Part::Old));
    let tag = if !named(Part::Incompatible).is_empty() {
        "incompatible"
    } else if missing.len() == parts.len() || missing.contains(&"plugin") {
        "none"
    } else if !missing.is_empty() {
        "partly"
    } else if !old.is_empty() {
        "old"
    } else {
        "connected"
    };
    (tag, missing, old)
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

    const CONNECT_CMD: &str = include_str!("../../../crates/delphi/src/connect_cmd.rs");
    const CONNECT_FILES: &str = include_str!("../../../crates/delphi/src/connect_files.rs");
    const MCP_CHECK: &str = include_str!("../../../crates/delphi-engine/src/mcp_check.rs");
    const HOST_INSTALL: &str = include_str!("../../../crates/delphi-engine/src/host_install.rs");

    fn between<'a>(s: &'a str, from: &str, to: &str) -> &'a str {
        let i = s.find(from).unwrap_or_else(|| panic!("the source no longer has {from}"));
        &s[i..i + s[i..].find(to).unwrap_or_else(|| panic!("nothing closes {from}"))]
    }
    /// Every word an enum's `name()` gives, in order.
    fn words(of: &str, prefix: &str) -> Vec<String> {
        of.lines().filter_map(|l| l.trim().strip_prefix(prefix)?.split('"').nth(1).map(str::to_string)).collect()
    }
    /// One host's row of the reduced answer: its tag, and the missing and old parts.
    fn row(host: &str, output: &str) -> (String, Vec<String>, Vec<String>) {
        let v = connect_status(Ok(json!({"hosts": [{"host": host, "ok": true, "output": output}]}))).unwrap();
        let r = v["hosts"].as_array().unwrap().iter().find(|r| r["host"] == host).unwrap().clone();
        let list = |k: &str| r[k].as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect();
        (r["tag"].as_str().unwrap().into(), list("missing"), list("old"))
    }
    fn plugin(host: &str, state: &str, launch: &str) -> String {
        format!("{host}: {state}\n{host}: launchable: {launch}\n{host}: launch path: /made-up/.local/bin/delphi\n{host}: source: a/b\n{host}: channel: stable (x)\nnext: nothing to do\npre-push label check: installed in this project (x)")
    }
    fn files(host: &str, server: &str, section: &str) -> String {
        format!("{host}: server: {server}: /made-up/x\n{host}: instruction section: {section}: /made-up/y\n{host}: role files: absent: none\n{host}: hooks: installed: /made-up/z")
    }

    /// Spec 151 AC-A6-19: the lines are read from the source that prints them, so a changed line or word fails here.
    #[test]
    fn spec_151_ac_a6_19_the_status_lines_are_the_ones_delphi_connect_prints() {
        let status = between(CONNECT_CMD, "    if status {\n        println!", "return 0;");
        let printed: Vec<&str> = status.split("println!(\"").skip(1).map(|p| &p[..p.find('"').unwrap()]).collect();
        assert_eq!(printed, ["{}: {}: {}", "{}: launchable: {}", "{}: launch path: {}", "{}: source: {}", "{}: channel: {}", "copilot: hooks file: {}", "next: {}", "or:   {p} (the same update, run for you after you confirm its plan)"]);
        assert!(status.contains("t.host, pre.state.name(), sanitize(&pre.detail)") && status.contains("print_hook_line();"));
        let hook = between(include_str!("../../../crates/delphi/src/handling_cmd.rs"), "pub fn hook_line(", "\n}");
        assert_eq!(hook.matches("=> \"pre-push label check: ").count(), hook.matches("=> \"").count());
        assert!(CONNECT_FILES.contains("format!(\"{host}: {item}: {}: {}\", st.name(), sanitize(&d))"));
        assert!(MCP_CHECK.contains("format!(\"{} ({})\", if self.ok { \"yes\" } else { \"no\" }, self.detail)"));
        // The four parts of a host whose files Delphi writes, in their order.
        let check = between(HOST_INSTALL, "pub fn check(host: &str", "\n}\n");
        let items: Vec<&str> = check.split("out.push((\"").skip(1).map(|p| &p[..p.find('"').unwrap()]).collect();
        assert_eq!(items, ["server", "instruction section", "role files", "hooks"]);
        // What `configured` says when the release was compared, and what it says when it was not (Copilot).
        for real in ["format!(\"plugin {release} is installed and enabled\")", "\"the Delphi plugin is installed and enabled (its installed copy records no release, so it is not compared)\""] {
            assert!(MCP_CHECK.contains(real), "{real}");
        }
        let details: Vec<&str> = MCP_CHECK.split("state: State::Configured, detail: ").skip(1).map(|d| &d[..d.find(", fix").unwrap()]).collect();
        assert_eq!(details.len(), 3, "each `configured` is known here: {details:?}");
    }

    /// Spec 151 AC-A6-19, §18.2 item 1: every state of each needed part, by the words the source gives them.
    #[test]
    fn spec_151_ac_a6_19_every_state_of_each_part_has_its_tag() {
        let s = |t: &str, m: &[&str], o: &[&str]| (t.to_string(), m.iter().map(|x| x.to_string()).collect::<Vec<_>>(), o.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        let states = words(MCP_CHECK, "State::");
        assert_eq!(states, ["configured", "missing", "stale", "incompatible", "unknown", "unverified"]);
        for host in ["claude-code", "copilot"] {
            for state in &states {
                let line = if state == "configured" { "configured: plugin 0.7.5 is installed and enabled".to_string() } else { format!("{state}: some words") };
                let (yes, no) = match state.as_str() {
                    "configured" => (s("connected", &[], &[]), s("partly", &["launch"], &[])),
                    "missing" => (s("none", &["plugin"], &[]), s("none", &["plugin", "launch"], &[])),
                    "stale" => (s("old", &[], &["plugin"]), s("partly", &["launch"], &["plugin"])),
                    "incompatible" => (s("incompatible", &[], &[]), s("incompatible", &["launch"], &[])),
                    _ => (s("unknown", &[], &[]), s("unknown", &[], &[])),
                };
                assert_eq!(row(host, &plugin(host, &line, "yes (it is this binary)")), yes, "{host} {state}");
                assert_eq!(row(host, &plugin(host, &line, "no (nothing there)")), no, "{host} {state}");
                assert_eq!(row(host, &plugin(host, &line, "perhaps (x)")).0, "unknown", "{host} {state}");
            }
        }
        let uncompared = "configured: the Delphi plugin is installed and enabled (its installed copy records no release, so it is not compared)";
        assert_eq!(row("copilot", &plugin("copilot", uncompared, "yes (x)")).0, "unknown", "nothing says that it is current");
        assert_eq!(row("copilot", &format!("{}\ncopilot: hooks file: missing (x)\nor:   delphi connect copilot --update (x)", plugin("copilot", "stale: x", "yes (x)"))).0, "old");

        let four = words(HOST_INSTALL, "Status::");
        assert_eq!(four[..4], ["current", "stale", "installed", "absent"]);
        for host in ["agy", "codex", "gemini"] {
            for a in &four[..4] {
                for b in &four[..4] {
                    let want = match (a.as_str(), b.as_str()) {
                        (_, "installed") => s("unknown", &[], &[]),
                        ("current" | "installed", "current") => s("connected", &[], &[]),
                        ("current" | "installed", "stale") => s("old", &[], &["section"]),
                        ("current" | "installed", _) => s("partly", &["section"], &[]),
                        ("stale", "current") => s("old", &[], &["server"]),
                        ("stale", "stale") => s("old", &[], &["server", "section"]),
                        ("stale", _) => s("partly", &["section"], &["server"]),
                        (_, "current") => s("partly", &["server"], &[]),
                        (_, "stale") => s("partly", &["server"], &["section"]),
                        _ => s("none", &["server", "section"], &[]),
                    };
                    assert_eq!(row(host, &files(host, a, b)), want, "{host}: {a}, {b}");
                }
            }
        }
    }

    /// Spec 151 AC-A6-19, §18.2 items 1 and 2: what is not known claims nothing, and no text of the method passes, whatever it holds.
    #[test]
    fn spec_151_ac_a6_19_an_unknown_answer_is_not_known_and_no_text_passes() {
        let good = files("agy", "current", "current");
        for bad in ["", "agy: server: current: x", &format!("{good}\nagy: server: current: x"), &format!("{good}\nsomething else"), &format!("{good}\nagy: a new part: current: x"), &format!("{good}\nagy: hooks: odd: x").replace("agy: hooks: installed: /made-up/z\n", ""), &good.replace("agy: ", "codex: "), &format!("{good}\nnext: x"), &good.replace("server: current", "server: currently")] {
            assert_eq!(row("agy", bad), ("unknown".into(), vec![], vec![]), "{bad}");
        }
        let all_unknown = |v: &Value| v["hosts"].as_array().is_some_and(|h| h.len() == 5 && h.iter().all(|r| r["tag"] == "unknown"));
        for odd in [json!(null), json!({}), json!({"hosts": "x"}), json!({"hosts": [{"host": "agy", "ok": false, "output": good}]}), json!({"hosts": [{"host": "agy", "output": good}]}), json!({"hosts": [{"host": "agy", "ok": true, "output": good}, {"host": "agy", "ok": true, "output": good}]})] {
            assert!(all_unknown(&connect_status(Ok(odd.clone())).unwrap()), "{odd}");
        }
        let secret = "SECRET-/made-up/.codex/token";
        let rows: Vec<Value> = CONNECT_HOSTS.iter().flat_map(|h| [json!({"host": h, "ok": true, "extra": secret, "output": format!("{}\n{secret}", files(h, "current", secret))})]).collect();
        let mut fine = json!({"hosts": rows, "more": secret});
        assert!(!connect_status(Ok(fine.clone())).unwrap().to_string().contains("SECRET"));
        fine["hosts"][1]["output"] = json!(files("agy", "stale", "current").replace("/made-up/x", secret));
        let said = connect_status(Ok(fine)).unwrap();
        assert!(said["hosts"][1]["tag"] == "old" && !said.to_string().contains("SECRET"));
        assert_eq!(connect_status(Err(secret.into())).unwrap_err(), "the status of the tools could not be read");
        // The read takes nothing from the window, is the `read` grant's, and asks for no act.
        assert_eq!(read_params("connect_status", &json!({"host": "vim"})), Some((Method::ConnectStatus, json!({}))));
        assert!(Method::ConnectStatus.paired_only() && !Method::ConnectStatus.asks());
        let lib = include_str!("lib.rs");
        assert!(lib.contains("if what == \"connect_status\" {\n        return work::connect_status(bridge.work_read(&what, &arg));"), "reduced before the window or the app cache has it");
    }
}
