//! `delphi relink` and `delphi project relink <id> <path>`: the one guarded path that changes a project's recorded root
//! (`specs/058` §23.2 R2, R3, R6, R9 and §23.3.2; amendment 058-A11, slice S2).
//!
//! - [`relink_commit`] is the only code that changes a record's root, including a spelling-only rewrite and finishing a journal. It
//!   takes a [`Binding`] (the workspace, the id, the canonical old root as recorded, the canonical new root and its directory
//!   identity), takes the registry locks, checks every part again, and writes through a journal.
//! - It has two callers, both CLI forms in this file, and both refuse without a terminal on stdin and stdout and inside an agent
//!   seat. No MCP tool, seat tool, daemon method or relay route reaches it (`tests/relink_sites.rs`).
//! - A terminal is not proof of the operator's intent: a same-user process can allocate one (§23.4). The boundary against a seat is
//!   its sandbox and pathguard on the workspace's `local/` and `config.toml` (R11). There is no prompt (OD-3).

use crate::home::{self, ProjectRecord};
use anyhow::{anyhow, bail, Context, Result};
use delphi_core::project_marker::{self, Marker, Problem};
use delphi_engine::scope;
use std::fs;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

/// What a CLI form says when it has no terminal (`specs/058` §23.3.2 step 1).
pub const TERMINAL_LINE: &str = "run `delphi relink` yourself, at a terminal";

/// The state of the recorded old root when the relink was bound (`specs/058` §23.2 R3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OldRoot {
    /// Gone, with a readable parent folder, and not an absent mount location: a move.
    Gone,
    /// The same folder by identity, spelled differently (a case-only rename, or a link left at the old path).
    Same,
    /// Cannot be judged, but readable: a missing parent, an absent mount, or present with its marker missing or naming another id.
    /// Only the long form, which names the id, relinks it.
    Ambiguous,
}

/// What a relink was checked against, and is checked against again at commit (`specs/058` §23.2 R2).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Binding {
    pub workspace: String,
    pub id: String,
    /// The root as recorded (canonical when it was registered).
    pub old_root: PathBuf,
    /// The canonical new root.
    pub new_root: PathBuf,
    pub new_dev: u64,
    pub new_ino: u64,
    pub old_state: OldRoot,
    /// The long form, which names the id: its explicit act for an Ambiguous old root.
    pub explicit: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum Step {
    /// The journal is written; nothing else has landed.
    Begun,
    /// `projects.json` holds the new root.
    Registry,
    /// `config.toml` holds it too.
    Config,
}

/// `<ws>/local/relink.journal.json` (`specs/058` §23.2 R6).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct Journal {
    schema: u32,
    binding: Binding,
    step: Step,
    /// `config.toml`'s project list before the relink, to put back on a roll-back.
    config_before: Vec<String>,
}

/// What [`relink_commit`] did.
#[derive(Debug, Clone)]
pub struct Committed {
    pub record: ProjectRecord,
    pub old_root: PathBuf,
    /// `config.toml` entries that match no registered project; left as they are.
    pub stale: Vec<String>,
    /// An interrupted relink of this id was finished.
    pub finished: bool,
    /// An interrupted relink of this id that had written nothing was discarded first.
    pub discarded: bool,
}

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    /// Stop right after the journal is written.
    AfterJournal,
    /// Stop right after `projects.json` is written.
    AfterRegistry,
    /// Make the two registries disagree before they are re-read.
    Disagree,
}

#[cfg(test)]
thread_local! {
    pub(crate) static FAULT: std::cell::Cell<Option<Fault>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
fn fault(at: Fault) -> Result<()> {
    if FAULT.with(|f| f.get()) == Some(at) {
        bail!("injected fault at {at:?}");
    }
    Ok(())
}

/// Every workspace of the home with its records. A registry that cannot be read fails the relink closed: the copy check must see
/// every workspace's live roots (`specs/058` §23.2 R3).
fn every_workspace(home: &Path) -> Result<Vec<(String, PathBuf, Vec<ProjectRecord>)>> {
    let mut out = Vec::new();
    let Ok(rd) = fs::read_dir(home.join("workspaces")) else { return Ok(out) };
    let mut dirs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|d| d.is_dir() && d.join("config.toml").exists()).collect();
    dirs.sort();
    for dir in dirs {
        let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let records = home::project_records(&dir).with_context(|| format!("the project registry of workspace `{name}` cannot be read; repair it before relinking"))?;
        out.push((name, dir, records));
    }
    Ok(out)
}

fn user_home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from).and_then(|h| fs::canonicalize(h).ok())
}

