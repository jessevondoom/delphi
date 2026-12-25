//! The project the app's work belongs to (`specs/138b` §21, §22.1 items 3, 5 and 7; slice A10-S2).
//!
//! - **`app.project_open {project_id}`** (`control`) opens a registered project and answers with its mission: the newest one that has both
//!   the project's stamp and the app's mark ([`crate::scope::app_marked`]), or a new one. Neither is ever added to a mission that exists.
//! - **Every act that starts work** goes through [`EngineService::work_place`]: the mission it names must exist and not be held; the
//!   `project_id` beside it must be that mission's; and the mission's project, named or not, must be admitted now, read from the
//!   registry on disk. Work that starts later than its act (an approved card, a Council's next step) is admitted again when it starts
//!   ([`EngineService::may_begin`]). An act that is refused has opened, made and started nothing. An act that stops work never comes here: stopping
//!   must not get harder.
//! - **Work of no project, and in a mission made outside the app, is not started from the app** (slice A10-S4, [`unplaced`], [`read_only`]):
//!   only the app's acts come here, so the console, a coding tool, `delphi chat`, `delphi run` and the timers they set keep their order.
//! - **A read** that names a `project_id` is only held to it ([`EngineService::read_project`]): a project on hold or gone can still be read.

use super::{err, EngineService};
use crate::mission::MissionState;
use crate::scope::{admit_project, app_marked, stamped_project, ProjectId, ProjectRefusal, APP_MARK};
use delphi_core::proto::{code, RpcError};
use delphi_core::server::RpcOutcome;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub const PROJECT_FORM: &str = "`project_id` is a registered project's id: 32 lowercase hex digits";
pub const PROJECT_ALONE: &str = "a `project_id` goes with the mission it was drawn in: name both";
pub const PROJECT_OTHER: &str = "that mission is not of the project named, so nothing was started";
pub const PROJECT_NEEDED: &str = "this workspace has projects: name the one to open";
/// To an app that names no project, or a mission with none, where there are projects (§22.1 item 3).
pub const OLDER_APP: &str = "Update the Delphi app, then try again.";
/// Of a project's mission the app did not make (§21.2 item 4).
pub const OUTSIDE_APP: &str = "This conversation was started outside the app, so it is read only here. Start a new one to go on.";
/// Why a mission takes no work from the app: the `data.reason` of the refusal and `observe.state`'s `read_only`.
pub const NO_PROJECT: &str = "no_project";
pub const NOT_THE_APP_S: &str = "outside_app";
pub const TOPIC_OTHER: &str = "that research topic belongs to a project, and the mission named is not of it: open the topic's project first";
pub const TOPIC_GONE: &str = "that research topic is not in the workspace or in a project's folder: its project may have been moved or taken out of Delphi";

/// The `project_id` a call names, or `None` when it names none.
pub(super) fn asked_project(p: &Value) -> Result<Option<ProjectId>, RpcError> {
    match &p["project_id"] {
        Value::Null => Ok(None),
        Value::String(s) if s.len() == 32 => ProjectId::parse(s).map(Some).map_err(|_| err(code::INVALID_PARAMS, PROJECT_FORM)),
        _ => Err(err(code::INVALID_PARAMS, PROJECT_FORM)),
    }
}

/// A project the app may not start work in, as the caller is told: the reason in words, and its code in `data.reason`.
fn refused(why: ProjectRefusal) -> RpcError {
    let c = if why == ProjectRefusal::Unregistered { code::NOT_FOUND } else { code::FORBIDDEN };
    RpcError { data: Some(json!({"reason": why.code()})), ..err(c, why.line()) }
}

/// Whether the app may start work that belongs to no project: only in a workspace that has none. A list that cannot be read may hold some.
pub(super) fn unplaced(ws: &Path) -> Result<(), RpcError> {
    match crate::scope::registered_ids(ws) {
        Err(_) => Err(refused(ProjectRefusal::ListUnreadable)),
        Ok(known) if known.is_empty() => Ok(()),
        Ok(_) => Err(RpcError { data: Some(json!({"reason": NO_PROJECT})), ..err(code::FORBIDDEN, OLDER_APP) }),
    }
}

/// Why the mission at `dir` is only read in the app, whatever the state of its project, or `None`.
pub(super) fn read_only(ws: &Path, dir: &Path) -> Option<&'static str> {
    match stamped_project(dir) {
        Some(_) => (!app_marked(dir)).then_some(NOT_THE_APP_S),
        None => unplaced(ws).is_err().then_some(NO_PROJECT),
    }
}

