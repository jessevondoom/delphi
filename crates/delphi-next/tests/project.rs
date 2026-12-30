//! Contract tests for `.delphi-project` and `.local/projects.toml` (LIB-18, LIB-19).

use delphi_next::project::{self, Place};
use std::path::{Path, PathBuf};
use std::process::Command;

fn bin() -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_delphi"));
    c.env_remove("DELPHI_NEXT_HOME")
        .env("HOME", "/nonexistent-delphi-home")
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("DELPHI_BRIDGE_SOCKET")
        .env_remove("DELPHI_BRIDGE_TOKEN")
        .env_remove("DELPHI_SEAT")
        .env_remove("CLAUDECODE");
    c
}

fn run_in(dir: &Path, args: &[&str]) -> (String, String, i32) {
    let o = bin().current_dir(dir).args(args).output().expect("run delphi");
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
}

fn git(repo: &Path, args: &[&str]) -> String {
    let o = Command::new("git")
        .args(args)
        .current_dir(repo)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_CONFIG_COUNT", "1")
        .env("GIT_CONFIG_KEY_0", "core.hooksPath")
        .env("GIT_CONFIG_VALUE_0", "/dev/null")
        .output()
        .expect("run git");
    assert!(o.status.success(), "git {}: {}", args.join(" "), String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn git_repo(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q", "-b", "main"]);
    git(dir, &["config", "user.name", "Contract Test"]);
    git(dir, &["config", "user.email", "contract@example.invalid"]);
    std::fs::write(dir.join("README.md"), "# Repo\n").unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "-m", "initial"]);
}

fn arg(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn start_json(dir: &Path, lib: &Path, extra: &[&str]) -> (serde_json::Value, i32) {
    let lib_s = arg(lib);
    let mut args = vec!["project", "start", "--library", &lib_s, "--json"];
    args.extend_from_slice(extra);
    let (out, err, code) = run_in(dir, &args);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("bad json ({e}): stdout={out} stderr={err}"));
    (v, code)
}

fn copy_project_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    std::fs::copy(src.join(project::FILE), dst.join(project::FILE)).unwrap();
}

