//! What waits and what runs in each project (`specs/138b` §21.2 item 5, §22.1 item 4; slice A10-S3).
//!
//! - **`observe.state`'s `waiting`**: `{projects: {<id>: n}, no_project: n}`, over every card pending in this daemon, whatever mission is
//!   read: approval cards, source cards, fetch cards and the decisions agents raised, each once. Project ids and numbers, never a card's
//!   text: an app that is not attached reads it too. What is counted is what `approval.list`, `sources.cards` and `app.owed_list` list.
//! - **`observe.state`'s `stop_all`**: what Stop all stops from the mission read, so the window need not work it out: `{project_id, tasks}`
//!   for a mission of a project; `{project_id: null, tasks}`, every task, in a workspace with no project; `null` in a mission with no
//!   project of a workspace that has projects, where only one task at a time is stopped. `unplaced`, with a project: how many tasks run in
//!   missions whose project cannot be read, which the project's Stop all leaves.
//! - `waiting` is `null` when the open decisions cannot be read: how many wait is not known then, which is not none.
//! - **A card's `project`**, for the app: `{id, name, under}`, or `null` for none, with `project_unread` when it has one that cannot be read.
//!
//! A mission's project is the one it is stamped with, registered or not. Nothing here asks whether work may start in it: what waits is
//! counted, and what runs is stopped, in a project that is on hold, moved or gone.

use super::{EngineService, RunKey};
use crate::decision_raised::Rec;
use crate::raised_index::Open;
use crate::scope::{project_entries, registered_ids, stamp_unread, stamped_project, told_apart, ProjectId};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

/// A raised decision that waits on the operator, and the mission it is of.
pub(super) struct Waiting {
    pub mission: String,
    pub rec: Rec,
    /// A snooze hides it from the list of what is owed now (`specs/138b` §19.5 item 4).
    pub snoozed: bool,
}

impl Waiting {
    /// Whether it is drawn as a card of its own, from `sources.cards`, which no snooze hides.
    pub fn own_card(&self) -> bool {
        ["source", "fetch_request"].contains(&self.rec.raise.kind.as_str())
    }
}

impl EngineService {
    pub(super) fn project_of(&self, mission: &str) -> Option<ProjectId> {
        stamped_project(&delphi_core::sessions::dir(&self.engine.ws.dir, mission))
    }

    fn unplaced(&self, mission: &str) -> bool {
        stamp_unread(&delphi_core::sessions::dir(&self.engine.ws.dir, mission))
    }

    /// Every mission with a raised decision open, from its log; none when they cannot be read.
    pub(crate) async fn raised_open(&self) -> Vec<(String, Arc<Open>)> {
        self.raised_read().await.unwrap_or_default()
    }

    /// [`Self::raised_open`], or `None` when they cannot be read.
    async fn raised_read(&self) -> Option<Vec<(String, Arc<Open>)>> {
        let (index, ws) = (self.raised.clone(), self.engine.ws.dir.clone());
        let live: Vec<(String, std::path::PathBuf)> = self.missions.lock().unwrap().values().map(|m| (m.id.clone(), m.dir.clone())).collect();
        tokio::task::spawn_blocking(move || {
            let mut all: BTreeMap<String, std::path::PathBuf> = delphi_core::sessions::dirs(&ws).into_iter().collect();
            all.extend(live);
            index.open(&all.into_iter().collect::<Vec<_>>())
        })
        .await
        .ok()
    }

    /// The raised decisions the operator can still answer in the app, of every mission. A source card its triage no longer holds and a
    /// fetch card past its age are answered nowhere here, and are not among them. `None` when they cannot be read.
    pub(super) async fn raised_waiting(&self) -> Option<Vec<Waiting>> {
        let open = self.raised_read().await?;
        if open.is_empty() {
            return Some(Vec::new());
        }
        let ws = &self.engine.ws.dir;
        let of = |kind: &str| open.iter().any(|(_, o)| o.recs.iter().any(|r| r.raise.kind == kind));
        let mut cards: BTreeSet<(String, String)> = BTreeSet::new();
        if of("source") {
            cards.extend(crate::source_triage::State::load(ws).hosts.into_values().filter_map(|h| h.card).map(|(id, mission, _)| (mission, id)));
        }
        if of("fetch_request") {
            let all = open.iter().flat_map(|(m, o)| o.recs.iter().map(move |r| (m.as_str(), r)));
            cards.extend(super::fetch_request::waiting(ws, all).into_iter().map(|(mission, id, _)| (mission, id)));
        }
        let (now_ms, turn_ms) = (crate::host_rpc::now_ms().max(0) as u64, super::app_decision_lines::last_operator_turn_ms(ws));
        let mut out = Vec::new();
        for (mission, o) in &open {
            for rec in &o.recs {
                let snoozed = super::app_decision_lines::active(&o.events, &format!("raised:{}", rec.id), &rec.payload_blake3, now_ms, turn_ms).is_some();
                let w = Waiting { mission: mission.clone(), rec: rec.clone(), snoozed };
                if !w.own_card() || cards.contains(&(mission.clone(), rec.id.clone())) {
                    out.push(w);
                }
            }
        }
        Some(out)
    }

    pub(super) async fn waiting_json(&self) -> Value {
        let Some(raised) = self.raised_waiting().await else { return Value::Null };
        let mut missions: Vec<String> = self.engine.broker.pending().into_iter().map(|c| c.mission_id).collect();
        missions.extend(raised.into_iter().filter(|w| w.own_card() || !w.snoozed).map(|w| w.mission));
        let (mut projects, mut none) = (BTreeMap::<String, u32>::new(), 0u32);
        for mission in missions {
            match self.project_of(&mission) {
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
        let mut out = json!({"project_id": project.as_ref().map(ProjectId::as_str), "tasks": self.running_of(project.as_ref()).len()});
        let unplaced = self.running_of(None).iter().filter(|(m, _)| self.unplaced(m)).count();
        if project.is_some() && unplaced > 0 {
            out["unplaced"] = json!(unplaced);
        }
        out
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
            let Some((project, unread)) = card["mission_id"].as_str().map(|m| (self.project_of(m), self.unplaced(m))) else { continue };
            if unread {
                card["project_unread"] = json!(true);
            }
            card["project"] = project.map_or(Value::Null, |id| {
                let name = entries.iter().find(|e| e.id == id).map(|e| e.name.clone());
                json!({"id": id.as_str(), "name": name, "under": under.get(id.as_str())})
            });
        }
        list
    }
}