/// How the recorded old root stands, by identity and never by spelling (`specs/058` §23.2 R3).
enum Judged {
    Gone,
    Same,
    Copy,
    Malformed(String),
    Ambiguous(String),
    Unreadable(String),
}

fn judge_old(old_root: &Path, id: &str, new_ident: (u64, u64)) -> Judged {
    match fs::symlink_metadata(old_root) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let parent = old_root.parent();
            match parent.map(fs::read_dir) {
                Some(Ok(_)) => {}
                Some(Err(e)) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    return Judged::Unreadable(format!("its parent folder {} cannot be read", parent.unwrap_or(old_root).display()));
                }
                _ => return Judged::Ambiguous(format!("its parent folder {} is missing", parent.unwrap_or(old_root).display())),
            }
            if scope::mount_location(old_root) {
                return Judged::Ambiguous(format!("{} is a mount location that is absent (an unmounted volume?)", old_root.display()));
            }
            Judged::Gone
        }
        Err(e) => Judged::Unreadable(format!("{} cannot be read ({})", old_root.display(), e.kind())),
        Ok(_) => match scope::identity(old_root) {
            Some(i) if i == new_ident => Judged::Same,
            Some(_) => match project_marker::read(old_root) {
                Marker::Id(m) if m == id => Judged::Copy,
                Marker::Id(other) => Judged::Ambiguous(format!("{} is still there and its marker names another project ({other})", old_root.display())),
                Marker::Absent => Judged::Ambiguous(format!("{} is still there and holds no .delphi-project marker", old_root.display())),
                Marker::Bad(Problem::Unreadable(why)) => Judged::Unreadable(format!("the marker in {} cannot be read ({why})", old_root.display())),
                // Red-team P3 #7: a malformed marker at a live old root is refused by both forms, as a copy is.
                Marker::Bad(p) => Judged::Malformed(format!("{} is still there and its .delphi-project marker cannot be used: {p}", old_root.display())),
            },
            None => Judged::Ambiguous(format!("{} is still there and is not a folder", old_root.display())),
        },
    }
}

/// `specs/058` §23.2 R9: where a project root may not go.
fn bounds(home: &Path, every: &[(String, PathBuf, Vec<ProjectRecord>)], ws_name: &str, id: &str, new_root: &Path, new_ident: (u64, u64)) -> Result<()> {
    let shown = new_root.display();
    if new_root.parent().is_none() {
        bail!("{shown} is the root folder; a project root cannot be");
    }
    if user_home().is_some_and(|h| h.starts_with(new_root)) {
        bail!("{shown} is your home folder or one of its ancestors; a project root cannot be");
    }
    let delphi_home = fs::canonicalize(home).unwrap_or_else(|_| home.to_path_buf());
    if delphi_home.starts_with(new_root) || new_root.starts_with(&delphi_home) {
        bail!("{shown} is the Delphi home ({}), one of its ancestors or inside it; a project root cannot be", delphi_home.display());
    }
    for (w, ws_dir, records) in every {
        for r in records {
            if r.root != new_root && scope::identity(&r.root) != Some(new_ident) {
                continue;
            }
            if w != ws_name {
                bail!("{shown} is already registered in workspace `{w}` (project {} ({}))", r.display_name, r.project_id);
            }
            if r.project_id != id {
                bail!("{shown} is already the root of project {} ({}) in this workspace", r.display_name, r.project_id);
            }
        }
        if w != ws_name && home::projects(ws_dir).iter().any(|p| p == new_root) {
            bail!("{shown} is already listed in workspace `{w}`'s config.toml");
        }
    }
    Ok(())
}