/// Whether work that starts later than the act that asked for it may start now in the mission at `dir` ([`EngineService::may_begin`]).
/// One with the app's mark whose stamp cannot be read is of no known project, so nothing starts there.
pub(super) fn begins(ws: &Path, dir: &Path, from_app: bool) -> Result<(), ProjectRefusal> {
    match stamped_project(dir) {
        Some(id) if from_app || app_marked(dir) => admit_project(ws, &id).map(|_| ()),
        None if app_marked(dir) => Err(ProjectRefusal::NotUsable),
        _ => Ok(()),
    }
}

/// Whether work may start in the registered project whose folder is `root`, now.
fn folder_begins(ws: &Path, root: &Path) -> Result<(), ProjectRefusal> {
    let known = crate::scope::registered_ids(ws).map_err(|_| ProjectRefusal::ListUnreadable)?;
    let entry = crate::scope::project_entries(ws).into_iter().find(|e| e.root == root && known.contains(e.id.as_str())).ok_or(ProjectRefusal::Unregistered)?;
    admit_project(ws, &entry.id).map(|_| ())
}

/// The check a research run makes when it is asked for and again when it leaves the queue (§23.1 item 3): the project of its mission, and
/// the one whose folder its record is in. `None` for either that its caller was never held to.
pub(super) struct RunCheck {
    pub ws: PathBuf,
    pub mission: Option<PathBuf>,
    pub from_app: bool,
    pub folder: Option<PathBuf>,
}

impl RunCheck {
    fn begins(&self) -> Result<(), ProjectRefusal> {
        self.mission.as_deref().map_or(Ok(()), |dir| begins(&self.ws, dir, self.from_app))?;
        self.folder.as_deref().map_or(Ok(()), |root| folder_begins(&self.ws, root))
    }

    pub fn now(&self) -> Result<(), RpcError> {
        self.begins().map_err(refused)
    }

    /// The reason a run that waited may not start, as its record keeps it.
    pub fn late(&self) -> Result<(), String> {
        self.begins().map_err(|why| why.line().to_string())
    }
}

tokio::task_local! {
    /// Whether this task answers one of the app's reads, on its own socket or on the narrator's, which only reads ([`reading`]).
    pub(super) static READING: bool;
}

/// Whether this is a read of the app's: a mission it may only read is then opened with nothing written to it.
pub(super) fn reading() -> bool {
    READING.try_with(|r| *r).unwrap_or(false)
}

/// Where an act that starts work works: a mission that exists, and its project when it has one. Checked, not yet opened.
pub(super) struct WorkPlace {
    pub mission: String,
    pub project: Option<ProjectId>,
}

impl EngineService {
    /// The mission an act that starts work names, checked (§21.2 items 1 and 3, §22.1 item 3) and not opened. Only `mission`: its project
    /// is the one it is stamped with, checked as if it had been named. Only `project_id`: refused. A mission with no project, and one
    /// the app did not make for its project, are read only here ([`read_only`]).
    pub(super) fn work_place(&self, p: &Value) -> Result<WorkPlace, RpcError> {
        let asked = asked_project(p)?;
        if p["mission"].is_null() && asked.is_some() {
            return Err(err(code::INVALID_PARAMS, PROJECT_ALONE));
        }
        let (mission, dir) = self.named_mission_dir(&p["mission"])?;
        let project = stamped_project(&dir);
        if asked.is_some() && asked != project {
            return Err(err(code::FORBIDDEN, PROJECT_OTHER));
        }
        let ws = &self.engine.ws.dir;
        match &project {
            Some(id) => {
                admit_project(ws, id).map_err(refused)?;
                if !app_marked(&dir) {
                    return Err(RpcError { data: Some(json!({"reason": NOT_THE_APP_S})), ..err(code::FORBIDDEN, OUTSIDE_APP) });
                }
            }
            None => unplaced(ws)?,
        }
        Ok(WorkPlace { mission, project })
    }

    /// Whether work that starts later than the act that asked for it (an approved card, the next step of a Council) may start now in the
    /// mission at `dir`: its project is admitted again, as the act's own check did. For the app's missions whoever asked, and for any
    /// stamped mission when the app asked (`from_app`). Others keep their order.
    pub(super) fn may_begin(&self, dir: &Path, from_app: bool) -> Result<(), RpcError> {
        begins(&self.engine.ws.dir, dir, from_app).map_err(refused)
    }

