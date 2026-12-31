//! Integration tests for Xenia team updates (`SHARE-14`, `SHARE-15`, `SHARE-16`),
//! library-root operator overview (`REV-8`), and `setup --settings` (`D-121`).

use delphi_layers::{Pins, TeamPin};
use delphi_next::cli::Ctx;
use delphi_next::overview;
use delphi_next::project;
use delphi_next::share::{self, Approval};
use delphi_xenia::identity::Identity;
use std::fs;
use std::path::Path;
use std::process::Command;

struct Yes {
    previews: Vec<String>,
}

impl Approval for Yes {
    fn approve(&mut self, preview: &str) -> Result<(), String> {
        self.previews.push(preview.to_string());
        Ok(())
    }
    fn override_as(&mut self, preview: &str) -> Result<String, String> {
        self.approve(preview).map(|_| "test".into())
    }
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(out.status.success(), "git {:?} failed: {}", args, String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn init_team_repo(dir: &Path, team_id: &str, id: &Identity, signed_at: &str) -> (String, String) {
    fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-b", "main"]);
    git(dir, &["config", "user.email", "test@example.com"]);
    git(dir, &["config", "user.name", "Test"]);
    fs::write(dir.join(".delphi-roster"), format!("{}\n", id.did())).unwrap();
    fs::write(dir.join("README.md"), "# Team\n").unwrap();
    let snap = delphi_layers::team_snapshot(dir).unwrap();
    let sig = delphi_xenia::team_sig::sign(id, team_id, snap.as_bytes(), signed_at).unwrap();
    fs::create_dir_all(dir.join(".delphi-team")).unwrap();
    fs::write(dir.join(delphi_layers::SNAPSHOT_FILES), &snap).unwrap();
    fs::write(dir.join(delphi_layers::SNAPSHOT_SIG), sig.to_json()).unwrap();
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-m", "initial snapshot"]);
    let head = git(dir, &["rev-parse", "HEAD"]);
    (head, id.did())
}

fn make_ctx(home: &Path, library: &Path, args: &[&str]) -> Ctx {
    Ctx {
        home: Some(home.to_path_buf()),
        library: Some(library.to_path_buf()),
        args: args.iter().map(|s| s.to_string()).collect(),
        ..Default::default()
    }
}

#[test]
fn share_14_project_file_round_trips_and_validates_share_docs() {
    let tmp = tempfile::tempdir().unwrap();
    let proj = tmp.path().join("proj");
    fs::create_dir_all(&proj).unwrap();
    fs::write(
        proj.join(".delphi-project"),
        "id = \"proj-a1b2c3\"\nname = \"Demo\"\nseparate = false\nshare_teams = [\"alpha\", \"beta\"]\nshare_mode = \"manual\"\nshare_docs = [\"docs/arch.md\"]\n",
    )
    .unwrap();
    let pf = project::read_project_file(&proj.join(".delphi-project")).unwrap();
    assert_eq!(pf.share_teams, vec!["alpha", "beta"]);
    assert_eq!(pf.share_mode.as_deref(), Some("manual"));
    assert_eq!(pf.share_docs, vec!["docs/arch.md"]);

    assert!(project::validate_share_doc_path("docs/*.md").is_err());
    assert!(project::validate_share_doc_path("../escape.md").is_err());
    assert!(project::validate_share_doc_path(".hidden/note.md").is_err());
    assert!(project::validate_share_doc_path("docs/ok.md").is_ok());
}

#[test]
fn share_16_pull_all_verifies_before_fast_forwarding_and_continues() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let lib = tmp.path().join("library");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(lib.join(".local")).unwrap();

    let id = Identity::load_or_create(&lib.join(".local/share.key")).unwrap();
    let remote_a = tmp.path().join("remote-alpha");
    let remote_b = tmp.path().join("remote-beta");
    let (head_a0, did) = init_team_repo(&remote_a, "alpha", &id, "2026-12-30T10:00:00Z");
    let (head_b0, _) = init_team_repo(&remote_b, "beta", &id, "2026-12-30T10:00:00Z");

    let local_a = tmp.path().join("local-alpha");
    let local_b = tmp.path().join("local-beta");
    git(tmp.path(), &["clone", &remote_a.display().to_string(), &local_a.display().to_string()]);
    git(tmp.path(), &["clone", &remote_b.display().to_string(), &local_b.display().to_string()]);

    let mut pins = Pins::default();
    pins.set_team(TeamPin { id: "alpha".into(), dir: local_a.clone(), roster: vec![did.clone()], accepted_head: Some(head_a0.clone()) });
    pins.set_team(TeamPin { id: "beta".into(), dir: local_b.clone(), roster: vec![did.clone()], accepted_head: Some(head_b0.clone()) });
    pins.store(&lib).unwrap();

    // Tamper remote alpha (unsigned change)
    fs::write(remote_a.join("README.md"), "# Tampered\n").unwrap();
    git(&remote_a, &["add", "README.md"]);
    git(&remote_a, &["commit", "-m", "tampered"]);

    // Valid signed update on remote beta
    fs::write(remote_b.join("README.md"), "# Updated beta\n").unwrap();
    let snap_b = delphi_layers::team_snapshot(&remote_b).unwrap();
    let sig_b = delphi_xenia::team_sig::sign(&id, "beta", snap_b.as_bytes(), "2026-12-30T10:05:00Z").unwrap();
    fs::write(remote_b.join(delphi_layers::SNAPSHOT_FILES), &snap_b).unwrap();
    fs::write(remote_b.join(delphi_layers::SNAPSHOT_SIG), sig_b.to_json()).unwrap();
    git(&remote_b, &["add", "-A"]);
    git(&remote_b, &["commit", "-m", "valid update"]);
    let head_b1 = git(&remote_b, &["rev-parse", "HEAD"]);

    let mut ctx = make_ctx(&home, &lib, &["pull"]);
    ctx.all = true;
    let out = share::command_with(&ctx, &mut Yes { previews: vec![] });
    assert_eq!(out.code, 1, "expected exit 1 when alpha is refused: {}", out.text);
    // alpha checkout must NOT be mutated
    assert_eq!(git(&local_a, &["rev-parse", "HEAD"]), head_a0);
    assert_eq!(fs::read_to_string(local_a.join("README.md")).unwrap(), "# Team\n");
    // beta must advance cleanly
    assert_eq!(git(&local_b, &["rev-parse", "HEAD"]), head_b1);
    assert!(out.text.contains("alpha: refused as external without modifying checkout"));
    assert!(out.text.contains("beta: accepted at"));
}

#[test]
fn rev_8_overview_omits_separate_and_updates_seen_cursor() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let lib = tmp.path().join("library");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(lib.join(".local")).unwrap();