/// Check a relink and bind it (`specs/058` §23.2 R2, R3, R9). `old_override` is the journal's old root when one is being finished.
fn evaluate(home: &Path, ws_name: &str, id: &str, new_root: &Path, explicit: bool, old_override: Option<&Path>) -> Result<Binding> {
    let every = every_workspace(home)?;
    let (_, _, records) = every.iter().find(|(w, _, _)| w == ws_name).ok_or_else(|| anyhow!("there is no workspace `{ws_name}`"))?;
    let record = records.iter().find(|r| r.project_id == id).ok_or_else(|| anyhow!("project {id} is not registered in workspace `{ws_name}`"))?;
    let old_root = old_override.map(Path::to_path_buf).unwrap_or_else(|| record.root.clone());
    let new_ident = scope::identity(new_root).ok_or_else(|| anyhow!("{} is not a folder", new_root.display()))?;
    match project_marker::read(new_root) {
        Marker::Id(m) if m == id => {}
        Marker::Id(other) => bail!("the .delphi-project marker in {} names project {other}, not {id}", new_root.display()),
        Marker::Absent => bail!("there is no .delphi-project marker in {}", new_root.display()),
        Marker::Bad(why) => bail!("the .delphi-project marker in {} cannot be used: {why}", new_root.display()),
    }
    // R3: a live root holding the same id at another identity, in any workspace, makes this folder a copy. `--workspace` cannot
    // override it.
    for (w, _, records) in &every {
        for r in records.iter().filter(|r| r.project_id == id) {
            if scope::identity(&r.root).is_some_and(|i| i != new_ident) && project_marker::read(&r.root) == Marker::Id(id.to_string()) {
                bail!(
                    "{} is a copy: project {} ({id}) is still at {} (workspace `{w}`). To give this folder its own identity, run `delphi project clone {}`",
                    new_root.display(),
                    r.display_name,
                    r.root.display(),
                    new_root.display()
                );
            }
        }
    }
    bounds(home, &every, ws_name, id, new_root, new_ident)?;
    let old_state = match judge_old(&old_root, id, new_ident) {
        Judged::Gone => OldRoot::Gone,
        Judged::Same => OldRoot::Same,
        Judged::Copy => bail!("{} is a copy: project {id} is still at {}. To give this folder its own identity, run `delphi project clone {}`", new_root.display(), old_root.display(), new_root.display()),
        Judged::Malformed(why) => bail!("Delphi cannot judge the registered root of project {id}: {why}. Repair or remove that marker by hand, and run this again"),
        Judged::Unreadable(why) => bail!("Delphi cannot see the registered root of project {id}: {why}. Make it readable, or check it by hand, and run this again"),
        Judged::Ambiguous(why) if !explicit => bail!(
            "Delphi cannot tell whether project {id} moved: {why}. If {} is that project, say so with `delphi project relink {id} {}`",
            new_root.display(),
            new_root.display()
        ),
        Judged::Ambiguous(_) => OldRoot::Ambiguous,
    };
    Ok(Binding { workspace: ws_name.to_string(), id: id.to_string(), old_root, new_root: new_root.to_path_buf(), new_dev: new_ident.0, new_ino: new_ident.1, old_state, explicit })
}

/// Bind a relink of `id` in `ws_name` to `new_root` (canonical), refusing with the reason (`specs/058` §23.3.2 step 5).
pub fn bind(home: &Path, ws_name: &str, id: &str, new_root: &Path, explicit: bool) -> Result<Binding> {
    evaluate(home, ws_name, id, new_root, explicit, None)
}

fn read_journal(ws_dir: &Path) -> Result<Option<Journal>> {
    let path = home::journal_path(ws_dir);
    let unreadable = || format!("the relink journal {} cannot be read; move it aside by hand once both registries are checked", path.display());
    // Red-team P3 #6: no link followed, no pipe blocked on, a small regular file only.
    let Some(bytes) = home::read_small(&path, home::JOURNAL_MAX).with_context(unreadable)? else { return Ok(None) };
    let j: Journal = serde_json::from_slice(&bytes).with_context(unreadable)?;
    // A journal belongs to the workspace it sits in: one copied from another workspace finishes nothing here.
    let here = ws_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if j.binding.workspace != here {
        bail!("the relink journal {} names workspace `{}`, not `{here}`; move it aside by hand once both registries are checked", path.display(), j.binding.workspace);
    }
    Ok(Some(j))
}

fn write_journal(ws_dir: &Path, j: &Journal) -> Result<()> {
    let path = home::journal_path(ws_dir);
    delphi_core::lock::write_atomic(&path, &serde_json::to_vec_pretty(j)?).with_context(|| format!("writing {}", path.display()))
}

/// How far a journal really got. A crash between the registry's rename and the journal's next write leaves `Begun` with the
/// registry already changed: that is a landed first step, never one to discard.
fn landed_step(ws_dir: &Path, j: &Journal) -> Step {
    if j.step == Step::Begun && home::read_registry(ws_dir).ok().and_then(|r| r.projects.get(&j.binding.id).map(|r| r.root == j.binding.new_root)) == Some(true) {
        return Step::Registry;
    }
    j.step
}

fn remove_journal(ws_dir: &Path) -> Result<()> {
    let path = home::journal_path(ws_dir);
    fs::remove_file(&path).with_context(|| format!("removing {}", path.display()))
}

