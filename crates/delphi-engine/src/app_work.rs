//! Host handoffs, sessions and missions from the desktop app (`specs/138b` §2.2 P3; rows 46, 34, 35, 37).
//!
//! - **The app's mission.** The app works in the daemon's open mission until the operator reopens another with `app.mission_open`
//!   (`control`, the seat, fenced at commit); from then on the app's reads that name no mission, its turns and its Councils use that one,
//!   until another is reopened or the daemon restarts. The window never names the mission a turn goes to: the daemon holds it.
//! - **Lists under `read`** (`app.handoff_list`, `app.missions_list`): ids, a host word, times, sizes, flags and the daemon's hashes. No
//!   handoff body, no title, nothing the operator typed beyond a mission's id (the form a mission id has: lowercase letters, digits, `-`).
//! - **Bodies under `private`** (`app.handoff_get`, `app.session_context`): a handoff's body is a host's text and can quote the operator;
//!   the context is the operator's prompts and the replies. Neither read writes anything, starts anything or delivers anything.
//! - **Acts under `control`** (`app.handoff_resume`, `app.session_new`, `app.mission_open`), none needing the seat since `specs/138a`
//!   §13.2 item 3, and each bound by the daemon's hash of what the app drew. A resumed handoff has no default (no "latest"), uses the mission's own
//!   project and never a folder from the app, goes through the messenger envelope check `handoff.resume` uses (`specs/001` A6-S3), and its
//!   task carries the handoff's taint with the host as author (AC-23), the operator's choice recorded apart as `by: app:<key name>`.

use super::{err, EngineService, Running};
use crate::mission::MissionState;
use delphi_core::proto::{code, RpcError};
use delphi_core::server::RpcOutcome;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Instant, SystemTime};

/// The prefix of a host handoff's id in the app: the id `handoff_put` gives it, `ho_host_<session>`.
pub const HANDOFF_PREFIX: &str = "ho_host_";
/// The most handoffs `app.handoff_list` returns, newest first.
pub const HANDOFFS_MAX: usize = 50;
/// The most missions `app.missions_list` returns, newest first.
pub const MISSIONS_MAX: usize = 200;

/// The fixed refusals of this module, so the window can match them with anchored patterns.
pub const NO_HANDOFF_ID: &str = "`handoff_id` is required: the app resumes the handoff it opened, and there is no \"latest\"";
pub const HANDOFF_CHANGED: &str = "the handoff changed since it was drawn: open it again";
pub const HANDOFF_GONE: &str = "no host handoff with that id waits for this mission's project";
pub const HANDOFF_TAMPERED: &str = "this handoff was changed after its host left it: it is not shown or resumed";
pub const HANDOFF_NO_ENVELOPE: &str = "this handoff has no envelope from its host, so it cannot be checked: resume it at a terminal with /resume-host";
pub const HANDOFF_CONSUMED: &str = "this handoff was already resumed";

/// The marker a resumed handoff leaves beside `handoff.json` in its host session's folder: the hash of the handoff file it consumed.
/// A host that leaves a new handoff writes a new file, whose hash differs, so the new one waits again.
pub const CONSUMED_FILE: &str = "handoff.resumed";

/// The hash of a host session's handoff file as it is now, or `None` when there is none.
fn handoff_file_hash(dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(dir.join("handoff.json")).ok()?;
    Some(delphi_core::canonical::payload_blake3(&json!(text)))
}

/// Whether the handoff now in `dir` was resumed already (by the app or the console).
pub fn handoff_consumed(dir: &Path) -> bool {
    match (handoff_file_hash(dir), std::fs::read_to_string(dir.join(CONSUMED_FILE))) {
        (Some(now), Ok(done)) => done.trim() == now,
        _ => false,
    }
}

/// Record that the handoff now in `dir` was resumed: written to a temporary file and renamed, so a reader sees all of it or none.
/// The caller holds the daemon's host gate, which `handoff_put` holds too, so the file cannot change between the check and here.
pub fn mark_consumed(dir: &Path) -> std::io::Result<()> {
    let now = handoff_file_hash(dir).ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no handoff"))?;
    let tmp = dir.join(format!("{CONSUMED_FILE}.tmp"));
    std::fs::write(&tmp, now)?;
    std::fs::rename(&tmp, dir.join(CONSUMED_FILE))
}
pub const SESSION_CHANGED: &str = "the session changed since it was drawn: read the missions again";
pub const MISSION_CHANGED: &str = "the mission changed since it was drawn: read the missions again";
pub const MISSION_GONE: &str = "no mission has that id";
pub const MISSION_HOST: &str = "a host session's mission is not reopened from the app";

/// A host session's id, as `handoff_put` takes one: 8 to 32 lowercase letters and digits.
fn host_session(s: &str) -> bool {
    (8..=32).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
}

/// The session a handoff id names (`ho_host_<session>`), or `None` for anything else.
pub fn handoff_session(id: &str) -> Option<&str> {
    id.strip_prefix(HANDOFF_PREFIX).filter(|s| host_session(s))
}

/// A content hash as the app sends one back: 64 lowercase hex digits.
fn hash_form(v: &Value) -> Option<&str> {
    v.as_str().filter(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)))
}

/// The host word of a handoff: the tool of `host:<tool>/<model>` (the label the daemon built at `handoff_put`), letters, digits, `.`,
/// `_` and `-` only, at most 40; `unknown` for anything else. An identifier, never a sentence.
pub fn host_word(caller_agent: &str) -> String {
    let tool = caller_agent.strip_prefix("host:").and_then(|r| r.split('/').next()).unwrap_or("");
    let ok = !tool.is_empty() && tool.len() <= 40 && tool.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
    if ok { tool.to_string() } else { "unknown".to_string() }
}

/// The author a resumed handoff's task names: the daemon's label for the host, `host:<tool>/<model>`, held to the characters the daemon
/// writes it with; `host:unknown` for anything else.
pub fn host_author(caller_agent: &str) -> String {
    let ok = caller_agent.starts_with("host:") && caller_agent.len() <= 90 && caller_agent.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b':' | b'/'));
    if ok { caller_agent.to_string() } else { "host:unknown".to_string() }
}

/// A handoff's body as the task that resumes it reads it: the contract (objective, the conversation the host sent, constraints, expected
/// output) and the pointers, as [`crate::host_rpc::resume_prompt`] puts them between its markers.
pub fn handoff_body(env: &crate::handoff::HandoffEnvelope) -> String {
    let points: Vec<String> = env.context_pointers.iter().map(|p| format!("- {}: {}", p.uri, p.reason)).collect();
    format!("{}\nPointers:\n{}", env.contract_text(), if points.is_empty() { "(none)".to_string() } else { points.join("\n") })
}

/// The daemon's hash over what the app draws of a handoff (§2.2 P3 item 1): its id, body, host, taint, bound role, and the role it runs
/// as (with whether that is the orchestrator's fallback), so a role that stops being able to work after the handoff was drawn is refused.
pub fn handoff_hash(id: &str, body: &str, host: &str, taint: &str, target: &str, runs_as: &str) -> String {
    delphi_core::canonical::payload_blake3(&json!({"handoff_id": id, "body": body, "host": host, "taint": taint, "target_agent": target, "runs_as": runs_as, "falls_back": runs_as != target}))
}

/// The daemon's hash of a mission's session as the app drew it.
pub fn session_hash(mission: &str, session: &str) -> String {
    delphi_core::canonical::payload_blake3(&json!({"mission_id": mission, "session_id": session}))
}

/// The daemon's hash of a mission row as the app drew it: its id and its scope stamp (a project, `held:`, or none), so a mission held
/// since it was drawn is not reopened on an old row.
pub fn mission_hash(mission: &str, stamp: &str) -> String {
    delphi_core::canonical::payload_blake3(&json!({"mission_id": mission, "scope": stamp}))
}

