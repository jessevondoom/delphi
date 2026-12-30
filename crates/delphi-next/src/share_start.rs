//! Start a new signed team repository (SHARE-5, SHARE-7, SHARE-12).
//!
//! `share start <folder> --name <team>` takes a git checkout with no snapshot yet, creates or reuses the local signing key
//! (`.local/share.key`) as `share publish` does, shows what it will write, runs the same SHARE-7 review with terminal confirmation,
//! writes `.delphi-roster` (when absent) and the first signed snapshot, commits locally as `share publish` does, pushes to `origin`
//! only when configured through the same confirmed path, and prints the exact join command with the signer's key fingerprint.

use crate::cli::{Ctx, Outcome};
use crate::final_check::{Going, Look};
use crate::share::{fail, git, git_output, head, library, listed, refused, roster, verify_tree, written, Approval, KEY_FILE, ROSTER_FILE};
use delphi_guard::share_check::{Files, Review};
use delphi_xenia::identity::Identity;
use serde_json::json;
use std::fs;
use std::path::Path;
use std::process::Command;

#[derive(Debug, PartialEq, Eq)]
struct StartTarget {
    url: Option<String>,
    branch: String,
    base: Option<String>,
    expected_remote: Option<String>,
}

fn start_target(dir: &Path) -> Result<StartTarget, String> {
    let branch = git(Some(dir), &["symbolic-ref", "HEAD"])?;
    if branch.is_empty() {
        return Err("HEAD is not on a branch".into());
    }
    let base = git(Some(dir), &["rev-parse", "--verify", "HEAD"]).ok();
    let remotes = git(Some(dir), &["remote"])?;
    let has_origin = remotes.lines().any(|r| r == "origin");
    let (url, expected_remote) = if has_origin {
        let url = git(Some(dir), &["remote", "get-url", "--push", "--all", "origin"])?;
        if url.lines().count() != 1 {
            return Err("share start needs one origin push URL".into());
        }
        let remote_ref = branch.strip_prefix("refs/heads/").map(|short| format!("refs/remotes/origin/{short}"));
        let expected_remote = remote_ref.as_deref().and_then(|r| git(Some(dir), &["rev-parse", "--verify", r]).ok());
        (Some(url), expected_remote)
    } else {
        (None, None)
    };
    Ok(StartTarget { url, branch, base, expected_remote })
}

fn review_start(ctx: &Ctx, library_root: &Path, dir: &Path, team: &str, approval: &mut dyn Approval, going: &Going, look: &Look) -> Result<(), String> {
    let config = crate::cli::config_path(ctx).ok_or("no configuration directory; pass --home")?;
    let folder = ctx.repo.as_deref().unwrap_or(Path::new("."));
    let root = crate::recall::repo_root(folder)?;
    let cwd_project = crate::recall::project_name(&root);
    let folder_project = crate::recall::project_name(dir);
    let mut projects: Vec<&str> = Vec::new();
    for candidate in [Some(cwd_project.as_str()), Some(folder_project.as_str()), ctx.project.as_deref(), Some(team)].into_iter().flatten() {
        if !candidate.is_empty() && !projects.contains(&candidate) {
            projects.push(candidate);
        }
    }
    crate::share::check_separate_projects(library_root, folder, &projects, going.files)?;
    crate::share::check_separate_projects(library_root, dir, &projects, going.files)?;
    look.ask(&mut Review { config: &config, projects: &projects, approval }, going)?;
    crate::share::check_separate_projects(library_root, folder, &projects, going.files)?;
    crate::share::check_separate_projects(library_root, dir, &projects, going.files)
}

pub(crate) fn check_generated_not_ignored(dir: &Path) -> Result<(), String> {
    let out = git_output(Command::new("git").current_dir(dir).args(["check-ignore", "--", ROSTER_FILE, crate::share::UNCHECKED_FILE, delphi_layers::SNAPSHOT_FILES, delphi_layers::SNAPSHOT_SIG]))
        .map_err(|e| format!("git check-ignore: {e}"))?;
    if out.status.success() {
        let stdout = String::from_utf8_lossy(&out.stdout);
        let path = stdout.lines().next().unwrap_or(delphi_layers::SNAPSHOT_FILES);
        return Err(format!("Git ignores a generated team file: {path:?}; nothing was signed"));
    }
    if out.status.code() != Some(1) {
        let detail = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(format!("git check-ignore failed{}{}", if detail.is_empty() { "" } else { ": " }, detail));
    }
    Ok(())
}