fn config_doc(ws_dir: &Path) -> Result<toml_edit::DocumentMut> {
    let config = ws_dir.join("config.toml");
    let text = delphi_core::registry_lock::read_config(&config).map_err(|e| anyhow!(e))?;
    text.parse().with_context(|| format!("parsing {}", config.display()))
}

/// `config.toml`'s `[workspace] projects`, as written.
fn config_entries(ws_dir: &Path) -> Result<Vec<String>> {
    let doc = config_doc(ws_dir)?;
    Ok(doc.get("workspace").and_then(|w| w.get("projects")).and_then(|p| p.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().map(String::from)).collect()).unwrap_or_default())
}

fn write_config_entries(ws_dir: &Path, entries: impl FnOnce(&mut toml_edit::Array)) -> Result<()> {
    let config = ws_dir.join("config.toml");
    let mut doc = config_doc(ws_dir)?;
    if doc.get("workspace").is_none() {
        doc["workspace"] = toml_edit::table();
    }
    if doc["workspace"].get("projects").is_none() {
        doc["workspace"]["projects"] = toml_edit::value(toml_edit::Array::new());
    }
    let array = doc["workspace"]["projects"].as_array_mut().ok_or_else(|| anyhow!("workspace.projects in {} is not an array", config.display()))?;
    entries(array);
    delphi_core::registry_lock::write_config(&config, &doc.to_string()).map_err(|e| anyhow!(e))
}

/// `specs/058` §23.2 R6: an entry matching the recorded old root by normalized text is rewritten to the new root; when none matched
/// and none names the new root, the new root is added. Idempotent: when nothing would change, nothing is written.
fn rewrite_config(ws_dir: &Path, old_root: &Path, new_root: &Path) -> Result<()> {
    let new_text = new_root.to_string_lossy().into_owned();
    let entries = config_entries(ws_dir)?;
    let normal: Vec<PathBuf> = entries.iter().map(|e| home::normalize_entry(e)).collect();
    if !normal.iter().any(|n| n == old_root) && normal.iter().any(|n| n == new_root) {
        return Ok(());
    }
    write_config_entries(ws_dir, |array| {
        let mut present = false;
        for value in array.iter_mut() {
            let Some(entry) = value.as_str().map(String::from) else { continue };
            let normal = home::normalize_entry(&entry);
            if normal == old_root {
                *value = toml_edit::Value::from(new_text.clone());
                present = true;
            } else if normal == new_root {
                present = true;
            }
        }
        if !present {
            array.push(new_text.clone());
        }
    })
}

/// Entries that match no registered project's root, by normalized text: named, never removed.
fn stale_entries(ws_dir: &Path) -> Result<Vec<String>> {
    let roots: Vec<PathBuf> = home::project_records(ws_dir)?.into_iter().map(|r| r.root).collect();
    Ok(config_entries(ws_dir)?.into_iter().filter(|e| !roots.contains(&home::normalize_entry(e))).collect())
}

/// Re-read both registries after a commit: the record holds the new root and `config.toml` lists it.
fn verify(ws_dir: &Path, b: &Binding) -> Result<()> {
    agree(ws_dir, &b.id, &b.new_root)
}

/// Both registries name `root` for `id`.
fn agree(ws_dir: &Path, id: &str, root: &Path) -> Result<()> {
    let record = home::read_registry(ws_dir)?.projects.get(id).cloned().ok_or_else(|| anyhow!("projects.json no longer holds project {id}"))?;
    if record.root != root {
        bail!("projects.json holds {} for project {id}, not {}", record.root.display(), root.display());
    }
    if !config_entries(ws_dir)?.iter().any(|e| home::normalize_entry(e) == root) {
        bail!("config.toml does not list {}", root.display());
    }
    Ok(())
}

/// Every check of the binding again, under the locks (`specs/058` §23.2 R2). `step` is how far a journal being finished got.
fn recheck(home: &Path, ws_dir: &Path, b: &Binding, step: Option<Step>) -> Result<()> {
    let registry = home::read_registry(ws_dir)?;
    let record = registry.projects.get(&b.id).ok_or_else(|| anyhow!("project {} is no longer registered in workspace `{}`", b.id, b.workspace))?;
    let landed = step.is_some_and(|s| s >= Step::Registry);
    if record.root != b.old_root && !(landed && record.root == b.new_root) {
        bail!("project {} is now recorded at {}, not {}", b.id, record.root.display(), b.old_root.display());
    }
    if fs::canonicalize(&b.new_root).ok().as_deref() != Some(b.new_root.as_path()) {
        bail!("{} no longer resolves to itself", b.new_root.display());
    }
    let now = evaluate(home, &b.workspace, &b.id, &b.new_root, b.explicit, Some(&b.old_root))?;
    if (now.new_dev, now.new_ino) != (b.new_dev, b.new_ino) {
        bail!("{} is another folder now", b.new_root.display());
    }
    if now != *b {
        bail!("what was checked has changed (the old root is now {:?}, it was {:?})", now.old_state, b.old_state);
    }
    Ok(())
}

