//! Build plan TOML slice manifest (`O-160`).
//!
//! Stores ordered build slices in `<library>/projects/<id>/plan.toml` with explicit
//! operator approval gating and dependency tracking, and syncs execution status changes
//! into `status.md` via `summary`'s `Board` under the per-project advisory lock.

use crate::cli::{fail, Ctx, Outcome};
use crate::project::atomic_write;
use crate::summary::{self, DigestEntry, SliceRow};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const PLAN_FILE: &str = "plan.toml";
const SIZES: [&str; 5] = ["XS", "S", "M", "L", "XL"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Approval {
    Pending,
    Approved,
    Hold,
    Pivot,
}

impl Approval {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Approved => "approved",
            Self::Hold => "hold",
            Self::Pivot => "pivot",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "pending" => Ok(Self::Pending),
            "approved" => Ok(Self::Approved),
            "hold" => Ok(Self::Hold),
            "pivot" => Ok(Self::Pivot),
            other => Err(format!("invalid approval `{other}` (expected pending, approved, hold, or pivot)")),
        }
    }
}

impl fmt::Display for Approval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliceStatus {
    Planned,
    Wip,
    Done,
    Blocked,
}

impl SliceStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Wip => "wip",
            Self::Done => "done",
            Self::Blocked => "blocked",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "planned" => Ok(Self::Planned),
            "wip" => Ok(Self::Wip),
            "done" => Ok(Self::Done),
            "blocked" => Ok(Self::Blocked),
            other => Err(format!("invalid status `{other}` (expected planned, wip, done, or blocked)")),
        }
    }
}

impl fmt::Display for SliceStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanSlice {
    pub id: String,
    pub title: String,
    pub size: String,
    pub host: String,
    pub depends_on: Vec<String>,
    pub approval: Approval,
    pub status: SliceStatus,
    pub note: String,
    pub verify_cmd: String,
}

fn plan_path(library_root: &Path, project_id: &str) -> PathBuf {
    library_root.join("projects").join(project_id).join(PLAN_FILE)
}

fn clean_opt_line(raw: &str, max_chars: usize) -> Result<String, String> {
    if raw.trim().is_empty() {
        return Ok(String::new());
    }
    summary::clean_line(raw, max_chars)
}

fn normalize_slice(slice: &PlanSlice) -> Result<PlanSlice, String> {
    let id = summary::clean_line(&slice.id, 64).map_err(|e| format!("slice id: {e}"))?;
    let title = summary::clean_line(&slice.title, 160).map_err(|e| format!("slice `{id}` title: {e}"))?;
    let size = slice.size.trim().to_ascii_uppercase();
    if !SIZES.contains(&size.as_str()) {
        return Err(format!("slice `{id}` size `{size}` must be one of XS, S, M, L, XL"));
    }
    let host = clean_opt_line(&slice.host, 32).map_err(|e| format!("slice `{id}` host: {e}"))?;
    let note = clean_opt_line(&slice.note, 240).map_err(|e| format!("slice `{id}` note: {e}"))?;
    let verify_cmd = clean_opt_line(&slice.verify_cmd, 400).map_err(|e| format!("slice `{id}` verify_cmd: {e}"))?;
    let mut depends_on = Vec::with_capacity(slice.depends_on.len());
    for dep in &slice.depends_on {
        depends_on.push(summary::clean_line(dep, 64).map_err(|e| format!("slice `{id}` depends_on: {e}"))?);
    }
    Ok(PlanSlice {
        id,
        title,
        size,
        host,
        depends_on,
        approval: slice.approval,
        status: slice.status,
        note,
        verify_cmd,
    })
}

fn required_str(table: &toml::Table, key: &str) -> Result<String, String> {
    table
        .get(key)
        .and_then(toml::Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| format!("missing string field `{key}`"))
}

fn optional_str(table: &toml::Table, key: &str) -> Result<String, String> {
    match table.get(key) {
        None => Ok(String::new()),
        Some(v) => v.as_str().map(str::to_string).ok_or_else(|| format!("field `{key}` must be a string")),
    }
}