/// The handoffs of host sessions of the project scope `project` (none: the home), newest first: the session, its folder, when the
/// handoff was written and its size. A handoff of another project is never listed (as [`crate::host_rpc::read_handoff`]).
pub fn handoffs_of(ws_dir: &Path, project: Option<&str>) -> Vec<(String, PathBuf, SystemTime, u64)> {
    let mut found: Vec<(String, PathBuf, SystemTime, u64)> = delphi_core::sessions::dirs(ws_dir)
        .into_iter()
        .filter_map(|(name, dir)| {
            let session = name.strip_prefix("host-").filter(|s| host_session(s))?.to_string();
            let meta = std::fs::symlink_metadata(dir.join("handoff.json")).ok().filter(|m| m.is_file())?;
            let scope = std::fs::read_to_string(dir.join("scope")).ok().map(|s| s.trim().to_string());
            (scope.as_deref() == project).then(|| (session, dir, meta.modified().unwrap_or(std::time::UNIX_EPOCH), meta.len()))
        })
        .collect();
    found.sort_by(|a, b| b.2.cmp(&a.2).then_with(|| b.0.cmp(&a.0)));
    found.truncate(HANDOFFS_MAX);
    found
}

fn rfc3339(t: SystemTime) -> String {
    let d = t.duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    delphi_core::time::format_unix_millis(d.as_secs() as i64, d.subsec_millis())
}

/// The newest modification time of a mission's event files, else of its folder (as `delphi missions` reads it).
pub(super) fn last_activity(dir: &Path) -> Option<SystemTime> {
    let newest = std::fs::read_dir(dir.join("events")).ok().and_then(|r| r.flatten().filter_map(|e| e.metadata().and_then(|m| m.modified()).ok()).max());
    newest.or_else(|| std::fs::metadata(dir).and_then(|m| m.modified()).ok())
}

impl EngineService {
    /// The mission the app works in: the one it reopened, else the daemon's open one.
    pub(crate) fn app_mission(&self) -> String {
        self.app_asked.lock().unwrap().mission.clone().unwrap_or_else(|| self.default_mission.clone())
    }

    /// The parameters of a state read an app session sends without a mission (`observe.state`, `observe.snapshot`, `session.snapshot`,
    /// `budget.get`): the app's mission is added, so the window shows the mission it reopened. Every other call is left as it came.
    ///
    /// A mission the app does name here, and in `usage.get`, must exist: these reads open what they are given, and an app's read never
    /// makes a mission (`specs/138b` §21.2 item 1). The same holds on the narrator socket, where an app with no paired key reads: that
    /// socket is read-only. It is given no mission it does not name, so its reads stay the daemon's own mission's.
    pub(crate) fn app_scoped(&self, method: &str, params: Value, scope: delphi_core::proto::Scope) -> Result<Value, RpcError> {
        use delphi_core::proto::Scope;
        let state = matches!(method, "observe.state" | "observe.snapshot" | "session.snapshot" | "budget.get");
        if !matches!(scope, Scope::App | Scope::Narrator) || !(state || method == "usage.get") {
            return Ok(params);
        }
        if !params["mission_id"].is_null() || !params["project_id"].is_null() {
            self.app_mission_id(&params)?;
        }
        Ok(if state && scope == Scope::App { self.with_app_mission(params) } else { params })
    }

    fn with_app_mission(&self, mut params: Value) -> Value {
        let Some(m) = self.app_asked.lock().unwrap().mission.clone() else { return params };
        if params.is_null() {
            params = json!({});
        }
        // Only when the call names no mission: one it names is taken as named (and checked by the method as before).
        if let Some(o) = params.as_object_mut().filter(|o| o.get("mission_id").is_none_or(Value::is_null)) {
            o.insert("mission_id".into(), json!(m));
        }
        params
    }

    /// The app's mission, loaded; refused when it was opened in a held folder or its project moved (`specs/058` §23.2 R4).
    pub(super) async fn app_mission_unheld(&self) -> Result<Arc<MissionState>, RpcError> {
        let m = self.app_existing_mission(&json!({})).await?;
        if let Some(line) = crate::scope::held_call(&self.engine.ws.dir, &m.dir, Path::new("")) {
            return Err(err(code::FORBIDDEN, line));
        }
        Ok(m)
    }

    /// The mission an act works in (`specs/138b` §21.2 item 1): the one it names, which must exist and not be held, whatever mission the
    /// daemon has open for the app, and whose project is admitted ([`super::app_project`]). An app from before that amendment names none: its act
    /// works in the app's mission, as it did, in a workspace with no project, and is refused in one that has some (slice A10-S4).
    pub(super) async fn act_mission(&self, p: &Value) -> Result<Arc<MissionState>, RpcError> {
        match &p["mission"] {
            Value::Null if p["project_id"].is_null() => {
                super::app_project::unplaced(&self.engine.ws.dir)?;
                self.app_mission_unheld().await
            }
            _ => self.work_mission(p).await,
        }
    }

    /// The project a mission is stamped with, as the handoffs are scoped (none: the home). One taken out of the registry is still that
    /// project, never the home, whose handoffs are not its own (§21.2 item 4).
    fn mission_project(&self, m: &MissionState) -> Option<String> {
        if let Some(id) = crate::scope::stamped_project(&m.dir) {
            return Some(id.as_str().to_string());
        }
        match crate::scope::mission_scope_of(&self.engine.ws.dir, &m.dir) {
            crate::scope::MissionScope::Project(id) => Some(id.as_str().to_string()),
            _ => None,
        }
    }

    /// The role a handoff's task would run as: its bound `target_agent`, or the orchestrator when that role cannot work here, as
    /// `handoff.resume` does.
    fn handoff_runs_as(&self, target: &str) -> String {
        if crate::host_rpc::servable_role(&self.engine.ws, target).is_ok() && self.engine.can_work(target) {
            target.to_string()
        } else {
            "orchestrator".to_string()
        }
    }

    /// `app.handoff_list {mission_id?, project_id?}` (`read`): the host handoffs waiting for the mission's project, or for the registered
    /// project named alone, newest first; ids, a host word, times and sizes only. A mission opened in a held folder lists none.
    pub(super) async fn handoff_list_for_app(&self, p: Value) -> RpcOutcome {
        let ws = self.engine.ws.dir.clone();
        let (mission, project) = match self.listed_project(&p)? {
            Some(id) => (None, Some(id.as_str().to_string())),
            None => {
                let m = self.app_existing_mission(&p).await?;
                if crate::scope::held_call(&ws, &m.dir, Path::new("")).is_some() {
                    return Ok(json!({"mission_id": m.id, "held": true, "handoffs": []}));
                }
                (Some(m.id.clone()), self.mission_project(&m))
            }
        };
        let rows = tokio::task::spawn_blocking(move || {
            handoffs_of(&ws, project.as_deref())
                .into_iter()
                .filter(|(_, dir, _, _)| !handoff_consumed(dir))
                .map(|(session, dir, at, size)| {
                    let host = std::fs::read_to_string(dir.join("handoff.json")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v["caller_agent"].as_str().map(host_word)).unwrap_or_else(|| "unknown".into());
                    json!({"handoff_id": format!("{HANDOFF_PREFIX}{session}"), "host": host, "at": rfc3339(at), "size_bytes": size})
                })
                .collect::<Vec<Value>>()
        })
        .await
        .map_err(|e| err(-32000, e.to_string()))?;
        Ok(json!({"mission_id": mission, "held": false, "handoffs": rows}))
    }

    /// One handoff of the mission's project, checked against its writer's envelope, with what the app draws and the daemon's hash.
    /// `reader`: the mission it is read in, or `""` for a project named with none.
    fn handoff_shown(&self, project: Option<&str>, reader: &str, id: &str) -> Result<(String, crate::handoff::HandoffEnvelope, Value), RpcError> {
        let session = handoff_session(id).ok_or_else(|| err(code::INVALID_PARAMS, "`handoff_id` is `ho_host_` and a host session's id"))?;
        let ws = &self.engine.ws.dir;
        let Some((session, env)) = crate::host_rpc::read_handoff(ws, project, Some(session)) else {
            return Err(err(code::NOT_FOUND, HANDOFF_GONE));
        };
        // `specs/001` §6E.3: a handoff changed since its host left it is neither shown nor resumed. Here nothing is logged: a read
        // writes nothing; the resume logs the delivery or the mismatch (`EngineService::deliver_handoff`).
        // From the app a handoff left before envelopes existed is not shown: without its host's envelope nothing proves it unchanged
        // (red-team read of #1072). The console's `/resume-host` still carries such a handoff in.
        let dir = delphi_core::sessions::dir(ws, &format!("host-{session}"));
        let Some(envelope) = crate::host_rpc::read_handoff_envelope(&dir) else { return Err(err(-32000, HANDOFF_NO_ENVELOPE)) };
        let handed = serde_json::to_value(&env).map_err(|e| err(-32000, e.to_string()))?;
        if crate::messenger_route::deliver(reader, &envelope, &handed, reader).refusal().is_some() {
            return Err(err(-32000, HANDOFF_TAMPERED));
        }
        if handoff_consumed(&dir) {
            return Err(err(code::NOT_FOUND, HANDOFF_CONSUMED));
        }
        let (body, host, taint) = (handoff_body(&env), host_word(&env.caller_agent), crate::host_rpc::TAINT);
        let runs_as = self.handoff_runs_as(&env.target_agent);
        let shown = json!({
            "handoff_id": id, "host": host, "taint": taint, "target_agent": env.target_agent, "runs_as": runs_as,
            "falls_back": runs_as != env.target_agent, "body": body, "payload_blake3": handoff_hash(id, &body, &host, taint, &env.target_agent, &runs_as),
        });
        Ok((session, env, shown))
    }