/// Undo what a journal's steps landed: the record's root and `config.toml`'s project list go back. The list is restored from the
/// first step on, since its write can land before the journal records it (no other writer changes it while a journal is pending).
fn rollback(ws_dir: &Path, j: &Journal) -> Result<()> {
    if j.step >= Step::Registry && config_entries(ws_dir)? != j.config_before {
        let before = j.config_before.clone();
        write_config_entries(ws_dir, |array| {
            array.clear();
            for e in before {
                array.push(e);
            }
        })?;
    }
    if j.step >= Step::Registry {
        let mut registry = home::read_registry(ws_dir)?;
        if let Some(r) = registry.projects.get_mut(&j.binding.id).filter(|r| r.root == j.binding.new_root) {
            r.root = j.binding.old_root.clone();
            home::write_registry(ws_dir, &registry)?;
        }
    }
    Ok(())
}

/// The one guarded commit path (`specs/058` §23.2 R2, R6). Under the home-level lock and then the workspace's, it reads any journal,
/// checks every part of `b` again, and only then writes: the journal, `projects.json`, `config.toml` (each by atomic rename), then
/// re-reads both and removes the journal. A journal of the same id is finished only by re-running every check against its binding,
/// and rolled back when one fails; a journal whose first step never landed is discarded.
pub fn relink_commit(home: &Path, b: &Binding) -> Result<Committed> {
    let ws_dir = home.join("workspaces").join(&b.workspace);
    let _lock = home::lock_registries(&ws_dir)?;
    // `specs/138b` §20.5 (AC-45): an app change to config.toml not yet settled fences every other writer of it. Refused before the
    // relink writes anything, so a relink is never left half done behind `write_config`'s own refusal.
    if let Some(why) = delphi_core::registry_lock::commit_pending(&ws_dir) {
        bail!("{why}");
    }
    let mut discarded = false;
    let mut finishing: Option<Journal> = None;
    if let Some(mut j) = read_journal(&ws_dir)? {
        j.step = landed_step(&ws_dir, &j);
        if j.binding.id != b.id {
            bail!("a relink of project {} in workspace `{}` did not finish; run `delphi relink` in that project's folder first", j.binding.id, b.workspace);
        }
        if j.step == Step::Begun {
            remove_journal(&ws_dir)?;
            discarded = true;
        } else if j.binding != *b {
            bail!(
                "an interrupted relink of project {} ({} -> {}) is pending; run `delphi relink` in {} to finish or undo it",
                b.id,
                j.binding.old_root.display(),
                j.binding.new_root.display(),
                j.binding.new_root.display()
            );
        } else {
            finishing = Some(j);
        }
    }
    if let Err(e) = recheck(home, &ws_dir, b, finishing.as_ref().map(|j| j.step)) {
        if let Some(j) = &finishing {
            rollback(&ws_dir, j)?;
            remove_journal(&ws_dir)?;
            bail!("the interrupted relink of project {} ({} -> {}) was undone, because a check no longer passes: {e:#}", b.id, b.old_root.display(), b.new_root.display());
        }
        bail!("changed since you ran it; run it again ({e:#})");
    }
    let finished = finishing.is_some();
    let mut journal = match finishing {
        Some(j) => j,
        None => {
            let j = Journal { schema: 1, binding: b.clone(), step: Step::Begun, config_before: config_entries(&ws_dir)? };
            write_journal(&ws_dir, &j)?;
            j
        }
    };
    #[cfg(test)]
    fault(Fault::AfterJournal)?;
    // Both steps are idempotent, so a journal being finished applies them again rather than trusting the step it recorded.
    let mut registry = home::read_registry(&ws_dir)?;
    let record = registry.projects.get_mut(&b.id).ok_or_else(|| anyhow!("project {} vanished from the registry", b.id))?;
    if record.root != b.new_root {
        record.root = b.new_root.clone();
        home::write_registry(&ws_dir, &registry)?;
    }
    if journal.step < Step::Registry {
        journal.step = Step::Registry;
        write_journal(&ws_dir, &journal)?;
    }
    #[cfg(test)]
    fault(Fault::AfterRegistry)?;
    rewrite_config(&ws_dir, &b.old_root, &b.new_root)?;
    if journal.step < Step::Config {
        journal.step = Step::Config;
        write_journal(&ws_dir, &journal)?;
    }
    #[cfg(test)]
    if FAULT.with(|f| f.get()) == Some(Fault::Disagree) {
        write_config_entries(&ws_dir, |a| a.clear())?;
    }
    verify(&ws_dir, b).map_err(|e| {
        anyhow!("the two registries disagree after the relink ({e:#}); the journal {} is kept: run `delphi relink` again to finish it", home::journal_path(&ws_dir).display())
    })?;
    remove_journal(&ws_dir)?;
    let record = home::read_registry(&ws_dir)?.projects.get(&b.id).cloned().ok_or_else(|| anyhow!("project {} vanished from the registry", b.id))?;
    Ok(Committed { record, old_root: b.old_root.clone(), stale: stale_entries(&ws_dir)?, finished, discarded })
}

