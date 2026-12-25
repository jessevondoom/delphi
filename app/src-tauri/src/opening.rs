//! Opening the project the operator picked (spec 151 §14.6 item 2, §17.1; spec 138b §21.2 item 2): what one pick does, from the line to the
//! mission the window then draws.
//!
//! The order is what keeps the window right. The home is read again, so a project that was removed, is on hold or has no folder is refused
//! before anything starts. Its Delphi is started only for a pick (`start`), one start at a time for each workspace. `app.project_open` is
//! then asked over a connection of its own, while the window still shows, and is still attached to, the project it was on. Only when that
//! answered does the window ask to be shown the new one ([`crate::bridge::Bridge::adopt`]). So a pick that fails, is refused, or was
//! dropped for a later one has changed nothing.

use std::path::Path;

use serde::Serialize;
use serde_json::{json, Value};

use crate::bridge::Bridge;
use crate::client::{Client, Error, Hello, Method};
use crate::locate::{self, Found, State};
use crate::projects::{self, Target};

/// The reasons of the daemon's own refusal of a project (spec 138b §23.2), passed on as they are.
const PROJECT_REASONS: [&str; 5] = ["unregistered", "on_hold", "folder_missing", "not_usable", "list_unreadable"];
/// The daemon's codes for a method it does not have, and for one a scope may not call.
const NO_METHOD: i64 = -32601;

/// A pick that was opened: the mission to draw, or none for a workspace by itself, whose first read names it (spec 138b §22.1 item 7), and
/// for one this app has no key for yet, which is shown only to be paired (`unpaired`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Opened {
    pub hash: String,
    pub project: Option<String>,
    pub mission: Option<String>,
    pub cards_only: bool,
    pub unpaired: bool,
    /// This app's own name there when its permission `control` is off: no mission is opened, and the project's History is what it may read
    /// (spec 138b §21.2 item 2).
    pub no_control: Option<String>,
    /// A newer conversation of the project could not be opened, so what waits in it cannot be shown (§23.2).
    pub passed_over: bool,
}

/// A pick that was not opened: one word the window makes its sentence from, and the program's own message for Details. `key`: this
/// app's own name there, when the permission `control` is off, for the one command that gives it (§14.7 item 3).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Refused {
    pub refused: &'static str,
    pub detail: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
}

fn no(refused: &'static str, detail: impl Into<String>) -> Refused {
    Refused { refused, detail: detail.into(), key: None }
}

/// The home a pick is made in.
pub struct Place<'a> {
    pub home: &'a Path,
    pub uid: u32,
}

fn answers(f: &Found) -> bool {
    f.answers || f.state == State::Unchecked
}

/// The Delphi of `t`'s workspace, started with `starter` (the workspace's name) when none runs and `start` is asked for.
fn running(bridge: &Bridge, at: &Place, t: &Target, start: bool, starter: &dyn Fn(&str) -> Result<String, String>) -> Result<Found, Refused> {
    let look = || locate::look(at.home, at.uid, &t.hash);
    if let Some(f) = look().filter(answers) {
        return Ok(f);
    }
    if !start {
        return Err(no("not_running", ""));
    }
    if !bridge.has_key() {
        return Err(no("not_paired", ""));
    }
    let lock = bridge.starting(&t.hash);
    let _one = lock.lock().unwrap_or_else(|e| e.into_inner());
    // Another pick of the same workspace may have started it meanwhile.
    if let Some(f) = look().filter(answers) {
        return Ok(f);
    }
    let said = starter(&t.workspace).map_err(|e| no("start_failed", e))?;
    look().filter(answers).ok_or_else(|| no("start_failed", said))
}

/// What a connection that did not open says.
fn unreached(e: Error) -> Refused {
    match e {
        Error::NotPaired => no("not_paired", ""),
        Error::Rpc { .. } => no("key_refused", e.to_string()),
        _ => no("unreachable", e.to_string()),
    }
}