    /// A research topic to go on with after an answer: its question, its project's folder when it has one, and itself. The project is
    /// admitted now, or the refusal says why. A topic that no registered folder holds any more is refused too.
    pub(super) async fn topic_to_begin(&self, id: &str) -> Result<(String, Option<PathBuf>, crate::research_record::Topic), RpcError> {
        let (ws, id) = (self.engine.ws.dir.clone(), id.to_string());
        tokio::task::spawn_blocking(move || {
            let found = crate::research_record::find(&ws, &id).and_then(|topic| Some((topic.read().ok()?["question"].as_str()?.to_string(), topic)));
            let Some((question, topic)) = found else { return Err(err(code::NOT_FOUND, TOPIC_GONE)) };
            let root = match topic_project(&ws, &topic) {
                // The folder as the registry writes it, which is how a run finds the project's name.
                Some((project, root)) => admit_project(&ws, &project).map(|_| Some(root)).map_err(refused)?,
                None => None,
            };
            Ok((question, root, topic))
        })
        .await
        .map_err(|e| err(code::INTERNAL, e.to_string()))?
    }

    /// The mission of [`Self::work_place`], opened.
    pub(super) async fn work_mission(&self, p: &Value) -> Result<Arc<MissionState>, RpcError> {
        let at = self.work_place(p)?;
        self.mission(Some(&at.mission)).await
    }

    /// A read's `project_id` must be the project of the mission it names, `dir`'s. Nothing is admitted: a project on hold is still read.
    pub(super) fn read_project(&self, p: &Value, dir: Option<&Path>) -> Result<(), RpcError> {
        match (asked_project(p)?, dir) {
            (None, _) => Ok(()),
            (Some(_), None) => Err(err(code::INVALID_PARAMS, PROJECT_ALONE)),
            (asked, Some(dir)) if stamped_project(dir) == asked => Ok(()),
            _ => Err(err(code::FORBIDDEN, "that mission is not of the project named")),
        }
    }

    /// The project a list's read names with no mission beside it (a key that may only read opens none): registered, on hold or not.
    pub(super) fn listed_project(&self, p: &Value) -> Result<Option<ProjectId>, RpcError> {
        let Some(id) = asked_project(p)?.filter(|_| p["mission_id"].is_null()) else { return Ok(None) };
        match crate::scope::registered_ids(&self.engine.ws.dir) {
            Err(_) => Err(refused(ProjectRefusal::ListUnreadable)),
            Ok(known) if known.contains(id.as_str()) => Ok(Some(id)),
            Ok(_) => Err(refused(ProjectRefusal::Unregistered)),
        }
    }

    /// The mission a list of a project is read from: one of that project, or one with none, which such a list holds too.
    pub(super) async fn listing_mission(&self, p: &Value) -> Result<Arc<MissionState>, RpcError> {
        let mut p = p.clone();
        let of_none = |id: &str| {
            let dir = delphi_core::sessions::dir(&self.engine.ws.dir, id);
            stamped_project(&dir).is_none() && !crate::scope::stamp_unread(&dir)
        };
        if p["mission_id"].as_str().is_some_and(|id| super::valid_mission_id(id) && of_none(id)) {
            asked_project(&p)?;
            p["project_id"] = Value::Null;
        }
        self.app_existing_mission(&p).await
    }