/// Both forms start here: a terminal on stdin and stdout, and not inside an agent seat (`specs/058` §23.2 R2, R11).
fn at_terminal() -> bool {
    std::io::stdin().is_terminal() && std::io::stdout().is_terminal() && !crate::xenia_terminal::inside_an_agent_seat()
}

fn home_flag(args: &[String]) -> PathBuf {
    home::delphi_home(args.iter().position(|a| a == "--home").and_then(|i| args.get(i + 1)).map(String::as_str))
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn positional(args: &[String]) -> Vec<&String> {
    args.iter().enumerate().filter(|(i, a)| !a.starts_with("--") && !(*i > 0 && matches!(args[*i - 1].as_str(), "--workspace" | "--home"))).map(|(_, a)| a).collect()
}

fn finish(out: Result<Vec<String>>, who: &str) -> i32 {
    match out {
        Ok(lines) => {
            for l in lines {
                println!("{l}");
            }
            0
        }
        Err(e) => {
            eprintln!("{who}: {e:#}");
            2
        }
    }
}

/// `delphi relink [folder] [--workspace <name>] [--home <dir>]` (`specs/058` §23.3.2).
pub fn cli(args: &[String]) -> i32 {
    if !at_terminal() {
        eprintln!("delphi relink: {TERMINAL_LINE}; nothing was written");
        return 2;
    }
    let home = home_flag(args);
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let folder = positional(args).first().map(|s| PathBuf::from(s.as_str())).unwrap_or(cwd);
    finish(short(&home, &folder, flag(args, "--workspace")), "delphi relink")
}

/// `delphi project relink <project-id> <new-path> [--workspace <name>] [--home <dir>]`: the same commit path, terminal rule, reader,
/// bounds and copy refusal; naming the id is its explicit act for an Ambiguous old root (`specs/058` §23.3.2).
pub fn long_cli(args: &[String], id: &str, path: &Path) -> i32 {
    if !at_terminal() {
        eprintln!("delphi project relink: {TERMINAL_LINE}; nothing was written");
        return 2;
    }
    finish(long(&home_flag(args), flag(args, "--workspace"), id, path), "delphi project relink")
}

/// The first folder above `folder` on the walk that holds a marker.
fn marker_above(home: &Path, folder: &Path) -> Option<PathBuf> {
    let delphi_home = fs::canonicalize(home).ok();
    scope::walk_dirs(folder, user_home().as_deref(), delphi_home.as_deref()).into_iter().skip(1).find(|d| fs::symlink_metadata(d.join(project_marker::NAME)).is_ok())
}

/// The short form, after the terminal check: only the folder's own marker is read, never one above it.
pub(crate) fn short(home: &Path, folder: &Path, ws_flag: Option<String>) -> Result<Vec<String>> {
    let folder = fs::canonicalize(folder).with_context(|| format!("resolving {}", folder.display()))?;
    let id = match project_marker::read(&folder) {
        Marker::Id(id) => id,
        Marker::Absent => match marker_above(home, &folder) {
            Some(above) => bail!("no .delphi-project marker in {}; the marker is in {}: run `delphi relink {}`", folder.display(), above.display(), above.display()),
            None => bail!("no .delphi-project marker in {}", folder.display()),
        },
        Marker::Bad(why) => bail!("the .delphi-project marker in {} cannot be used: {why}", folder.display()),
    };
    relink_to(home, ws_flag, &id, &folder, false)
}

/// The long form, after the terminal check.
pub(crate) fn long(home: &Path, ws_flag: Option<String>, id: &str, path: &Path) -> Result<Vec<String>> {
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
        bail!("`{id}` is not a project id (32 lowercase hex characters; `delphi project list` shows them)");
    }
    let new_root = fs::canonicalize(path).with_context(|| format!("resolving {}", path.display()))?;
    if !new_root.is_dir() {
        bail!("{} is not a folder", new_root.display());
    }
    match project_marker::read(&new_root) {
        Marker::Id(m) if m == id => {}
        Marker::Id(other) => bail!("the .delphi-project marker in {} names project {other}, not {id}", new_root.display()),
        Marker::Absent => bail!(
            "no .delphi-project marker in {}. A project registered without one keeps resolving at its registered path: move the folder back, or register this folder as a new project",
            new_root.display()
        ),
        Marker::Bad(why) => bail!("the .delphi-project marker in {} cannot be used: {why}", new_root.display()),
    }
    relink_to(home, ws_flag, id, &new_root, true)
}

