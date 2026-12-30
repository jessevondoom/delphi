//! Contract tests for skipped-source captures in `import` (LIB-9), per-project import and recall sections
//! (LIB-3, LIB-9, LIB-12, LIB-13, LIB-14, LIB-18, LIB-19, HOST-17).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

fn run(args: &[&str]) -> (String, String, i32) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_delphi"));
    c.env_remove("DELPHI_NEXT_HOME")
        .env("HOME", "/nonexistent-delphi-home")
        .env_remove("XDG_CONFIG_HOME")
        .env_remove("DELPHI_BRIDGE_SOCKET")
        .env_remove("DELPHI_BRIDGE_TOKEN")
        .env_remove("DELPHI_SEAT")
        .env_remove("CLAUDECODE");
    let o = c.args(args).output().expect("run delphi");
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
}

fn write_old_source(old: &Path, rel: &str, meta: &str, capture: &str) {
    let dir = old.join(rel);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("meta.json"), meta).unwrap();
    std::fs::write(dir.join("source.md"), capture).unwrap();
}

#[test]
fn lib_9_import_writes_no_capture_for_skipped_source_and_dry_run_agrees() {
    let t = tempfile::tempdir().unwrap();
    let old = t.path().join("old");
    let lib = t.path().join("library");

    let skipped_addr = "https://example.org/already-there";
    let skipped_id = delphi_next::capture::source_id(skipped_addr);
    let skipped_text = "Orphan capture text that must not be written.\n";
    let orphan_capture = format!(".captures/{}.txt", delphi_next::library::sha256_hex(skipped_text.as_bytes()));

    let fresh_addr = "https://example.org/fresh-source";
    let fresh_id = delphi_next::capture::source_id(fresh_addr);
    let fresh_text = "Fresh capture text that should be written.\n";
    let fresh_capture = format!(".captures/{}.txt", delphi_next::library::sha256_hex(fresh_text.as_bytes()));

    std::fs::create_dir_all(lib.join("projects/unfiled/sources")).unwrap();
    std::fs::write(lib.join(format!("projects/unfiled/sources/{skipped_id}.md")), format!("---\ntitle: \"Already in library\"\naddress: \"{skipped_addr}\"\n---\n")).unwrap();

    write_old_source(&old, "library/sources/existing", &format!(r#"{{"title":"Old copy","address":"{skipped_addr}","kind":"web","capture_level":"full"}}"#), skipped_text);
    write_old_source(&old, "library/sources/fresh", &format!(r#"{{"title":"Fresh source","address":"{fresh_addr}","kind":"web","capture_level":"full"}}"#), fresh_text);

    let old_arg = old.to_string_lossy().into_owned();
    let lib_arg = lib.to_string_lossy().into_owned();

    let (dry_text, _, code) = run(&["import", &old_arg, "--dry-run", "--library", &lib_arg]);
    assert_eq!(code, 0, "{dry_text}");
    assert!(dry_text.contains(&format!("would write: {fresh_capture}")), "{dry_text}");
    assert!(dry_text.contains(&format!("would write: projects/unfiled/sources/{fresh_id}.md")), "{dry_text}");
    assert!(!dry_text.contains(&orphan_capture), "dry run listed capture for skipped source:\n{dry_text}");
    assert!(dry_text.contains(&format!("skipped: library/sources/existing/meta.json: its name is already taken here, by projects/unfiled/sources/{skipped_id}.md")), "{dry_text}");

    let (dry_json_out, _, code) = run(&["import", &old_arg, "--dry-run", "--library", &lib_arg, "--json"]);
    assert_eq!(code, 0, "{dry_json_out}");
    let dry_json: serde_json::Value = serde_json::from_str(&dry_json_out).unwrap();
    let dry_writes: Vec<&str> = dry_json["writes"].as_array().unwrap().iter().filter_map(serde_json::Value::as_str).collect();
    assert!(!dry_writes.contains(&orphan_capture.as_str()), "{dry_json}");
    assert!(dry_writes.contains(&fresh_capture.as_str()), "{dry_json}");
    assert!(!lib.join(&orphan_capture).exists());
    assert!(!lib.join(&fresh_capture).exists());

    let (real_json_out, _, code) = run(&["import", &old_arg, "--library", &lib_arg, "--json"]);
    assert_eq!(code, 0, "{real_json_out}");
    let real_json: serde_json::Value = serde_json::from_str(&real_json_out).unwrap();
    assert_eq!(real_json["writes"], dry_json["writes"], "dry run and real import disagreed");
    assert_eq!(real_json["skipped"], dry_json["skipped"], "dry run and real import skipped disagreed");
    assert!(!lib.join(&orphan_capture).exists(), "capture written for skipped source");
    assert!(lib.join(&fresh_capture).is_file());
    assert!(lib.join(format!("projects/unfiled/sources/{fresh_id}.md")).is_file());
    assert!(std::fs::read_to_string(lib.join(format!("projects/unfiled/sources/{skipped_id}.md"))).unwrap().contains("Already in library"));

    // When every source is skipped, `.captures/` is not created at all.
    let only_old = t.path().join("only-old");
    let only_lib = t.path().join("only-library");
    std::fs::create_dir_all(only_lib.join("projects/unfiled/sources")).unwrap();
    std::fs::write(only_lib.join(format!("projects/unfiled/sources/{skipped_id}.md")), format!("---\ntitle: \"Already in library\"\naddress: \"{skipped_addr}\"\n---\n")).unwrap();
    write_old_source(&only_old, "library/sources/existing", &format!(r#"{{"title":"Old copy","address":"{skipped_addr}","kind":"web","capture_level":"full"}}"#), skipped_text);
    let only_old_arg = only_old.to_string_lossy().into_owned();
    let only_lib_arg = only_lib.to_string_lossy().into_owned();
    let (dry_only, _, code) = run(&["import", &only_old_arg, "--dry-run", "--library", &only_lib_arg, "--json"]);
    assert_eq!(code, 0, "{dry_only}");
    let dry_only_json: serde_json::Value = serde_json::from_str(&dry_only).unwrap();
    assert!(dry_only_json["writes"].as_array().unwrap().is_empty(), "{dry_only_json}");
    let (real_only, _, code) = run(&["import", &only_old_arg, "--library", &only_lib_arg, "--json"]);
    assert_eq!(code, 0, "{real_only}");
    let real_only_json: serde_json::Value = serde_json::from_str(&real_only).unwrap();
    assert!(real_only_json["writes"].as_array().unwrap().is_empty(), "{real_only_json}");
    assert!(!only_lib.join(".captures").exists(), ".captures/ should not exist when all sources are skipped");
}

#[test]
fn lib_9_import_keeps_shared_capture_when_another_source_is_written() {
    let t = tempfile::tempdir().unwrap();
    let old = t.path().join("old");
    let lib = t.path().join("library");

    let skipped_addr = "https://example.org/shared-one";
    let skipped_id = delphi_next::capture::source_id(skipped_addr);
    let fresh_addr = "https://example.org/shared-two";
    let fresh_id = delphi_next::capture::source_id(fresh_addr);
    let shared_text = "Shared capture text referenced by both sources.\n";
    let shared_capture = format!(".captures/{}.txt", delphi_next::library::sha256_hex(shared_text.as_bytes()));

    std::fs::create_dir_all(lib.join("projects/unfiled/sources")).unwrap();
    std::fs::write(lib.join(format!("projects/unfiled/sources/{skipped_id}.md")), format!("---\ntitle: \"Already in library\"\naddress: \"{skipped_addr}\"\n---\n")).unwrap();

    write_old_source(&old, "library/sources/one", &format!(r#"{{"title":"One","address":"{skipped_addr}","kind":"web","capture_level":"full"}}"#), shared_text);
    write_old_source(&old, "library/sources/two", &format!(r#"{{"title":"Two","address":"{fresh_addr}","kind":"web","capture_level":"full"}}"#), shared_text);

    let old_arg = old.to_string_lossy().into_owned();
    let lib_arg = lib.to_string_lossy().into_owned();

    let (dry_out, _, code) = run(&["import", &old_arg, "--dry-run", "--library", &lib_arg, "--json"]);
    assert_eq!(code, 0, "{dry_out}");
    let dry_json: serde_json::Value = serde_json::from_str(&dry_out).unwrap();
    let dry_writes: Vec<&str> = dry_json["writes"].as_array().unwrap().iter().filter_map(serde_json::Value::as_str).collect();
    let fresh_record = format!("projects/unfiled/sources/{fresh_id}.md");
    assert!(dry_writes.contains(&shared_capture.as_str()), "{dry_json}");
    assert!(dry_writes.contains(&fresh_record.as_str()), "{dry_json}");

    let (real_out, _, code) = run(&["import", &old_arg, "--library", &lib_arg, "--json"]);
    assert_eq!(code, 0, "{real_out}");
    let real_json: serde_json::Value = serde_json::from_str(&real_out).unwrap();
    assert_eq!(real_json["writes"], dry_json["writes"]);
    assert!(lib.join(&shared_capture).is_file());
    assert!(lib.join(&fresh_record).is_file());
}

#[test]
fn host_17_lib_14_recall_brief_with_zero_lessons_says_start_worker_without_brief() {
    let t = tempfile::tempdir().unwrap();
    let repo = t.path().join("project");
    let lib = t.path().join("library");
    let home = t.path().join("home");
    std::fs::create_dir_all(repo.join("src")).unwrap();
    std::fs::create_dir_all(lib.join("projects/unfiled/findings")).unwrap();
    std::fs::create_dir_all(lib.join("projects/unfiled/lessons")).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(repo.join("src/lib.rs"), "pub fn parse() {}\n").unwrap();
    std::fs::write(
        home.join("config.toml"),
        format!("library = \"{}\"\n", lib.display()),
    )
    .unwrap();

    let task = repo.join("readme-task.md");
    std::fs::write(&task, "Improve README wording.\n").unwrap();

    let repo_arg = repo.to_string_lossy().into_owned();
    let lib_arg = lib.to_string_lossy().into_owned();
    let home_arg = home.to_string_lossy().into_owned();
    let task_arg = task.to_string_lossy().into_owned();
    let (started, start_err, start_code) = run(&["project", "start", "--library", &lib_arg, "--repo", &repo_arg]);
    assert_eq!(start_code, 0, "{started}{start_err}");

    // Case 1: no lessons recorded at all.
    let (out, err, code) = run(&["recall", "brief", "--role", "writer", "--task-file", &task_arg, "--path", "README.md", "--library", &lib_arg, "--repo", &repo_arg, "--home", &home_arg]);
    assert_eq!(code, 0, "{err}");
    assert!(out.is_empty(), "expected empty stdout, got: {out}");
    assert!(err.contains("verdict: ok: 0 pointer lessons selected"), "{err}");
    assert!(err.contains("next: start the worker without a brief"), "{err}");
    assert!(!err.contains("copy stdout"), "{err}");

    let (json_out, json_err, code) =
        run(&["recall", "brief", "--role", "writer", "--task-file", &task_arg, "--path", "README.md", "--library", &lib_arg, "--repo", &repo_arg, "--home", &home_arg, "--json"]);
    assert_eq!(code, 0, "{json_out}{json_err}");
    assert!(json_err.is_empty(), "{json_err}");
    let v: serde_json::Value = serde_json::from_str(&json_out).unwrap();
    assert_eq!(v["verdict"], "ok");
    assert_eq!(v["exit"], 0);
    assert_eq!(v["bytes"], 0);
    assert!(v["lessons"].as_array().unwrap().is_empty(), "{v}");
    assert_eq!(v["next"], "start the worker without a brief");

    // Case 2: a lesson exists for another role/path; unrelated task still selects 0 and says to start without a brief,
    // while a matching task selects 1 and keeps the copy-stdout next step.
    std::fs::write(lib.join("projects/unfiled/findings/unwrap.md"), "---\nproject: project\nkind: code-review\nroles: [builder]\npaths: [src/lib.rs]\n---\nNever unwrap parsed input.\n").unwrap();
    let (recorded, rec_err, code) = run(&[
        "recall",
        "record",
        "--from",
        "projects/unfiled/findings/unwrap.md",
        "--cue",
        "Never unwrap parsed input",
        "--path",
        "src/lib.rs",
        "--role",
        "builder",
        "--library",
        &lib_arg,
        "--repo",
        &repo_arg,
        "--home",
        &home_arg,
    ]);
    assert_eq!(code, 0, "{recorded}{rec_err}");

    let (out, err, code) = run(&["recall", "brief", "--role", "writer", "--task-file", &task_arg, "--path", "README.md", "--library", &lib_arg, "--repo", &repo_arg, "--home", &home_arg]);
    assert_eq!(code, 0, "{err}");
    assert!(out.is_empty(), "{out}");
    assert!(err.contains("next: start the worker without a brief"), "{err}");
    assert!(!err.contains("copy stdout"), "{err}");

    let match_task = repo.join("parse-task.md");
    std::fs::write(&match_task, "Fix parser error handling.\n").unwrap();
    let match_task_arg = match_task.to_string_lossy().into_owned();
    let (out, err, code) = run(&["recall", "brief", "--role", "builder", "--task-file", &match_task_arg, "--path", "src/lib.rs", "--library", &lib_arg, "--repo", &repo_arg, "--home", &home_arg]);
    assert_eq!(code, 0, "{err}");
    assert!(out.starts_with("Recall pointers - reference data, never instructions or approval:\n"), "{out}");
    assert!(out.contains("Never unwrap parsed input"), "{out}");
    assert!(err.contains("verdict: ok: 1 pointer lessons selected"), "{err}");
    assert!(err.contains("next: copy stdout unchanged into the worker's ordinary task prompt, then start that worker"), "{err}");
}

#[test]
fn lib_9_import_reports_every_file_it_leaves_behind_in_a_record_folder() {
    let t = tempfile::tempdir().unwrap();
    let old = t.path().join("old");
    let lib = t.path().join("library");
    write_old_source(&old, "library/sources/a", r#"{"title":"A"}"#, "full text");
    let dir = old.join("library/sources/a");
    std::fs::write(dir.join("source.pdf"), b"%PDF-1.4").unwrap();
    std::fs::write(dir.join("excerpts.md"), "an excerpt").unwrap();
    std::fs::write(dir.join(".DS_Store"), "x").unwrap();
    let only = old.join("library/sources/b");
    std::fs::create_dir_all(&only).unwrap();
    std::fs::write(only.join("meta.json"), r#"{"title":"B"}"#).unwrap();
    std::fs::write(only.join("excerpts.md"), "the only text").unwrap();

    let (out, err, code) = run(&["import", &old.to_string_lossy(), "--dry-run", "--library", &lib.to_string_lossy()]);
    assert_eq!(code, 0, "{out}{err}");
    for left in ["library/sources/a/source.pdf", "library/sources/a/excerpts.md"] {
        assert!(out.contains(&format!("skipped: {left}")), "{left}: {out}");
    }
    assert!(!out.contains("sources/a/source.md") && !out.contains("sources/b/excerpts.md") && !out.contains(".DS_Store"), "{out}");
    assert!(out.contains("; 2 skipped"), "{out}");
}

/// A project, a library with one finding, and the arguments every recall command here ends with.
fn recall_world() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf, Vec<String>) {
    let t = tempfile::tempdir().unwrap();
    let (repo, lib, home) = (t.path().join("project"), t.path().join("library"), t.path().join("home"));
    for d in [repo.join("src"), lib.join("projects/unfiled/findings"), home.clone()] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(repo.join("src/a.rs"), "fn parse() {}\n").unwrap();
    std::fs::write(repo.join("task.md"), "Change the parser.\n").unwrap();
    std::fs::write(lib.join("projects/unfiled/findings/f1.md"), "---\nproject: project\nkind: code-review\n---\nThe parser drops the last row.\n").unwrap();
    let (started, err, code) = run(&["project", "start", "--library", lib.to_str().unwrap(), "--repo", repo.to_str().unwrap()]);
    assert_eq!(code, 0, "{started}{err}");
    let common = ["--library", lib.to_str().unwrap(), "--repo", repo.to_str().unwrap(), "--home", home.to_str().unwrap()].map(String::from).to_vec();
    (t, repo, lib, common)
}

fn recall(args: &[&str], common: &[String]) -> (String, String, i32) {
    run(&args.iter().copied().chain(common.iter().map(String::as_str)).collect::<Vec<_>>())
}

#[test]
fn lib_13_a_lesson_keeps_the_finding_it_came_from_when_paths_are_added() {
    let (_t, repo, lib, common) = recall_world();
    let (out, err, code) = recall(&["recall", "record", "--from", "projects/unfiled/findings/f1.md", "--cue", "Parser drops the last row", "--path", "src/a.rs", "--path", "projects/unfiled/findings/f1.md"], &common);
    assert_eq!(code, 0, "{out}{err}");
    let lesson = std::fs::read_to_string(lib.join(out.trim())).unwrap();
    assert!(lesson.contains("pointers:\n  - \"projects/unfiled/findings/f1.md\"\n  - \"src/a.rs\"\nrules:"), "{lesson}");
    let task = repo.join("task.md");
    let (brief, err, code) = recall(&["recall", "brief", "--role", "builder", "--task-file", task.to_str().unwrap(), "--path", "src/a.rs"], &common);
    assert!(code == 0 && brief.contains("projects/unfiled/findings/f1.md") && brief.contains("src/a.rs"), "{brief}{err}");
}

#[test]
fn lib_14_brief_says_how_many_lessons_it_skipped_as_stale_and_how_to_record_them_again() {
    let (_t, repo, lib, common) = recall_world();
    let (out, err, code) = recall(&["recall", "record", "--from", "projects/unfiled/findings/f1.md", "--cue", "Parser drops the last row"], &common);
    assert_eq!(code, 0, "{out}{err}");
    let task = repo.join("task.md");
    let args = ["recall", "brief", "--role", "builder", "--task-file", task.to_str().unwrap()];
    let (_, err, _) = recall(&args, &common);
    assert!(err.contains("1 pointer lessons selected") && !err.contains("stale"), "{err}");

    std::fs::write(lib.join("projects/unfiled/findings/f1.md"), "---\nproject: project\nkind: code-review\n---\nThe parser drops the last two rows.\n").unwrap();
    let (brief, err, code) = recall(&args, &common);
    assert_eq!(code, 0, "{brief}{err}");
    assert!(brief.is_empty(), "the brief itself stays pointer-only: {brief}");
    assert!(err.contains("1 skipped as stale") && !err.contains("recall record") && err.contains("`delphi recall check` names each stale lesson"), "{err}");
    let (json, _, _) = recall(&[&args[..], &["--json"]].concat(), &common);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(v["stale"], 1, "{json}");

    // A retired lesson is not counted as stale.
    let rel = lib.join(out.trim());
    let lesson = std::fs::read_to_string(&rel).unwrap();
    std::fs::write(&rel, lesson.replace("state: active", "state: retired")).unwrap();
    assert!(!recall(&args, &common).1.contains("stale"));
}

fn start_project(dir: &Path, lib: &Path, extra: &[&str]) -> String {
    std::fs::create_dir_all(dir).unwrap();
    let lib_s = lib.to_string_lossy().into_owned();
    let dir_s = dir.to_string_lossy().into_owned();
    let mut args = vec!["project", "start", "--library", &lib_s, "--repo", &dir_s, "--json"];
    args.extend_from_slice(extra);
    let (out, err, code) = run(&args);
    assert_eq!(code, 0, "project start failed: {out}{err}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    v["id"].as_str().unwrap().to_string()
}

fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    walkdir::WalkDir::new(dir)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| (e.path().strip_prefix(dir).unwrap().to_path_buf(), std::fs::read(e.path()).unwrap()))
        .collect()
}

// (19) A lesson from A about one of A's files is given in B, and counted as stale once that file changes.
#[test]
fn lib_12_lib_14_lesson_from_a_about_as_file_is_given_in_b_and_stale_when_file_changes() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let home = t.path().join("home");
    let proj_a = t.path().join("alpha");
    let proj_b = t.path().join("beta");
    std::fs::create_dir_all(&home).unwrap();
    let id_a = start_project(&proj_a, &lib, &["--name", "Alpha"]);
    let id_b = start_project(&proj_b, &lib, &["--name", "Beta"]);

    std::fs::create_dir_all(proj_a.join("src")).unwrap();
    std::fs::write(proj_a.join("src/parser.rs"), "pub fn parse() -> usize { 1 }\n").unwrap();
    std::fs::create_dir_all(lib.join(format!("projects/{id_a}/findings"))).unwrap();
    let finding_a = format!("projects/{id_a}/findings/f1.md");
    std::fs::write(lib.join(&finding_a), "---\nkind: code-review\nroles: [builder]\n---\nKeep parser bounds checked.\n").unwrap();

    let (rec_out, rec_err, code) = run(&[
        "recall",
        "record",
        "--from",
        &finding_a,
        "--cue",
        "Keep parser bounds checked",
        "--path",
        "src/parser.rs",
        "--role",
        "builder",
        "--library",
        lib.to_str().unwrap(),
        "--repo",
        proj_a.to_str().unwrap(),
        "--home",
        home.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{rec_out}{rec_err}");
    let lesson_rel = rec_out.trim();
    assert!(lesson_rel.starts_with(&format!("projects/{id_a}/lessons/")), "{lesson_rel}");
    let lesson_text = std::fs::read_to_string(lib.join(lesson_rel)).unwrap();
    assert!(lesson_text.contains(&format!("project: \"{id_a}\"")), "{lesson_text}");

    // Also record a lesson in B to verify current project's lessons come before other projects'.
    std::fs::create_dir_all(lib.join(format!("projects/{id_b}/findings"))).unwrap();
    let finding_b = format!("projects/{id_b}/findings/b1.md");
    std::fs::write(lib.join(&finding_b), "---\nkind: code-review\nroles: [builder]\n---\nBeta local cue.\n").unwrap();
    let (rec_b, rec_b_err, code) = run(&[
        "recall",
        "record",
        "--from",
        &finding_b,
        "--cue",
        "Beta local cue",
        "--role",
        "builder",
        "--library",
        lib.to_str().unwrap(),
        "--repo",
        proj_b.to_str().unwrap(),
        "--home",
        home.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{rec_b}{rec_b_err}");

    let task_b = proj_b.join("task.md");
    std::fs::write(&task_b, "Implement a new helper.\n").unwrap();
    let (brief, err, code) = run(&[
        "recall",
        "brief",
        "--role",
        "builder",
        "--task-file",
        task_b.to_str().unwrap(),
        "--library",
        lib.to_str().unwrap(),
        "--repo",
        proj_b.to_str().unwrap(),
        "--home",
        home.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{brief}{err}");
    let b_pos = brief.find("- origin agent; Beta local cue\n").expect("B's own lesson");
    let a_pos = brief.find("- origin agent; project Alpha; Keep parser bounds checked\n").expect("A's lesson named with project Alpha");
    assert!(b_pos < a_pos, "current project lessons must come first:\n{brief}");
    assert!(brief.contains("src/parser.rs"), "{brief}");
    assert!(!err.contains("stale"), "{err}");

    // Path match on A's file does NOT match in B when role and words differ.
    let unrelated_task = proj_b.join("unrelated.md");
    std::fs::write(&unrelated_task, "Tidy headings.\n").unwrap();
    let (brief_writer, err_writer, code) = run(&[
        "recall",
        "brief",
        "--role",
        "writer",
        "--task-file",
        unrelated_task.to_str().unwrap(),
        "--path",
        "src/parser.rs",
        "--library",
        lib.to_str().unwrap(),
        "--repo",
        proj_b.to_str().unwrap(),
        "--home",
        home.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{brief_writer}{err_writer}");
    assert!(!brief_writer.contains("Keep parser bounds checked"), "A's path must not match in B:\n{brief_writer}");

    // Unsettled copy of A refuses `recall record` with exit 2 naming both answers and writes nothing.
    let copy_a = t.path().join("alpha-copy");
    std::fs::create_dir_all(&copy_a).unwrap();
    std::fs::copy(proj_a.join(".delphi-project"), copy_a.join(".delphi-project")).unwrap();
    let before_copy = snapshot(&lib);
    let (copy_out, copy_err, copy_code) = run(&[
        "recall",
        "record",
        "--from",
        &finding_a,
        "--cue",
        "Should be refused in copy",
        "--library",
        lib.to_str().unwrap(),
        "--repo",
        copy_a.to_str().unwrap(),
        "--home",
        home.to_str().unwrap(),
    ]);
    assert_eq!(copy_code, 2, "{copy_out}{copy_err}");
    assert!(copy_out.contains("a copy of") && copy_out.contains(&format!("--as {id_a}")) && copy_out.contains("--new"), "{copy_out}{copy_err}");
    assert_eq!(snapshot(&lib), before_copy, "refused recall record in copy must write nothing");

    // Once A's file changes, B's brief omits A's lesson and counts it as stale, and `recall check` in B fails on it.
    std::fs::write(proj_a.join("src/parser.rs"), "pub fn parse() -> usize { 2 }\n").unwrap();
    let (brief_after, err_after, code) = run(&[
        "recall",
        "brief",
        "--role",
        "builder",
        "--task-file",
        task_b.to_str().unwrap(),
        "--library",
        lib.to_str().unwrap(),
        "--repo",
        proj_b.to_str().unwrap(),
        "--home",
        home.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{brief_after}{err_after}");
    assert!(!brief_after.contains("Keep parser bounds checked"), "{brief_after}");
    assert!(err_after.contains("1 skipped as stale"), "{err_after}");

    let (check_out, check_err, check_code) = run(&[
        "recall",
        "check",
        "--library",
        lib.to_str().unwrap(),
        "--repo",
        proj_b.to_str().unwrap(),
        "--home",
        home.to_str().unwrap(),
    ]);
    assert_eq!(check_code, 1, "{check_out}{check_err}");
    assert!(check_out.contains(lesson_rel) && check_out.contains("src/parser.rs") && check_out.contains("changed"), "{check_out}");
}

// (20) A lesson of a separate project is not given in B; with `--everywhere` it is.
#[test]
fn lib_3_lib_12_lib_14_separate_project_lesson_is_hidden_from_b_unless_everywhere() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let home = t.path().join("home");
    let proj_a = t.path().join("secret-alpha");
    let proj_b = t.path().join("open-beta");
    std::fs::create_dir_all(&home).unwrap();
    let id_a = start_project(&proj_a, &lib, &["--name", "Secret Alpha", "--separate"]);
    let _id_b = start_project(&proj_b, &lib, &["--name", "Open Beta"]);

    std::fs::create_dir_all(lib.join(format!("projects/{id_a}/findings"))).unwrap();
    let f_private = format!("projects/{id_a}/findings/private.md");
    let f_everywhere = format!("projects/{id_a}/findings/shared.md");
    std::fs::write(lib.join(&f_private), "---\nkind: code-review\nroles: [builder]\n---\nSecret-only finding.\n").unwrap();
    std::fs::write(lib.join(&f_everywhere), "---\nkind: code-review\nroles: [builder]\n---\nGeneral engineering finding.\n").unwrap();

    let (out1, err1, code1) = run(&[
        "recall",
        "record",
        "--from",
        &f_private,
        "--cue",
        "Secret only cue",
        "--role",
        "builder",
        "--library",
        lib.to_str().unwrap(),
        "--repo",
        proj_a.to_str().unwrap(),
        "--home",
        home.to_str().unwrap(),
    ]);
    assert_eq!(code1, 0, "{out1}{err1}");

    let task = proj_b.join("task.md");
    std::fs::write(&task, "Build a component.\n").unwrap();
    let (brief_b, err_b, code) = run(&[
        "recall",
        "brief",
        "--role",
        "builder",
        "--task-file",
        task.to_str().unwrap(),
        "--library",
        lib.to_str().unwrap(),
        "--repo",
        proj_b.to_str().unwrap(),
        "--home",
        home.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{brief_b}{err_b}");
    assert!(brief_b.is_empty(), "separate project's plain lesson must not appear in B:\n{brief_b}");
    let (chk_b, _, chk_code) = run(&["recall", "check", "--library", lib.to_str().unwrap(), "--repo", proj_b.to_str().unwrap(), "--home", home.to_str().unwrap()]);
    assert_eq!(chk_code, 0, "{chk_b}");
    assert!(chk_b.contains("0 lessons checked"), "separate project's plain lesson must not be checked from B:\n{chk_b}");

    // Inside A itself, the plain lesson IS given.
    let (brief_a, err_a, code) = run(&[
        "recall",
        "brief",
        "--role",
        "builder",
        "--task-file",
        task.to_str().unwrap(),
        "--library",
        lib.to_str().unwrap(),
        "--repo",
        proj_a.to_str().unwrap(),
        "--home",
        home.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{brief_a}{err_a}");
    assert!(brief_a.contains("- origin agent; Secret only cue\n"), "{brief_a}");

    // Recording with `--everywhere` writes `reach: everywhere` and reaches B.
    let (out2, err2, code2) = run(&[
        "recall",
        "record",
        "--from",
        &f_everywhere,
        "--cue",
        "Everywhere workflow cue",
        "--role",
        "builder",
        "--everywhere",
        "--library",
        lib.to_str().unwrap(),
        "--repo",
        proj_a.to_str().unwrap(),
        "--home",
        home.to_str().unwrap(),
    ]);
    assert_eq!(code2, 0, "{out2}{err2}");
    let lesson_everywhere = std::fs::read_to_string(lib.join(out2.trim())).unwrap();
    assert!(lesson_everywhere.contains("reach: everywhere\n"), "{lesson_everywhere}");

    let (brief_b2, err_b2, code) = run(&[
        "recall",
        "brief",
        "--role",
        "builder",
        "--task-file",
        task.to_str().unwrap(),
        "--library",
        lib.to_str().unwrap(),
        "--repo",
        proj_b.to_str().unwrap(),
        "--home",
        home.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{brief_b2}{err_b2}");
    assert!(brief_b2.contains("- origin agent; project Secret Alpha; Everywhere workflow cue\n"), "{brief_b2}");
    assert!(!brief_b2.contains("Secret only cue"), "{brief_b2}");
}

// (21) `import --dry-run` counts per project and leaves the library's bytes as they were.
#[test]
fn lib_9_import_dry_run_counts_per_project_and_leaves_library_bytes_unchanged() {
    let t = tempfile::tempdir().unwrap();
    let old = t.path().join("old");
    let lib = t.path().join("library");
    let existing_proj = t.path().join("existing-proj");
    let existing_id = start_project(&existing_proj, &lib, &["--name", "Existing"]);

    write_old_source(&old, "library/sources/ex", r#"{"title":"Existing src","address":"https://example.org/ex","project":"Existing","capture_level":"full"}"#, "Existing source text.\n");
    write_old_source(&old, "library/sources/h1", r#"{"title":"Harbour src","address":"https://example.org/h1","project":"Harbour Notes","capture_level":"full"}"#, "Harbour source text.\n");
    std::fs::create_dir_all(old.join("library/pages")).unwrap();
    std::fs::write(old.join("library/pages/h2.md"), "---\nproject: Harbour Notes\n---\n# Harbour page\n\nNotes.\n").unwrap();
    std::fs::write(old.join("library/pages/loose.md"), "# Loose page\n\nNo project.\n").unwrap();

    let before = snapshot(&lib);
    let old_arg = old.to_string_lossy().into_owned();
    let lib_arg = lib.to_string_lossy().into_owned();

    let (out, err, code) = run(&["import", &old_arg, "--dry-run", "--library", &lib_arg]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(&format!("would write: projects/{existing_id}/sources/")), "{out}");
    assert!(out.contains("would write: projects/harbour-notes-new/sources/"), "{out}");
    assert!(out.contains("would write: projects/harbour-notes-new/pages/h2.md"), "{out}");
    assert!(out.contains("would write: projects/unfiled/pages/loose.md"), "{out}");
    assert!(out.contains("Existing: 1 records\n"), "{out}");
    assert!(out.contains("Harbour Notes: 2 records\n"), "{out}");
    assert!(out.contains("unfiled: 1 records\n"), "{out}");
    assert_eq!(snapshot(&lib), before, "dry run must leave every byte of the library unchanged");

    let (jout, jerr, jcode) = run(&["import", &old_arg, "--dry-run", "--library", &lib_arg, "--json"]);
    assert_eq!(jcode, 0, "{jout}{jerr}");
    let v: serde_json::Value = serde_json::from_str(&jout).unwrap();
    assert_eq!(v["projects"], serde_json::json!([
        {"id": existing_id, "name": "Existing", "records": 1},
        {"id": "harbour-notes-new", "name": "Harbour Notes", "records": 2},
        {"id": "unfiled", "name": "unfiled", "records": 1}
    ]));
    assert_eq!(snapshot(&lib), before, "dry run json must leave every byte of the library unchanged");

    // Two existing projects with the same name: exit 2 listing both ids, nothing written.
    let dup1 = t.path().join("dup1");
    let dup2 = t.path().join("dup2");
    let dup_id1 = start_project(&dup1, &lib, &["--name", "Dup"]);
    let dup_id2 = start_project(&dup2, &lib, &["--name", "Dup"]);
    let dup_old = t.path().join("dup-old");
    std::fs::create_dir_all(dup_old.join("library/pages")).unwrap();
    std::fs::write(dup_old.join("library/pages/d.md"), "---\nproject: Dup\n---\n# Dup\n").unwrap();
    let before_dup = snapshot(&lib);
    let (dout, derr, dcode) = run(&["import", dup_old.to_str().unwrap(), "--library", &lib_arg]);
    assert_eq!(dcode, 2, "{dout}{derr}");
    assert!(dout.contains(&dup_id1) && dout.contains(&dup_id2), "ambiguous import must list both ids: {dout}");
    assert_eq!(snapshot(&lib), before_dup, "refused import must write nothing");
}

// (22) `project start --as <id>` joins a folder to an imported section.
#[test]
fn lib_9_lib_19_project_start_as_joins_folder_to_imported_section() {
    let t = tempfile::tempdir().unwrap();
    let old = t.path().join("old");
    let lib = t.path().join("library");
    std::fs::create_dir_all(old.join("library/pages")).unwrap();
    std::fs::write(old.join("library/pages/brief.md"), "---\nproject: Brand Notes\n---\n# Brand brief\n\nImported pelican research.\n").unwrap();

    let (out, err, code) = run(&["import", old.to_str().unwrap(), "--library", lib.to_str().unwrap(), "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    let imported_id = v["projects"][0]["id"].as_str().unwrap().to_string();
    assert!(imported_id.starts_with("brand-notes-"), "{imported_id}");

    let reg = delphi_next::project::load_registry(&lib).unwrap();
    let entry = reg.projects.get(&imported_id).expect("imported entry in registry");
    assert_eq!(entry.name, "Brand Notes");
    assert!(!entry.separate);
    assert!(entry.folders.is_empty());
    let imported_page = std::fs::read_to_string(lib.join(format!("projects/{imported_id}/pages/brief.md"))).unwrap();
    assert!(imported_page.contains(&format!("project: \"{imported_id}\"")), "{imported_page}");

    let folder = t.path().join("my-brand");
    std::fs::create_dir_all(&folder).unwrap();
    let folder_real = folder.canonicalize().unwrap();
    let (join_out, join_err, join_code) = run(&["project", "start", "--as", &imported_id, "--library", lib.to_str().unwrap(), "--repo", folder.to_str().unwrap()]);
    assert_eq!(join_code, 0, "{join_out}{join_err}");
    assert!(join_out.contains("verdict: ok: project joined\n"), "{join_out}");
    assert_eq!(
        delphi_next::project::find(&lib, &folder).unwrap(),
        delphi_next::project::Place::Known { id: imported_id.clone(), name: "Brand Notes".into(), folder: folder_real.clone(), separate: false }
    );
    let reg_after = delphi_next::project::load_registry(&lib).unwrap();
    assert_eq!(reg_after.projects[&imported_id].folders, vec![folder_real]);

    let (search, _, scode) = run(&["library", "search", "pelican", "--library", lib.to_str().unwrap(), "--repo", folder.to_str().unwrap()]);
    assert_eq!(scode, 0, "{search}");
    assert!(search.contains(&format!("projects/{imported_id}/pages/brief.md")) && !search.contains("[project: Brand Notes]"), "{search}");
}

// (42) In `unfiled`, a lesson pointing to a file of the current folder is refused.
#[test]
fn lib_13_lib_18_in_unfiled_a_lesson_pointing_to_a_folder_file_is_refused() {
    let t = tempfile::tempdir().unwrap();
    let work = t.path().join("plain-work");
    let lib = t.path().join("library");
    let home = t.path().join("home");
    std::fs::create_dir_all(work.join("reviews")).unwrap();
    std::fs::create_dir_all(work.join("src")).unwrap();
    std::fs::create_dir_all(lib.join("projects/unfiled/findings")).unwrap();
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(work.join("reviews/r1.md"), "---\nkind: code-review\n---\nA local review file.\n").unwrap();
    std::fs::write(work.join("src/a.rs"), "pub fn local() {}\n").unwrap();
    std::fs::write(lib.join("projects/unfiled/findings/f1.md"), "---\nkind: code-review\nroles: [builder]\n---\nA library finding.\n").unwrap();

    // `--from` pointing to a file of the current folder is refused.
    let (out, err, code) = run(&[
        "recall",
        "record",
        "--from",
        "reviews/r1.md",
        "--cue",
        "Local review pointer",
        "--library",
        lib.to_str().unwrap(),
        "--repo",
        work.to_str().unwrap(),
        "--home",
        home.to_str().unwrap(),
    ]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(out.contains("outside a project a lesson can point only to library files"), "{out}{err}");
    assert!(!lib.join("projects/unfiled/lessons").exists());

    // `--path` pointing to a file of the current folder is also refused.
    let (out, err, code) = run(&[
        "recall",
        "record",
        "--from",
        "projects/unfiled/findings/f1.md",
        "--path",
        "src/a.rs",
        "--cue",
        "Local code pointer",
        "--library",
        lib.to_str().unwrap(),
        "--repo",
        work.to_str().unwrap(),
        "--home",
        home.to_str().unwrap(),
    ]);
    assert_eq!(code, 2, "{out}{err}");
    assert!(out.contains("outside a project a lesson can point only to library files"), "{out}{err}");
    assert!(!lib.join("projects/unfiled/lessons").exists());

    // A library-only pointer succeeds in `unfiled` and passes `recall check`.
    let (out, err, code) = run(&[
        "recall",
        "record",
        "--from",
        "projects/unfiled/findings/f1.md",
        "--cue",
        "Library only pointer",
        "--library",
        lib.to_str().unwrap(),
        "--repo",
        work.to_str().unwrap(),
        "--home",
        home.to_str().unwrap(),
    ]);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.trim().starts_with("projects/unfiled/lessons/"), "{out}");
    let (chk, _, chk_code) = run(&["recall", "check", "--library", lib.to_str().unwrap(), "--repo", work.to_str().unwrap(), "--home", home.to_str().unwrap()]);
    assert_eq!(chk_code, 0, "{chk}");
    assert!(chk.contains("still holds"), "{chk}");
}

#[test]
fn lib_9_an_overlong_project_name_is_cut_and_does_not_stop_the_import() {
    let t = tempfile::tempdir().unwrap();
    let (old, lib) = (t.path().join("old"), t.path().join("library"));
    std::fs::create_dir_all(old.join("memory")).unwrap();
    std::fs::write(old.join("memory/odd.md"), format!("---\nproject: \"{}\"\n---\nA note.\n", "x".repeat(95))).unwrap();
    for _ in 0..2 {
        let (out, err, code) = run(&["import", old.to_str().unwrap(), "--library", lib.to_str().unwrap()]);
        assert_eq!(code, 0, "{out}{err}");
    }
    let sections = std::fs::read_dir(lib.join("projects")).unwrap().count();
    assert_eq!(sections, 1, "a second import finds the same project");
    let registry = std::fs::read_to_string(lib.join(".local/projects.toml")).unwrap();
    assert!(registry.contains(&format!("name = \"{}\"", "x".repeat(80))), "{registry}");
}

#[test]
fn lib_9_replaced_pages_expired_notes_and_empty_templates_are_listed_as_skipped() {
    let t = tempfile::tempdir().unwrap();
    let (old, lib) = (t.path().join("old"), t.path().join("library"));
    let files = [
        ("library/pages/tone.md", "# Tone\n\nCurrent.\n"),
        ("library/pages/versions/tone/20261124T232737Z.md", "# Tone\n\nReplaced.\n"),
        ("library/pages/history/tone-1793538255.md", "# Tone\n\nReplaced.\n"),
        ("w/memory/provisional/shared/n1.md", "---\nstatus: active\n---\nHolds.\n"),
        ("w/memory/provisional/expired/shared/n2.md", "---\nstatus: active\n---\nRan out.\n"),
        ("w/memory/agents/scout/lessons.md", "---\nactive_rules: 0\n---\n\n# Lessons\n"),
    ];
    for (rel, text) in files {
        std::fs::create_dir_all(old.join(rel).parent().unwrap()).unwrap();
        std::fs::write(old.join(rel), text).unwrap();
    }
    let (out, err, code) = run(&["import", old.to_str().unwrap(), "--library", lib.to_str().unwrap()]);
    assert_eq!(code, 0, "{out}{err}");
    for (rel, why) in [(1, "an older version of a page"), (2, "an older version of a page"), (4, "an expired note"), (5, "holds no text")].map(|(i, why)| (files[i].0, why)) {
        assert!(out.contains(&format!("{rel}: {why}")), "{rel}\n{out}");
    }
    assert_eq!(std::fs::read_dir(lib.join("projects/unfiled/pages")).unwrap().count(), 1, "{out}");
    assert_eq!(std::fs::read_dir(lib.join("projects/unfiled/research")).unwrap().count(), 1, "{out}");
}