    /// `app.handoff_get {handoff_id, mission_id?, project_id?}` (`private`): one handoff's body, host, taint, bound role and the daemon's hash over
    /// them, and the role it would run as. Reads only: nothing is delivered, logged or started.
    pub(super) async fn handoff_get_for_app(&self, p: Value) -> RpcOutcome {
        let (mission, project) = match self.listed_project(&p)? {
            Some(project) => (None, Some(project.as_str().to_string())),
            None => {
                let m = self.app_existing_mission(&p).await?;
                if crate::scope::held_call(&self.engine.ws.dir, &m.dir, Path::new("")).is_some() {
                    return Err(err(code::NOT_FOUND, HANDOFF_GONE));
                }
                (Some(m.id.clone()), self.mission_project(&m))
            }
        };
        let Some(id) = p["handoff_id"].as_str() else { return Err(err(code::INVALID_PARAMS, NO_HANDOFF_ID)) };
        let (_, _, shown) = self.handoff_shown(project.as_deref(), mission.as_deref().unwrap_or_default(), id)?;
        Ok(json!({"mission_id": mission, "handoff": shown}))
    }

    /// `app.handoff_resume {handoff_id, payload_blake3, mission}` (`control`, the seat): the handoff the app opened, bound by the daemon's hash
    /// (which covers the bound role), resumed in the mission it was drawn in through `handoff.resume`'s envelope check. No folder is taken: the
    /// mission's own project is used. The task runs as the bound role (or the orchestrator, as the card said beforehand), at the
    /// handoff's taint, with the host as author and `by` the key.
    pub(super) async fn handoff_resume_for_app(&self, p: &Value, by: &str) -> RpcOutcome {
        let Some(id) = p["handoff_id"].as_str() else { return Err(err(code::INVALID_PARAMS, NO_HANDOFF_ID)) };
        let Some(hash) = hash_form(&p["payload_blake3"]) else { return Err(err(code::INVALID_PARAMS, "`payload_blake3` is the hash of the handoff drawn")) };
        let m = self.act_mission(p).await?;
        // One resume of a handoff, by the app or the console: checked and recorded under the host gate, which `handoff_put` and the
        // console's `handoff.resume` hold too (red-team read of #1072).
        let _gate = self.host_gate.lock().await;
        // The gate can be held for a while: the project is admitted again before the handoff is used up (`specs/138b` §21.2 item 3).
        if !p["mission"].is_null() {
            self.work_place(p)?;
        }
        let (session, env, shown) = self.handoff_shown(self.mission_project(&m).as_deref(), &m.id, id)?;
        if shown["payload_blake3"].as_str() != Some(hash) {
            return Err(err(code::INVALID_PARAMS, HANDOFF_CHANGED));
        }
        self.deliver_handoff(&m, &session, &env).await?;
        mark_consumed(&delphi_core::sessions::dir(&self.engine.ws.dir, &format!("host-{session}"))).map_err(|e| err(-32000, format!("the handoff could not be marked resumed, so it was not resumed: {e}")))?;
        let target = shown["runs_as"].as_str().unwrap_or("orchestrator").to_string();
        let task_id = self.spawn_handoff_task(&m, &target, &crate::host_rpc::resume_prompt(&session, &env), &session, &host_author(&env.caller_agent), by);
        Ok(json!({"task_id": task_id, "mission_id": m.id, "handoff_id": id, "role": target, "taint": crate::host_rpc::TAINT}))
    }

    /// Start a resumed handoff's task in the background ([`crate::engine::Engine::run_task_from_handoff`]), tracked for Stop and the
    /// snapshot as any task is, with its author and who chose it written on its `task.created`.
    /// The running list (read through `observe.*` and `session.snapshot` by a `read` key) holds `handoff:<session>`, never the handoff's
    /// text, which is `private`'s (red-team read of #1072). The console's `handoff.resume` starts its task here too, with `by: console`.
    pub(super) fn spawn_handoff_task(&self, m: &Arc<MissionState>, target: &str, prompt: &str, session: &str, author: &str, by: &str) -> String {
        let task_id = m.next_task_id();
        let key = crate::engine::readonly_key(&m.id, &task_id);
        self.engine.task_by.lock().unwrap().insert(key.clone(), by.to_string());
        self.engine.task_author.lock().unwrap().insert(key, author.to_string());
        let run_key: super::RunKey = (m.id.clone(), task_id.clone());
        self.running.lock().unwrap().insert(run_key.clone(), Running { target: target.to_string(), prompt: format!("handoff:{session}"), started: Instant::now() });
        let (engine, running, tid, m, target, prompt) = (self.engine.clone(), self.running.clone(), task_id.clone(), m.clone(), target.to_string(), prompt.to_string());
        let h = tokio::spawn(async move {
            if let Err(e) = engine.run_task_from_handoff(&m, tid.clone(), &target, &prompt).await {
                super::elog_task_failed(&m.id, &tid, &e);
                let mut ev = delphi_core::event::EventEnvelope::new(&m.id, "task.failed", json!({"error": engine.secrets.redact(&e.to_string())}));
                ev.task_id = Some(tid.clone());
                let _ = m.append(ev).await;
            }
            running.lock().unwrap().remove(&(m.id.clone(), tid.clone()));
        });
        self.keep_abort(run_key, h.abort_handle());
        task_id
    }

    /// `app.session_context {full?, mission_id?}` (`private`): what the next task would be told of the conversation (`/context`), the
    /// text itself only with `full: true` (`/context full`). Reads only.
    pub(super) async fn session_context_for_app(&self, p: Value) -> RpcOutcome {
        let full = match &p["full"] {
            Value::Null => false,
            Value::Bool(b) => *b,
            _ => return Err(err(code::INVALID_PARAMS, "`full` is true or false")),
        };
        let m = self.app_existing_mission(&p).await?;
        let mut out = self.context_of(&m)?;
        if !full {
            if let Some(o) = out.as_object_mut() {
                o.remove("text");
            }
        }
        out["mission_id"] = json!(m.id);
        Ok(out)
    }