/// The key's session on `f`, for `control`: refused with the one command when the key does not hold it, and as an older Delphi when that one
/// does not have `app.project_open`.
fn control(bridge: &Bridge, f: &Found) -> Result<(Client, bool), Refused> {
    if !f.app_socket.exists() {
        return Err(no("older", "it has no socket for the app"));
    }
    let (c, hello, name): (Client, Hello, String) = bridge.visit(f).map_err(unreached)?;
    if !hello.grants.iter().any(|g| g == "control") {
        return Err(Refused { key: Some(name), ..no("no_control", "") });
    }
    Ok((c, hello.methods.is_some_and(|m| m.iter().any(|m| m == Method::ProjectOpen.name()))))
}

/// `app.project_open {project_id}` at `f`: the mission it names, and whether it passed one over.
fn ask(bridge: &Bridge, f: &Found, project: &str) -> Result<(String, bool), Refused> {
    let (mut c, has) = control(bridge, f)?;
    if !has {
        return Err(no("older", "it does not know app.project_open"));
    }
    match c.call(Method::ProjectOpen, json!({ "project_id": project })) {
        Ok(v) => {
            let mission = crate::work::mission_id(&v["mission_id"]).filter(|_| v["project_id"] == project);
            mission.map(|m| (m.to_string(), v["passed_over"] == true)).ok_or_else(|| no("refused", "the answer named no mission of this project"))
        }
        Err(e) => Err(match &e {
            Error::Rpc { code: NO_METHOD, .. } => no("older", e.to_string()),
            Error::Rpc { data, .. } => {
                let word = PROJECT_REASONS.iter().copied().find(|r| data["reason"] == **r);
                no(word.unwrap_or("refused"), e.to_string())
            }
            _ => no("unreachable", e.to_string()),
        }),
    }
}

/// Open what `key` names, up to showing it. `start`: a pick, Try again or Open, which may start its Delphi; without it (the app opening, a
/// reconnect) one that does not run is refused with `not_running` and nothing starts.
pub fn open(bridge: &Bridge, at: &Place, key: &str, start: bool, starter: &dyn Fn(&str) -> Result<String, String>) -> Result<Opened, Refused> {
    let t = projects::target(at.home, at.uid, key).map_err(|w| no(w, ""))?;
    let f = running(bridge, at, &t, start, starter)?;
    let opened = Opened { hash: t.hash.clone(), project: t.project.clone(), mission: None, cards_only: t.cards_only, unpaired: false, no_control: None, passed_over: false };
    if !bridge.has_key() {
        return Ok(Opened { unpaired: true, ..opened });
    }
    match &t.project {
        Some(p) => match ask(bridge, &f, p) {
            Ok((mission, passed_over)) => Ok(Opened { mission: Some(mission), passed_over, ..opened }),
            // Reading a project takes no `control`: it is shown for reading, and nothing is opened.
            Err(Refused { refused: "no_control", key: Some(key), .. }) => Ok(Opened { no_control: Some(key), ..opened }),
            Err(why) => Err(why),
        },
        None => Ok(opened),
    }
}

/// Stop all tasks of a Delphi that is older than this app and cannot open a project (spec 138b §22.1 item 4): `app.task_cancel` with `all`
/// alone, which stops everything it runs, sent only there. The window says so first, and asks once.
pub fn stop_everything(bridge: &Bridge, at: &Place, key: &str) -> Result<Value, String> {
    let t = projects::target(at.home, at.uid, key).map_err(|_| "that is not in the list any more")?;
    let f = locate::look(at.home, at.uid, &t.hash).filter(answers).ok_or("Delphi is not running there")?;
    let (mut c, has) = control(bridge, &f).map_err(|r| if r.detail.is_empty() { r.refused.replace('_', " ") } else { r.detail })?;
    if has {
        return Err("this Delphi opens projects: pick one, and stop its tasks in Chat".into());
    }
    c.call(Method::TaskCancel, json!({ "all": true })).map_err(|e| e.to_string())
}