fn relink_to(home: &Path, ws_flag: Option<String>, id: &str, new_root: &Path, explicit: bool) -> Result<Vec<String>> {
    let every = every_workspace(home)?;
    let holding: Vec<&str> = every.iter().filter(|(_, _, rs)| rs.iter().any(|r| r.project_id == id)).map(|(w, _, _)| w.as_str()).collect();
    let ws_name = match (ws_flag, holding.as_slice()) {
        (_, []) => bail!("project {id} is not registered in any workspace of {}", home.display()),
        (Some(w), names) if names.contains(&w.as_str()) => w,
        (Some(w), names) => bail!("project {id} is not registered in workspace `{w}`; it is in: {}", names.join(", ")),
        (None, [one]) => one.to_string(),
        (None, names) => bail!("project {id} is registered in several workspaces ({}); pass --workspace <name> to choose the one to update", names.join(", ")),
    };
    let ws_dir = home.join("workspaces").join(&ws_name);
    let mut lines = Vec::new();
    // A relink of this id that did not finish is finished first, by re-running every check against its own binding.
    let pending = read_journal(&ws_dir)?;
    if let Some(j) = pending.as_ref().filter(|j| j.binding.id == id && landed_step(&ws_dir, j) != Step::Begun) {
        lines.push(format!("Finishing an interrupted relink of project {id}: {} -> {}.", j.binding.old_root.display(), j.binding.new_root.display()));
        let c = relink_commit(home, &j.binding)?;
        lines.extend(report(home, &ws_name, &c));
        return Ok(lines);
    }
    if let Some(j) = pending.as_ref().filter(|j| j.binding.id != id) {
        bail!("a relink of project {} in workspace `{ws_name}` did not finish; run `delphi relink` in that project's folder first", j.binding.id);
    }
    let (_, _, records) = every.iter().find(|(w, _, _)| *w == ws_name).expect("the workspace was just found");
    let record = records.iter().find(|r| r.project_id == id).expect("the id was just found");
    if record.root == new_root {
        // The record is right; `config.toml` may not be (a whole-document writer that raced an earlier relink, red-team P2-1). Under
        // the locks, the list is brought into line, idempotently, and both are checked; the record's root is not touched.
        let _lock = home::lock_registries(&ws_dir)?;
        // An interrupted relink of this id that wrote nothing would otherwise keep every registry writer refusing.
        if let Some(j) = read_journal(&ws_dir)?.filter(|j| j.binding.id == id && landed_step(&ws_dir, j) == Step::Begun) {
            remove_journal(&ws_dir)?;
            lines.push(format!("An interrupted relink of project {id} that had written nothing ({} -> {}) was discarded.", j.binding.old_root.display(), j.binding.new_root.display()));
        }
        if home::read_registry(&ws_dir)?.projects.get(id).map(|r| r.root.as_path()) != Some(new_root) {
            bail!("changed since you ran it; run it again (project {id} is no longer recorded at {})", new_root.display());
        }
        let before = config_entries(&ws_dir)?;
        rewrite_config(&ws_dir, new_root, new_root)?;
        agree(&ws_dir, id, new_root)?;
        if config_entries(&ws_dir)? != before {
            lines.push(format!("config.toml did not list {}; it does now, so both registries agree.", new_root.display()));
            let stale = stale_entries(&ws_dir)?;
            if !stale.is_empty() {
                lines.push(format!("config.toml entries that match no registered project (left as they are): {}", stale.join(", ")));
            }
        }
        lines.push(format!("Project {} ({id}) in workspace {ws_name} is already at {}: nothing to do.", record.display_name, new_root.display()));
        return Ok(lines);
    }
    let b = bind(home, &ws_name, id, new_root, explicit)?;
    let c = relink_commit(home, &b)?;
    lines.extend(report(home, &ws_name, &c));
    Ok(lines)
}

