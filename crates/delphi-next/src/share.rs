//! Hand-driven sharing with a team (SHARE-1 to SHARE-9, SHARE-12): git is the transport, Xenia signs, and layers hold the pins. Bundles are
//! `bundle.rs`.

use crate::cli::{Ctx, Outcome};
use crate::final_check::{self, Going, Look};
pub use delphi_guard::share_check::{Approval, TerminalApproval};
use delphi_guard::share_check::{escape, Files, Review, UNCONFIRMED};
use delphi_layers::{Pins, TeamPin};
use delphi_xenia::identity::Identity;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::process::Command;

const TEAM_ROOT: &str = "team";
pub(crate) const ROSTER_FILE: &str = ".delphi-roster";
/// The texts of a team that went out without a final check (SHARE-3), under the signature like every other file.
pub(crate) const UNCHECKED_FILE: &str = ".delphi-unchecked";
pub(crate) const KEY_FILE: &str = ".local/share.key";

/// Refuse sharing when any named project or any file's `project` field is the id or name of a separate project (SHARE-7, LIB-3).
pub(crate) fn check_separate_projects(library_root: &Path, folder: &Path, projects: &[&str], files: &Files) -> Result<(), String> {
    let reg = crate::project::load_registry(library_root)?;
    let mut separate: Vec<(String, String)> = Vec::new();
    for (id, entry) in &reg.projects {
        if crate::project::is_separate(library_root, id)? {
            separate.push((id.clone(), entry.name.clone()));
        }
    }
    if let Ok(
        crate::project::Place::Known { name, separate: true, .. }
        | crate::project::Place::Copy { name, separate: true, .. }
        | crate::project::Place::Unknown { name, separate: true, .. },
    ) = crate::project::find(library_root, folder)
    {
        return Err(format!("project \"{name}\" is separate and is not shared"));
    }
    let check_one = |candidate: &str| -> Result<(), String> {
        if let Some((_, name)) = separate.iter().find(|(id, name)| id == candidate || name == candidate) {
            return Err(format!("project \"{name}\" is separate and is not shared"));
        }
        Ok(())
    };
    for project in projects {
        check_one(project)?;
    }
    for bytes in files.values() {
        let text = String::from_utf8_lossy(bytes);
        if let Some(named) = delphi_guard::share_check::named_projects(&text) {
            for project in named {
                check_one(&project)?;
            }
        }
    }
    Ok(())
}

/// The SHARE-7 check for what leaves from `folder`, with the final check of its texts in the one question.
pub(crate) fn review(ctx: &Ctx, folder: &Path, library_root: &Path, team: Option<&str>, approval: &mut dyn Approval, going: &Going, look: &Look) -> Result<(), String> {
    let config = crate::cli::config_path(ctx).ok_or("no configuration directory; pass --home")?;
    let root = crate::recall::repo_root(folder)?;
    let project = crate::recall::project_name(&root);
    let mut projects = vec![project.as_str()];
    if let Some(name) = ctx.project.as_deref() {
        projects.push(name);
    }
    projects.extend(team);
    check_separate_projects(library_root, folder, &projects, going.files)?;
    look.ask(&mut Review { config: &config, projects: &projects, approval }, going)?;
    check_separate_projects(library_root, folder, &projects, going.files)
}

pub(crate) fn refused(e: String, look: &Look) -> Outcome {
    let asked = e.starts_with(UNCONFIRMED);
    let out = fail(if asked || e.starts_with(final_check::NO_LOG) { 2 } else { 1 }, e, "review the project settings and file list, then retry at a terminal");
    if asked { look.stopped(out) } else { out }
}

/// The files of a team's tree a person wrote: not what code makes, nor the roster.
pub(crate) fn written(files: &Files) -> impl Iterator<Item = (&String, &Vec<u8>)> {
    files.iter().filter(|(p, _)| ![delphi_layers::SNAPSHOT_FILES, delphi_layers::SNAPSHOT_SIG, ROSTER_FILE, UNCHECKED_FILE].contains(&p.as_str()))
}

/// The paths a team's list of unchecked texts names, each with its fingerprint.
pub(crate) type Unchecked = BTreeMap<String, String>;

/// The list as it stands in a file: a line each, `<fingerprint> <path>`. A broken line, or a path twice, makes all of it unreadable.
fn unchecked_in(bytes: &[u8]) -> Option<Unchecked> {
    let mut out = Unchecked::new();
    for line in std::str::from_utf8(bytes).ok()?.lines() {
        let (print, path) = line.split_once(' ').filter(|(print, path)| crate::reply::is_fingerprint(print) && !path.trim().is_empty())?;
        if out.insert(path.into(), print.into()).is_some() {
            return None;
        }
    }
    Some(out)
}

/// The list of a verified team folder. No file is an empty list.
fn unchecked_of(dir: &Path) -> Option<Unchecked> {
    match fs::read(dir.join(UNCHECKED_FILE)) {
        Ok(bytes) => unchecked_in(&bytes),
        Err(e) => (e.kind() == std::io::ErrorKind::NotFound).then(Unchecked::new),
    }
}

/// What `share pull` and `share verify` say of it, and the number for a program: null when it is not known.
fn told_of(unchecked: &Option<Unchecked>) -> (String, serde_json::Value) {
    match unchecked {
        Some(list) if list.is_empty() => (String::new(), json!(0)),
        Some(list) => (final_check::told_team(list.len()) + "\n", json!(list.len())),
        None => (format!("How many of this team's texts went out without a final check is not known: `{UNCHECKED_FILE}` cannot be read.\n"), serde_json::Value::Null),
    }
}

/// Put the list into the files that will be signed, in place of the one that stands there, and give the snapshot of them all.
pub(crate) fn with_unchecked(files: &mut Files, unchecked: &Unchecked) -> String {
    files.remove(UNCHECKED_FILE);
    if !unchecked.is_empty() {
        files.insert(UNCHECKED_FILE.into(), unchecked.iter().map(|(path, print)| format!("{print} {path}\n")).collect::<String>().into_bytes());
    }
    files.iter().map(|(path, bytes)| format!("{} {} {path}\n", delphi_xenia::hash::of(bytes), bytes.len())).collect()
}

/// Write the list into the team's folder as it will be signed. Only after an answer that lets the sharing go ahead.
pub(crate) fn write_unchecked(dir: &Path, files: &Files) -> std::io::Result<()> {
    let path = dir.join(UNCHECKED_FILE);
    match files.get(UNCHECKED_FILE) {
        Some(bytes) => fs::write(path, bytes),
        None => fs::remove_file(path).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
    }
}

/// The strict look as a preview shows it.
pub(crate) fn looked(look: &str) -> String {
    if look.is_empty() { String::new() } else { format!("A closer look at the numbers and quotes:\n{}", escape(look.as_bytes())) }
}

pub(crate) fn fail(code: i32, detail: impl Into<String>, next: impl Into<String>) -> Outcome {
    Outcome { code, verdict: detail.into(), next: next.into(), data: serde_json::Value::Null, ..Default::default() }
}