// (5) `start` writes three fields and no path.
#[test]
fn lib_18_project_start_writes_three_fields_and_no_path() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("Brand refresh");
    std::fs::create_dir(&proj).unwrap();
    let proj_real = proj.canonicalize().unwrap();

    let (out, err, code) = run_in(&proj, &["project", "start", "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("verdict: ok: project started\n"), "{out}");

    let raw = std::fs::read_to_string(proj.join(project::FILE)).unwrap();
    assert!(!raw.contains(&proj_real.to_string_lossy().to_string()), "project file must hold no path: {raw}");
    let table: toml::Table = raw.parse().unwrap();
    let mut keys: Vec<&str> = table.keys().map(String::as_str).collect();
    keys.sort();
    assert_eq!(keys, vec!["id", "name", "separate"]);

    let id = table["id"].as_str().unwrap();
    assert!(id.starts_with("brand-refresh-"), "{id}");
    let hex = id.strip_prefix("brand-refresh-").unwrap();
    assert_eq!(hex.len(), 6);
    assert!(hex.bytes().all(|b| b.is_ascii_hexdigit()), "{id}");
    assert_eq!(table["name"].as_str(), Some("Brand refresh"));
    assert_eq!(table["separate"].as_bool(), Some(false));

    let section = lib.join("projects").join(id);
    assert!(section.is_dir());
    assert!(lib.join(".gitignore").is_file());
    assert!(out.contains(&format!("project: Brand refresh ({id})\n")), "{out}");
    assert!(out.contains(&format!("folder: {}\n", proj_real.display())), "{out}");
    assert!(out.contains(&format!("section: {}\n", section.display())), "{out}");

    let reg = project::load_registry(&lib).unwrap();
    assert_eq!(reg.library.len(), 6);
    assert!(reg.library.bytes().all(|b| b.is_ascii_hexdigit()));
    let entry = reg.projects.get(id).unwrap();
    assert_eq!(entry.name, "Brand refresh");
    assert!(!entry.separate);
    assert_eq!(entry.folders, vec![proj_real]);

    // Running plain `project start` again changes nothing and says `ok: already a project`.
    let (again, _, code) = run_in(&proj, &["project", "start", "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{again}");
    assert!(again.contains("verdict: ok: already a project\n"), "{again}");
    assert_eq!(std::fs::read_to_string(proj.join(project::FILE)).unwrap(), raw);
}

// (6) The home folder and `/` are refused, nothing written.
#[test]
fn lib_18_home_folder_and_root_are_refused_with_nothing_written() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let lib = t.path().join("library");
    std::fs::create_dir(&home).unwrap();

    let o = bin()
        .env("HOME", &home)
        .current_dir(&home)
        .args(["project", "start", "--library", &arg(&lib)])
        .output()
        .expect("run delphi");
    assert_eq!(o.status.code(), Some(2), "{}", String::from_utf8_lossy(&o.stdout));
    assert!(!home.join(project::FILE).exists());
    assert!(!lib.exists());

    let o = bin()
        .env("HOME", &home)
        .args(["project", "start", "--repo", "/", "--library", &arg(&lib)])
        .output()
        .expect("run delphi");
    assert_eq!(o.status.code(), Some(2), "{}", String::from_utf8_lossy(&o.stdout));
    assert!(!lib.exists());

    // Even if a project file sits in the home folder, a subfolder below home never inherits it.
    std::fs::write(home.join(project::FILE), "id = \"home-123456\"\nname = \"Home\"\nseparate = false\n").unwrap();
    let sub = home.join("work");
    std::fs::create_dir(&sub).unwrap();
    let o = bin()
        .env("HOME", &home)
        .current_dir(&sub)
        .args(["project", "start", "--library", &arg(&lib)])
        .output()
        .expect("run delphi");
    let out = String::from_utf8_lossy(&o.stdout);
    assert_eq!(o.status.code(), Some(0), "{out}");
    assert!(out.contains("verdict: ok: project started\n"), "{out}");
    assert!(sub.join(project::FILE).is_file());
}

// (7) A subfolder, and a linked worktree without the file, find the project.
#[test]
fn lib_18_subfolder_and_linked_worktree_without_file_find_project() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let main = t.path().join("main-repo");
    git_repo(&main);
    let main_real = main.canonicalize().unwrap();

    let (v, code) = start_json(&main, &lib, &[]);
    assert_eq!(code, 0, "{v}");
    let id = v["id"].as_str().unwrap().to_string();

    let sub = main.join("docs/notes");
    std::fs::create_dir_all(&sub).unwrap();
    let place = project::find(&lib, &sub).unwrap();
    assert_eq!(
        place,
        Place::Known { id: id.clone(), name: "main-repo".into(), folder: main_real.clone(), separate: false }
    );

    let wt = t.path().join("linked-wt");
    git(&main, &["worktree", "add", "-q", "-b", "feat", &arg(&wt)]);
    assert!(!wt.join(project::FILE).exists());
    let wt_sub = wt.join("src");
    std::fs::create_dir_all(&wt_sub).unwrap();

    assert_eq!(
        project::find(&lib, &wt).unwrap(),
        Place::Known { id: id.clone(), name: "main-repo".into(), folder: main_real.clone(), separate: false }
    );
    assert_eq!(
        project::find(&lib, &wt_sub).unwrap(),
        Place::Known { id: id.clone(), name: "main-repo".into(), folder: main_real.clone(), separate: false }
    );

    // `project start` in the subfolder or worktree sees the already-known project and writes no second file.
    for dir in [&sub, &wt] {
        let (out, _, code) = run_in(dir, &["project", "start", "--library", &arg(&lib)]);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("verdict: ok: already a project\n"), "{out}");
        assert!(out.contains(&format!("folder: {}\n", main_real.display())), "{out}");
        assert!(!dir.join(project::FILE).exists());
    }
}

// (8) A renamed folder is `Known`.
#[test]
fn lib_19_renamed_folder_is_known() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let alpha = t.path().join("alpha");
    let beta = t.path().join("beta");
    std::fs::create_dir(&alpha).unwrap();

    let (v, code) = start_json(&alpha, &lib, &[]);
    assert_eq!(code, 0, "{v}");
    let id = v["id"].as_str().unwrap().to_string();

    std::fs::rename(&alpha, &beta).unwrap();
    let beta_real = beta.canonicalize().unwrap();

    let place = project::find(&lib, &beta).unwrap();
    assert_eq!(place, Place::Known { id: id.clone(), name: "alpha".into(), folder: beta_real.clone(), separate: false });

    project::settle(&lib, &place).unwrap();
    let reg = project::load_registry(&lib).unwrap();
    assert_eq!(reg.projects[&id].folders, vec![beta_real]);
}