    /// `app.missions_list {mission_id?, project_id?}` (`read`): the workspace's missions, the most recently active first, each with its id,
    /// last activity, whether this daemon has it open, whether it is held, whether it is the one asked for (the app's when none is named),
    /// and the daemon's hash of the row; and that mission's current session with its hash. Host sessions are not listed. Reads only.
    ///
    /// With `project_id` (`specs/138b` §21.2 item 6): that registered project's missions, then those with no project, each row naming its
    /// `project_id` or null, and none of another project's, nor one whose project cannot be read. The project may be on hold, and needs
    /// no mission: named alone, no mission is the one asked for, and there is no session.
    pub(super) async fn missions_list_for_app(&self, p: &Value) -> RpcOutcome {
        let project = super::app_project::asked_project(p)?;
        let current = if self.listed_project(p)?.is_some() { None } else { Some(self.listing_mission(p).await?) };
        let session = match &current {
            Some(m) => Some(crate::session::current(&m.replay().map_err(|e| err(-32000, e.to_string()))?).0),
            None => None,
        };
        let open: Vec<String> = self.missions.lock().unwrap().keys().cloned().collect();
        let (ws, app) = (self.engine.ws.dir.clone(), current.as_ref().map(|m| m.id.clone()));
        let rows = tokio::task::spawn_blocking(move || {
            let mut rows: Vec<(String, Option<SystemTime>, String, Option<crate::scope::ProjectId>)> = delphi_core::sessions::dirs(&ws)
                .into_iter()
                .filter(|(id, dir)| super::valid_mission_id(id) && !id.starts_with("host-") && (project.is_none() || !crate::scope::stamp_unread(dir)))
                .map(|(id, dir)| {
                    let stamp = std::fs::read_to_string(dir.join("scope")).map(|s| s.trim().to_string()).unwrap_or_default();
                    let of = crate::scope::stamp_project(&stamp);
                    (id, last_activity(&dir), stamp, of)
                })
                .filter(|(_, _, _, of)| project.is_none() || of.is_none() || *of == project)
                .collect();
            rows.sort_by(|a, b| (project.is_some() && a.3.is_none()).cmp(&(project.is_some() && b.3.is_none())).then_with(|| b.1.cmp(&a.1)).then_with(|| b.0.cmp(&a.0)));
            rows.truncate(MISSIONS_MAX);
            rows.into_iter()
                .map(|(id, last, stamp, of)| {
                    let mut row = json!({
                        "mission_id": id, "last_active": last.map(rfc3339), "open": open.contains(&id), "held": stamp.starts_with(crate::scope::HELD_STAMP),
                        "current": app.as_deref() == Some(id.as_str()), "mission_blake3": mission_hash(&id, &stamp),
                    });
                    if project.is_some() {
                        row["project_id"] = json!(of.as_ref().map(crate::scope::ProjectId::as_str));
                    }
                    row
                })
                .collect::<Vec<Value>>()
        })
        .await
        .map_err(|e| err(-32000, e.to_string()))?;
        let id = current.as_ref().map(|m| m.id.as_str());
        Ok(json!({"mission_id": id, "session_id": session, "session_blake3": id.zip(session.as_deref()).map(|(m, s)| session_hash(m, s)), "missions": rows}))
    }

    /// `app.session_new {payload_blake3, mission}` (`control`, the seat): a new session of the mission named, as `session.new` starts one, bound to
    /// the session the app drew (so two presses do not start two), its `session.started` naming the key as `by`.
    pub(super) async fn session_new_for_app(&self, p: &Value, by: &str) -> RpcOutcome {
        let Some(hash) = hash_form(&p["payload_blake3"]) else { return Err(err(code::INVALID_PARAMS, "`payload_blake3` is the hash of the session drawn")) };
        let m = self.act_mission(p).await?;
        let events = m.replay().map_err(|e| err(-32000, e.to_string()))?;
        let (session, _) = crate::session::current(&events);
        if session_hash(&m.id, &session) != hash {
            return Err(err(code::INVALID_PARAMS, SESSION_CHANGED));
        }
        let id = self.begin_session_by(&m, "new", Some(by)).await.map_err(|e| err(-32000, e.to_string()))?;
        Ok(json!({"session_id": id, "mission_id": m.id}))
    }