fn parse_plan(text: &str) -> Result<Vec<PlanSlice>, String> {
    let root: toml::Table = text.parse().map_err(|e: toml::de::Error| format!("cannot parse {PLAN_FILE}: {}", e.message()))?;
    let Some(val) = root.get("slice") else {
        return Ok(Vec::new());
    };
    let arr = val.as_array().ok_or_else(|| format!("{PLAN_FILE}: `slice` must be an array of tables"))?;
    let mut slices = Vec::with_capacity(arr.len());
    let mut seen = HashSet::new();
    for (idx, item) in arr.iter().enumerate() {
        let tbl = item.as_table().ok_or_else(|| format!("{PLAN_FILE}: slice[{idx}] must be a table"))?;
        let id = required_str(tbl, "id").map_err(|e| format!("{PLAN_FILE}: slice[{idx}]: {e}"))?;
        let title = required_str(tbl, "title").map_err(|e| format!("{PLAN_FILE}: slice `{id}`: {e}"))?;
        let size = required_str(tbl, "size").map_err(|e| format!("{PLAN_FILE}: slice `{id}`: {e}"))?;
        let host = optional_str(tbl, "host").map_err(|e| format!("{PLAN_FILE}: slice `{id}`: {e}"))?;
        let note = optional_str(tbl, "note").map_err(|e| format!("{PLAN_FILE}: slice `{id}`: {e}"))?;
        let verify_cmd = optional_str(tbl, "verify_cmd").map_err(|e| format!("{PLAN_FILE}: slice `{id}`: {e}"))?;
        let approval_raw = optional_str(tbl, "approval").map_err(|e| format!("{PLAN_FILE}: slice `{id}`: {e}"))?;
        let approval = if approval_raw.is_empty() { Approval::Pending } else { Approval::parse(&approval_raw)? };
        let status_raw = optional_str(tbl, "status").map_err(|e| format!("{PLAN_FILE}: slice `{id}`: {e}"))?;
        let status = if status_raw.is_empty() { SliceStatus::Planned } else { SliceStatus::parse(&status_raw)? };
        let depends_on = match tbl.get("depends_on") {
            None => Vec::new(),
            Some(v) => {
                let items = v.as_array().ok_or_else(|| format!("{PLAN_FILE}: slice `{id}`: `depends_on` must be an array of strings"))?;
                let mut out = Vec::with_capacity(items.len());
                for d in items {
                    out.push(d.as_str().map(str::to_string).ok_or_else(|| format!("{PLAN_FILE}: slice `{id}`: `depends_on` entries must be strings"))?);
                }
                out
            }
        };
        let slice = normalize_slice(&PlanSlice { id, title, size, host, depends_on, approval, status, note, verify_cmd })?;
        if !seen.insert(slice.id.clone()) {
            return Err(format!("{PLAN_FILE}: duplicate slice id `{}`", slice.id));
        }
        slices.push(slice);
    }
    Ok(slices)
}

fn render_plan(slices: &[PlanSlice]) -> Result<String, String> {
    let mut seen = HashSet::new();
    let mut arr = Vec::with_capacity(slices.len());
    for raw in slices {
        let s = normalize_slice(raw)?;
        if !seen.insert(s.id.clone()) {
            return Err(format!("{PLAN_FILE}: duplicate slice id `{}`", s.id));
        }
        let mut tbl = toml::Table::new();
        tbl.insert("id".into(), toml::Value::String(s.id));
        tbl.insert("title".into(), toml::Value::String(s.title));
        tbl.insert("size".into(), toml::Value::String(s.size));
        tbl.insert("host".into(), toml::Value::String(s.host));
        tbl.insert("depends_on".into(), toml::Value::Array(s.depends_on.into_iter().map(toml::Value::String).collect()));
        tbl.insert("approval".into(), toml::Value::String(s.approval.as_str().into()));
        tbl.insert("status".into(), toml::Value::String(s.status.as_str().into()));
        tbl.insert("note".into(), toml::Value::String(s.note));
        tbl.insert("verify_cmd".into(), toml::Value::String(s.verify_cmd));
        arr.push(toml::Value::Table(tbl));
    }
    let mut root = toml::Table::new();
    root.insert("slice".into(), toml::Value::Array(arr));
    toml::to_string(&root).map_err(|e| format!("cannot serialize {PLAN_FILE}: {e}"))
}