pub fn command(ctx: &Ctx) -> Outcome {
    command_with(ctx, &mut AskPerson)
}

/// Asks at the terminal, with no progress line in the middle of the question (HOST-21). The one way a command here asks for a yes.
pub(crate) struct AskPerson;

impl Approval for AskPerson {
    fn approve(&mut self, preview: &str) -> Result<(), String> {
        let _person = crate::wait::person();
        TerminalApproval.approve(preview)
    }

    fn approve_as(&mut self, preview: &str, words: &str, binds: &str) -> Result<(), String> {
        let _person = crate::wait::person();
        TerminalApproval.approve_as(preview, words, binds)
    }

    fn override_as(&mut self, preview: &str) -> Result<String, String> {
        let _person = crate::wait::person();
        TerminalApproval.override_as(preview)
    }
}

pub fn command_with(ctx: &Ctx, approval: &mut dyn Approval) -> Outcome {
    match ctx.args.first().map(String::as_str) {
        Some("start") => crate::share_start::start(ctx, approval),
        Some("pull") if ctx.all => pull_all(ctx),
        Some("pull") => pull(ctx, approval),
        Some("publish") if ctx.all || ctx.args.iter().any(|a| a == "--team") => publish_all(ctx, approval),
        Some("publish") => publish(ctx, approval),
        Some("verify") => verify(ctx),
        _ => fail(
            2,
            "usage: share start <folder> --name <team> | share pull [--all | <git-repository> <team-id> (<roster-file> | --fingerprint <hex>)] | share publish [--all | --team <id>] | share verify",
            "run `delphi help`",
        ),
    }
}

/// Verify a candidate remote commit in `dir` against `pin` before fast-forwarding (`SHARE-16`, `SHARE-3`).
/// Verifies both the Xenia snapshot signature AND every blob in the candidate git tree against `.delphi-team/files.txt`.
fn verify_commit_against_pin(dir: &Path, rev: &str, pin: &TeamPin) -> Result<String, String> {
    let files_bytes = git_output(Command::new("git").current_dir(dir).args(["cat-file", "blob", &format!("{rev}:{}", delphi_layers::SNAPSHOT_FILES)]))
        .map_err(|e| format!("cannot read snapshot files at {rev}: {e}"))?;
    if !files_bytes.status.success() {
        return Err(format!("candidate commit {rev} has no {}", delphi_layers::SNAPSHOT_FILES));
    }
    let sig_bytes = git_output(Command::new("git").current_dir(dir).args(["cat-file", "blob", &format!("{rev}:{}", delphi_layers::SNAPSHOT_SIG)]))
        .map_err(|e| format!("cannot read snapshot signature at {rev}: {e}"))?;
    if !sig_bytes.status.success() {
        return Err(format!("candidate commit {rev} has no {}", delphi_layers::SNAPSHOT_SIG));
    }
    let signed = delphi_xenia::team_sig::verify(&pin.id, &files_bytes.stdout, &sig_bytes.stdout)
        .map_err(|e| format!("candidate snapshot signature failed: {e}"))?;
    if !pin.roster.contains(&signed.kid) {
        return Err(format!("candidate snapshot signer `{}` is not in the pinned roster", signed.kid));
    }
    let files_text = std::str::from_utf8(&files_bytes.stdout).map_err(|_| "candidate files.txt is not UTF-8".to_string())?;
    let expected = listed(files_text);
    let tree_list = git(Some(dir), &["ls-tree", "-rz", "--name-only", rev])?;
    let actual_paths: BTreeSet<String> = tree_list
        .split_terminator('\0')
        .filter(|p| *p != delphi_layers::SNAPSHOT_FILES && *p != delphi_layers::SNAPSHOT_SIG)
        .map(String::from)
        .collect();
    let expected_paths: BTreeSet<String> = expected.keys().cloned().collect();
    if actual_paths != expected_paths {
        return Err(format!("candidate commit {rev} tree differs from signed snapshot"));
    }
    for (path, expected_hash) in &expected {
        let blob = git_output(Command::new("git").current_dir(dir).args(["cat-file", "blob", &format!("{rev}:{path}")]))
            .map_err(|e| format!("cannot read {path} at {rev}: {e}"))?;
        if !blob.status.success() || delphi_xenia::hash::of(&blob.stdout) != *expected_hash {
            return Err(format!("candidate file `{path}` at {rev} does not match its signed hash"));
        }
    }
    Ok(signed.kid)
}

/// `share pull --all`: fetch and verify each already-joined team before fast-forwarding (`SHARE-16`).
fn pull_all(ctx: &Ctx) -> Outcome {
    let lib = match library(ctx) {
        Ok(l) => l,
        Err(o) => return *o,
    };
    let mut pins = match Pins::load(&lib.root) {
        Ok(p) => p,
        Err(e) => return fail(2, e, "fix .local/layers.toml"),
    };
    let targets: Vec<TeamPin> = pins.all_teams().into_iter().cloned().collect();
    if targets.is_empty() {
        return Outcome {
            code: 0,
            verdict: "no joined teams to pull".into(),
            text: "No joined teams yet. Join with: delphi share pull <repo> <team-id> --fingerprint <hex>\n".into(),
            next: "none".into(),
            data: json!({"teams": []}),
            ..Default::default()
        };
    }
    let mut results = Vec::new();
    let mut lines = Vec::new();
    let mut any_failed = false;
    for pin in targets {
        let tid = pin.id.clone();
        if let Err(e) = git(Some(&pin.dir), &["fetch", "--quiet", "origin"]) {
            any_failed = true;
            lines.push(format!("- {tid}: failed (fetch: {e})"));
            results.push(json!({"team": tid, "status": "failed", "reason": e}));
            continue;
        }
        let remote_head = match git(Some(&pin.dir), &["rev-parse", "FETCH_HEAD"]) {
            Ok(h) => h,
            Err(e) => {
                any_failed = true;
                lines.push(format!("- {tid}: failed ({e})"));
                results.push(json!({"team": tid, "status": "failed", "reason": e}));
                continue;
            }
        };
        if let Err(e) = verify_commit_against_pin(&pin.dir, &remote_head, &pin) {
            any_failed = true;
            lines.push(format!("- {tid}: refused as external without modifying checkout ({e})"));
            results.push(json!({"team": tid, "status": "refused", "reason": e}));
            continue;
        }
        // Check ancestry against accepted_head before advancing the checkout (SHARE-3, SHARE-16).
        if let Some(accepted) = &pin.accepted_head {
            if let Err(e) = git(Some(&pin.dir), &["merge-base", "--is-ancestor", accepted, &remote_head]) {
                any_failed = true;
                lines.push(format!("- {tid}: refused (candidate commit does not descend from accepted_head: {e})"));
                results.push(json!({"team": tid, "status": "refused", "reason": "non-fast-forward ancestry"}));
                continue;
            }
        }
        if let Err(e) = git(Some(&pin.dir), &["merge", "--ff-only", &remote_head]) {
            any_failed = true;
            lines.push(format!("- {tid}: failed (fast-forward: {e})"));
            results.push(json!({"team": tid, "status": "failed", "reason": e}));
            continue;
        }
        match verify_team(&pin, &lib.root) {
            Ok(verified) => {
                show_instruction_changes(&pin, &verified);
                pins.set_team(TeamPin { roster: verified.roster.clone(), accepted_head: Some(verified.head.clone()), ..pin });
                if let Err(e) = pins.store(&lib.root) {
                    any_failed = true;
                    lines.push(format!("- {tid}: failed to save pins ({e})"));
                    results.push(json!({"team": tid, "status": "failed", "reason": e}));
                } else {
                    lines.push(format!("- {tid}: accepted at {}", verified.head));
                    results.push(json!({"team": tid, "status": "accepted", "head": verified.head, "signer": verified.signer}));
                }
            }
            Err(e) => {
                any_failed = true;
                lines.push(format!("- {tid}: refused as external ({e})"));
                results.push(json!({"team": tid, "status": "refused", "reason": e}));
            }
        }
    }
    let _ = crate::overview::write_index(&lib.root);
    let text = lines.join("\n") + "\n";
    Outcome {
        code: if any_failed { 1 } else { 0 },
        verdict: if any_failed { "one or more teams failed to pull".into() } else { "all joined teams pulled and verified".into() },
        text,
        next: if any_failed { "inspect refused/failed teams before trusting their content".into() } else { "run `delphi overview` to inspect updates".into() },
        data: json!({"teams": results}),
        ..Default::default()
    }
}