    /// `app.mission_open {mission_id, payload_blake3}` (`control`, the seat): reopen an earlier mission as the app's, as `mission.open`
    /// opens one for the console. Only a mission that exists (none is made), never a host session's, never a held one (`specs/058` §23.2
    /// R4), and only as the row the app drew.
    pub(super) async fn mission_open_for_app(&self, p: &Value) -> RpcOutcome {
        let Some(id) = p["mission_id"].as_str().filter(|i| super::valid_mission_id(i)) else {
            return Err(err(code::INVALID_PARAMS, "`mission_id` is a mission's id: lowercase letters, digits and `-`"));
        };
        let Some(hash) = hash_form(&p["payload_blake3"]) else { return Err(err(code::INVALID_PARAMS, "`payload_blake3` is the hash of the mission drawn")) };
        if id.starts_with("host-") {
            return Err(err(code::INVALID_PARAMS, MISSION_HOST));
        }
        let ws = self.engine.ws.dir.clone();
        let dir = delphi_core::sessions::dir(&ws, id);
        if !dir.is_dir() {
            return Err(err(code::NOT_FOUND, MISSION_GONE));
        }
        if let Some(line) = crate::scope::held_call(&ws, &dir, Path::new("")) {
            return Err(err(code::FORBIDDEN, line));
        }
        let stamp = std::fs::read_to_string(dir.join("scope")).map(|s| s.trim().to_string()).unwrap_or_default();
        if mission_hash(id, &stamp) != hash {
            return Err(err(code::INVALID_PARAMS, MISSION_CHANGED));
        }
        let m = super::app_project::READING.scope(true, self.mission(Some(id))).await?;
        // Under the research lock (`set_app_mission`): a research cancel checks the mission and stops a run under it (138b P9).
        self.set_app_mission((m.id != self.default_mission).then(|| m.id.clone()));
        Ok(json!({"mission_id": m.id, "budget": EngineService::budget_json(&m), "recovery": self.recovery_json(&m.id)}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ids and words the app is sent are of their forms: a handoff's id names a host session; the host word is an identifier.
    #[test]
    fn handoff_ids_and_host_words_are_of_their_form() {
        assert_eq!(handoff_session("ho_host_abcdef12"), Some("abcdef12"));
        for bad in ["", "ho_host_", "ho_host_ABCDEFGH", "ho_host_abc", "ho_host_abcdef12/../x", "latest", "ho_abcdef12"] {
            assert_eq!(handoff_session(bad), None, "{bad}");
        }
        assert_eq!(host_word("host:claude-code/opus-4"), "claude-code");
        for bad in ["claude-code/opus", "host:/x", "host:a b/c", "host:<b>/x", "host:\u{202e}x/y"] {
            assert_eq!(host_word(bad), "unknown", "{bad}");
        }
        assert_eq!(host_author("host:claude-code/opus-4"), "host:claude-code/opus-4");
        assert_eq!(host_author("operator"), "host:unknown");
        assert_eq!(host_author("host:x y"), "host:unknown");
    }

    /// The hash over a handoff changes with each field it covers, the bound role included.
    #[test]
    fn the_handoff_hash_covers_body_host_taint_and_role() {
        let base = handoff_hash("ho_host_abcdef12", "b", "h", "t", "builder", "builder");
        for other in [
            handoff_hash("ho_host_abcdef13", "b", "h", "t", "builder", "builder"),
            handoff_hash("ho_host_abcdef12", "c", "h", "t", "builder", "builder"),
            handoff_hash("ho_host_abcdef12", "b", "i", "t", "builder", "builder"),
            handoff_hash("ho_host_abcdef12", "b", "h", "u", "builder", "builder"),
            handoff_hash("ho_host_abcdef12", "b", "h", "t", "scout", "scout"),
            // The bound role cannot work now: the orchestrator's fallback is bound too (red-team read of #1072).
            handoff_hash("ho_host_abcdef12", "b", "h", "t", "builder", "orchestrator"),
        ] {
            assert_ne!(base, other);
        }
        assert_eq!(base.len(), 64);
        assert_ne!(mission_hash("m-1", ""), mission_hash("m-1", "held:ab"));
        assert_ne!(session_hash("m-1", "s1"), session_hash("m-1", "s2"));
    }

    use crate::model::Step;
    use crate::testkit::{events_of, setup, Fx};
    use delphi_core::proto::Scope;
    use delphi_core::server::CallContext;

    const KEY: &str = "app-0a1b2c";
    const SESSION: &str = "abcdef0123456789";

    fn key_holds(f: &Fx, grants: &[&str]) {
        let k = delphi_core::app_keys::AppKey { name: KEY.into(), public_key: "ab".repeat(32), paired_at: "2026-12-01T00:00:00.000Z".into(), last_used: "2026-12-01T00:00:00.000Z".into(), app_version: "0.7.0".into(), grants: grants.iter().map(|g| g.to_string()).collect(), update_auto: false };
        delphi_core::app_keys::KeyStore::at(&f.engine.ws.home).save(&[k]).unwrap();
    }

    async fn read(svc: &Arc<EngineService>, method: &str, p: Value) -> RpcOutcome {
        svc.extension().call(method, p, CallContext { scope: Scope::App, client_id: 7 }).await.expect("handled")
    }

    async fn act(svc: &Arc<EngineService>, method: &str, p: Value) -> RpcOutcome {
        svc.app_act(KEY, method, p).await.expect("an act method")
    }

    /// A workspace whose open mission shares its project scope with a host session that left a handoff whose every host field holds
    /// `mark`; the service, with the mission adopted.
    async fn handoff_fixture(mark: &str) -> (Fx, Arc<EngineService>) {
        let f = setup(vec![Step::text("Picking it up.")], 5.0, |_| {});
        let svc = EngineService::new(f.engine.clone(), &f.m.id);
        svc.adopt(f.m.clone());
        let host = CallContext { scope: Scope::Host, client_id: 0 };
        let put = json!({"session": SESSION, "tool": "codex", "cwd": f.root.to_string_lossy(), "objective": format!("{mark} finish the parser"), "constraints": [format!("{mark} constraint")], "conversation": format!("{mark} you said: ship it")});
        svc.extension().call("host.handoff_put", put, host).await.expect("handled").unwrap();
        // The app's mission is stamped with the host session's scope, as a mission opened in the same folder is.
        let host_dir = delphi_core::sessions::dir(&f.engine.ws.dir, &format!("host-{SESSION}"));
        if let Ok(stamp) = std::fs::read_to_string(host_dir.join("scope")) {
            std::fs::write(f.m.dir.join("scope"), stamp).unwrap();
        }
        (f, svc)
    }

    async fn task_created(f: &Fx) -> delphi_core::event::EventEnvelope {
        let until = Instant::now() + crate::testkit::LIVENESS;
        loop {
            if let Some(e) = events_of(f, "task.created").into_iter().last() {
                return e;
            }
            assert!(Instant::now() < until, "no task was created");
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    }

    /// `specs/138b` AC-8, AC-23 (handoff), AC-1: the list carries no body; the read carries the body, host, taint, bound role and the
    /// daemon's hash over them and starts nothing; the resume has no "latest", takes no folder, refuses a changed hash or a changed bound
    /// role, goes through the envelope check, and starts a task for the bound role at the handoff's taint with the host as author and the
    /// key as `by`; `app.request` records ids, never the body.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_8_handoff_resume_needs_an_id_binds_target_agent_takes_no_folder_and_keeps_taint() {
        let mark = "MARK-p3-handoff";
        let (f, svc) = handoff_fixture(mark).await;
        key_holds(&f, &["read", "control", "private"]);
        let id = format!("{HANDOFF_PREFIX}{SESSION}");

        // The list: ids, a host word, a time and a size. No body.
        let list = read(&svc, "app.handoff_list", json!({})).await.unwrap();
        assert_eq!((list["handoffs"][0]["handoff_id"].as_str(), list["handoffs"][0]["host"].as_str()), (Some(id.as_str()), Some("codex")), "{list}");
        assert!(list["handoffs"][0]["size_bytes"].as_u64().unwrap() > 0 && list["handoffs"][0]["at"].is_string());
        assert!(!list.to_string().contains(mark), "the list carries no body: {list}");

        // The read: the body, host, taint, bound role, the role it runs as, and the hash. It writes nothing.
        let before = f.m.replay().unwrap().len();
        let got = read(&svc, "app.handoff_get", json!({"handoff_id": id})).await.unwrap();
        let h = &got["handoff"];
        assert!(h["body"].as_str().unwrap().contains(&format!("Objective: {mark} finish the parser")) && h["body"].as_str().unwrap().contains(&format!("{mark} you said")), "{got}");
        assert_eq!((h["taint"].as_str(), h["host"].as_str(), h["target_agent"].as_str(), h["runs_as"].as_str()), (Some("external_untrusted"), Some("codex"), Some("orchestrator"), Some("orchestrator")));
        let hash = h["payload_blake3"].as_str().unwrap().to_string();
        assert_eq!(hash, handoff_hash(&id, h["body"].as_str().unwrap(), "codex", "external_untrusted", "orchestrator", "orchestrator"));
        assert_eq!(h["falls_back"], json!(false));
        assert_eq!(f.m.replay().unwrap().len(), before, "reading a handoff writes nothing");
        for bad in [json!({}), json!({"handoff_id": "latest"}), json!({"handoff_id": "ho_host_../../x"})] {
            assert!(read(&svc, "app.handoff_get", bad.clone()).await.is_err(), "{bad}");
        }
        // Another scope is refused the app's reads.
        for scope in [Scope::Console, Scope::Narrator, Scope::Host, Scope::Relay] {
            assert_eq!(svc.extension().call("app.handoff_get", json!({"handoff_id": id}), CallContext { scope, client_id: 1 }).await.unwrap().unwrap_err().code, code::FORBIDDEN, "{scope:?}");
        }

        // No "latest": without an id it is refused; a folder is not taken; a hash that is not the drawn one is refused.
        let no_id = act(&svc, "app.handoff_resume", json!({"payload_blake3": hash})).await.unwrap_err();
        assert_eq!((no_id.code, no_id.message.as_str()), (code::INVALID_PARAMS, NO_HANDOFF_ID));
        let folder = act(&svc, "app.handoff_resume", json!({"handoff_id": id, "payload_blake3": hash, "cwd": "/tmp"})).await.unwrap_err();
        assert!(folder.code == code::INVALID_PARAMS && folder.message.contains("`cwd` is not one of them"), "{}", folder.message);
        let other = act(&svc, "app.handoff_resume", json!({"handoff_id": id, "payload_blake3": "0".repeat(64)})).await.unwrap_err();
        assert_eq!(other.message, HANDOFF_CHANGED);
        assert!(events_of(&f, "task.created").is_empty(), "nothing started");

        // Resumed: the bound role, the handoff's taint, the host as author, the key as `by`; the envelope's delivery is logged.
        let r = act(&svc, "app.handoff_resume", json!({"handoff_id": id, "payload_blake3": hash})).await.unwrap();
        assert_eq!((r["role"].as_str(), r["taint"].as_str()), (Some("orchestrator"), Some("external_untrusted")), "{r}");
        let created = task_created(&f).await;
        assert_eq!(created.task_id.as_deref(), r["task_id"].as_str());
        let p = &created.payload;
        assert_eq!((p["source"].as_str(), p["ceiling"].as_str(), p["author"].as_str(), p["by"].as_str()), (Some("handoff"), Some("L0"), Some("host:codex/unknown"), Some("app:app-0a1b2c")), "{p}");
        // The handoff's own delivery (the one that carries its envelope and text); the task itself may deliver its own internal messages.
        let handed = events_of(&f, crate::messenger_route::DELIVERED).into_iter().filter(|e| e.payload["text"].as_str().is_some_and(|t| t.contains(mark))).count();
        assert_eq!(handed, 1, "through `handoff.resume`'s envelope check");
        // The record: the method and the handoff's id, never its text.
        let recs: Vec<Value> = events_of(&f, "app.request").into_iter().map(|e| e.payload).collect();
        assert!(recs.iter().any(|r| r["method"] == "app.handoff_resume" && r["state"] == "done" && r["ids"]["handoff_id"] == json!(id)), "{recs:?}");
        assert!(!serde_json::to_string(&recs).unwrap().contains(mark));
        // The running list, which a `read` key sees through `observe.*` and `session.snapshot`, names the handoff, never its text.
        let snap = read(&svc, "session.snapshot", json!({})).await.unwrap();
        assert!(!snap.to_string().contains(mark), "{snap}");
        // Since 138b P6 (red-team read of #1129, P1 d) the app is sent no running task's prompt at all.
        if let Some(t) = snap["running_tasks"].as_array().and_then(|a| a.first()) {
            assert!(t.get("prompt").is_none(), "{t}");
        }

        // Resumed once: not listed, not opened, not resumed again, by the app or by the console (red-team read of #1072).
        assert_eq!(act(&svc, "app.handoff_resume", json!({"handoff_id": id, "payload_blake3": hash})).await.unwrap_err().message, HANDOFF_CONSUMED);
        assert_eq!(read(&svc, "app.handoff_list", json!({})).await.unwrap()["handoffs"], json!([]));
        assert_eq!(read(&svc, "app.handoff_get", json!({"handoff_id": id})).await.unwrap_err().message, HANDOFF_CONSUMED);
        let console = svc.extension().call("handoff.resume", json!({}), CallContext { scope: Scope::Console, client_id: 1 }).await.unwrap().unwrap_err();
        assert_eq!(console.message, HANDOFF_CONSUMED);
        assert_eq!(events_of(&f, "task.created").len(), 1, "one task for one handoff");

        // A changed bound role is refused by the envelope check, also once the envelope file beside it is
        // deleted. Nothing new starts either way.
        let host_dir = delphi_core::sessions::dir(&f.engine.ws.dir, &format!("host-{SESSION}"));
        let file = host_dir.join("handoff.json");
        let mut env: Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
        env["target_agent"] = json!("builder");
        std::fs::write(&file, serde_json::to_string(&env).unwrap()).unwrap();
        assert_eq!(act(&svc, "app.handoff_resume", json!({"handoff_id": id, "payload_blake3": hash})).await.unwrap_err().message, HANDOFF_TAMPERED);
        assert_eq!(read(&svc, "app.handoff_get", json!({"handoff_id": id})).await.unwrap_err().message, HANDOFF_TAMPERED, "a changed handoff is not shown");
        // Deleting the envelope file beside it changes nothing: the check is against the envelope the daemon logged (A6-S5).
        std::fs::remove_file(host_dir.join("handoff.envelope.json")).unwrap();
        assert_eq!(act(&svc, "app.handoff_resume", json!({"handoff_id": id, "payload_blake3": hash})).await.unwrap_err().message, HANDOFF_TAMPERED);
        assert_eq!(read(&svc, "app.handoff_get", json!({"handoff_id": id})).await.unwrap_err().message, HANDOFF_TAMPERED);
        assert_eq!(events_of(&f, "task.created").len(), 1);
        // No other scope reaches the app's reads, and the acts are not methods of any other socket's dispatch.
        for scope in [Scope::Console, Scope::Narrator, Scope::Host, Scope::Relay] {
            for m in ["app.handoff_list", "app.handoff_get", "app.missions_list", "app.session_context"] {
                assert_eq!(svc.extension().call(m, json!({"handoff_id": id}), CallContext { scope, client_id: 1 }).await.unwrap().unwrap_err().code, code::FORBIDDEN, "{m} {scope:?}");
            }
            for m in ["app.handoff_resume", "app.session_new", "app.mission_open"] {
                assert!(!matches!(svc.extension().call(m, json!({"handoff_id": id, "payload_blake3": hash}), CallContext { scope, client_id: 1 }).await, Some(Ok(_))), "{m} {scope:?}");
            }
        }

        // Without `control` the act is refused at the call, on the same service.
        key_holds(&f, &["read", "private"]);
        assert_eq!(act(&svc, "app.handoff_resume", json!({"handoff_id": id, "payload_blake3": hash})).await.unwrap_err().code, code::FORBIDDEN);
    }

    /// The console's `/resume-host` (`handoff.resume`, `specs/062` S10) starts a host's handoff as the app does: at the handoff's taint
    /// (L0) with the host as author and `by: console`, never as an operator task, so the host's text is not kept as the operator's prompt;
    /// the envelope check still runs, and one resume consumes the handoff for both paths (fix of 138b B3, operator 2026-12-07).
    #[tokio::test(flavor = "multi_thread")]
    async fn the_console_resumes_a_host_handoff_at_l0_with_the_host_as_author() {
        let mark = "MARK-console-resume";
        let (f, svc) = handoff_fixture(mark).await;
        key_holds(&f, &["read", "control", "private"]);
        let id = format!("{HANDOFF_PREFIX}{SESSION}");
        let hash = read(&svc, "app.handoff_get", json!({"handoff_id": id})).await.unwrap()["handoff"]["payload_blake3"].as_str().unwrap().to_string();
        let console = CallContext { scope: Scope::Console, client_id: 1 };

        let r = svc.extension().call("handoff.resume", json!({}), console).await.unwrap().unwrap();
        assert_eq!((r["session"].as_str(), r["role"].as_str(), r["taint"].as_str()), (Some(SESSION), Some("orchestrator"), Some("external_untrusted")), "{r}");
        let created = task_created(&f).await;
        let task_id = r["task_id"].as_str().unwrap();
        assert_eq!(created.task_id.as_deref(), Some(task_id));
        let p = &created.payload;
        assert_eq!((p["source"].as_str(), p["ceiling"].as_str(), p["author"].as_str(), p["by"].as_str()), (Some("handoff"), Some("L0"), Some("host:codex/unknown"), Some("console")), "{p}");
        assert!(!f.engine.operator_prompts.lock().unwrap().keys().any(|k| k.ends_with(&format!("/{task_id}"))), "the host's text is not recorded as the operator's prompt");
        assert!(!f.engine.operator_prompts.lock().unwrap().values().any(|v| v.contains(mark)));
        // Through the envelope check, as before.
        let handed = events_of(&f, crate::messenger_route::DELIVERED).into_iter().filter(|e| e.payload["text"].as_str().is_some_and(|t| t.contains(mark))).count();
        assert_eq!(handed, 1);

        // Consumed for both paths: the console and the app are each refused a second resume, and nothing new starts.
        assert_eq!(svc.extension().call("handoff.resume", json!({}), console).await.unwrap().unwrap_err().message, HANDOFF_CONSUMED);
        assert_eq!(act(&svc, "app.handoff_resume", json!({"handoff_id": id, "payload_blake3": hash})).await.unwrap_err().message, HANDOFF_CONSUMED);
        assert_eq!(read(&svc, "app.handoff_list", json!({})).await.unwrap()["handoffs"], json!([]));
        assert_eq!(events_of(&f, "task.created").len(), 1, "one task for one handoff");
    }

    /// `specs/138b` AC-8 (sessions and missions): the missions list carries ids, times, flags and hashes, no operator text; a new session
    /// is bound to the session drawn and names the key; the context's text comes only with `full`; reopening a mission makes it the app's
    /// for its reads, its state and its turns; a held mission, a host session's, a missing one or a stale row is refused, and no read
    /// makes a mission.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_8_session_and_mission_twins() {
        let f = setup(vec![Step::text("Done.")], 5.0, |_| {});
        let svc = EngineService::new(f.engine.clone(), &f.m.id);
        svc.adopt(f.m.clone());
        key_holds(&f, &["read", "control", "private"]);
        let ws = f.engine.ws.dir.clone();
        for (id, stamp) in [("m-earlier", None), ("m-held", Some("held:abcd")), (&*format!("host-{SESSION}"), None)] {
            let d = delphi_core::sessions::dir(&ws, id);
            std::fs::create_dir_all(d.join("events")).unwrap();
            if let Some(s) = stamp {
                std::fs::write(d.join("scope"), s).unwrap();
            }
        }

        let list = read(&svc, "app.missions_list", json!({})).await.unwrap();
        let row = |id: &str| list["missions"].as_array().unwrap().iter().find(|r| r["mission_id"] == id).cloned();
        assert_eq!(list["mission_id"], json!(f.m.id));
        assert!(row(&f.m.id).unwrap()["current"] == true && row("m-earlier").unwrap()["open"] == false && row("m-held").unwrap()["held"] == true, "{list}");
        assert!(row(&format!("host-{SESSION}")).is_none(), "a host session is not one of the operator's missions");
        for r in list["missions"].as_array().unwrap() {
            let keys: Vec<&str> = r.as_object().unwrap().keys().map(String::as_str).collect();
            assert_eq!(keys, ["current", "held", "last_active", "mission_blake3", "mission_id", "open"], "no title, no text: {r}");
        }

        // A new session, bound to the one drawn: `session.started` names the key; the old hash is refused after.
        let drawn = list["session_blake3"].as_str().unwrap().to_string();
        assert_eq!(act(&svc, "app.session_new", json!({"payload_blake3": "1".repeat(64)})).await.unwrap_err().message, SESSION_CHANGED);
        assert_eq!(act(&svc, "app.session_new", json!({})).await.unwrap_err().code, code::INVALID_PARAMS);
        let started = act(&svc, "app.session_new", json!({"payload_blake3": drawn})).await.unwrap();
        let ev = events_of(&f, "session.started").into_iter().last().unwrap();
        assert_eq!((ev.payload["session_id"].clone(), ev.payload["reason"].as_str(), ev.payload["by"].as_str()), (started["session_id"].clone(), Some("new"), Some("app:app-0a1b2c")));
        assert_eq!(act(&svc, "app.session_new", json!({"payload_blake3": drawn})).await.unwrap_err().message, SESSION_CHANGED, "not two by accident");

        // The context: counts without `full`, the text with it.
        let brief = read(&svc, "app.session_context", json!({})).await.unwrap();
        assert!(brief.get("text").is_none() && brief["session"] == started["session_id"], "{brief}");
        assert!(read(&svc, "app.session_context", json!({"full": true})).await.unwrap()["text"].is_string());
        assert_eq!(read(&svc, "app.session_context", json!({"full": "yes"})).await.unwrap_err().code, code::INVALID_PARAMS);

        // Refused: a held mission, a host session's, one that does not exist, a stale row; nothing was made by trying.
        let hash_of = |id: &str| row(id).unwrap()["mission_blake3"].as_str().unwrap().to_string();
        assert_eq!(act(&svc, "app.mission_open", json!({"mission_id": "m-held", "payload_blake3": hash_of("m-held")})).await.unwrap_err().code, code::FORBIDDEN);
        assert_eq!(act(&svc, "app.mission_open", json!({"mission_id": format!("host-{SESSION}"), "payload_blake3": "0".repeat(64)})).await.unwrap_err().message, MISSION_HOST);
        assert_eq!(act(&svc, "app.mission_open", json!({"mission_id": "m-nowhere", "payload_blake3": "0".repeat(64)})).await.unwrap_err().code, code::NOT_FOUND);
        assert!(!delphi_core::sessions::dir(&ws, "m-nowhere").exists(), "no mission is made by asking");
        assert_eq!(act(&svc, "app.mission_open", json!({"mission_id": "m-earlier", "payload_blake3": hash_of("m-held")})).await.unwrap_err().message, MISSION_CHANGED);
        assert_eq!(read(&svc, "app.handoff_list", json!({"mission_id": "m-nowhere"})).await.unwrap_err().code, code::NOT_FOUND);

        // Reopened: the app's reads and its state are that mission's; the console's open mission is unchanged.
        let opened = act(&svc, "app.mission_open", json!({"mission_id": "m-earlier", "payload_blake3": hash_of("m-earlier")})).await.unwrap();
        assert_eq!(opened["mission_id"], "m-earlier");
        assert_eq!(read(&svc, "app.missions_list", json!({})).await.unwrap()["mission_id"], "m-earlier");
        assert_eq!(read(&svc, "observe.state", json!({})).await.unwrap()["mission_id"], "m-earlier");
        assert_eq!(read(&svc, "session.snapshot", json!({})).await.unwrap()["mission_id"], "m-earlier");
        let console = svc.extension().call("session.snapshot", json!({}), CallContext { scope: Scope::Console, client_id: 1 }).await.unwrap().unwrap();
        assert_eq!(console["mission_id"], json!(f.m.id), "the console's mission is its own");
        // The app's turn goes to the mission it names (`specs/138a` §13.2 item 2), here the reopened one.
        let turn = act(&svc, "app.task_submit", json!({"mission": "m-earlier", "prompt": "hello", "expected_seq": 0, "turn_id": "e".repeat(32)})).await.unwrap();
        assert_eq!(turn["mission_id"], "m-earlier");
        let recs: Vec<Value> = events_of(&f, "app.request").into_iter().map(|e| e.payload).collect();
        assert!(recs.iter().any(|r| r["method"] == "app.mission_open" && r["state"] == "done" && r["ids"]["mission_id"] == "m-earlier"), "{recs:?}");
        // A state read that names a mission is taken as named: the app's mission is added only where none is named.
        assert_eq!(read(&svc, "observe.state", json!({"mission_id": f.m.id})).await.unwrap()["mission_id"], json!(f.m.id));

        // The app's mission held since it was reopened: a new session and a Council are refused there (red-team read of #1072).
        std::fs::write(delphi_core::sessions::dir(&ws, "m-earlier").join("scope"), "held:abcd").unwrap();
        let now = read(&svc, "app.missions_list", json!({})).await.unwrap();
        let session_new = act(&svc, "app.session_new", json!({"payload_blake3": now["session_blake3"]})).await.unwrap_err();
        assert_eq!((session_new.code, session_new.message.as_str()), (code::FORBIDDEN, crate::scope::HELD_MISSION_LINE));
        assert_eq!(act(&svc, "app.council_start", json!({"proposition": "Ship it?"})).await.unwrap_err().code, code::FORBIDDEN);
    }

    /// Two missions in one daemon, `m1` drawn and `m-other` beside it, and the hashes the app draws an act from.
    async fn two_missions(f: &Fx, svc: &Arc<EngineService>) {
        svc.adopt(f.m.clone());
        std::fs::create_dir_all(delphi_core::sessions::dir(&f.engine.ws.dir, "m-other").join("events")).unwrap();
    }

    /// Another pick: the daemon's app mission is changed to `id`, as another window or a late reply does.
    async fn pick(svc: &Arc<EngineService>, id: &str) {
        let list = read(svc, "app.missions_list", json!({})).await.unwrap();
        let hash = list["missions"].as_array().unwrap().iter().find(|r| r["mission_id"] == id).unwrap()["mission_blake3"].clone();
        act(svc, "app.mission_open", json!({"mission_id": id, "payload_blake3": hash})).await.unwrap();
        assert_eq!(read(svc, "app.missions_list", json!({})).await.unwrap()["mission_id"], json!(id));
    }

    /// `specs/138b` §21.2 item 1, AC-A10-2: a Council, a new session, a handoff's resume and a turn drawn in one mission run there, also
    /// when the daemon's app mission changed before they were sent; and with none of them is anything started in the other mission.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_ac_a10_2_an_act_drawn_before_another_pick_runs_in_the_mission_it_names() {
        let (f, svc) = handoff_fixture("MARK-a10").await;
        two_missions(&f, &svc).await;
        key_holds(&f, &["read", "control", "private"]);
        let drawn = f.m.id.clone();
        let id = format!("{HANDOFF_PREFIX}{SESSION}");
        let session = read(&svc, "app.missions_list", json!({})).await.unwrap()["session_blake3"].clone();
        let handoff = read(&svc, "app.handoff_get", json!({"handoff_id": id})).await.unwrap()["handoff"]["payload_blake3"].clone();
        pick(&svc, "m-other").await;
        let other = svc.mission(Some("m-other")).await.unwrap();
        let before = other.replay().unwrap().len();

        for (method, p) in [
            ("app.session_new", json!({"payload_blake3": session})),
            ("app.handoff_resume", json!({"handoff_id": id, "payload_blake3": handoff})),
            ("app.council_start", json!({"proposition": "Ship the table?"})),
            ("app.task_submit", json!({"prompt": "hello", "expected_seq": 0, "turn_id": "e".repeat(32)})),
        ] {
            // A mission that does not exist, a host session's or a malformed id is refused, and nothing is made or started.
            for (bad, code) in [(json!("m-nowhere"), code::NOT_FOUND), (json!(format!("host-{SESSION}")), code::NOT_FOUND), (json!("../x"), code::INVALID_PARAMS), (json!(7), code::INVALID_PARAMS)] {
                let mut p = p.clone();
                p["mission"] = bad.clone();
                assert_eq!(act(&svc, method, p).await.unwrap_err().code, code, "{method} {bad}");
            }
            assert!(!delphi_core::sessions::dir(&f.engine.ws.dir, "m-nowhere").exists(), "{method}: no mission is made by naming one");
            let mut p = p;
            p["mission"] = json!(drawn);
            let r = act(&svc, method, p).await.unwrap_or_else(|e| panic!("{method}: {}", e.message));
            assert_eq!(r["mission_id"], json!(drawn), "{method}: {r}");
        }
        assert_eq!(other.replay().unwrap().len(), before, "the mission picked since holds nothing of them");
        let recorded = |method: &str| events_of(&f, "app.request").into_iter().any(|e| e.payload["method"] == method && e.payload["state"] == "done" && e.payload["ids"]["mission_id"] == json!(drawn));
        for m in ["app.session_new", "app.handoff_resume", "app.council_start", "app.task_submit"] {
            assert!(recorded(m), "{m}: the record names the mission");
        }
    }

    /// §21.8: every event an app is sent names a mission, and it is the mission of the log the event was written to; that is what the
    /// window leaves another mission's events out by. (A live text frame, `delta.frame`, is not an event; the hub names its mission, §22.1 item 1.)
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_a10_every_event_an_app_is_sent_names_the_mission_of_its_log() {
        let f = setup(vec![Step::text("Done."), Step::text("Done.")], 5.0, |_| {});
        let svc = EngineService::new(f.engine.clone(), &f.m.id);
        two_missions(&f, &svc).await;
        key_holds(&f, &["read", "control"]);
        let q = delphi_core::hub::ClientQueue::new(4096);
        let id = f.engine.hub.attach(Scope::App, q.clone());
        f.engine.hub.subscribe(id);
        for (i, mission) in [f.m.id.as_str(), "m-other"].into_iter().enumerate() {
            let p = json!({"prompt": "hello", "expected_seq": 0, "turn_id": format!("{i}").repeat(32), "mission": mission});
            act(&svc, "app.task_submit", p).await.unwrap_or_else(|e| panic!("{mission}: {}", e.message));
        }
        let mut sent = std::collections::BTreeMap::<String, usize>::new();
        while let Ok(Some(n)) = tokio::time::timeout(std::time::Duration::from_secs(2), q.pop()).await {
            if n.params["type"].is_string() {
                *sent.entry(n.params["mission_id"].as_str().unwrap_or("").to_string()).or_default() += 1;
            }
        }
        assert_eq!(sent.keys().map(String::as_str).collect::<std::collections::BTreeSet<_>>(), [f.m.id.as_str(), "m-other"].into(), "{sent:?}");
        for mission in [f.m.id.as_str(), "m-other"] {
            let log = svc.mission(Some(mission)).await.unwrap().replay().unwrap();
            assert!(log.iter().any(|e| e.kind == "task.created"), "{mission}");
            assert!(log.iter().all(|e| e.mission_id == mission), "{mission}");
        }
    }

    /// §21.2 item 1: a named mission that is held is refused, though the app's own mission is not.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_a10_an_act_that_names_a_held_mission_is_refused() {
        let f = setup(vec![Step::text("Done.")], 5.0, |_| {});
        let svc = EngineService::new(f.engine.clone(), &f.m.id);
        two_missions(&f, &svc).await;
        key_holds(&f, &["read", "control"]);
        std::fs::write(delphi_core::sessions::dir(&f.engine.ws.dir, "m-other").join("scope"), "held:abcd").unwrap();
        for (method, p) in [("app.council_start", json!({"proposition": "Ship it?", "mission": "m-other"})), ("app.session_new", json!({"payload_blake3": "0".repeat(64), "mission": "m-other"}))] {
            assert_eq!(act(&svc, method, p).await.unwrap_err().code, code::FORBIDDEN, "{method}");
        }
    }