    /// `app.project_open {project_id}` (`control`): the project's mission, opened. The project must be admitted now (registered, not on
    /// hold, its folder there); otherwise nothing changes. `project_id` may be left out only in a workspace with no registered project:
    /// the app then works in the daemon's open mission, as before. The daemon keeps no "current project": the window holds what it drew.
    pub(super) async fn project_open_for_app(&self, p: &Value) -> RpcOutcome {
        let ws = self.engine.ws.dir.clone();
        let Some(id) = asked_project(p)? else {
            return match crate::scope::registered_ids(&ws) {
                Err(_) => Err(refused(ProjectRefusal::ListUnreadable)),
                Ok(known) if !known.is_empty() => Err(err(code::INVALID_PARAMS, PROJECT_NEEDED)),
                Ok(_) => Ok(self.opened(None, &*self.app_mission_unheld().await?, false)),
            };
        };
        // One at a time, so two calls at once make one mission.
        let _one = self.project_gate.lock().await;
        let root = admit_project(&ws, &id).map_err(refused)?;
        // The second list, the one of `config.toml` (§21.2 item 3). One that cannot be read now keeps the list the daemon has.
        match crate::boot::project_roots_now(&ws) {
            Ok(list) => self.engine.projects.set(list),
            Err(e) => delphi_core::elog::error("app", "project_list", &format!("the list of projects was not renewed: {e}"), json!({})),
        }
        let mut passed_over = false;
        for (mission, _) in app_missions_of(&ws, &id) {
            match self.mission(Some(&mission)).await {
                Ok(m) => return Ok(self.opened(Some(&id), &m, passed_over)),
                // One that cannot be opened is not usable; the next newest is tried, and else a new one is made.
                Err(e) => {
                    passed_over = true;
                    delphi_core::elog::error("app", "project_mission", &format!("the mission {mission} could not be opened: {}", e.message), json!({"mission": mission}));
                }
            }
        }
        let m = self.make_app_mission(&id, &root).await?;
        Ok(self.opened(Some(&id), &m, passed_over))
    }

    /// `passed_over`: a newer mission of the project could not be opened, so what waits in it cannot be shown (§23.2).
    fn opened(&self, project: Option<&ProjectId>, m: &MissionState, passed_over: bool) -> Value {
        json!({"passed_over": passed_over, "project_id": project.map(ProjectId::as_str), "mission_id": m.id, "budget": EngineService::budget_json(m), "recovery": self.recovery_json(&m.id)})
    }

    /// A new mission of `id`, stamped by [`EngineService::mission_at`] from the project's root and then marked as the app's. One that
    /// comes out with another stamp, or that cannot be marked, is taken away again: it was made here and holds no work.
    async fn make_app_mission(&self, id: &ProjectId, root: &Path) -> Result<Arc<MissionState>, RpcError> {
        let ws = &self.engine.ws.dir;
        let day = self.engine.now()[..10].to_string();
        let mut n = 0u32;
        let (name, dir) = loop {
            let seed = format!("{}/{}/{}/{n}", id.as_str(), std::process::id(), crate::host_rpc::now_ms());
            let name = format!("{day}-app-{}", &blake3::hash(seed.as_bytes()).to_hex()[..8]);
            let dir = delphi_core::sessions::dir(ws, &name);
            if !dir.exists() {
                break (name, dir);
            }
            n += 1;
        };
        let m = self.mission_at(Some(&name), root.to_str()).await?;
        let marked = if stamped_project(&dir).as_ref() == Some(id) && crate::scope::held_call(ws, &dir, Path::new("")).is_none() {
            std::fs::write(dir.join(APP_MARK), "").map_err(|e| err(code::INTERNAL, format!("the project's mission could not be made: {e}")))
        } else {
            Err(admit_project(ws, id).err().map_or_else(|| err(code::INTERNAL, "the project's mission could not be made"), refused))
        };
        if let Err(e) = marked {
            self.missions.lock().unwrap().remove(&name);
            drop(m);
            let _ = std::fs::remove_dir_all(&dir);
            return Err(e);
        }
        Ok(m)
    }
}

/// The missions the app made for `project` and that are not held, the most recently active first.
fn app_missions_of(ws: &Path, project: &ProjectId) -> Vec<(String, PathBuf)> {
    let mut found: Vec<_> = delphi_core::sessions::dirs(ws)
        .into_iter()
        .filter(|(id, dir)| super::valid_mission_id(id) && !id.starts_with("host-") && app_marked(dir) && stamped_project(dir).as_ref() == Some(project))
        .filter(|(_, dir)| crate::scope::held_call(ws, dir, Path::new("")).is_none())
        .map(|(id, dir)| (super::app_work::last_activity(&dir), id, dir))
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    found.into_iter().map(|(_, id, dir)| (id, dir)).collect()
}

/// The project a research topic belongs to: the registered one whose folder holds it.
pub(super) fn topic_project(ws: &Path, topic: &crate::research_record::Topic) -> Option<(ProjectId, PathBuf)> {
    crate::scope::project_entries(ws).into_iter().map(|e| (e.id, e.root)).find(|(_, root)| crate::research_record::topics_dir(root).join(&topic.id) == topic.dir)
}

#[cfg(test)]
#[path = "app_project_tests.rs"]
mod tests;