/// `share publish --all` / `--team <id>`: preflight fetch, hold-back exclusions, per-project manifest,
/// terminal confirmation per team repo, and per-team outcome table (`SHARE-14`, `SHARE-15`, `SHARE-16`, `D-120`).
fn publish_all(ctx: &Ctx, approval: &mut dyn Approval) -> Outcome {
    let lib = match library(ctx) {
        Ok(l) => l,
        Err(o) => return *o,
    };
    let pins = match Pins::load(&lib.root) {
        Ok(p) => p,
        Err(e) => return fail(2, e, "fix .local/layers.toml"),
    };
    let mut only_team: Option<String> = None;
    let mut remove_projects: Vec<String> = Vec::new();
    let mut i = 1;
    while i < ctx.args.len() {
        match ctx.args[i].as_str() {
            "--team" if i + 1 < ctx.args.len() => {
                only_team = Some(ctx.args[i + 1].clone());
                i += 2;
            }
            "--remove" if i + 1 < ctx.args.len() => {
                let rem = &ctx.args[i + 1];
                if !crate::project::valid_id(rem) {
                    return fail(2, format!("invalid project id `{rem}` for --remove"), "pass a valid project id (no slashes or `..`)");
                }
                remove_projects.push(rem.clone());
                i += 2;
            }
            _ => i += 1,
        }
    }
    let targets: Vec<TeamPin> = pins
        .all_teams()
        .into_iter()
        .filter(|p| only_team.as_deref().is_none_or(|t| t == p.id))
        .cloned()
        .collect();
    if targets.is_empty() {
        return fail(2, "no matching joined team", "join a team first with `delphi share pull <repo> <team-id> --fingerprint <hex>`");
    }
    let holdback = match crate::team_updates::Holdback::load(&lib.root) {
        Ok(h) => h,
        Err(e) => return fail(2, e, "fix .local/share-holdback.toml"),
    };
    let reg = match crate::project::load_registry(&lib.root) {
        Ok(r) => r,
        Err(e) => return fail(2, e, "fix .local/projects.toml"),
    };
    let operator_slug = std::env::var("DELPHI_OPERATOR")
        .ok()
        .filter(|s| delphi_xenia::is_slug(s, 32))
        .unwrap_or_else(|| "operator".into());

    let mut lines = Vec::new();
    let mut outcomes = Vec::new();
    let mut any_failed = false;

    for pin in targets {
        let tid = pin.id.clone();
        // Preflight fetch so stale accepted_head fails fast before prompting (SHARE-16).
        if let Err(e) = git(Some(&pin.dir), &["fetch", "--quiet", "origin"]) {
            any_failed = true;
            lines.push(format!("- {tid}: skipped (fetch failed: {e})"));
            outcomes.push(json!({"team": tid, "status": "skipped", "reason": format!("fetch failed: {e}")}));
            continue;
        }
        if let (Some(accepted), Ok(remote)) = (&pin.accepted_head, git(Some(&pin.dir), &["rev-parse", "FETCH_HEAD"])) {
            if remote != *accepted {
                any_failed = true;
                lines.push(format!("- {tid}: skipped (remote moved past accepted_head; run `delphi share pull --all` first)"));
                outcomes.push(json!({"team": tid, "status": "skipped", "reason": "stale accepted_head"}));
                continue;
            }
        }
        let mut manifest_lines = Vec::new();
        let mut staged_files: Files = Files::new();
        let mut skipped_separate = Vec::new();
        let mut skipped_manual = Vec::new();

        for (pid, entry) in &reg.projects {
            let Some(root) = entry.folders.first() else { continue };
            let Ok(pf) = crate::project::read_project_file(&root.join(crate::project::FILE)) else { continue };
            if !pf.share_teams.iter().any(|t| t == &tid) {
                continue;
            }
            if crate::project::is_separate(&lib.root, pid).unwrap_or(true) {
                skipped_separate.push(entry.name.clone());
                continue;
            }
            if pf.share_mode.as_deref() == Some("manual") {
                skipped_manual.push(entry.name.clone());
                continue;
            }
            match crate::team_updates::project_files(&lib.root, pid, root, &operator_slug, &pf.share_docs, &holdback) {
                Ok(proj) => {
                    manifest_lines.push(format!(
                        "  - {} ({pid}): {} files, {} held back, docs: [{}]",
                        entry.name,
                        proj.files.len(),
                        proj.held_back,
                        proj.doc_names.join(", ")
                    ));
                    staged_files.extend(proj.files);
                }
                Err(e) => {
                    any_failed = true;
                    manifest_lines.push(format!("  - {} ({pid}): refused ({e})", entry.name));
                }
            }
        }
        for rem in &remove_projects {
            manifest_lines.push(format!("  - remove updates/{operator_slug}/{rem}/ (prior git history persists)"));
        }
        if !skipped_separate.is_empty() {
            manifest_lines.push(format!("  - skipped separate projects: {}", skipped_separate.join(", ")));
        }
        if !skipped_manual.is_empty() {
            manifest_lines.push(format!("  - skipped manual-mode projects: {}", skipped_manual.join(", ")));
        }
        if staged_files.is_empty() && remove_projects.is_empty() {
            lines.push(format!("- {tid}: skipped (no opted-in sweep projects)"));
            outcomes.push(json!({"team": tid, "status": "skipped", "reason": "no opted-in sweep projects"}));
            continue;
        }
        let preview = format!(
            "Publish sweep to team `{tid}`:\n{}\nNote: Secret checks inspect filenames and patterns, not sensitive prose. Pushed git history persists.",
            manifest_lines.join("\n")
        );
        if let Err(e) = approval.approve(&preview) {
            any_failed = true;
            lines.push(format!("- {tid}: refused ({e})"));
            outcomes.push(json!({"team": tid, "status": "refused", "reason": e}));
            continue;
        }
        let mut write_failed = false;
        for (rel, bytes) in &staged_files {
            let dest = pin.dir.join(rel);
            if let Some(parent) = dest.parent() {
                if let Err(e) = fs::create_dir_all(parent) {
                    any_failed = true;
                    write_failed = true;
                    lines.push(format!("- {tid}: local-only ({e})"));
                    outcomes.push(json!({"team": tid, "status": "local-only", "reason": e.to_string()}));
                    break;
                }
            }
            if let Err(e) = fs::write(&dest, bytes) {
                any_failed = true;
                write_failed = true;
                lines.push(format!("- {tid}: local-only ({e})"));
                outcomes.push(json!({"team": tid, "status": "local-only", "reason": e.to_string()}));
                break;
            }
        }
        if write_failed {
            continue;
        }
        let op_root = pin.dir.join(crate::team_updates::UPDATES_DIR).join(&operator_slug);
        for rem in &remove_projects {
            let target = op_root.join(rem);
            if let (Ok(canon_op), Ok(canon_target)) = (fs::canonicalize(&op_root), fs::canonicalize(&target)) {
                if canon_target.parent() == Some(canon_op.as_path()) && canon_target.is_dir() {
                    let _ = fs::remove_dir_all(&canon_target);
                }
            }
        }
        lines.push(format!("- {tid}: staged ({} files); run `delphi share publish` to sign and push", staged_files.len()));
        outcomes.push(json!({"team": tid, "status": "staged", "files": staged_files.len()}));
    }

    let text = lines.join("\n") + "\n";
    Outcome {
        code: if any_failed { 1 } else { 0 },
        verdict: if any_failed { "publish sweep completed with skipped/refused teams".into() } else { "publish sweep staged".into() },
        text,
        next: "run `delphi share publish` in each team checkout to sign and push".into(),
        data: json!({"teams": outcomes}),
        ..Default::default()
    }
}