// (9) A copied one is `Copy`; `--as` settles it for good; `--new` gives a new id and keeps `separate = true`.
#[test]
fn lib_19_copied_folder_is_copy_and_as_or_new_settles_it() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let orig = t.path().join("orig");
    std::fs::create_dir(&orig).unwrap();
    let orig_real = orig.canonicalize().unwrap();

    let (v, code) = start_json(&orig, &lib, &["--separate"]);
    assert_eq!(code, 0, "{v}");
    let id = v["id"].as_str().unwrap().to_string();

    let copy_a = t.path().join("copy-a");
    copy_project_dir(&orig, &copy_a);
    let copy_a_real = copy_a.canonicalize().unwrap();

    let place = project::find(&lib, &copy_a).unwrap();
    assert_eq!(
        place,
        Place::Copy { id: id.clone(), name: "orig".into(), folder: copy_a_real.clone(), separate: true, other: orig_real.clone() }
    );

    // Plain start is refused and names both answers.
    let (out, _, code) = run_in(&copy_a, &["project", "start", "--library", &arg(&lib)]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains(&format!("--as {id}")) && out.contains("--new"), "{out}");

    // `--as` with another id is refused.
    let (_, _, code) = run_in(&copy_a, &["project", "start", "--as", "other-123456", "--library", &arg(&lib)]);
    assert_eq!(code, 2);

    // `--as <own id>` settles it for good.
    let (out, _, code) = run_in(&copy_a, &["project", "start", "--as", &id, "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("verdict: ok: project joined\n"), "{out}");
    assert_eq!(
        project::find(&lib, &copy_a).unwrap(),
        Place::Known { id: id.clone(), name: "orig".into(), folder: copy_a_real, separate: true }
    );
    assert_eq!(
        project::find(&lib, &orig).unwrap(),
        Place::Known { id: id.clone(), name: "orig".into(), folder: orig_real, separate: true }
    );

    // `--new` on a second copy gives a new id, uses the folder's name, and keeps `separate = true`.
    let copy_b = t.path().join("copy-b");
    copy_project_dir(&orig, &copy_b);
    let copy_b_real = copy_b.canonicalize().unwrap();
    assert!(matches!(project::find(&lib, &copy_b).unwrap(), Place::Copy { .. }));

    let (v, code) = start_json(&copy_b, &lib, &["--new"]);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["detail"], "project started");
    let new_id = v["id"].as_str().unwrap().to_string();
    assert_ne!(new_id, id);
    assert!(new_id.starts_with("copy-b-"), "{new_id}");
    assert_eq!(v["name"], "copy-b");
    assert_eq!(v["separate"], true);

    let pf = project::read_project_file(&copy_b.join(project::FILE)).unwrap();
    assert_eq!(pf.id, new_id);
    assert_eq!(pf.name, "copy-b");
    assert!(pf.separate);
    assert_eq!(
        project::find(&lib, &copy_b).unwrap(),
        Place::Known { id: new_id.clone(), name: "copy-b".into(), folder: copy_b_real, separate: true }
    );
    assert!(project::is_separate(&lib, &new_id).unwrap());
}