pub fn start(ctx: &Ctx, approval: &mut dyn Approval) -> Outcome {
    if ctx.args.len() != 2 {
        return fail(2, "usage: share start <folder> --name <team>", "run `delphi share start <folder> --name <team>` at a terminal");
    }
    let Some(team) = ctx.name.as_deref() else {
        return fail(2, "share start needs --name <team>", "run `delphi share start <folder> --name <team>` at a terminal");
    };
    if !delphi_xenia::is_slug(team, 32) {
        return fail(2, "team id must be a lowercase slug of at most 32 characters", "choose the team's stable id");
    }
    let folder_arg = &ctx.args[1];
    let dir = match fs::canonicalize(folder_arg) {
        Ok(p) if p.is_dir() => p,
        Ok(p) => return fail(2, format!("{} is not a directory", p.display()), "give the root of a git checkout"),
        Err(e) => return fail(2, format!("{folder_arg}: {e}"), "give an existing git checkout folder"),
    };
    if !git(Some(&dir), &["rev-parse", "--is-inside-work-tree"]).is_ok_and(|s| s == "true") {
        return fail(2, format!("{} is not a git checkout", dir.display()), "initialize or clone a git repository, then rerun `share start`");
    }
    let top = match git(Some(&dir), &["rev-parse", "--show-toplevel"]).and_then(|s| fs::canonicalize(s).map_err(|e| e.to_string())) {
        Ok(p) => p,
        Err(e) => return fail(2, format!("cannot locate the git checkout root: {e}"), "give the root of a git checkout"),
    };
    if top != dir {
        return fail(2, format!("{} is inside git repository {}, not its root", dir.display(), top.display()), "pass the repository root to `share start`");
    }
    let target = match start_target(&dir) {
        Ok(t) => t,
        Err(e) => return fail(1, e, "checkout a branch and check the origin remote"),
    };
    let snapshot_dir = dir.join(Path::new(delphi_layers::SNAPSHOT_FILES).parent().unwrap_or_else(|| Path::new(".delphi-team")));
    let has_committed_snapshot = target.base.as_deref().is_some_and(|base| git(Some(&dir), &["ls-tree", "--name-only", base, "--", ".delphi-team"]).is_ok_and(|out| !out.is_empty()));
    if fs::symlink_metadata(&snapshot_dir).is_ok()
        || fs::symlink_metadata(dir.join(delphi_layers::SNAPSHOT_FILES)).is_ok()
        || fs::symlink_metadata(dir.join(delphi_layers::SNAPSHOT_SIG)).is_ok()
        || has_committed_snapshot
    {
        return fail(1, format!("{} already holds a team snapshot", dir.display()), "use `delphi share publish` for an existing team, or choose an unstarted git checkout");
    }

    let lib = match library(ctx) {
        Ok(l) => l,
        Err(o) => return *o,
    };
    let key_path = lib.root.join(KEY_FILE);
    let identity = match Identity::load_or_create(&key_path) {
        Ok(i) => i,
        Err(e) => return fail(2, format!("cannot load the sharing key: {e}"), "fix .local/share.key"),
    };
    let did = identity.did();
    let fingerprint = identity.fingerprint();

    let base_snapshot = match delphi_layers::team_snapshot(&dir) {
        Ok(snapshot) => snapshot,
        Err(e) => {
            return fail(1, format!("cannot snapshot the team repository: {e}"), "remove unreadable entries and symbolic links, then rerun `share start`");
        }
    };
    let mut files = Files::new();
    for path in listed(&base_snapshot).into_keys() {
        if path.chars().any(char::is_control) {
            return fail(1, "control character in a team path", "rename the file");
        }
        match fs::read(dir.join(&path)) {
            Ok(bytes) => {
                files.insert(path, bytes);
            }
            Err(e) => return fail(1, e.to_string(), "check the team checkout"),
        }
    }
    match git(Some(&dir), &["ls-files", "-z", "--others", "--ignored", "--exclude-standard"]) {
        Ok(ignored) => {
            if let Some(path) = ignored.split_terminator('\0').find(|p| files.contains_key(*p)) {
                return fail(1, format!("Git ignores a file in the team tree: {path:?}; nothing was signed"), "move it out of the team checkout or stop ignoring it");
            }
        }
        Err(e) => return fail(1, e, "check the team checkout"),
    }
    if let Err(e) = check_generated_not_ignored(&dir) {
        return fail(1, e, "stop ignoring `.delphi-roster`, `.delphi-unchecked` and `.delphi-team/` in `.gitignore`");
    }

    let roster_path = dir.join(ROSTER_FILE);
    let (roster_members, write_roster) = if files.contains_key(ROSTER_FILE) {
        let existing = match roster(&roster_path) {
            Ok(r) => r,
            Err(e) => return fail(2, e, "fix .delphi-roster before starting the team"),
        };
        if !existing.contains(&did) {
            return fail(1, format!("this install's sharing key `{did}` is not in {ROSTER_FILE}"), "add this key to .delphi-roster or remove the file so `share start` writes it");
        }
        (existing, None)
    } else {
        let bytes = format!("{did}\n").into_bytes();
        files.insert(ROSTER_FILE.into(), bytes.clone());
        (vec![did.clone()], Some(bytes))
    };

    let look = Look::at(ctx, &lib, &dir, written(&files));
    let unchecked: crate::share::Unchecked = look.unchecked().map(|(p, print)| (p.to_string(), print.to_string())).collect();
    let snapshot = crate::share::with_unchecked(&mut files, &unchecked);
    files.insert(delphi_layers::SNAPSHOT_FILES.into(), snapshot.as_bytes().to_vec());

    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let signed_at = delphi_xenia::time::format_utc(now);
    let destination = match &target.url {
        Some(url) => format!("{url} {}", target.branch),
        None => format!("{} {}", dir.display(), target.branch),
    };
    let base_line = target.base.as_deref().unwrap_or("(unborn branch; first commit)");
    let mode_line = if target.url.is_some() { "Will commit locally and push to origin" } else { "Will commit locally only (no origin remote)" };
    let roster_note = if write_roster.is_some() { format!("Generated roster: {ROSTER_FILE}\n") } else { String::new() };
    let strict = crate::cli::strict_look(ctx, &dir, written(&files).map(|(p, _)| p));
    let preview = format!(
        "Start team {team:?}\nSigner: {did} (fingerprint {fingerprint}) at {signed_at}\nCurrent head: {base_line}\n{mode_line}\n{roster_note}{}Generated signature: {}\nExact files.txt bytes:\n{snapshot}",
        crate::share::looked(&strict),
        delphi_layers::SNAPSHOT_SIG
    );
    let going = Going { command: "share start", what: team, hash: &delphi_xenia::hash::of(snapshot.as_bytes()), action: &preview, destination: &destination, files: &files, plain: None, told: &crate::final_check::told_team(unchecked.len()) };
    if let Err(e) = review_start(ctx, &lib.root, &dir, team, approval, &going, &look) {
        return refused(e, &look);
    }

    let current = match delphi_layers::team_snapshot(&dir) {
        Ok(snapshot) => snapshot,
        Err(e) => {
            return fail(1, format!("cannot snapshot the team repository after the preview: {e}; nothing was signed"), "remove unreadable entries and symbolic links, then rerun `share start`");
        }
    };
    if current != base_snapshot || fs::symlink_metadata(&snapshot_dir).is_ok() || start_target(&dir).as_ref() != Ok(&target) {
        return fail(1, "the repository changed after the preview; nothing was signed", "review the new tree and rerun `share start`");
    }

    let signature = match delphi_xenia::team_sig::sign(&identity, team, snapshot.as_bytes(), &signed_at) {
        Ok(s) => s,
        Err(e) => return fail(2, format!("signing refused: {e}"), "fix the team id, key or clock"),
    };
    let sig_json = signature.to_json();
    files.insert(delphi_layers::SNAPSHOT_SIG.into(), sig_json.as_bytes().to_vec());

    let snapshot_path = dir.join(delphi_layers::SNAPSHOT_FILES);
    let sig_path = dir.join(delphi_layers::SNAPSHOT_SIG);
    let write_all = || -> std::io::Result<()> {
        if let Some(bytes) = &write_roster {
            fs::write(&roster_path, bytes)?;
        }
        crate::share::write_unchecked(&dir, &files)?;
        fs::create_dir_all(snapshot_path.parent().unwrap())?;
        fs::write(&snapshot_path, &snapshot)?;
        fs::write(&sig_path, &sig_json)
    };
    if let Err(e) = write_all() {
        return fail(2, format!("cannot write the signed snapshot: {e}"), "fix the repository permissions");
    }
    if delphi_layers::team_snapshot(&dir).as_deref() != Ok(snapshot.as_str()) {
        return fail(1, "the repository tree changed while writing the snapshot", "inspect the repository and retry `share start`");
    }

    if let Err(e) = git(Some(&dir), &["add", "-A", "--", "."]) {
        return fail(1, e, "fix the repository and rerun `share start`");
    }
    let tree = match git(Some(&dir), &["write-tree"]) {
        Ok(t) => t,
        Err(e) => return fail(1, e, "inspect the index"),
    };
    if let Err(e) = verify_tree(&dir, &tree, &files) {
        return fail(1, e, "inspect ignored files, filters and the Git index; nothing committed");
    }

    let mut commit = Command::new("git");
    commit.current_dir(&dir).args(["commit", "--no-verify", "-m", "delphi share start"]);
    commit.env("GIT_AUTHOR_NAME", "Delphi sharing").env("GIT_AUTHOR_EMAIL", "noreply@localhost").env("GIT_COMMITTER_NAME", "Delphi sharing").env("GIT_COMMITTER_EMAIL", "noreply@localhost");
    match git_output(&mut commit) {
        Ok(o) if o.status.success() => {}
        Ok(o) => {
            return fail(1, format!("git commit failed: {}", String::from_utf8_lossy(&o.stderr).trim()), "fix the repository and inspect the signed files before retrying");
        }
        Err(e) => return fail(1, format!("git commit failed: {e}"), "fix git and retry"),
    }
    let new_head = match head(&dir) {
        Ok(h) => h,
        Err(e) => return fail(1, e, "inspect the repository commit"),
    };
    let expected_show = match &target.base {
        Some(base) => format!("{tree} {base}"),
        None => tree,
    };
    if git(Some(&dir), &["show", "-s", "--format=%T %P", &new_head]) != Ok(expected_show) {
        return fail(1, "the commit differs from the approved tree or parent", "inspect the local commit; nothing pushed");
    }

    let pushed = if let Some(url) = &target.url {
        let lease = match &target.expected_remote {
            Some(oid) => format!("--force-with-lease={}:{oid}", target.branch),
            None => format!("--force-with-lease={}:", target.branch),
        };
        if let Err(e) = git(Some(&dir), &["push", "--no-follow-tags", "--no-recurse-submodules", &lease, "--", url, &format!("{new_head}:{}", target.branch)]) {
            return fail(1, format!("{e}; the signed commit remains local"), "check the remote and reconcile the local commit before retrying");
        }
        true
    } else {
        false
    };

    let join_repo = target.url.unwrap_or_else(|| dir.display().to_string());
    let join_command = format!("delphi share pull {} {} --fingerprint {}", crate::capture::shell_quote(&join_repo), team, fingerprint);
    let text = format!(
        "team: {team}\nsigner: {did}\nfingerprint: {fingerprint}\nsigned snapshot: {}\n{}: {new_head}\njoin: {join_command}\n",
        signature.hash,
        if pushed { "pushed head" } else { "committed head" }
    );
    let verdict = if pushed {
        format!("started team `{team}` signed by {did} and pushed to origin")
    } else {
        format!("started team `{team}` signed by {did} (local commit; no origin remote)")
    };
    let next = if pushed {
        format!("give a teammate: `{join_command}`")
    } else {
        format!("push this checkout or share locally, then a teammate runs `{join_command}`")
    };
    Outcome {
        code: 0,
        text,
        verdict,
        next,
        data: json!({
            "team": team,
            "folder": dir,
            "head": new_head,
            "pushed": pushed,
            "signer": did,
            "fingerprint": fingerprint,
            "snapshot": signature.hash,
            "strict": strict,
            "roster": roster_members,
            "join_command": join_command,
            "join_args": ["share", "pull", join_repo, team, "--fingerprint", fingerprint],
        }),
        ..Default::default()
    }
}