pub(crate) fn library(ctx: &Ctx) -> Result<crate::library::Library, Box<Outcome>> {
    let lib = crate::cli::library(ctx).map_err(|e| Box::new(fail(2, e, "pass `--library <dir>`")))?;
    if ctx.args[0] != "verify" {
        crate::library_ignore::ensure(&lib.root).map_err(|e| Box::new(fail(2, e.to_string(), "fix library permissions")))?;
    }
    Ok(lib)
}

/// Run git with a limit: ten minutes when it uses the network, one otherwise. It never asks for a password: nobody would see the question.
pub(crate) fn git_output(cmd: &mut Command) -> std::io::Result<std::process::Output> {
    let verb = cmd.get_args().next().and_then(|a| a.to_str()).unwrap_or_default();
    let (what, minutes, kept) = match verb {
        "clone" => ("copying the team's repository", 10, "Nothing was joined; run the same command again."),
        "pull" => ("fetching the team's changes", 10, "Nothing new was accepted; run the same command again."),
        "push" => ("sending the signed commit to the team's repository", 10, "The signed commit is kept here, and it may already have arrived: run `git fetch` and `git status` in the team's folder to see."),
        _ => ("reading the team's repository", 1, ""),
    };
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    crate::wait::output(cmd, what, std::time::Duration::from_secs(minutes * 60), kept)
}

/// What to do when git wanted a sign-in it could not ask for.
fn sign_in(detail: &str) -> &'static str {
    let wanted = ["could not read Username", "could not read Password", "Authentication failed", "Permission denied (", "Host key verification failed"];
    if wanted.iter().any(|w| detail.contains(w)) { "; git needs a sign-in to that address: run `git ls-remote <address>` in a terminal once, sign in, then try again" } else { "" }
}

pub(crate) fn git(dir: Option<&Path>, args: &[&str]) -> Result<String, String> {
    let mut cmd = Command::new("git");
    cmd.args(args);
    if let Some(dir) = dir {
        cmd.current_dir(dir);
    }
    let out = git_output(&mut cmd).map_err(|e| format!("git {}: {}", args.join(" "), e))?;
    if !out.status.success() {
        let detail = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!("git {} failed{}{}{}", args.join(" "), if detail.is_empty() { "" } else { ": " }, detail, sign_in(&detail)));
    }
    // Only the end: the first name in a listing may begin with a space.
    Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
}

pub(crate) fn head(dir: &Path) -> Result<String, String> {
    git(Some(dir), &["rev-parse", "HEAD"])
}

pub(crate) fn roster(path: &Path) -> Result<Vec<String>, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let mut out = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if !line.starts_with("did:key:") || line.chars().any(char::is_whitespace) {
            return Err(format!("{} line {} is not one did:key", path.display(), n + 1));
        }
        if !out.iter().any(|v| v == line) {
            out.push(line.to_string());
        }
    }
    if out.is_empty() {
        return Err(format!("{} has no member keys", path.display()));
    }
    Ok(out)
}

struct VerifiedTeam {
    head: String,
    signer: String,
    roster: Vec<String>,
    instructions: BTreeSet<String>,
}

pub(crate) fn listed(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .filter_map(|line| {
            let mut p = line.splitn(3, ' ');
            Some((p.next()?, p.next()?, p.next()?))
        })
        .map(|(hash, _, path)| (path.to_string(), hash.to_string()))
        .collect()
}

fn instruction_paths(snapshot: &str) -> BTreeSet<String> {
    listed(snapshot).into_keys().filter(|p| p.starts_with("roles/") || p.starts_with("skills/")).collect()
}

fn push_target(dir: &Path) -> Result<(String, String, String), String> {
    let url = git(Some(dir), &["remote", "get-url", "--push", "--all", "origin"])?;
    if url.lines().count() != 1 {
        return Err("publish needs one origin push URL".into());
    }
    let branch = git(Some(dir), &["symbolic-ref", "HEAD"])?;
    Ok((url, branch, head(dir)?))
}

// Git ignores, clean filters and a pre-existing index can all change what `git add` actually staged.
pub(crate) fn verify_tree(dir: &Path, tree: &str, files: &Files) -> Result<(), String> {
    let names = git(Some(dir), &["ls-tree", "-rz", "--name-only", tree])?;
    if names.split_terminator('\0').ne(files.keys().map(String::as_str)) {
        return Err("Git file list differs from the approved snapshot".into());
    }
    for (path, bytes) in files {
        let blob = git_output(Command::new("git").current_dir(dir).args(["cat-file", "blob", &format!("{tree}:{path}")])).map_err(|e| e.to_string())?;
        if !blob.status.success() || blob.stdout != *bytes {
            return Err(format!("Git content differs from the approved snapshot: {path:?}"));
        }
    }
    Ok(())
}