// (10) Two worktrees that both hold the file are not copies.
#[test]
fn lib_19_two_worktrees_with_file_are_not_copies() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let main = t.path().join("repo-main");
    git_repo(&main);
    let main_real = main.canonicalize().unwrap();

    let (v, code) = start_json(&main, &lib, &[]);
    assert_eq!(code, 0, "{v}");
    let id = v["id"].as_str().unwrap().to_string();

    git(&main, &["add", project::FILE]);
    git(&main, &["commit", "-q", "-m", "track project file"]);

    let wt = t.path().join("repo-wt");
    git(&main, &["worktree", "add", "-q", "-b", "second", &arg(&wt)]);
    assert!(wt.join(project::FILE).is_file());
    let wt_real = wt.canonicalize().unwrap();

    let place = project::find(&lib, &wt).unwrap();
    assert_eq!(place, Place::Known { id: id.clone(), name: "repo-main".into(), folder: wt_real.clone(), separate: false });

    let (out, _, code) = run_in(&wt, &["project", "start", "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("verdict: ok: already a project\n"), "{out}");

    project::settle(&lib, &place).unwrap();
    let reg = project::load_registry(&lib).unwrap();
    assert_eq!(reg.projects[&id].folders, vec![main_real, wt_real]);
}

// Renamed, started again, then copied: the copy is a copy, though the first folder is gone.
#[test]
fn lib_19_a_copy_of_a_renamed_folder_is_a_copy() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let (old, new, copy) = (t.path().join("brand"), t.path().join("brand 2027"), t.path().join("other"));
    std::fs::create_dir(&old).unwrap();
    assert_eq!(start_json(&old, &lib, &[]).1, 0);
    std::fs::rename(&old, &new).unwrap();
    assert_eq!(start_json(&new, &lib, &[]).1, 0);
    copy_project_dir(&new, &copy);
    assert!(matches!(project::find(&lib, &copy).unwrap(), Place::Copy { .. }));
    assert!(matches!(project::find(&lib, &new).unwrap(), Place::Known { .. }));
}

// A project copied to another place in the same repository is a copy, not a worktree of it.
#[test]
fn lib_19_a_copy_inside_one_repository_is_a_copy() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let repo = t.path().join("clients");
    git_repo(&repo);
    let a = repo.join("client-a");
    std::fs::create_dir(&a).unwrap();
    let (v, code) = start_json(&a, &lib, &[]);
    assert_eq!(code, 0, "{v}");
    let b = repo.join("client-b");
    copy_project_dir(&a, &b);

    let place = project::find(&lib, &b).unwrap();
    assert!(matches!(&place, Place::Copy { other, .. } if *other == a.canonicalize().unwrap()), "{place:?}");

    // The same folder in a second worktree is still the same project.
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "clients"]);
    let wt = t.path().join("clients-wt");
    git(&repo, &["worktree", "add", "-q", "-b", "second", &arg(&wt)]);
    assert!(matches!(project::find(&lib, &wt.join("client-a")).unwrap(), Place::Known { .. }));
}