    let pub_dir = tmp.path().join("pub");
    let priv_dir = tmp.path().join("priv");
    fs::create_dir_all(&pub_dir).unwrap();
    fs::create_dir_all(&priv_dir).unwrap();

    let s1 = project::start(&lib, &pub_dir, &project::StartOptions { name: Some("PublicWork".into()), ..Default::default() }).unwrap();
    let s2 = project::start(&lib, &priv_dir, &project::StartOptions { name: Some("TopSecretProj".into()), separate: true, ..Default::default() }).unwrap();
    assert_ne!(s1.id, s2.id);

    let ctx = make_ctx(&home, &lib, &[]);
    let out = overview::command(&ctx);
    assert_eq!(out.code, 0);
    let html = fs::read_to_string(lib.join("index.html")).unwrap();
    assert!(html.contains("PublicWork"));
    assert!(!html.contains("TopSecretProj"));
    assert!(!out.text.contains("TopSecretProj"));

    let mark_ctx = make_ctx(&home, &lib, &["--mark-seen"]);
    let out2 = overview::command(&mark_ctx);
    assert_eq!(out2.code, 0);
    assert!(lib.join(".local/overview-seen.toml").is_file());
}

#[test]
fn d_121_setup_settings_noninteractive_omits_theme() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let lib = tmp.path().join("library");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&lib).unwrap();

    let mut ctx = make_ctx(&home, &lib, &["--settings"]);
    ctx.json = true;
    let out = delphi_next::setup::command(&ctx);
    assert_eq!(out.code, 0, "{}", out.verdict);
    assert!(out.text.contains("Detected CLIs:"));
    assert!(out.text.contains("Current author_family:"));
    assert!(!out.text.to_lowercase().contains("theme ="));
}