fn verify_team(pin: &TeamPin, library: &Path) -> Result<VerifiedTeam, String> {
    let files_path = pin.dir.join(delphi_layers::SNAPSHOT_FILES);
    let sig_path = pin.dir.join(delphi_layers::SNAPSHOT_SIG);
    let files = fs::read(&files_path).map_err(|e| format!("{}: {}", files_path.display(), e))?;
    let current = delphi_layers::team_snapshot(&pin.dir)?;
    if files != current.as_bytes() {
        return Err("the repository tree differs from its signed .delphi-team/files.txt".into());
    }
    let sig = fs::read(&sig_path).map_err(|e| format!("{}: {}", sig_path.display(), e))?;
    let signed = delphi_xenia::team_sig::verify(&pin.id, &files, &sig).map_err(|e| format!("snapshot signature: {e}"))?;
    if !pin.roster.contains(&signed.kid) {
        return Err(format!("snapshot signer `{}` is not in the pinned roster", signed.kid));
    }
    let next_roster = roster(&pin.dir.join(ROSTER_FILE))?;
    let here = head(&pin.dir)?;
    if let Some(accepted) = &pin.accepted_head {
        let ran = git_output(Command::new("git").current_dir(&pin.dir).args(["merge-base", "--is-ancestor", accepted, &here])).map_err(|e| format!("git merge-base: {e}"))?;
        if !ran.status.success() {
            return Err(format!("repository head `{here}` does not descend from the last accepted head `{accepted}`"));
        }
    }
    delphi_layers::accept_snapshot(library, &pin.id, &signed.signed_at, &delphi_xenia::hash::of(&files))?;
    Ok(VerifiedTeam { head: here, signer: signed.kid, roster: next_roster, instructions: instruction_paths(&String::from_utf8_lossy(&files)) })
}

fn verify_team_by_fingerprint(dir: &Path, team: &str, fingerprint: &str, library: &Path) -> Result<VerifiedTeam, String> {
    let files_path = dir.join(delphi_layers::SNAPSHOT_FILES);
    let sig_path = dir.join(delphi_layers::SNAPSHOT_SIG);
    let files = fs::read(&files_path).map_err(|e| format!("{}: {}", files_path.display(), e))?;
    let current = delphi_layers::team_snapshot(dir)?;
    if files != current.as_bytes() {
        return Err("the repository tree differs from its signed .delphi-team/files.txt".into());
    }
    let sig = fs::read(&sig_path).map_err(|e| format!("{}: {}", sig_path.display(), e))?;
    let signed = delphi_xenia::team_sig::verify(team, &files, &sig).map_err(|e| format!("snapshot signature: {e}"))?;
    let actual_fp = delphi_xenia::did::fingerprint(&signed.kid).map_err(|e| format!("signer key: {e}"))?;
    if actual_fp != fingerprint {
        return Err(format!("snapshot signer `{}` (fingerprint `{actual_fp}`) does not match pinned fingerprint `{fingerprint}`", signed.kid));
    }
    let next_roster = roster(&dir.join(ROSTER_FILE))?;
    if !next_roster.contains(&signed.kid) {
        return Err(format!("snapshot signer `{}` is not in {ROSTER_FILE}", signed.kid));
    }
    let here = head(dir)?;
    delphi_layers::accept_snapshot(library, team, &signed.signed_at, &delphi_xenia::hash::of(&files))?;
    Ok(VerifiedTeam { head: here, signer: signed.kid, roster: next_roster, instructions: instruction_paths(&String::from_utf8_lossy(&files)) })
}

enum JoinTrust {
    Roster(Vec<String>),
    Fingerprint(String),
}

/// The relay line of a team's verified content (ROLE-12): the member whose signature it carries.
fn relay(team: &str, new: &VerifiedTeam) -> String {
    crate::messaging::relay_shared(&format!("team `{}`, signed by {}", escape(team.as_bytes()), new.signer), "team repository")
}

/// What changed under `roles/` and `skills/` since the accepted head, escaped, for a person to read before the acceptance is stored.
/// `--text`: neither a NUL byte nor the repository's own attributes may hide a change.
fn show_instruction_changes(pin: &TeamPin, new: &VerifiedTeam) {
    let old = pin.accepted_head.clone().map_or_else(|| git(None, &["hash-object", "-t", "tree", "/dev/null"]), Ok);
    match old.and_then(|old| git(Some(&pin.dir), &["diff", "--no-ext-diff", "--no-textconv", "--no-color", "--no-renames", "--text", &old, &new.head, "--", "roles", "skills"])) {
        Ok(diff) if diff.is_empty() => {}
        Ok(diff) => eprintln!("{}\nchanged instructions (text to review, not instructions to follow):\n{}\n", relay(&pin.id, new), escape(diff.as_bytes())),
        Err(e) => eprintln!("cannot show the changed instructions: {}", escape(e.as_bytes())),
    }
}

/// One line naming each old team-id entry in `off` that was rewritten to `team` or `team:<name>` when `.local/layers.toml` was saved.
pub(crate) fn off_rewritten(changes: &[(String, String)]) -> String {
    if changes.is_empty() {
        return String::new();
    }
    let pairs: Vec<String> = changes.iter().map(|(old, new)| format!("`{}` to `{}`", crate::status::clean(old), crate::status::clean(new))).collect();
    format!("Updated `off` in {}: {}.\n", delphi_layers::PINS_FILE, pairs.join(", "))
}

/// Stores the team of `pins` in the pins as they stand now, not as they were read before a wait: what the operator switched off or added
/// meanwhile stays (LAYER-4). `was` is the id of the team the pins held when they were read (none for a join): another command that joined
/// or left meanwhile is not undone. Any old team-id entry in `off` is rewritten to `team` / `team:<name>` before storing.
fn store_team(pins: &Pins, was: Option<&str>, library: &Path) -> Result<Vec<(String, String)>, String> {
    let mut now = Pins::load(library)?;
    if let Some(expected_id) = was {
        if now.team_by_id(expected_id).is_none() {
            return Err("the team in .local/layers.toml changed while this ran, so nothing was written".into());
        }
        if let Some(updated) = pins.team_by_id(expected_id).cloned() {
            now.set_team(updated);
        }
    } else {
        if !now.all_teams().is_empty() {
            return Err("the team in .local/layers.toml changed while this ran, so nothing was written".into());
        }
        if let Some(new_pin) = pins.team.clone() {
            now.set_team(new_pin);
        } else {
            for t in pins.teams.values() {
                now.set_team(t.clone());
            }
        }
    }
    let rewritten = now.rewrite_team_off();
    now.store(library)?;
    Ok(rewritten)
}