// (11) An unknown id is `Unknown`, and `start` keeps the id.
#[test]
fn lib_19_unknown_id_is_unknown_and_start_keeps_id() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let foreign = t.path().join("foreign");
    std::fs::create_dir(&foreign).unwrap();
    let foreign_real = foreign.canonicalize().unwrap();
    std::fs::write(
        foreign.join(project::FILE),
        "id = \"foreign-work-123abc\"\nname = \"Foreign work\"\nseparate = false\n",
    )
    .unwrap();

    let place = project::find(&lib, &foreign).unwrap();
    assert_eq!(
        place,
        Place::Unknown {
            id: "foreign-work-123abc".into(),
            name: "Foreign work".into(),
            folder: foreign_real.clone(),
            separate: false,
        }
    );

    // `--new` and `--as` are refused on an unknown project file.
    assert_eq!(run_in(&foreign, &["project", "start", "--new", "--library", &arg(&lib)]).2, 2);
    assert_eq!(run_in(&foreign, &["project", "start", "--as", "foreign-work-123abc", "--library", &arg(&lib)]).2, 2);
    assert!(!lib.exists());

    // Plain `project start` takes it in under the exact same id.
    let (out, _, code) = run_in(&foreign, &["project", "start", "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("project: Foreign work (foreign-work-123abc)\n"), "{out}");
    assert!(out.contains("verdict: ok: project started\n"), "{out}");
    assert!(lib.join("projects/foreign-work-123abc").is_dir());

    let pf = project::read_project_file(&foreign.join(project::FILE)).unwrap();
    assert_eq!(pf.id, "foreign-work-123abc");
    assert_eq!(
        project::find(&lib, &foreign).unwrap(),
        Place::Known {
            id: "foreign-work-123abc".into(),
            name: "Foreign work".into(),
            folder: foreign_real,
            separate: false,
        }
    );
}

// (38) `--separate` on a known project changes the file and says how to undo it; the entry stays separate after the folder is deleted.
#[test]
fn lib_18_separate_on_known_project_updates_file_and_survives_folder_deletion() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("secret-plan");
    std::fs::create_dir(&proj).unwrap();
    let proj_real = proj.canonicalize().unwrap();

    let (v, code) = start_json(&proj, &lib, &[]);
    assert_eq!(code, 0, "{v}");
    let id = v["id"].as_str().unwrap().to_string();
    assert!(!project::is_separate(&lib, &id).unwrap());
    assert_eq!(project::open_ids(&lib).unwrap(), vec![id.clone(), project::UNFILED.to_string()]);

    let (out, _, code) = run_in(&proj, &["project", "start", "--separate", "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("verdict: ok: project updated\n"), "{out}");
    let file_path = proj_real.join(project::FILE);
    assert!(
        out.contains(&format!("Set separate = true in {}; to undo it, edit that line.\n", file_path.display())),
        "{out}"
    );
    assert!(project::read_project_file(&file_path).unwrap().separate);
    assert!(project::is_separate(&lib, &id).unwrap());
    assert_eq!(project::open_ids(&lib).unwrap(), vec![project::UNFILED.to_string()]);

    // Updating `--name` prints the exact name line and updates both file and registry.
    let (out, _, code) = run_in(&proj, &["project", "start", "--name", "Renamed plan", "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("verdict: ok: project updated\n"), "{out}");
    assert!(out.contains(&format!("Set name = \"Renamed plan\" in {}.\n", file_path.display())), "{out}");
    assert_eq!(project::read_project_file(&file_path).unwrap().name, "Renamed plan");
    assert_eq!(project::load_registry(&lib).unwrap().projects[&id].name, "Renamed plan");

    // Deleting the folder leaves the entry separate (falls back to registry's value).
    std::fs::remove_dir_all(&proj).unwrap();
    assert!(project::is_separate(&lib, &id).unwrap());
    assert_eq!(project::open_ids(&lib).unwrap(), vec![project::UNFILED.to_string()]);
}

// (39) `--as` from a folder with no file leaves both folders `Known`.
#[test]
fn lib_19_as_from_folder_without_file_leaves_both_folders_known() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let first = t.path().join("first");
    let second = t.path().join("second");
    std::fs::create_dir(&first).unwrap();
    std::fs::create_dir(&second).unwrap();
    let first_real = first.canonicalize().unwrap();
    let second_real = second.canonicalize().unwrap();

    let (v, code) = start_json(&first, &lib, &["--name", "Shared work"]);
    assert_eq!(code, 0, "{v}");
    let id = v["id"].as_str().unwrap().to_string();

    // Missing `--as` id is refused and writes nothing.
    let (_, _, code) = run_in(&second, &["project", "start", "--as", "missing-123456", "--library", &arg(&lib)]);
    assert_eq!(code, 2);
    assert!(!second.join(project::FILE).exists());

    assert_eq!(project::find(&lib, &second).unwrap(), Place::None);
    let (out, _, code) = run_in(&second, &["project", "start", "--as", &id, "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("verdict: ok: project joined\n"), "{out}");
    assert!(second.join(project::FILE).is_file());

    assert_eq!(
        project::find(&lib, &first).unwrap(),
        Place::Known { id: id.clone(), name: "Shared work".into(), folder: first_real, separate: false }
    );
    assert_eq!(
        project::find(&lib, &second).unwrap(),
        Place::Known { id, name: "Shared work".into(), folder: second_real, separate: false }
    );
}

#[test]
fn lib_18_lib_19_unreadable_file_and_corrupt_registry_refuse_and_never_fallback() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("bad");
    std::fs::create_dir(&proj).unwrap();

    // Unreadable `.delphi-project` (> 4 KiB, invalid TOML, `unfiled`, control character in name).
    for bad in [
        "not = [valid toml\n".to_string(),
        "id = \"unfiled\"\nname = \"Bad\"\nseparate = false\n".to_string(),
        "id = \"ok-123456\"\nname = \"two\\nlines\"\nseparate = false\n".to_string(),
        format!("id = \"ok-123456\"\nname = \"Ok\"\nseparate = false\n# {}\n", "x".repeat(5000)),
    ] {
        std::fs::write(proj.join(project::FILE), bad).unwrap();
        let place = project::find(&lib, &proj).unwrap();
        assert!(matches!(place, Place::Unreadable { .. }), "{place:?}");
        let extras: [&[&str]; 3] = [&[], &["--new"], &["--as", "ok-123456"]];
        for extra in extras {
            let mut args = vec!["project", "start", "--library"];
            let lib_s = arg(&lib);
            args.push(&lib_s);
            args.extend_from_slice(extra);
            let (out, _, code) = run_in(&proj, &args);
            assert_eq!(code, 2, "{out}");
            assert!(out.contains("cannot be read") && out.contains("fix or remove that file"), "{out}");
        }
    }

    // A file Delphi 0.7 left is named as such, with the way out, and stays as it is.
    let old = "{\n  \"project_id\": \"fb7fe75ed570a02d61fd7d21f9bd41f7\",\n  \"schema\": 1\n}\n";
    std::fs::write(proj.join(project::FILE), old).unwrap();
    let (out, _, code) = run_in(&proj, &["project", "start", "--library", &arg(&lib)]);
    assert!(code == 2 && out.contains("written by Delphi 0.7") && out.contains("mv -n .delphi-project .delphi-project.old"), "{out}");
    let home = t.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("config.toml"), format!("library = {:?}\n", arg(&lib))).unwrap();
    let (status, _, _) = run_in(&proj, &["status", "--home", &arg(&home)]);
    let hook = Command::new("sh")
        .args(["-c", "printf '%s' \"$1\" | \"$0\" status --hook session-start --host claude-code --home \"$2\"", env!("CARGO_BIN_EXE_delphi")])
        .args([serde_json::json!({"session_id": "s", "cwd": &proj}).to_string(), arg(&home)])
        .output()
        .unwrap();
    for said in [status, String::from_utf8_lossy(&hook.stdout).into_owned()] {
        assert!(said.contains("written by Delphi 0.7") && said.contains("mv -n .delphi-project .delphi-project.old") && said.contains("delphi project start"), "{said}");
    }
    assert_eq!(std::fs::read_to_string(proj.join(project::FILE)).unwrap(), old);
    // Other JSON is only unreadable.
    std::fs::write(proj.join(project::FILE), "{\"schema\": 1}\n").unwrap();
    let (out, _, code) = run_in(&proj, &["project", "start", "--library", &arg(&lib)]);
    assert!(code == 2 && out.contains("cannot be read") && !out.contains("0.7"), "{out}");

    // Editing `separate = false` in the project file undoes `--separate`.
    let edit_dir = t.path().join("undo-sep");
    std::fs::create_dir(&edit_dir).unwrap();
    let (v, code) = start_json(&edit_dir, &lib, &["--separate"]);
    assert_eq!(code, 0, "{v}");
    let id = v["id"].as_str().unwrap().to_string();
    assert!(project::is_separate(&lib, &id).unwrap());
    let edited = std::fs::read_to_string(edit_dir.join(project::FILE)).unwrap().replace("separate = true", "separate = false");
    std::fs::write(edit_dir.join(project::FILE), edited).unwrap();
    assert!(!project::is_separate(&lib, &id).unwrap());

    // A section with no entry counts as separate; `unfiled` is never separate.
    assert!(project::is_separate(&lib, "orphan-123456").unwrap());
    assert!(!project::is_separate(&lib, project::UNFILED).unwrap());

    // Corrupt `.local/projects.toml` is always an error (exit 2), never an empty registry.
    let bad_lib = t.path().join("bad-lib");
    std::fs::create_dir_all(bad_lib.join(".local")).unwrap();
    std::fs::write(bad_lib.join(project::REGISTRY), "library = [broken\n").unwrap();
    let ok_dir: PathBuf = t.path().join("clean");
    std::fs::create_dir(&ok_dir).unwrap();
    assert!(project::find(&bad_lib, &ok_dir).is_err());
    assert!(project::is_separate(&bad_lib, "any-123456").is_err());
    assert!(project::open_ids(&bad_lib).is_err());
    let (out, _, code) = run_in(&ok_dir, &["project", "start", "--library", &arg(&bad_lib)]);
    assert_eq!(code, 2, "{out}");
    assert!(!ok_dir.join(project::FILE).exists());
}

// LIB-18 Check (1): `--minimal` writes only `.delphi-project` with `index_note = false`,
// registers `.local/projects.toml`, creates the library section, and emits no `DELPHI-INDEX.md` and no `reviews/`.
#[test]
fn lib_18_minimal_check_1_writes_only_project_file_and_section() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("minimal-one");
    std::fs::create_dir(&proj).unwrap();

    let (v, code) = start_json(&proj, &lib, &["--minimal"]);
    assert_eq!(code, 0, "{v}");
    let id = v["id"].as_str().unwrap();

    let raw = std::fs::read_to_string(proj.join(project::FILE)).unwrap();
    let table: toml::Table = raw.parse().unwrap();
    assert_eq!(table.get("index_note").and_then(toml::Value::as_bool), Some(false), "{raw}");
    assert!(table.get("dashboard").is_none(), "must not persist dashboard = false: {raw}");

    assert!(lib.join(project::REGISTRY).is_file());
    let section = lib.join("projects").join(id);
    assert!(section.is_dir());
    assert!(!proj.join("DELPHI-INDEX.md").exists(), "no DELPHI-INDEX.md at minimal start");
    assert!(!section.join("reviews").exists(), "no reviews/ dashboard at minimal start");
    assert!(v["dashboard"].is_null(), "{v}");
}

// LIB-18 Check (2) & LIB-20: `index_note = false` persists across sessions until set to `true` or removed;
// explicit `project index` writes `DELPHI-INDEX.md` once, leaves `index_note = false`, and prints a reminder.
#[test]
fn lib_18_minimal_check_2_persists_across_sessions_and_index_writes_once() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("minimal-two");
    std::fs::create_dir(&proj).unwrap();

    let (v, code) = start_json(&proj, &lib, &["--minimal"]);
    assert_eq!(code, 0, "{v}");

    // Session start hook (HOST-15) must not write DELPHI-INDEX.md when index_note = false.
    let mut hook = bin()
        .current_dir(&proj)
        .args(["status", "--library", &arg(&lib), "--hook", "session-start", "--host", "claude-code"])
        .env("CLAUDECODE", "1")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    let payload = serde_json::json!({"hook_event_name": "SessionStart", "cwd": proj}).to_string();
    hook.stdin.take().unwrap().write_all(payload.as_bytes()).unwrap();
    let hook_out = hook.wait_with_output().unwrap();
    assert!(hook_out.status.success());
    assert!(!proj.join("DELPHI-INDEX.md").exists(), "session-start must not create DELPHI-INDEX.md");

    // Writing a decision (auto-rewrite trigger) must also leave index_note = false respected.
    let (out, err, code) = run_in(&proj, &["decision", "save", "Use plain text", "--standing", "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(!proj.join("DELPHI-INDEX.md").exists(), "decision save must not create DELPHI-INDEX.md");

    // Explicit `project index` writes once, leaves `index_note = false`, and reminds how to re-enable.
    let (out, err, code) = run_in(&proj, &["project", "index", "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(proj.join("DELPHI-INDEX.md").is_file(), "project index must write DELPHI-INDEX.md");
    assert!(out.contains("index_note = true"), "should remind how to re-enable auto-rewrite: {out}");
    let pf = project::read_project_file(&proj.join(project::FILE)).unwrap();
    assert_eq!(pf.index_note, Some(false), "project index must not toggle index_note");

    // `--json` carries `index_note: false` while disabled.
    let (jout, jerr, jcode) = run_in(&proj, &["project", "index", "--json", "--library", &arg(&lib)]);
    assert_eq!(jcode, 0, "{jout}{jerr}");
    let jval: serde_json::Value = serde_json::from_str(&jout).unwrap();
    assert_eq!(jval["index_note"].as_bool(), Some(false), "{jval}");

    // Removing the key re-enables auto-rewrite on the next session start.
    let first = std::fs::read_to_string(proj.join("DELPHI-INDEX.md")).unwrap();
    let pf_text = std::fs::read_to_string(proj.join(project::FILE)).unwrap().replace("index_note = false\n", "");
    std::fs::write(proj.join(project::FILE), pf_text).unwrap();
    let (out, err, code) = run_in(&proj, &["decision", "save", "Enable index again", "--standing", "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{out}{err}");
    let updated = std::fs::read_to_string(proj.join("DELPHI-INDEX.md")).unwrap();
    assert_ne!(updated, first, "auto-rewrite should resume once index_note key is removed");
    assert!(updated.contains("Enable index again"), "{updated}");
}

// LIB-18 Check (3), HOST-13 & HOST-15: existing `DELPHI-INDEX.md` is never deleted (noted in one line),
// and `status` + session-start report the index note as disabled (`index_note = false`) rather than missing or stale.
#[test]
fn lib_18_minimal_check_3_keeps_existing_index_and_status_reports_disabled() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("minimal-three");
    std::fs::create_dir(&proj).unwrap();

    let existing = "# Hand-written index\n";
    std::fs::write(proj.join("DELPHI-INDEX.md"), existing).unwrap();

    let (out, err, code) = run_in(&proj, &["project", "start", "--minimal", "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(std::fs::read_to_string(proj.join("DELPHI-INDEX.md")).unwrap(), existing);
    assert!(out.contains("existing DELPHI-INDEX.md left unchanged"), "{out}");

    let (st_out, st_err, st_code) = run_in(&proj, &["status", "--library", &arg(&lib)]);
    assert_eq!(st_code, 0, "{st_out}{st_err}");
    assert!(st_out.contains("index note: disabled (index_note = false)"), "{st_out}");

    let (st_json_out, _, st_json_code) = run_in(&proj, &["status", "--library", &arg(&lib), "--json"]);
    assert_eq!(st_json_code, 0);
    let st_json: serde_json::Value = serde_json::from_str(&st_json_out).unwrap();
    assert_eq!(st_json["index_note"].as_str(), Some("disabled (index_note = false)"), "{st_json}");

    let mut hook = bin()
        .current_dir(&proj)
        .args(["status", "--library", &arg(&lib), "--hook", "session-start", "--host", "claude-code"])
        .env("CLAUDECODE", "1")
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    use std::io::Write;
    let payload = serde_json::json!({"hook_event_name": "SessionStart", "cwd": proj}).to_string();
    hook.stdin.take().unwrap().write_all(payload.as_bytes()).unwrap();
    let hook_out = hook.wait_with_output().unwrap();
    let hook_text = String::from_utf8_lossy(&hook_out.stdout);
    assert!(hook_out.status.success(), "{hook_text}");
    assert!(hook_text.contains("index: disabled (index_note = false)"), "{hook_text}");
}

// LIB-18 Check (4): `--minimal` composes with `--name`, `--separate`, `--organisation`, `--as`, and `--new`.
#[test]
fn lib_18_minimal_check_4_composes_with_name_separate_organisation_as_and_new() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");

    // --name + --separate + --organisation none + --minimal
    let p1 = t.path().join("p1");
    std::fs::create_dir(&p1).unwrap();
    let (v1, code) = start_json(&p1, &lib, &["--minimal", "--name", "Alpha", "--separate", "--organisation", "none"]);
    assert_eq!(code, 0, "{v1}");
    let id1 = v1["id"].as_str().unwrap().to_string();
    let pf1 = project::read_project_file(&p1.join(project::FILE)).unwrap();
    assert_eq!(pf1.name, "Alpha");
    assert!(pf1.separate);
    assert_eq!(pf1.organisation.as_deref(), Some("none"));
    assert_eq!(pf1.index_note, Some(false));
    assert!(!p1.join("DELPHI-INDEX.md").exists());
    assert!(!lib.join("projects").join(&id1).join("reviews").exists());

    // --as + --minimal on a fresh folder joining Alpha
    let p2 = t.path().join("p2");
    std::fs::create_dir(&p2).unwrap();
    let (v2, code) = start_json(&p2, &lib, &["--minimal", "--as", &id1, "--name", "Alpha Two"]);
    assert_eq!(code, 0, "{v2}");
    assert_eq!(v2["id"].as_str(), Some(id1.as_str()));
    let pf2 = project::read_project_file(&p2.join(project::FILE)).unwrap();
    assert_eq!(pf2.index_note, Some(false));
    assert!(!p2.join("DELPHI-INDEX.md").exists());

    // --new + --minimal on a copy of Alpha
    let p3 = t.path().join("p3");
    copy_project_dir(&p1, &p3);
    let (v3, code) = start_json(&p3, &lib, &["--minimal", "--new", "--name", "Alpha Copy"]);
    assert_eq!(code, 0, "{v3}");
    let id3 = v3["id"].as_str().unwrap().to_string();
    assert_ne!(id3, id1);
    let pf3 = project::read_project_file(&p3.join(project::FILE)).unwrap();
    assert_eq!(pf3.name, "Alpha Copy");
    assert_eq!(pf3.index_note, Some(false));
    assert!(!p3.join("DELPHI-INDEX.md").exists());
    assert!(!lib.join("projects").join(&id3).join("reviews").exists());
}