/// Load build slices from `<library_root>/projects/<project_id>/plan.toml`.
/// Returns an empty list if the file does not exist yet.
pub fn load_plan(library_root: &Path, project_id: &str) -> Result<Vec<PlanSlice>, String> {
    let path = plan_path(library_root, project_id);
    match fs::read_to_string(&path) {
        Ok(text) => parse_plan(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

/// Atomically persist build slices to `<library_root>/projects/<project_id>/plan.toml`.
pub fn save_plan(library_root: &Path, project_id: &str, slices: &[PlanSlice]) -> Result<(), String> {
    let rendered = render_plan(slices)?;
    let path = plan_path(library_root, project_id);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    atomic_write(&path, rendered.as_bytes())
}

/// Agent-facing helper to propose a new slice. Only `Approval::Pending` is accepted;
/// moving a slice to `Approval::Approved` requires an explicit operator call.
pub fn propose_slice(library_root: &Path, project_id: &str, slice: PlanSlice) -> Result<(), String> {
    if slice.approval != Approval::Pending {
        return Err("only an operator call may approve or hold a slice; agents may only propose `pending` slices".into());
    }
    let clean = normalize_slice(&slice)?;
    if clean.depends_on.iter().any(|dep| dep == &clean.id) {
        return Err(format!("slice `{}` cannot depend on itself", clean.id));
    }
    summary::with_lock(library_root, project_id, Duration::from_secs(2), || {
        let mut slices = load_plan(library_root, project_id)?;
        if slices.iter().any(|s| s.id == clean.id) {
            return Err(format!("slice `{}` already exists in {PLAN_FILE}", clean.id));
        }
        slices.push(clean);
        save_plan(library_root, project_id, &slices)
    })
}

/// Operator-only call to change a slice's approval state (`Approved`, `Hold`, `Pivot`, or `Pending`).
pub fn set_slice_approval_operator(library_root: &Path, project_id: &str, slice_id: &str, approval: Approval, note: &str) -> Result<(), String> {
    let clean_note = clean_opt_line(note, 240)?;
    summary::with_lock(library_root, project_id, Duration::from_secs(2), || {
        let mut slices = load_plan(library_root, project_id)?;
        let Some(slice) = slices.iter_mut().find(|s| s.id == slice_id) else {
            return Err(format!("slice `{slice_id}` not found in {PLAN_FILE}"));
        };
        slice.approval = approval;
        if !clean_note.is_empty() {
            slice.note = clean_note;
        }
        save_plan(library_root, project_id, &slices)
    })
}

/// Returns slices that are `Approved` and `Planned` and whose `depends_on` entries are all `Done`.
pub fn ready_slices(slices: &[PlanSlice]) -> Vec<&PlanSlice> {
    let by_id: HashMap<&str, SliceStatus> = slices.iter().map(|s| (s.id.as_str(), s.status)).collect();
    slices
        .iter()
        .filter(|s| {
            s.approval == Approval::Approved
                && s.status == SliceStatus::Planned
                && s.depends_on.iter().all(|dep| by_id.get(dep.as_str()) == Some(&SliceStatus::Done))
        })
        .collect()
}

fn slice_work_label(s: &PlanSlice) -> String {
    format!("{}: {}", s.id, s.title)
}

fn matches_slice(row: &SliceRow, slice: &PlanSlice, label: &str) -> bool {
    let prefix = format!("{}: ", slice.id);
    row.work.eq_ignore_ascii_case(label) || row.work.starts_with(&prefix)
}

fn sync_board_for_slice_locked(library_root: &Path, project_id: &str, slice: &PlanSlice, was_done: bool) -> Result<(), String> {
    let label = slice_work_label(slice);
    let host = if slice.host.is_empty() { "local".to_string() } else { slice.host.clone() };
    let mut board = summary::read(library_root, project_id)?;
    board.wip.retain(|r| !matches_slice(r, slice, &label));
    board.planned.retain(|r| !matches_slice(r, slice, &label));
    match slice.status {
        SliceStatus::Wip => {
            let status = if slice.note.is_empty() { "in progress".to_string() } else { slice.note.clone() };
            board.wip.push(SliceRow { work: label, size: slice.size.clone(), host, status });
        }
        SliceStatus::Planned => {
            let status = if slice.note.is_empty() { "planned".to_string() } else { slice.note.clone() };
            board.planned.push(SliceRow { work: label, size: slice.size.clone(), host, status });
        }
        SliceStatus::Blocked => {
            let status = if slice.note.is_empty() {
                "blocked".to_string()
            } else if slice.note.to_ascii_lowercase().starts_with("blocked") {
                slice.note.clone()
            } else {
                format!("blocked: {}", slice.note)
            };
            board.planned.push(SliceRow { work: label, size: slice.size.clone(), host, status });
        }
        SliceStatus::Done => {
            if !was_done {
                let raw = if slice.note.is_empty() {
                    format!("{} ({})", slice.title, slice.id)
                } else {
                    format!("{} ({}): {}", slice.title, slice.id, slice.note)
                };
                let text: String = raw.chars().take(240).collect();
                board.digest.push(DigestEntry { epoch: board.prompt_epoch, major: false, kind: "landed".into(), text });
            }
        }
    }
    board.updated = summary::now_iso();
    atomic_write(&summary::status_path(library_root, project_id), summary::render(&board).as_bytes())
}

/// Update a slice's execution `status` and `note` in `plan.toml` and automatically
/// sync the change into `status.md` via `summary`'s `Board` under one advisory lock.
pub fn set_slice_status(library_root: &Path, project_id: &str, slice_id: &str, status: SliceStatus, note: &str) -> Result<(), String> {
    let clean_note = clean_opt_line(note, 240)?;
    summary::with_lock(library_root, project_id, Duration::from_secs(2), || {
        let mut slices = load_plan(library_root, project_id)?;
        let Some(slice) = slices.iter_mut().find(|s| s.id == slice_id) else {
            return Err(format!("slice `{slice_id}` not found in {PLAN_FILE}"));
        };
        if matches!(status, SliceStatus::Wip | SliceStatus::Done) && slice.approval != Approval::Approved {
            return Err(format!(
                "cannot move unapproved slice `{slice_id}` (approval: {}) to `{status}`",
                slice.approval
            ));
        }
        let was_done = slice.status == SliceStatus::Done;
        slice.status = status;
        if !clean_note.is_empty() {
            slice.note = clean_note;
        }
        let updated = slice.clone();
        save_plan(library_root, project_id, &slices)?;
        sync_board_for_slice_locked(library_root, project_id, &updated, was_done)
    })
}

fn flag_value(args: &[String], name: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone())
}

fn parse_depends(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .collect()
}

fn slice_json(s: &PlanSlice, ready: bool) -> serde_json::Value {
    json!({
        "id": s.id,
        "title": s.title,
        "size": s.size,
        "host": s.host,
        "depends_on": s.depends_on,
        "approval": s.approval.as_str(),
        "status": s.status.as_str(),
        "note": s.note,
        "verify_cmd": s.verify_cmd,
        "ready": ready,
    })
}

pub fn command(ctx: &Ctx) -> Outcome {
    let sub = ctx.args.first().map(String::as_str).unwrap_or("show");
    let lib = match crate::cli::library(ctx) {
        Ok(l) => l,
        Err(e) => return fail(2, e, "pass `--library <dir>`"),
    };
    let here = ctx.repo.clone().unwrap_or_else(|| std::env::current_dir().unwrap_or_default());
    let place = match crate::project::find(&lib.root, &here) {
        Ok(p) if !p.is_unsettled() => p,
        Ok(_) => return fail(2, "this folder is not settled as one project yet", "run `delphi project start` first"),
        Err(e) => return fail(2, e, "check the project folder"),
    };
    let project_id = place.section_id().to_string();
    match sub {
        "show" => {
            let slices = match load_plan(&lib.root, &project_id) {
                Ok(s) => s,
                Err(e) => return fail(2, e, "fix or move plan.toml"),
            };
            let ready = ready_slices(&slices);
            let ready_ids: Vec<&str> = ready.iter().map(|s| s.id.as_str()).collect();
            let ready_set: HashSet<&str> = ready_ids.iter().copied().collect();
            let mut text = if slices.is_empty() {
                format!("No build slices in {PLAN_FILE} for {project_id}.\n")
            } else {
                let mut out = String::new();
                for s in &slices {
                    let is_ready = ready_set.contains(s.id.as_str());
                    let marker = if is_ready { " [READY]" } else { "" };
                    let deps = if s.depends_on.is_empty() {
                        "-".to_string()
                    } else {
                        s.depends_on.join(",")
                    };
                    out.push_str(&format!(
                        "{}: {} ({}) [approval: {}, status: {}, depends: {}]{marker}\n",
                        s.id, s.title, s.size, s.approval, s.status, deps
                    ));
                    if !s.note.is_empty() {
                        out.push_str(&format!("  note: {}\n", s.note));
                    }
                }
                if !ready_ids.is_empty() {
                    out.push_str(&format!("Ready: {}\n", ready_ids.join(", ")));
                }
                out
            };
            if text.is_empty() {
                text.push('\n');
            }
            let data = json!({
                "project": project_id,
                "ready": ready_ids,
                "slices": slices.iter().map(|s| slice_json(s, ready_set.contains(s.id.as_str()))).collect::<Vec<_>>(),
            });
            Outcome {
                code: 0,
                text,
                verdict: format!("{} slice(s), {} ready for {project_id}", slices.len(), ready_ids.len()),
                next: if ready_ids.is_empty() {
                    "run `delphi plan propose` or `delphi plan approve`".into()
                } else {
                    format!("start a ready slice: {}", ready_ids.join(", "))
                },
                data,
                ..Default::default()
            }
        }
        "propose" => {
            let Some(id) = flag_value(&ctx.args, "--id") else {
                return fail(2, "missing --id <id>", "pass `--id <slice-id>`");
            };
            let Some(title) = ctx.title.clone().or_else(|| flag_value(&ctx.args, "--title")) else {
                return fail(2, "missing --title \"<t>\"", "pass `--title \"<title>\"`");
            };
            let size = flag_value(&ctx.args, "--size").unwrap_or_else(|| "M".to_string());
            let host = ctx.host.clone().or_else(|| flag_value(&ctx.args, "--host")).unwrap_or_default();
            let depends_on = flag_value(&ctx.args, "--depends").map(|d| parse_depends(&d)).unwrap_or_default();
            let verify_cmd = flag_value(&ctx.args, "--verify").unwrap_or_default();
            let slice = PlanSlice {
                id: id.clone(),
                title,
                size: size.clone(),
                host,
                depends_on: depends_on.clone(),
                approval: Approval::Pending,
                status: SliceStatus::Planned,
                note: String::new(),
                verify_cmd,
            };
            if let Err(e) = propose_slice(&lib.root, &project_id, slice) {
                return fail(2, e, "check slice fields and plan.toml");
            }
            Outcome {
                code: 0,
                text: format!("Proposed {id} (approval: pending, status: planned).\n"),
                verdict: format!("proposed slice {id}"),
                next: format!("operator may approve with `delphi plan approve --id {id} --decision approved`"),
                data: json!({
                    "project": project_id,
                    "id": id,
                    "size": size.trim().to_ascii_uppercase(),
                    "depends_on": depends_on,
                    "approval": "pending",
                    "status": "planned",
                }),
                ..Default::default()
            }
        }
        "status" => {
            let Some(id) = flag_value(&ctx.args, "--id") else {
                return fail(2, "missing --id <id>", "pass `--id <slice-id>`");
            };
            let Some(state_raw) = flag_value(&ctx.args, "--state") else {
                return fail(2, "missing --state planned|wip|done|blocked", "pass `--state <state>`");
            };
            let status = match SliceStatus::parse(&state_raw) {
                Ok(s) => s,
                Err(e) => return fail(2, e, "use planned, wip, done, or blocked"),
            };
            let note = flag_value(&ctx.args, "--note").unwrap_or_default();
            if let Err(e) = set_slice_status(&lib.root, &project_id, &id, status, &note) {
                return fail(2, e, "check slice id and plan.toml");
            }
            Outcome {
                code: 0,
                text: format!("Updated {id} status to {status}.\n"),
                verdict: format!("set {id} status to {status}"),
                next: "run `delphi plan show` or `delphi summary show`".into(),
                data: json!({
                    "project": project_id,
                    "id": id,
                    "status": status.as_str(),
                    "note": note,
                }),
                ..Default::default()
            }
        }
        "approve" => {
            let Some(id) = flag_value(&ctx.args, "--id") else {
                return fail(2, "missing --id <id>", "pass `--id <slice-id>`");
            };
            let Some(decision_raw) = flag_value(&ctx.args, "--decision") else {
                return fail(2, "missing --decision approved|hold|pivot|pending", "pass `--decision <decision>`");
            };
            let decision = match Approval::parse(&decision_raw) {
                Ok(d) => d,
                Err(e) => return fail(2, e, "use approved, hold, pivot, or pending"),
            };
            let note = flag_value(&ctx.args, "--note").unwrap_or_default();
            if let Err(e) = set_slice_approval_operator(&lib.root, &project_id, &id, decision, &note) {
                return fail(2, e, "check slice id and plan.toml");
            }
            Outcome {
                code: 0,
                text: format!("Set {id} approval to {decision}.\n"),
                verdict: format!("set {id} approval to {decision}"),
                next: "run `delphi plan show`".into(),
                data: json!({
                    "project": project_id,
                    "id": id,
                    "approval": decision.as_str(),
                    "note": note,
                }),
                ..Default::default()
            }
        }
        other => fail(2, format!("unknown plan subcommand `{other}`"), "run `delphi help plan`"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slice(id: &str, title: &str, depends_on: &[&str], approval: Approval, status: SliceStatus) -> PlanSlice {
        PlanSlice {
            id: id.into(),
            title: title.into(),
            size: "S".into(),
            host: "antigravity".into(),
            depends_on: depends_on.iter().map(|s| s.to_string()).collect(),
            approval,
            status,
            note: String::new(),
            verify_cmd: "cargo test".into(),
        }
    }

    #[test]
    fn toml_round_trip_preserves_slices() {
        let dir = tempfile::tempdir().unwrap();
        let pid = "delphi-test";
        let input = vec![
            slice("S-1", "Manifest module", &[], Approval::Approved, SliceStatus::Done),
            PlanSlice {
                note: "waiting on S-1".into(),
                verify_cmd: "cargo test -p delphi-next --lib build_plan".into(),
                ..slice("S-2", "CLI wiring", &["S-1"], Approval::Pending, SliceStatus::Planned)
            },
        ];
        save_plan(dir.path(), pid, &input).unwrap();
        let loaded = load_plan(dir.path(), pid).unwrap();
        assert_eq!(loaded, input);
    }

    #[test]
    fn ready_slices_enforces_approval_and_dependency_gating() {
        let slices = vec![
            slice("S-1", "Base", &[], Approval::Approved, SliceStatus::Planned),
            slice("S-2", "Unapproved", &[], Approval::Pending, SliceStatus::Planned),
            slice("S-3", "Held", &[], Approval::Hold, SliceStatus::Planned),
            slice("S-4", "Pivoted", &[], Approval::Pivot, SliceStatus::Planned),
            slice("S-5", "Already done", &[], Approval::Approved, SliceStatus::Done),
            slice("S-6", "Dep done", &["S-5"], Approval::Approved, SliceStatus::Planned),
            slice("S-7", "Blocked dep", &[], Approval::Approved, SliceStatus::Blocked),
            slice("S-8", "Waits on blocked", &["S-7"], Approval::Approved, SliceStatus::Planned),
            slice("S-9", "Waits on planned", &["S-1"], Approval::Approved, SliceStatus::Planned),
            slice("S-10", "Missing dep", &["NOPE"], Approval::Approved, SliceStatus::Planned),
            slice("S-11", "In progress", &["S-5"], Approval::Approved, SliceStatus::Wip),
        ];
        let ready_ids: Vec<&str> = ready_slices(&slices).into_iter().map(|s| s.id.as_str()).collect();
        assert_eq!(ready_ids, ["S-1", "S-6"]);
    }

    #[test]
    fn agent_cannot_propose_approved_slice_but_operator_can_approve() {
        let dir = tempfile::tempdir().unwrap();
        let pid = "proj-guard";

        let err = propose_slice(dir.path(), pid, slice("S-1", "Sneaky", &[], Approval::Approved, SliceStatus::Planned)).unwrap_err();
        assert!(err.contains("operator"));
        assert!(load_plan(dir.path(), pid).unwrap().is_empty());

        propose_slice(dir.path(), pid, slice("S-1", "Valid proposal", &[], Approval::Pending, SliceStatus::Planned)).unwrap();
        let after_prop = load_plan(dir.path(), pid).unwrap();
        assert_eq!(after_prop[0].approval, Approval::Pending);

        set_slice_approval_operator(dir.path(), pid, "S-1", Approval::Approved, "ok to build").unwrap();
        let after_op = load_plan(dir.path(), pid).unwrap();
        assert_eq!(after_op[0].approval, Approval::Approved);
        assert_eq!(after_op[0].note, "ok to build");
    }

    #[test]
    fn set_slice_status_syncs_status_md_through_planned_wip_done() {
        let dir = tempfile::tempdir().unwrap();
        let pid = "proj-sync";
        save_plan(dir.path(), pid, &[slice("O-160", "Build plan manifest", &[], Approval::Approved, SliceStatus::Planned)]).unwrap();

        set_slice_status(dir.path(), pid, "O-160", SliceStatus::Planned, "queued").unwrap();
        let b1 = summary::read(dir.path(), pid).unwrap();
        assert_eq!(b1.planned.len(), 1);
        assert!(b1.wip.is_empty());
        assert_eq!(b1.planned[0].work, "O-160: Build plan manifest");
        assert_eq!(b1.planned[0].status, "queued");

        set_slice_status(dir.path(), pid, "O-160", SliceStatus::Wip, "coding").unwrap();
        let b2 = summary::read(dir.path(), pid).unwrap();
        assert!(b2.planned.is_empty());
        assert_eq!(b2.wip.len(), 1);
        assert_eq!(b2.wip[0].work, "O-160: Build plan manifest");
        assert_eq!(b2.wip[0].status, "coding");

        set_slice_status(dir.path(), pid, "O-160", SliceStatus::Blocked, "waiting on review").unwrap();
        let b3 = summary::read(dir.path(), pid).unwrap();
        assert!(b3.wip.is_empty());
        assert_eq!(b3.planned.len(), 1);
        assert_eq!(b3.planned[0].status, "blocked: waiting on review");

        set_slice_status(dir.path(), pid, "O-160", SliceStatus::Done, "tests green").unwrap();
        let b4 = summary::read(dir.path(), pid).unwrap();
        assert!(b4.wip.is_empty());
        assert!(b4.planned.is_empty());
        assert_eq!(b4.digest.len(), 1);
        assert_eq!(b4.digest[0].kind, "landed");
        assert!(b4.digest[0].text.contains("O-160"));
        assert!(b4.digest[0].text.contains("tests green"));
    }

    fn parse_cli(args: &[&str]) -> (String, Ctx) {
        let argv: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        crate::cli::parse_args(&argv).unwrap()
    }

    #[test]
    fn cli_parse_args_accepts_plan_subcommands() {
        let (cmd, ctx) = parse_cli(&[
            "plan", "propose", "--id", "S-1", "--title", "CLI wiring", "--size", "S", "--host", "antigravity", "--depends", "A,B", "--verify", "cargo test",
        ]);
        assert_eq!(cmd, "plan");
        assert_eq!(ctx.title.as_deref(), Some("CLI wiring"));
        assert_eq!(ctx.host.as_deref(), Some("antigravity"));
        assert_eq!(flag_value(&ctx.args, "--id").as_deref(), Some("S-1"));
        assert_eq!(flag_value(&ctx.args, "--size").as_deref(), Some("S"));
        assert_eq!(flag_value(&ctx.args, "--depends").as_deref(), Some("A,B"));
        assert_eq!(flag_value(&ctx.args, "--verify").as_deref(), Some("cargo test"));

        let (cmd, ctx) = parse_cli(&["plan", "status", "--id", "S-1", "--state", "wip", "--note", "coding"]);
        assert_eq!(cmd, "plan");
        assert_eq!(flag_value(&ctx.args, "--state").as_deref(), Some("wip"));
        assert_eq!(flag_value(&ctx.args, "--note").as_deref(), Some("coding"));

        let (cmd, ctx) = parse_cli(&["plan", "approve", "--id", "S-1", "--decision", "approved"]);
        assert_eq!(cmd, "plan");
        assert_eq!(flag_value(&ctx.args, "--decision").as_deref(), Some("approved"));

        let (cmd, ctx) = parse_cli(&["plan", "show"]);
        assert_eq!(cmd, "plan");
        assert_eq!(ctx.args, ["show"]);
    }

    #[test]
    fn cli_command_dispatches_propose_show_approve_status_happy_path() {
        let lib_dir = tempfile::tempdir().unwrap();
        let repo_dir = tempfile::tempdir().unwrap();
        let started = crate::project::start(
            lib_dir.path(),
            repo_dir.path(),
            &crate::project::StartOptions {
                name: Some("plan-cli-test".into()),
                separate: false,
                new: false,
                as_id: None,
                organisation: None,
                minimal: false,
            },
        )
        .unwrap();
        let pid = started.id;
        let lib = lib_dir.path().to_str().unwrap();
        let repo = repo_dir.path().to_str().unwrap();

        let run_plan = |rest: &[&str]| -> Outcome {
            let mut argv = vec!["plan", "--library", lib, "--repo", repo];
            argv.extend_from_slice(rest);
            let (_, ctx) = parse_cli(&argv);
            command(&ctx)
        };

        let out = run_plan(&["propose", "--id", "S-1", "--title", "Base slice", "--size", "S", "--host", "antigravity", "--verify", "cargo test"]);
        assert_eq!(out.code, 0, "{}", out.verdict);
        assert_eq!(out.data["approval"], "pending");

        let out = run_plan(&["propose", "--id", "S-2", "--title", "Follow-up", "--depends", "S-1"]);
        assert_eq!(out.code, 0, "{}", out.verdict);
        assert_eq!(out.data["size"], "M");
        assert_eq!(out.data["depends_on"], json!(["S-1"]));

        let out = run_plan(&["show"]);
        assert_eq!(out.code, 0, "{}", out.verdict);
        assert_eq!(out.data["ready"], json!([]));
        assert!(out.text.contains("S-1: Base slice"));
        assert!(!out.text.contains("[READY]"));

        let out = run_plan(&["approve", "--id", "S-1", "--decision", "approved"]);
        assert_eq!(out.code, 0, "{}", out.verdict);
        assert_eq!(out.data["approval"], "approved");

        let out = run_plan(&["approve", "--id", "S-2", "--decision", "approved"]);
        assert_eq!(out.code, 0, "{}", out.verdict);

        let out = run_plan(&["show"]);
        assert_eq!(out.code, 0, "{}", out.verdict);
        assert_eq!(out.data["ready"], json!(["S-1"]));
        assert!(out.text.contains("[READY]"));

        let out = run_plan(&["status", "--id", "S-1", "--state", "wip", "--note", "building"]);
        assert_eq!(out.code, 0, "{}", out.verdict);
        let board = summary::read(lib_dir.path(), &pid).unwrap();
        assert_eq!(board.wip.len(), 1);
        assert_eq!(board.wip[0].status, "building");

        let out = run_plan(&["status", "--id", "S-1", "--state", "done", "--note", "green"]);
        assert_eq!(out.code, 0, "{}", out.verdict);
        let board = summary::read(lib_dir.path(), &pid).unwrap();
        assert!(board.wip.is_empty());
        assert_eq!(board.digest.len(), 1);

        let out = run_plan(&["show"]);
        assert_eq!(out.code, 0, "{}", out.verdict);
        assert_eq!(out.data["ready"], json!(["S-2"]));

        let out = run_plan(&["propose", "--id", "S-3"]);
        assert_eq!(out.code, 2);
        let out = run_plan(&["bogus"]);
        assert_eq!(out.code, 2);
    }

    #[test]
    fn set_slice_status_refuses_unapproved_slice_for_wip_and_done() {
        let dir = tempfile::tempdir().unwrap();
        let pid = "proj-gate";
        save_plan(
            dir.path(),
            pid,
            &[
                slice("S-P", "Pending slice", &[], Approval::Pending, SliceStatus::Planned),
                slice("S-H", "Held slice", &[], Approval::Hold, SliceStatus::Planned),
                slice("S-V", "Pivoted slice", &[], Approval::Pivot, SliceStatus::Planned),
            ],
        )
        .unwrap();

        for (id, target) in [
            ("S-P", SliceStatus::Wip),
            ("S-P", SliceStatus::Done),
            ("S-H", SliceStatus::Wip),
            ("S-H", SliceStatus::Done),
            ("S-V", SliceStatus::Wip),
            ("S-V", SliceStatus::Done),
        ] {
            let err = set_slice_status(dir.path(), pid, id, target, "trying").unwrap_err();
            assert!(err.contains("cannot move unapproved slice"), "unexpected err: {err}");
        }
        let after = load_plan(dir.path(), pid).unwrap();
        assert!(after.iter().all(|s| s.status == SliceStatus::Planned));
    }

    #[test]
    fn set_slice_status_preserves_note_when_empty_and_skips_duplicate_landed_digest() {
        let dir = tempfile::tempdir().unwrap();
        let pid = "proj-note-dup";
        save_plan(
            dir.path(),
            pid,
            &[PlanSlice {
                note: "original note".into(),
                ..slice("S-1", "Tracked slice", &[], Approval::Approved, SliceStatus::Planned)
            }],
        )
        .unwrap();

        set_slice_status(dir.path(), pid, "S-1", SliceStatus::Wip, "").unwrap();
        let after_wip = load_plan(dir.path(), pid).unwrap();
        assert_eq!(after_wip[0].note, "original note");
        let b1 = summary::read(dir.path(), pid).unwrap();
        assert_eq!(b1.wip[0].status, "original note");

        set_slice_status(dir.path(), pid, "S-1", SliceStatus::Done, "   ").unwrap();
        let after_done = load_plan(dir.path(), pid).unwrap();
        assert_eq!(after_done[0].note, "original note");
        let b2 = summary::read(dir.path(), pid).unwrap();
        assert_eq!(b2.digest.len(), 1);
        assert_eq!(b2.digest[0].kind, "landed");

        // Marking an already-Done slice Done again must not append a duplicate landed digest entry.
        set_slice_status(dir.path(), pid, "S-1", SliceStatus::Done, "updated note").unwrap();
        let after_done2 = load_plan(dir.path(), pid).unwrap();
        assert_eq!(after_done2[0].note, "updated note");
        let b3 = summary::read(dir.path(), pid).unwrap();
        assert_eq!(b3.digest.len(), 1);
    }

    #[test]
    fn propose_slice_rejects_self_dependency() {
        let dir = tempfile::tempdir().unwrap();
        let pid = "proj-self-dep";
        let err = propose_slice(
            dir.path(),
            pid,
            slice("S-1", "Self ref", &["S-1"], Approval::Pending, SliceStatus::Planned),
        )
        .unwrap_err();
        assert!(err.contains("cannot depend on itself"), "unexpected err: {err}");
        assert!(load_plan(dir.path(), pid).unwrap().is_empty());
    }
}