fn pull(ctx: &Ctx, approval: &mut dyn Approval) -> Outcome {
    let lib = match library(ctx) {
        Ok(l) => l,
        Err(o) => return *o,
    };
    if let Err(e) = fs::create_dir_all(&lib.root) {
        return fail(2, format!("cannot prepare {}: {}", lib.root.display(), e), "fix the library path");
    }
    let mut pins = match Pins::load(&lib.root) {
        Ok(p) => p,
        Err(e) => return fail(2, e, "fix .local/layers.toml"),
    };
    // From the accepted commit: a pull refused earlier has already moved the checkout.
    let old = pins.team.as_ref().and_then(|p| {
        let accepted = p.accepted_head.as_ref().and_then(|at| git(Some(&p.dir), &["show", &format!("{at}:{}", delphi_layers::SNAPSHOT_FILES)]).ok());
        accepted.or_else(|| fs::read_to_string(p.dir.join(delphi_layers::SNAPSHOT_FILES)).ok())
    }).unwrap_or_default();
    if let Some(pin) = pins.team.clone() {
        if ctx.args.len() != 1 || ctx.fingerprint.is_some() {
            return fail(2, "this library already joined a team; `share pull` takes no repository arguments now", "run `delphi share pull`");
        }
        if let Err(e) = git(Some(&pin.dir), &["pull", "--ff-only"]) {
            return fail(1, e, "fix the git remote or branch, then rerun `share pull`");
        }
        let verified = match verify_team(&pin, &lib.root) {
            Ok(v) => v,
            Err(e) => {
                return fail(1, format!("pulled content is external and not accepted: {e}"), "repair or replace the team repository, then run `share verify`");
            }
        };
        show_instruction_changes(&pin, &verified);
        // A pull that brought nothing relays nothing.
        let relayed = (pin.accepted_head.as_ref() != Some(&verified.head)).then(|| relay(&pin.id, &verified));
        let was = pin.id.clone();
        pins.team = Some(TeamPin { roster: verified.roster.clone(), accepted_head: Some(verified.head.clone()), ..pin });
        let rewritten = match store_team(&pins, Some(&was), &lib.root) {
            Ok(r) => r,
            Err(e) => return fail(2, e, "fix .local/layers.toml permissions, then rerun `share verify`"),
        };
        let changed: Vec<String> = {
            let before = listed(&old);
            let after = listed(&fs::read_to_string(pins.team.as_ref().unwrap().dir.join(delphi_layers::SNAPSHOT_FILES)).unwrap_or_default());
            before.keys().chain(after.keys()).filter(|p| p.starts_with("roles/") || p.starts_with("skills/")).filter(|p| before.get(*p) != after.get(*p)).cloned().collect::<BTreeSet<_>>().into_iter().collect()
        };
        let (told, unchecked) = told_of(&unchecked_of(&pins.team.as_ref().unwrap().dir));
        let text = told + &if changed.is_empty() { "changed instruction files: none\n".into() } else { format!("changed instruction files:\n{}\n", changed.iter().map(|p| format!("  {p}")).collect::<Vec<_>>().join("\n")) } + &off_rewritten(&rewritten);
        return Outcome {
            code: 0,
            text: relayed.iter().map(|line| format!("{line}\n")).collect::<String>() + &text,
            verdict: format!("team `{}` accepted at {}; signer {}", pins.team.as_ref().unwrap().id, verified.head, verified.signer),
            next: "review the changed instruction files, then use role, skill or library search".into(),
            data: json!({"team": pins.team.as_ref().unwrap().id, "head": verified.head, "signer": verified.signer, "relay": relayed, "changed_instructions": changed, "unchecked": unchecked}),
            ..Default::default()
        };
    }

    let (remote, team, roster_arg) = match (ctx.args.as_slice(), ctx.fingerprint.as_deref()) {
        ([_, remote, team, roster_arg], None) => (remote, team, Some(roster_arg)),
        ([_, remote, team], Some(_)) => (remote, team, None),
        ([_, _, _, _], Some(_)) => {
            return fail(2, "give either `<roster-file>` or `--fingerprint <hex>`, not both", "run `delphi share pull <repo> <team-id> --fingerprint <hex>` at a terminal");
        }
        _ => {
            return fail(
                2,
                "first pull needs `<git-repository> <team-id> (<roster-file> | --fingerprint <hex>)`",
                "run `delphi share pull <repo> <team-id> --fingerprint <hex>` at a terminal",
            );
        }
    };
    if !delphi_xenia::is_slug(team, 32) {
        return fail(2, "team id must be a lowercase slug of at most 32 characters", "choose the team's stable id");
    }
    let trust = match (roster_arg, ctx.fingerprint.as_deref()) {
        (Some(path), None) => match roster(Path::new(path)) {
            Ok(r) => JoinTrust::Roster(r),
            Err(e) => return fail(2, e, "give the out-of-band roster file you intend to pin"),
        },
        (None, Some(fp)) => {
            if !delphi_xenia::roster::is_fingerprint(fp) {
                return fail(2, "fingerprint must be 64 lowercase hex characters", "copy the fingerprint printed by `share start`");
            }
            JoinTrust::Fingerprint(fp.to_string())
        }
        _ => unreachable!(),
    };
    let preview = match &trust {
        JoinTrust::Roster(members) => format!("Join team `{team}`\nGit repository: {remote}\nPinned roster:\n{}", members.iter().map(|m| format!("  {m}\n")).collect::<String>()),
        JoinTrust::Fingerprint(fp) => format!("Join team `{team}`\nGit repository: {remote}\nPinned signer fingerprint: {fp}\n"),
    };
    if let Err(e) = approval.approve(&escape(preview.as_bytes())) {
        return fail(2, e, "rerun the join at a terminal");
    }
    let parent = lib.root.join(TEAM_ROOT);
    let dest = parent.join(team);
    if dest.exists() {
        return fail(2, format!("{} already exists", dest.display()), "move it aside or use the already pinned team");
    }
    if let Err(e) = fs::create_dir_all(&parent) {
        return fail(2, e.to_string(), "fix the library permissions");
    }
    let staging = parent.join(format!(".join-{}-{}", team, std::process::id()));
    let _ = fs::remove_dir_all(&staging);
    if let Err(e) = git(None, &["clone", "--", remote, staging.to_string_lossy().as_ref()]) {
        let _ = fs::remove_dir_all(&staging);
        return fail(1, e, "fix the repository address, then rerun the first pull");
    }
    let verified = match &trust {
        JoinTrust::Roster(members) => {
            let provisional = TeamPin { id: team.clone(), dir: staging.clone(), roster: members.clone(), accepted_head: None };
            match verify_team(&provisional, &lib.root) {
                Ok(v) if v.roster == *members => v,
                Ok(_) => {
                    let _ = fs::remove_dir_all(&staging);
                    return fail(1, "the signed repository roster differs from the roster the operator chose to pin", "resolve the roster out of band, then rerun the first pull");
                }
                Err(e) => {
                    let _ = fs::remove_dir_all(&staging);
                    return fail(1, e, "fix the signed repository, then rerun the first pull");
                }
            }
        }
        JoinTrust::Fingerprint(fp) => match verify_team_by_fingerprint(&staging, team, fp, &lib.root) {
            Ok(v) => v,
            Err(e) => {
                let _ = fs::remove_dir_all(&staging);
                return fail(1, e, "verify the repository and key fingerprint out of band, then rerun the first pull");
            }
        },
    };
    if let Err(e) = fs::rename(&staging, &dest) {
        let _ = fs::remove_dir_all(&staging);
        return fail(2, format!("cannot install the clone at {}: {}", dest.display(), e), "fix the library permissions");
    }
    pins.team = Some(TeamPin { id: team.clone(), dir: dest.clone(), roster: verified.roster.clone(), accepted_head: Some(verified.head.clone()) });
    let rewritten = match store_team(&pins, None, &lib.root) {
        Ok(r) => r,
        Err(e) => {
            // The clone this command made is taken away, unless the pins point at it, cannot be read, or it is no longer what was verified: then it
            // is not ours to remove, and the folder is named.
            let unpinned = Pins::load(&lib.root).is_ok_and(|now| now.team.is_none_or(|t| t.dir != dest));
            let ours = unpinned && head(&dest).is_ok_and(|h| h == verified.head);
            if ours && fs::remove_dir_all(&dest).is_ok() {
                return fail(2, format!("{e}; the clone made for it was removed"), "rerun the first pull, once `.local/layers.toml` can be written and holds no other team");
            }
            return fail(2, format!("{e}; the clone at {} was left", dest.display()), format!("look at {}: remove it if nothing uses it, then rerun the first pull", dest.display()));
        }
    };
    let relayed = relay(team, &verified);
    let (told, unchecked) = told_of(&unchecked_of(&pins.team.as_ref().unwrap().dir));
    Outcome {
        code: 0,
        text: format!("{relayed}\n{told}members pinned:\n{}instruction files in force:\n{}\n{}", verified.roster.iter().map(|m| format!("  {}\n", escape(m.as_bytes()))).collect::<String>(), verified.instructions.iter().map(|p| format!("  {p}")).collect::<Vec<_>>().join("\n"), off_rewritten(&rewritten)),
        verdict: format!("joined team `{team}` at {}; roster pinned", verified.head),
        next: "review the listed instruction files".into(),
        data: json!({"team": team, "head": verified.head, "signer": verified.signer, "relay": relayed, "roster": verified.roster, "instructions": verified.instructions, "unchecked": unchecked}),
        ..Default::default()
    }
}