fn report(home: &Path, ws_name: &str, c: &Committed) -> Vec<String> {
    let mut lines = Vec::new();
    if c.discarded {
        lines.push(format!("An interrupted relink of project {} that had written nothing was discarded.", c.record.project_id));
    }
    if c.finished {
        lines.push("The interrupted relink is finished; both registries agree.".into());
    }
    lines.push(format!("relinked project {} ({}) in workspace {ws_name}: {} -> {}", c.record.display_name, c.record.project_id, c.old_root.display(), c.record.root.display()));
    if let Some(url) = git_origin(&c.record.root) {
        lines.push(format!("git remote origin: {url}"));
    }
    let ws_dir = home.join("workspaces").join(ws_name);
    if daemon_running(home, &ws_dir) {
        lines.push(format!("The daemon of workspace {ws_name} is running: the `@project/{}` zone appears at its next start.", c.record.display_name));
    }
    if !c.stale.is_empty() {
        lines.push(format!("config.toml entries that match no registered project (left as they are): {}", c.stale.join(", ")));
    }
    lines
}

pub(crate) fn daemon_running(home: &Path, ws_dir: &Path) -> bool {
    let Ok(layout) = delphi_core::spawn::layout(home, ws_dir) else { return false };
    let now = delphi_core::time::parse_rfc3339(&delphi_core::time::now_rfc3339()).unwrap_or(0);
    delphi_core::presence::running_facts(delphi_core::presence::read(&layout.presence).as_ref(), ws_dir, now).is_some()
}

/// The `origin` remote of a git folder, read as text from `.git/config` without running git (`specs/058` §23.3.2 step 6).
/// `.git` is opened as a directory without following a link, and `config` is opened inside it the same way, once: a regular file,
/// bounded. Credentials (any userinfo) and any query or fragment are not shown (red-team P3 #9).
pub(crate) fn git_origin(root: &Path) -> Option<String> {
    use std::io::Read;
    use std::os::fd::FromRawFd;
    use std::os::unix::ffi::OsStrExt;
    let git = std::ffi::CString::new(root.join(".git").as_os_str().as_bytes()).ok()?;
    // SAFETY: a valid C path; the descriptor is owned and closed below.
    let dir = unsafe { libc::open(git.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC) };
    if dir < 0 {
        return None;
    }
    // SAFETY: `dir` is an open directory descriptor; the name is a literal C string.
    let fd = unsafe { libc::openat(dir, c"config".as_ptr(), libc::O_RDONLY | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC) };
    // SAFETY: `dir` is ours and no longer needed.
    unsafe { libc::close(dir) };
    if fd < 0 {
        return None;
    }
    // SAFETY: `fd` is a fresh descriptor this function owns.
    let file = unsafe { std::fs::File::from_raw_fd(fd) };
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut text = String::new();
    file.take(64 * 1024).read_to_string(&mut text).ok()?;
    let mut in_origin = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_origin = line.replace(' ', "") == "[remote\"origin\"]";
            continue;
        }
        if !in_origin {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            if key.trim() == "url" {
                let url: String = value.trim().chars().filter(|c| !c.is_control()).take(300).collect();
                return Some(clean_remote(&url));
            }
        }
    }
    None
}

/// A remote URL with no userinfo, query or fragment: `https://u:t@host/p?x#y` is `https://host/p`; `me@host:p` is `host:p`.
fn clean_remote(url: &str) -> String {
    let url = url.split(['?', '#']).next().unwrap_or("");
    let (scheme, rest) = match url.split_once("://") {
        Some((s, r)) => (Some(s), r),
        None => (None, url),
    };
    let (authority, path) = match scheme {
        Some(_) => rest.split_once('/').map(|(a, p)| (a, Some(p))).unwrap_or((rest, None)),
        // scp-like `user@host:path`: the authority ends at the first `:`.
        None => rest.split_once(':').map(|(a, p)| (a, Some(p))).unwrap_or((rest, None)),
    };
    let host = authority.rsplit_once('@').map(|(_, h)| h).unwrap_or(authority);
    match (scheme, path) {
        (Some(s), Some(p)) => format!("{s}://{host}/{p}"),
        (Some(s), None) => format!("{s}://{host}"),
        (None, Some(p)) => format!("{host}:{p}"),
        (None, None) => host.to_string(),
    }
}

#[cfg(test)]
#[path = "relink_tests.rs"]
mod tests;