    /// §21.2 item 1: a state read, the session, the missions and their marks answer for the mission the window names, whichever the
    /// daemon has open; a mission that does not exist is refused and is not made, by the narrator's reads too when the app sends them.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_a10_reads_answer_for_the_mission_named_and_make_none() {
        let f = setup(vec![Step::text("Done.")], 5.0, |_| {});
        let svc = EngineService::new(f.engine.clone(), &f.m.id);
        two_missions(&f, &svc).await;
        key_holds(&f, &["read", "control", "private"]);
        pick(&svc, "m-other").await;
        let drawn = json!({"mission_id": f.m.id});
        for m in ["observe.state", "observe.snapshot", "session.snapshot", "usage.get", "app.missions_list", "app.handoff_list", "app.session_context", "app.owed_list", "app.settings_get", "app.research_running", "app.councils_list"] {
            assert_eq!(read(&svc, m, drawn.clone()).await.unwrap_or_else(|e| panic!("{m}: {}", e.message))["mission_id"], drawn["mission_id"], "{m}");
            assert_eq!(read(&svc, m, json!({"mission_id": "m-nowhere"})).await.expect_err(m).code, code::NOT_FOUND, "{m}");
            assert!(read(&svc, m, json!({"mission_id": 7})).await.is_err(), "{m}: not a mission's id");
        }
        for m in ["budget.get", "app.history_timeline", "history.view", "app.notes_get"] {
            let p = |id: &str| json!({"mission_id": id, "zoom": "week"});
            assert!(read(&svc, m, p(&f.m.id)).await.is_ok(), "{m}");
            assert_eq!(read(&svc, m, p("m-nowhere")).await.expect_err(m).code, code::NOT_FOUND, "{m}");
        }
        assert!(!delphi_core::sessions::dir(&f.engine.ws.dir, "m-nowhere").exists(), "no read makes a mission");
        // The row marked as the app's is the one the window names.
        let list = read(&svc, "app.missions_list", drawn.clone()).await.unwrap();
        let current: Vec<&Value> = list["missions"].as_array().unwrap().iter().filter(|r| r["current"] == true).map(|r| &r["mission_id"]).collect();
        assert_eq!(current, [&drawn["mission_id"]]);
    }

    /// §21.2 item 1, an app from before this amendment: an act and a read that name no mission go where they went, the app's mission.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_a10_an_older_app_that_names_no_mission_works_in_the_app_s_mission() {
        let f = setup(vec![Step::text("Done.")], 5.0, |_| {});
        let svc = EngineService::new(f.engine.clone(), &f.m.id);
        two_missions(&f, &svc).await;
        key_holds(&f, &["read", "control"]);
        pick(&svc, "m-other").await;
        assert_eq!(act(&svc, "app.council_start", json!({"proposition": "Ship it?"})).await.unwrap()["mission_id"], "m-other");
        assert_eq!(read(&svc, "observe.state", json!({})).await.unwrap()["mission_id"], "m-other");
    }

    /// §21.2 items 1 and 5: task ids repeat across missions, so a stop that names its mission stops that one and no other.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_a10_a_stop_of_one_task_names_its_mission() {
        let f = setup(vec![Step::Hang, Step::Hang], 5.0, |_| {});
        let svc = EngineService::new(f.engine.clone(), &f.m.id);
        two_missions(&f, &svc).await;
        key_holds(&f, &["read", "control"]);
        let start = |m: &'static str, id: char| json!({"mission": m, "prompt": "wait", "expected_seq": 0, "turn_id": id.to_string().repeat(32)});
        let a = act(&svc, "app.task_submit", start("m1", 'a')).await.unwrap()["task_id"].clone();
        let b = act(&svc, "app.task_submit", start("m-other", 'b')).await.unwrap()["task_id"].clone();
        assert_eq!(a, b, "the same id in two missions");
        assert_eq!(act(&svc, "app.task_cancel", json!({"task_id": a, "mission": "m-nowhere"})).await.unwrap_err().code, code::NOT_FOUND);
        act(&svc, "app.task_cancel", json!({"task_id": a, "mission": "m1"})).await.unwrap();
        let left: Vec<String> = svc.running.lock().unwrap().keys().map(|(m, _)| m.clone()).collect();
        assert_eq!(left, ["m-other"], "the other mission's task goes on");
    }

    /// §21.2 item 1 for a window with no paired key, which reads on the narrator socket: a state read that names a mission answers for it
    /// when it exists and is refused when it does not, and makes no folder. One that names none answers for the daemon's own mission, never
    /// the one the paired app reopened; the console still opens a mission by naming it.
    #[tokio::test(flavor = "multi_thread")]
    async fn spec_138b_a10_an_unpaired_window_s_read_of_an_unknown_mission_is_refused_and_makes_no_folder() {
        let f = setup(vec![], 5.0, |_| {});
        let svc = EngineService::new(f.engine.clone(), &f.m.id);
        two_missions(&f, &svc).await;
        key_holds(&f, &["read", "control"]);
        pick(&svc, "m-other").await;
        let ext = svc.extension();
        let call = |scope: Scope, method: &'static str, p: Value| ext.call(method, p, CallContext { scope, client_id: 3 });
        for method in ["observe.state", "observe.snapshot", "session.snapshot", "usage.get", "budget.get"] {
            for (bad, want) in [(json!("m-nowhere"), code::NOT_FOUND), (json!("../x"), code::INVALID_PARAMS), (json!(7), code::INVALID_PARAMS)] {
                assert_eq!(call(Scope::Narrator, method, json!({"mission_id": bad})).await.unwrap().expect_err(method).code, want, "{method} {bad}");
            }
            assert!(!delphi_core::sessions::dir(&f.engine.ws.dir, "m-nowhere").exists(), "{method} made a mission");
            for m in ["m1", "m-other"] {
                call(Scope::Narrator, method, json!({"mission_id": m})).await.unwrap().unwrap_or_else(|e| panic!("{method} {m}: {}", e.message));
            }
            assert!(call(Scope::Narrator, method, Value::Null).await.unwrap().is_ok(), "{method} with no parameters");
        }
        assert_eq!(call(Scope::Narrator, "observe.state", json!({})).await.unwrap().unwrap()["mission_id"], "m1");
        assert_eq!(call(Scope::Narrator, "observe.state", json!({"mission_id": "m-other"})).await.unwrap().unwrap()["mission_id"], "m-other");
        assert_eq!(call(Scope::Console, "observe.state", json!({"mission_id": "m-new"})).await.unwrap().unwrap()["mission_id"], "m-new");
    }
}