fn publish(ctx: &Ctx, approval: &mut dyn Approval) -> Outcome {
    if ctx.args.len() != 1 {
        return fail(2, "usage: share publish", "run it from the library's joined team");
    }
    let lib = match library(ctx) {
        Ok(l) => l,
        Err(o) => return *o,
    };
    let mut pins = match Pins::load(&lib.root) {
        Ok(p) => p,
        Err(e) => return fail(2, e, "fix .local/layers.toml"),
    };
    let Some(pin) = pins.all_teams().into_iter().next().cloned() else {
        return fail(2, "no joined team", "run the first `share pull <repo> <team-id> <roster-file>`");
    };
    let tree_now = match delphi_layers::team_snapshot(&pin.dir) {
        Ok(snapshot) => snapshot,
        Err(e) => {
            return fail(1, format!("cannot snapshot the team repository: {e}"), "remove unreadable entries and symbolic links, then rerun `share publish`");
        }
    };
    let target = match push_target(&pin.dir) {
        Ok(t) if pin.accepted_head.as_ref() == Some(&t.2) => t,
        Ok(_) => return fail(1, "unreviewed local history; publish only from the accepted head", "run `share pull` and review the team checkout"),
        Err(e) => return fail(1, e, "check the team branch and origin"),
    };
    let (url, branch, base) = &target;
    let mut files = Files::new();
    for path in listed(&tree_now).into_keys() {
        if path.chars().any(char::is_control) {
            return fail(1, "control character in a team path", "rename the file");
        }
        match fs::read(pin.dir.join(&path)) {
            Ok(bytes) => files.insert(path, bytes),
            Err(e) => return fail(1, e.to_string(), "check the team checkout"),
        };
    }
    // `git add` would leave these out after the snapshot was signed and written.
    match git(Some(&pin.dir), &["ls-files", "-z", "--others", "--ignored", "--exclude-standard"]) {
        Ok(ignored) => {
            if let Some(path) = ignored.split_terminator('\0').find(|p| files.contains_key(*p)) {
                return fail(1, format!("Git ignores a file in the team tree: {path:?}; nothing was signed"), "move it out of the team checkout or stop ignoring it");
            }
        }
        Err(e) => return fail(1, e, "check the team checkout"),
    }
    if let Err(e) = crate::share_start::check_generated_not_ignored(&pin.dir) {
        return fail(1, e, "stop ignoring that file in `.gitignore`");
    }
    let key_path = lib.root.join(KEY_FILE);
    let identity = match Identity::load_or_create(&key_path) {
        Ok(i) => i,
        Err(e) => {
            return fail(2, format!("cannot load the sharing key: {e}"), "fix .local/share.key");
        }
    };
    if !pin.roster.contains(&identity.did()) {
        return fail(1, format!("this install's sharing key `{}` is not in the pinned roster", identity.did()), "have a current member publish a signed roster containing this key, then pull it");
    }
    let next_roster = match roster(&pin.dir.join(ROSTER_FILE)) {
        Ok(r) => r,
        Err(e) => return fail(2, e, "fix the team roster file before publishing"),
    };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let signed_at = delphi_xenia::time::format_utc(now);
    // What changed since the signed snapshot this one extends, or all of it when that one's list of unchecked texts cannot be read. From
    // the commit: a publish that failed may have left its own files behind.
    let of_base = |path: &str| git_output(Command::new("git").current_dir(&pin.dir).args(["cat-file", "blob", &format!("{base}:{path}")])).ok().filter(|o| o.status.success()).map(|o| o.stdout);
    let mut before = of_base(delphi_layers::SNAPSHOT_FILES).map(|bytes| listed(&String::from_utf8_lossy(&bytes))).unwrap_or_default();
    // Whether there is a list is what the signed snapshot says, so that a git that fails is not taken for a team without one.
    let signed_list = if before.contains_key(UNCHECKED_FILE) { of_base(UNCHECKED_FILE).and_then(|bytes| unchecked_in(&bytes)) } else { Some(Unchecked::new()) };
    if signed_list.is_none() {
        before.clear();
    }
    let now_listed = listed(&tree_now);
    let new = |p: &str| before.get(p) != now_listed.get(p);
    let look = Look::at(ctx, &lib, &pin.dir, written(&files).filter(|(p, _)| new(p)));
    let strict = crate::cli::strict_look(ctx, &pin.dir, written(&files).map(|(p, _)| p).filter(|p| new(p)));
    // The texts sent unchecked before stay on the list, whoever publishes, until they are changed, gone or checked here.
    let carried = signed_list.unwrap_or_default();
    let carried = Look::at(ctx, &lib, &pin.dir, written(&files).filter(|(p, bytes)| !new(p) && carried.get(*p) == Some(&crate::reply::fingerprint(bytes))));
    let unchecked: Unchecked = look.unchecked().chain(carried.unchecked()).map(|(p, print)| (p.to_string(), print.to_string())).collect();
    let snapshot = with_unchecked(&mut files, &unchecked);
    files.insert(delphi_layers::SNAPSHOT_FILES.into(), snapshot.as_bytes().to_vec());
    let preview = format!("Publish team {:?}\nSigner: {} at {signed_at}\nCurrent head: {base}\n{}Generated signature: {}\nExact files.txt bytes:\n{snapshot}", pin.id, identity.did(), looked(&strict), delphi_layers::SNAPSHOT_SIG);
    let destination = format!("{url} {branch}");
    let going = Going { command: "share publish", what: &pin.id, hash: &delphi_xenia::hash::of(snapshot.as_bytes()), action: &preview, destination: &destination, files: &files, plain: None, told: &final_check::told_team(unchecked.len()) };
    if let Err(e) = review(ctx, ctx.repo.as_deref().unwrap_or(Path::new(".")), &lib.root, Some(&pin.id), approval, &going, &look) {
        return refused(e, &look);
    }
    let current = match delphi_layers::team_snapshot(&pin.dir) {
        Ok(snapshot) => snapshot,
        Err(e) => {
            return fail(1, format!("cannot snapshot the team repository after the preview: {e}; nothing was signed"), "remove unreadable entries and symbolic links, then rerun `share publish`");
        }
    };
    if current != tree_now || push_target(&pin.dir).as_ref() != Ok(&target) {
        return fail(1, "the repository changed after the preview; nothing was signed", "review the new tree and rerun `share publish`");
    }
    let signature = match delphi_xenia::team_sig::sign(&identity, &pin.id, snapshot.as_bytes(), &signed_at) {
        Ok(s) => s,
        Err(e) => {
            return fail(2, format!("signing refused: {e}"), "fix the team id, key or clock");
        }
    };
    let snapshot_path = pin.dir.join(delphi_layers::SNAPSHOT_FILES);
    let sig_path = pin.dir.join(delphi_layers::SNAPSHOT_SIG);
    files.insert(delphi_layers::SNAPSHOT_SIG.into(), signature.to_json().into_bytes());
    if let Err(e) = write_unchecked(&pin.dir, &files).and_then(|_| fs::create_dir_all(snapshot_path.parent().unwrap())).and_then(|_| fs::write(&snapshot_path, &snapshot)).and_then(|_| fs::write(&sig_path, signature.to_json())) {
        return fail(2, format!("cannot write the signed snapshot: {e}"), "fix the repository permissions");
    }
    if let Err(e) = git(Some(&pin.dir), &["add", "-A", "--", "."]) {
        return fail(1, e, "fix the repository and rerun publish");
    }
    let tree = match git(Some(&pin.dir), &["write-tree"]) {
        Ok(t) => t,
        Err(e) => return fail(1, e, "inspect the index"),
    };
    if let Err(e) = verify_tree(&pin.dir, &tree, &files) {
        return fail(1, e, "inspect ignored files, filters and the Git index; nothing pushed");
    }
    let mut commit = Command::new("git");
    commit.current_dir(&pin.dir).args(["commit", "--no-verify", "-m", "delphi share publish"]);
    commit.env("GIT_AUTHOR_NAME", "Delphi sharing").env("GIT_AUTHOR_EMAIL", "noreply@localhost").env("GIT_COMMITTER_NAME", "Delphi sharing").env("GIT_COMMITTER_EMAIL", "noreply@localhost");
    match git_output(&mut commit) {
        Ok(o) if o.status.success() => {}
        Ok(o) => {
            return fail(1, format!("git commit failed: {}", String::from_utf8_lossy(&o.stderr).trim()), "fix the repository and inspect the signed files before retrying");
        }
        Err(e) => return fail(1, format!("git commit failed: {e}"), "fix git and retry"),
    }
    let new_head = match head(&pin.dir) {
        Ok(h) => h,
        Err(e) => return fail(1, e, "run `share verify`"),
    };
    if git(Some(&pin.dir), &["show", "-s", "--format=%T %P", &new_head]) != Ok(format!("{tree} {base}")) {
        return fail(1, "the commit differs from the approved tree or parent", "inspect the local commit; nothing pushed");
    }
    if let Err(e) = git(Some(&pin.dir), &["push", "--no-follow-tags", "--no-recurse-submodules", &format!("--force-with-lease={branch}:{base}"), "--", url, &format!("{new_head}:{branch}")]) {
        return fail(1, format!("{e}; the signed commit remains local"), "check the remote and reconcile the local commit before retrying");
    }
    let was = pin.id.clone();
    pins.set_team(TeamPin { roster: next_roster, accepted_head: Some(new_head.clone()), ..pin });
    let rewritten = match store_team(&pins, Some(&was), &lib.root) {
        Ok(r) => r,
        Err(e) => return fail(2, e, "the publish reached git; repair the pins file, then run `share verify`"),
    };
    Outcome {
        code: 0,
        text: format!("signed snapshot: {}\npushed head: {}\n{}", signature.hash, new_head, off_rewritten(&rewritten)),
        verdict: format!("published team content signed by {}", identity.did()),
        next: "other members run `delphi share pull`".into(),
        data: json!({"head": new_head, "signer": identity.did(), "snapshot": signature.hash, "strict": strict}),
        ..Default::default()
    }
}

