//! What waits and what runs in each project (`specs/138b` §21.2 item 5, §22.1 item 4; slice A10-S3).
//!
//! - **`observe.state`'s `waiting`**: `{projects: {<id>: n}, no_project: n}`, over every approval card pending in this daemon, whatever
//!   mission is read. Project ids and numbers, never a card's text: an app that is not attached reads it too.
//! - **`observe.state`'s `stop_all`**: what Stop all stops from the mission read, so the window need not work it out: `{project_id, tasks}`
//!   for a mission of a project; `{project_id: null, tasks}`, every task, in a workspace with no project; `null` in a mission with no
//!   project of a workspace that has projects, where only one task at a time is stopped.
//! - **A card's `project`**, for the app: `{id, name, under}`, or `null` for none.
//!
//! A mission's project is the one it is stamped with, registered or not. Nothing here asks whether work may start in it: what waits is
//! counted, and what runs is stopped, in a project that is on hold, moved or gone.

use super::{EngineService, RunKey};
use crate::scope::{project_entries, registered_ids, stamped_project, told_apart, ProjectId};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;

impl EngineService {
    fn project_of(&self, mission: &str) -> Option<ProjectId> {
        stamped_project(&delphi_core::sessions::dir(&self.engine.ws.dir, mission))
    }

    pub(super) fn waiting_json(&self) -> Value {
        let (mut projects, mut none) = (BTreeMap::<String, u32>::new(), 0u32);
        for card in self.engine.broker.pending() {
            match self.project_of(&card.mission_id) {
                Some(id) => *projects.entry(id.as_str().to_string()).or_default() += 1,
                None => none += 1,
            }
        }
        json!({"projects": projects, "no_project": none})
    }

    /// The tasks this daemon runs in missions of `project`; every one with `None`.
    pub(super) fn running_of(&self, project: Option<&ProjectId>) -> Vec<RunKey> {
        let all: Vec<RunKey> = self.running.lock().unwrap().keys().cloned().collect();
        all.into_iter().filter(|(mission, _)| project.is_none_or(|p| self.project_of(mission).as_ref() == Some(p))).collect()
    }

    pub(super) fn stop_all_json(&self, mission_dir: &Path) -> Value {
        let project = stamped_project(mission_dir);
        // A list that cannot be read may hold projects, so nothing says that one stop is all that is running here.
        if project.is_none() && registered_ids(&self.engine.ws.dir).map_or(true, |known| !known.is_empty()) {
            return Value::Null;
        }
        json!({"project_id": project.as_ref().map(ProjectId::as_str), "tasks": self.running_of(project.as_ref()).len()})
    }

    /// `list`, each card with its `project`, and an approval card with the `mission_id` it is of and when it was raised (`since_ms`), which
    /// the window has from its own mission's events alone. `under` is what tells the project from another of its name; a project that is
    /// not in the list, or a list that cannot be read, gives the id and no name.
    pub(super) fn cards_placed(&self, mut list: Value) -> Value {
        let entries = project_entries(&self.engine.ws.dir);
        let under = told_apart(&entries);
        for card in list.as_array_mut().into_iter().flatten() {
            if let Some((r, age)) = card["approval_id"].as_str().and_then(|id| Some((self.engine.broker.get(id)?, self.engine.broker.age(id)?))) {
                card["mission_id"] = json!(r.mission_id);
                card["since_ms"] = json!((crate::host_rpc::now_ms().max(0) as u64).saturating_sub(age.as_millis() as u64));
            }
            // An approval answered since the list was made is of no mission known here; it says nothing of its project.
            let Some(project) = card["mission_id"].as_str().map(|m| self.project_of(m)) else { continue };
            card["project"] = project.map_or(Value::Null, |id| {
                let name = entries.iter().find(|e| e.id == id).map(|e| e.name.clone());
                json!({"id": id.as_str(), "name": name, "under": under.get(id.as_str())})
            });
        }
        list
    }
}