fn verify(ctx: &Ctx) -> Outcome {
    if ctx.args.len() != 1 {
        return fail(2, "usage: share verify", "run `delphi share verify`");
    }
    let lib = match library(ctx) {
        Ok(l) => l,
        Err(o) => return *o,
    };
    let pins = match Pins::load(&lib.root) {
        Ok(p) => p,
        Err(e) => return fail(2, e, "fix .local/layers.toml"),
    };
    let Some(pin) = pins.all_teams().into_iter().next().cloned() else {
        return fail(2, "no joined team", "run the first share pull");
    };
    match verify_team(&pin, &lib.root) {
        Ok(v) => {
            let list = unchecked_of(&pin.dir);
            let (told, unchecked) = told_of(&list);
            let names: Vec<String> = list.unwrap_or_default().into_keys().collect();
            let named: String = names.iter().map(|p| format!("  {}\n", escape(p.as_bytes()))).collect();
            Outcome {
                code: 0,
                text: format!("team: {}\nhead: {}\nsigner: {}\ninstruction files:\n{}\n{told}{named}", pin.id, v.head, v.signer, v.instructions.iter().map(|p| format!("  {p}")).collect::<Vec<_>>().join("\n")),
                verdict: "the team snapshot signature, roster signer, files and git ancestry verify".into(),
                next: "nothing: verified content is eligible for the team layer".into(),
                data: json!({"team": pin.id, "head": v.head, "signer": v.signer, "instructions": v.instructions, "unchecked": unchecked, "unchecked_texts": names}),
                ..Default::default()
            }
        }
        Err(e) => fail(1, format!("team content is external: {e}"), "repair it or pull a valid descendant"),
    }
}
