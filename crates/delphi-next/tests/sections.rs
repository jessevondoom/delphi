//! Contract tests for project sections, visibility, separate projects and section-aware capture/ask/check/search/health
//! (LIB-2, LIB-3, LIB-5, LIB-6, LIB-8, LIB-16, LIB-18, LIB-19, GUARD-4, CAP-2, READ-7).

use std::collections::BTreeMap;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[path = "fixtures/ask/stand_in.rs"]
mod stand_in;

const ARTICLE_A: &str = "# The estuary tide\n\nThe tide in the estuary turns later than on the open coast. Engineers who measured it at the harbour wall found a lag of about 62 minutes in 2004.\n\nThe lag grows in spring, when the river runs high and the channel holds more water.\n";
const ARTICLE_B: &str = "# The estuary tide (revised)\n\nThe tide in the estuary turns later than on the open coast. Surveyors at the north pier recorded a lag of about 84 minutes in 2019.\n\nThe lag shrinks in autumn, when river discharge falls after dry summer months.\n";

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

fn run_hook(home: &Path, args: &[&str], stdin: &str) -> (String, String, i32) {
    let mut child = bin()
        .env("DELPHI_NEXT_HOME", home)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn delphi");
    child.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let o = child.wait_with_output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
}

fn arg(p: &Path) -> String {
    p.to_string_lossy().into_owned()
}

fn start_project(dir: &Path, lib: &Path, extra: &[&str]) -> String {
    std::fs::create_dir_all(dir).unwrap();
    let lib_s = arg(lib);
    let mut args = vec!["project", "start", "--library", &lib_s, "--json"];
    args.extend_from_slice(extra);
    let (out, err, code) = run_in(dir, &args);
    assert_eq!(code, 0, "project start failed: stdout={out} stderr={err}");
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    v["id"].as_str().unwrap().to_string()
}

fn git(repo: &Path, args: &[&str]) {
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

fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    walkdir::WalkDir::new(dir)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| (e.path().strip_prefix(dir).unwrap().to_path_buf(), std::fs::read(e.path()).unwrap()))
        .collect()
}

// (12) With no project, a capture lands in `unfiled` and a search from a project finds it.
#[test]
fn lib_3_lib_5_lib_18_capture_without_project_lands_in_unfiled_and_search_from_project_finds_it() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let plain = t.path().join("plain");
    let proj_a = t.path().join("alpha");
    std::fs::create_dir_all(&plain).unwrap();
    let _id_a = start_project(&proj_a, &lib, &["--name", "Alpha"]);

    let src_file = t.path().join("unfiled-note.md");
    std::fs::write(&src_file, ARTICLE_A).unwrap();
    let (out, err, code) = run_in(&plain, &["capture", &arg(&src_file), "--address", "https://example.org/unfiled-tide", "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{out}{err}");
    let id = out.lines().find_map(|l| l.strip_prefix("source: s-")).unwrap();
    let rec_path = lib.join(format!("projects/unfiled/sources/{id}.md"));
    assert!(rec_path.is_file(), "capture without project must land in projects/unfiled/sources/: {out}");
    let rec = std::fs::read_to_string(&rec_path).unwrap();
    assert!(rec.contains("project: \"unfiled\""), "{rec}");

    let (search, _, code) = run_in(&proj_a, &["library", "search", "harbour", "wall", "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{search}");
    assert!(search.contains(&format!("[project: unfiled] projects/unfiled/sources/{id}.md")), "{search}");

    let (jout, _, jcode) = run_in(&proj_a, &["library", "search", "harbour", "wall", "--library", &arg(&lib), "--json"]);
    assert_eq!(jcode, 0, "{jout}");
    let v: serde_json::Value = serde_json::from_str(&jout).unwrap();
    assert_eq!(v["hits"][0]["project"], "unfiled", "{jout}");
}

// (13) A search in B names A for A's record, and `--project` resolves id/name and refuses ambiguous names.
#[test]
fn lib_3_lib_5_search_in_b_names_a_for_as_record_and_resolves_project_filter() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj_a = t.path().join("project-a");
    let proj_b = t.path().join("project-b");
    let id_a = start_project(&proj_a, &lib, &["--name", "Alpha"]);
    let id_b = start_project(&proj_b, &lib, &["--name", "Beta"]);

    let page_a = lib.join(format!("projects/{id_a}/pages/estuary.md"));
    std::fs::create_dir_all(page_a.parent().unwrap()).unwrap();
    std::fs::write(&page_a, "# Alpha estuary\n\nUnique albatross measurement in alpha.\n").unwrap();

    let page_b = lib.join(format!("projects/{id_b}/pages/local.md"));
    std::fs::create_dir_all(page_b.parent().unwrap()).unwrap();
    std::fs::write(&page_b, "# Beta estuary\n\nUnique albatross measurement in beta.\n").unwrap();

    // Searching in B names Alpha for A's record, and does not tag B's own record.
    let (out, _, code) = run_in(&proj_b, &["library", "search", "albatross", "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(&format!("[project: Alpha] projects/{id_a}/pages/estuary.md")), "{out}");
    assert!(out.contains(&format!("projects/{id_b}/pages/local.md")) && !out.contains("[project: Beta]"), "{out}");

    // JSON includes `project` (the section id).
    let (jout, _, jcode) = run_in(&proj_b, &["library", "search", "albatross", "--library", &arg(&lib), "--json"]);
    assert_eq!(jcode, 0, "{jout}");
    let v: serde_json::Value = serde_json::from_str(&jout).unwrap();
    let hits = v["hits"].as_array().unwrap();
    assert_eq!(hits.len(), 2, "{jout}");
    assert!(hits.iter().any(|h| h["project"] == id_a && h["path"] == format!("projects/{id_a}/pages/estuary.md")), "{jout}");
    assert!(hits.iter().any(|h| h["project"] == id_b && h["path"] == format!("projects/{id_b}/pages/local.md")), "{jout}");

    // `--project` accepts either name or id.
    for filter in ["Alpha", id_a.as_str()] {
        let (out, _, code) = run_in(&proj_b, &["library", "search", "albatross", "--project", filter, "--library", &arg(&lib)]);
        assert_eq!(code, 0, "{filter}: {out}");
        assert!(out.contains(&format!("projects/{id_a}/pages/estuary.md")) && !out.contains(&id_b), "{filter}: {out}");
    }

    // Two projects sharing the same name: `--project <name>` exits 2 listing both ids.
    let proj_a2 = t.path().join("project-a2");
    let id_a2 = start_project(&proj_a2, &lib, &["--name", "Alpha"]);
    let (out, _, code) = run_in(&proj_b, &["library", "search", "albatross", "--project", "Alpha", "--library", &arg(&lib)]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains(&id_a) && out.contains(&id_a2), "ambiguous name must list both ids: {out}");
    let (hout, _, hcode) = run_in(&proj_b, &["library", "health", "--project", "Alpha", "--library", &arg(&lib)]);
    assert_eq!(hcode, 2, "{hout}");
    assert!(hout.contains(&id_a) && hout.contains(&id_a2), "health ambiguous name must list both ids: {hout}");
}

// (14) With A separate, B's search, health and `check` do not see it and print `left out: 1 separate`; A's own folder does.
#[test]
fn lib_3_lib_5_lib_16_separate_project_is_hidden_from_b_and_visible_in_a() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj_a = t.path().join("secret-a");
    let proj_b = t.path().join("open-b");
    let id_a = start_project(&proj_a, &lib, &["--name", "Secret Alpha", "--separate"]);
    let id_b = start_project(&proj_b, &lib, &["--name", "Open Beta"]);

    let src_file = t.path().join("secret-source.md");
    std::fs::write(&src_file, ARTICLE_A).unwrap();
    let (cap_out, _, cap_code) = run_in(&proj_a, &["capture", &arg(&src_file), "--address", "https://example.org/secret-a", "--library", &arg(&lib)]);
    assert_eq!(cap_code, 0, "{cap_out}");
    let src_id = cap_out.lines().find_map(|l| l.strip_prefix("source: s-")).unwrap().to_string();

    let page_a = lib.join(format!("projects/{id_a}/pages/classified.md"));
    std::fs::create_dir_all(page_a.parent().unwrap()).unwrap();
    std::fs::write(&page_a, format!("# Classified\n\nEngineers \"found a lag of about 62 minutes\" [s-{src_id}].\n")).unwrap();
    let unquoted_a = lib.join(format!("projects/{id_a}/claims/unquoted.md"));
    std::fs::create_dir_all(unquoted_a.parent().unwrap()).unwrap();
    std::fs::write(&unquoted_a, format!("---\nstatement: Secret unquoted claim.\nsources: [{src_id}]\n---\n")).unwrap();

    // From B: search does not see A and prints `left out: 1 separate`.
    let (out, _, code) = run_in(&proj_b, &["library", "search", "Classified", "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains(&id_a) && out.contains("verdict: ok: 0 files match"), "{out}");
    assert!(out.contains("left out: 1 separate\n"), "{out}");

    // From B: naming A with `--project` gives 0 hits and prints `left out: 1 separate`.
    for filter in ["Secret Alpha", id_a.as_str()] {
        let (out, _, code) = run_in(&proj_b, &["library", "search", "Classified", "--project", filter, "--library", &arg(&lib)]);
        assert_eq!(code, 0, "{filter}: {out}");
        assert!(out.contains("0 files match") && out.contains("left out: 1 separate\n"), "{filter}: {out}");
    }

    // From B: health does not see A's unquoted claim and prints `left out: 1 separate`.
    let (hout, _, hcode) = run_in(&proj_b, &["library", "health", "--library", &arg(&lib)]);
    assert_eq!(hcode, 0, "{hout}");
    assert!(!hout.contains(&id_a) && hout.contains("0 health issues") && hout.contains("left out: 1 separate\n"), "{hout}");

    // From B: check on a file in A's separate section exits 2 naming A and saying to run check from its folder.
    let (cout, _, ccode) = run_in(&proj_b, &["check", &arg(&page_a), "--library", &arg(&lib)]);
    assert_eq!(ccode, 2, "{cout}");
    assert!(cout.contains("project \"Secret Alpha\" is separate"), "{cout}");
    assert!(cout.contains("next: run check from its folder"), "{cout}");

    // From B: a page in B citing A's source does NOT see A's source and prints `left out: 1 separate`.
    let page_b = lib.join(format!("projects/{id_b}/pages/cross.md"));
    std::fs::create_dir_all(page_b.parent().unwrap()).unwrap();
    std::fs::write(&page_b, format!("# Cross\n\nEngineers \"found a lag of about 62 minutes\" [s-{src_id}].\n")).unwrap();
    let (cout, _, ccode) = run_in(&proj_b, &["check", &arg(&page_b), "--library", &arg(&lib)]);
    assert_eq!(ccode, 1, "{cout}");
    assert!(cout.contains("CHK-3 failed") && cout.contains("names no source") && cout.contains("left out: 1 separate\n"), "{cout}");

    // From A's own folder: search, health and check all see A and print no `left out`.
    let (out, _, code) = run_in(&proj_a, &["library", "search", "Classified", "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains(&format!("projects/{id_a}/pages/classified.md")) && !out.contains("left out:"), "{out}");

    let (hout, _, hcode) = run_in(&proj_a, &["library", "health", "--library", &arg(&lib)]);
    assert_eq!(hcode, 0, "{hout}");
    assert!(hout.contains(&format!("projects/{id_a}/claims/unquoted.md")) && !hout.contains("left out:"), "{hout}");

    let (cout, _, ccode) = run_in(&proj_a, &["check", &arg(&page_a), "--library", &arg(&lib)]);
    assert_eq!(ccode, 0, "{cout}");
    assert!(cout.contains("CHK-2 checked") && !cout.contains("left out:"), "{cout}");
}

// (15) One address in two projects: one id, two records, one captured text, and health does not call them duplicates.
#[test]
fn lib_6_lib_8_lib_16_one_address_in_two_projects_has_one_id_two_records_one_capture() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj_a = t.path().join("proj-a");
    let proj_b = t.path().join("proj-b");
    let id_a = start_project(&proj_a, &lib, &["--name", "Project A"]);
    let id_b = start_project(&proj_b, &lib, &["--name", "Project B"]);

    let file = t.path().join("shared.md");
    std::fs::write(&file, ARTICLE_A).unwrap();
    let addr = "https://example.org/shared-tides";

    let (out_a, _, code_a) = run_in(&proj_a, &["capture", &arg(&file), "--address", addr, "--library", &arg(&lib), "--json"]);
    let (out_b, _, code_b) = run_in(&proj_b, &["capture", &arg(&file), "--address", addr, "--library", &arg(&lib), "--json"]);
    assert_eq!((code_a, code_b), (0, 0), "{out_a}\n{out_b}");
    let va: serde_json::Value = serde_json::from_str(&out_a).unwrap();
    let vb: serde_json::Value = serde_json::from_str(&out_b).unwrap();
    assert_eq!(va["id"], vb["id"], "same address must give same id");
    assert_eq!(va["sha256"], vb["sha256"], "same text must share one capture hash");
    let src_id = va["id"].as_str().unwrap();
    assert_eq!(va["record"], format!("projects/{id_a}/sources/{src_id}.md"));
    assert_eq!(vb["record"], format!("projects/{id_b}/sources/{src_id}.md"));
    assert!(lib.join(va["record"].as_str().unwrap()).is_file());
    assert!(lib.join(vb["record"].as_str().unwrap()).is_file());
    let captures: Vec<_> = std::fs::read_dir(lib.join(".captures")).unwrap().flatten().collect();
    assert_eq!(captures.len(), 1, "one captured text file shared by both projects");

    // `library health` looks for duplicate sources only within one section.
    let (hout, _, hcode) = run_in(&proj_a, &["library", "health", "--library", &arg(&lib), "--json"]);
    assert_eq!(hcode, 0, "{hout}");
    let hv: serde_json::Value = serde_json::from_str(&hout).unwrap();
    assert!(hv["duplicate_sources"].as_array().unwrap().is_empty(), "same address in different projects is not a duplicate: {hout}");
}

// (16) A page in B citing a source only in A passes `check`.
#[test]
fn lib_8_chk_2_page_in_b_citing_source_only_in_a_passes_check() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj_a = t.path().join("proj-a");
    let proj_b = t.path().join("proj-b");
    let _id_a = start_project(&proj_a, &lib, &["--name", "Project A"]);
    let id_b = start_project(&proj_b, &lib, &["--name", "Project B"]);

    let file = t.path().join("a-only.md");
    std::fs::write(&file, ARTICLE_A).unwrap();
    let (cap_out, _, cap_code) = run_in(&proj_a, &["capture", &arg(&file), "--address", "https://example.org/a-only", "--library", &arg(&lib)]);
    assert_eq!(cap_code, 0, "{cap_out}");
    let src_id = cap_out.lines().find_map(|l| l.strip_prefix("source: s-")).unwrap();

    let page_b = lib.join(format!("projects/{id_b}/pages/ref.md"));
    std::fs::create_dir_all(page_b.parent().unwrap()).unwrap();
    std::fs::write(&page_b, format!("# Ref\n\nEngineers \"found a lag of about 62 minutes\" [s-{src_id}].\n")).unwrap();

    let (out, _, code) = run_in(&proj_b, &["check", &arg(&page_b), "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("CHK-2 checked"), "{out}");
}

// (17) In a copy, search works and `capture` (and capture hook) exits 2 / reports unsettled naming both answers.
#[test]
fn lib_19_in_a_copy_search_works_and_writers_refuse_naming_both_answers() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let home = t.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("config.toml"), format!("library = \"{}\"\n", lib.display())).unwrap();

    let orig = t.path().join("orig");
    let copy = t.path().join("copy");
    let id = start_project(&orig, &lib, &["--name", "Orig"]);
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::copy(orig.join(".delphi-project"), copy.join(".delphi-project")).unwrap();

    let page_orig = lib.join(format!("projects/{id}/pages/note.md"));
    std::fs::create_dir_all(page_orig.parent().unwrap()).unwrap();
    std::fs::write(&page_orig, "# Orig note\n\nUnique pelicans observed.\n").unwrap();

    // Search works in the copy and reads the original's section.
    let (sout, _, scode) = run_in(&copy, &["library", "search", "pelicans", "--library", &arg(&lib)]);
    assert_eq!(scode, 0, "{sout}");
    assert!(sout.contains(&format!("projects/{id}/pages/note.md")), "{sout}");

    // `capture` exits 2 naming both answers (`--as <id>` and `--new`) and writes nothing.
    let outside = t.path().join("outside.md");
    std::fs::write(&outside, ARTICLE_A).unwrap();
    let before = snapshot(&lib);
    let (cout, _, ccode) = run_in(&copy, &["capture", &arg(&outside), "--address", "https://example.org/copy-refused", "--library", &arg(&lib)]);
    assert_eq!(ccode, 2, "{cout}");
    assert!(cout.contains("a copy of") && cout.contains("nothing is saved until this is settled"), "{cout}");
    assert!(cout.contains(&format!("delphi project start --as {id}")), "{cout}");
    assert!(cout.contains("delphi project start --new"), "{cout}");
    assert_eq!(snapshot(&lib), before, "refused capture in copy must write nothing");

    // Capture hook adds `S` and `next` as context and writes nothing.
    let hook_input = serde_json::json!({
        "tool_name": "Read",
        "cwd": copy,
        "tool_input": {"file_path": outside},
        "tool_response": {}
    });
    let (hout, _, hcode) = run_hook(&home, &["capture", "--hook", "post-tool", "--host", "claude-code"], &hook_input.to_string());
    assert_eq!(hcode, 0, "{hout}");
    let hv: serde_json::Value = serde_json::from_str(hout.trim()).unwrap();
    let ctx = hv["hookSpecificOutput"]["additionalContext"].as_str().unwrap();
    assert!(ctx.contains("a copy of") && ctx.contains(&format!("--as {id}")) && ctx.contains("--new"), "{ctx}");
    assert_eq!(snapshot(&lib), before, "capture hook in copy must write nothing");
}

// (18) A flat library is refused and unchanged.
#[test]
fn lib_2_flat_library_is_refused_and_unchanged() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    for d in ["sources", "claims", "findings"] {
        std::fs::create_dir_all(lib.join(d)).unwrap();
    }
    std::fs::write(lib.join("sources/s1.md"), "---\ntitle: Flat source\n---\n").unwrap();
    std::fs::write(lib.join("claims/c1.md"), "---\nstatement: Flat claim.\nsources: [s1]\n---\n").unwrap();
    let before = snapshot(&lib);

    let (out, _, code) = run_in(t.path(), &["library", "search", "Flat", "--library", &arg(&lib)]);
    assert_eq!(code, 2, "{out}");
    assert!(
        out.contains(&format!("{} keeps records at its root (sources, claims, findings): move them into projects/unfiled/ (nothing was changed)", lib.display())),
        "{out}"
    );
    assert_eq!(snapshot(&lib), before, "flat library must be untouched");
}

// (40) From B, A's claim is judged against A's own capture when B holds a different text of the same address.
#[test]
fn lib_8_chk_2_from_b_as_claim_is_judged_against_as_own_capture() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj_a = t.path().join("proj-a");
    let proj_b = t.path().join("proj-b");
    let id_a = start_project(&proj_a, &lib, &["--name", "Project A"]);
    let _id_b = start_project(&proj_b, &lib, &["--name", "Project B"]);

    let addr = "https://example.org/evolving-tide";
    let file_a = t.path().join("v1.md");
    let file_b = t.path().join("v2.md");
    std::fs::write(&file_a, ARTICLE_A).unwrap();
    std::fs::write(&file_b, ARTICLE_B).unwrap();

    let (cap_a, _, ca) = run_in(&proj_a, &["capture", &arg(&file_a), "--address", addr, "--library", &arg(&lib)]);
    let (cap_b, _, cb) = run_in(&proj_b, &["capture", &arg(&file_b), "--address", addr, "--library", &arg(&lib)]);
    assert_eq!((ca, cb), (0, 0), "{cap_a}\n{cap_b}");
    let src_id = cap_a.lines().find_map(|l| l.strip_prefix("source: s-")).unwrap();

    let claim_a = lib.join(format!("projects/{id_a}/claims/lag-a.md"));
    std::fs::create_dir_all(claim_a.parent().unwrap()).unwrap();
    std::fs::write(
        &claim_a,
        format!("---\nstatement: The estuary tide lags by about 62 minutes in 2004.\nsources: [{src_id}]\nquote: \"found a lag of about 62 minutes in 2004\"\n---\n"),
    )
    .unwrap();

    // From B: `check` on A's claim judges it against A's capture (62 minutes in 2004), not B's (84 minutes in 2019).
    let (cout, _, ccode) = run_in(&proj_b, &["check", &arg(&claim_a), "--library", &arg(&lib)]);
    assert_eq!(ccode, 0, "{cout}");
    assert!(cout.contains("CHK-2 checked"), "{cout}");

    // From B: `library search` also computes A's claim mark against A's capture (`quote found`).
    let (sout, _, scode) = run_in(&proj_b, &["library", "search", "about", "62", "minutes", "--library", &arg(&lib), "--json"]);
    assert_eq!(scode, 0, "{sout}");
    let sv: serde_json::Value = serde_json::from_str(&sout).unwrap();
    let claim_hit = sv["hits"].as_array().unwrap().iter().find(|h| h["path"] == format!("projects/{id_a}/claims/lag-a.md")).expect("claim hit");
    assert_eq!(claim_hit["mark"], "quote found", "{sout}");
}

// (41) From a subfolder, reading a file elsewhere in the project captures nothing, with a project file, with git only;
// nor does a file in the session's folder with neither.
#[test]
fn cap_2_capture_hook_skips_project_folder_git_root_and_cwd_from_subfolder() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    std::fs::create_dir_all(&lib).unwrap();
    let home = t.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::write(home.join("config.toml"), format!("library = \"{}\"\n", lib.display())).unwrap();

    let hook_read = |cwd: &Path, file: &Path| {
        let input = serde_json::json!({
            "tool_name": "Read",
            "cwd": cwd,
            "tool_input": {"file_path": file},
            "tool_response": {}
        });
        run_hook(&home, &["capture", "--hook", "post-tool", "--host", "claude-code"], &input.to_string())
    };

    // Case 1: folder with `.delphi-project` (no git); from `sub/`, reading sibling `other/doc.md` captures nothing.
    let proj = t.path().join("with-project-file");
    let _id = start_project(&proj, &lib, &["--name", "With File"]);
    let proj_sub = proj.join("sub");
    let proj_other = proj.join("other");
    std::fs::create_dir_all(&proj_sub).unwrap();
    std::fs::create_dir_all(&proj_other).unwrap();
    let proj_doc = proj_other.join("doc.md");
    std::fs::write(&proj_doc, ARTICLE_A).unwrap();
    let (out, _, code) = hook_read(&proj_sub, &proj_doc);
    assert_eq!((out.as_str(), code), ("", 0), "sibling inside project folder must not be captured");

    // Case 2: git repo without `.delphi-project`; from `sub/`, reading sibling `other/doc.md` captures nothing.
    let repo = t.path().join("git-only");
    git_repo(&repo);
    let repo_sub = repo.join("sub");
    let repo_other = repo.join("other");
    std::fs::create_dir_all(&repo_sub).unwrap();
    std::fs::create_dir_all(&repo_other).unwrap();
    let repo_doc = repo_other.join("doc.md");
    std::fs::write(&repo_doc, ARTICLE_A).unwrap();
    let (out, _, code) = hook_read(&repo_sub, &repo_doc);
    assert_eq!((out.as_str(), code), ("", 0), "sibling inside git root must not be captured");

    // Case 3: plain folder with neither `.delphi-project` nor git; reading inside `cwd` captures nothing,
    // while reading outside `cwd` IS captured into `unfiled`.
    let plain_sub = t.path().join("plain/sub");
    let plain_other = t.path().join("plain/other");
    std::fs::create_dir_all(&plain_sub).unwrap();
    std::fs::create_dir_all(&plain_other).unwrap();
    let in_cwd = plain_sub.join("local.md");
    let out_of_cwd = plain_other.join("external.md");
    std::fs::write(&in_cwd, ARTICLE_A).unwrap();
    std::fs::write(&out_of_cwd, ARTICLE_B).unwrap();
    let (out, _, code) = hook_read(&plain_sub, &in_cwd);
    assert_eq!((out.as_str(), code), ("", 0), "file in cwd with neither project file nor git must not be captured");
    let (out, _, code) = hook_read(&plain_sub, &out_of_cwd);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("delphi captured") && out.contains("(citable text)"), "{out}");
    assert!(lib.join("projects/unfiled/sources").is_dir());
}

// `ask` writes `projects/<current>/reads/`, counts receipts across every section (READ-7), and refuses unsettled folders.
#[test]
fn read_7_lib_19_ask_writes_in_section_counts_across_sections_and_refuses_unsettled() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let home = t.path().join("home");
    std::fs::create_dir_all(&home).unwrap();

    let proj_a = t.path().join("proj-a");
    let proj_b = t.path().join("proj-b");
    let copy_a = t.path().join("copy-a");
    let id_a = start_project(&proj_a, &lib, &["--name", "Project A"]);
    let id_b = start_project(&proj_b, &lib, &["--name", "Project B"]);
    std::fs::create_dir_all(&copy_a).unwrap();
    std::fs::copy(proj_a.join(".delphi-project"), copy_a.join(".delphi-project")).unwrap();

    let src_file = t.path().join("src.md");
    std::fs::write(&src_file, ARTICLE_A).unwrap();
    let (cap_out, _, cap_code) = run_in(&proj_a, &["capture", &arg(&src_file), "--address", "https://example.org/ask-src", "--library", &arg(&lib)]);
    assert_eq!(cap_code, 0, "{cap_out}");
    let src_id = cap_out.lines().find_map(|l| l.strip_prefix("source: s-")).unwrap();

    let work = t.path().join("work.md");
    std::fs::write(&work, format!("The estuary tide lags by about 62 minutes [s-{src_id}].\n")).unwrap();
    let work_hash = delphi_next::library::sha256_hex(&std::fs::read(&work).unwrap());

    let carrier = t.path().join("fake-claude");
    let script = format!("#!/bin/sh\ncat >/dev/null\n{}", stand_in::prints(t.path(), "claude", Some("reader-model"), "ok", Some((10, 4))));
    std::fs::write(&carrier, script).unwrap();
    std::fs::set_permissions(&carrier, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(
        home.join("config.toml"),
        format!(
            "library = {:?}\nauthor_family = \"author\"\n\n[carriers.claude]\nprogram = {:?}\nfamily = \"other\"\nmodel = \"reader-model\"\ntimeout_seconds = 5\ntoken_ceiling = 20000\n",
            lib.display().to_string(),
            carrier.display().to_string()
        ),
    )
    .unwrap();

    // Unsettled copy refuses `ask` exit 2 naming both answers and writes nothing.
    let (out, _, code) = run_in(&copy_a, &["ask", "--family", "other", &arg(&work), "--home", &arg(&home)]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("a copy of") && out.contains(&format!("--as {id_a}")) && out.contains("--new"), "{out}");

    // First read from A lands in `projects/<id_a>/reads/<work_hash>/`.
    let (out, _, code) = run_in(&proj_a, &["ask", "--family", "other", &arg(&work), "--home", &arg(&home)]);
    assert_eq!(code, 0, "{out}");
    assert!(lib.join(format!("projects/{id_a}/reads/{work_hash}")).is_dir(), "{out}");

    // Second read from B lands in `projects/<id_b>/reads/<work_hash>/`.
    let (out, _, code) = run_in(&proj_b, &["ask", "--family", "other", &arg(&work), "--home", &arg(&home)]);
    assert_eq!(code, 0, "{out}");
    assert!(lib.join(format!("projects/{id_b}/reads/{work_hash}")).is_dir(), "{out}");

    // Third read from B (or unfiled) is refused because READ-7 counts receipts across every section (1 + 1 = 2).
    let (out, _, code) = run_in(&proj_b, &["ask", "--family", "other", &arg(&work), "--home", &arg(&home)]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("read cap reached: 2 receipts"), "{out}");
}

fn finding(lib: &Path, id: &str, name: &str, text: &str) {
    let file = lib.join(format!("projects/{id}/findings/{name}.md"));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, format!("# {text}\n")).unwrap();
}

#[test]
fn lib_5_files_holding_some_words_are_listed_apart_and_another_project_is_not_crowded_out() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let (api, portal, secret) = (t.path().join("api"), t.path().join("portal"), t.path().join("secret"));
    let id_api = start_project(&api, &lib, &["--name", "Api"]);
    let id_portal = start_project(&portal, &lib, &["--name", "Portal"]);
    let id_secret = start_project(&secret, &lib, &["--name", "Secret", "--separate"]);
    for i in 0..8 {
        finding(&lib, &id_api, &format!("note-{i}"), &format!("Api note {i} on responses"));
    }
    finding(&lib, &id_portal, "error-format", "The portal's error responses use one address per Error kind");
    finding(&lib, &id_secret, "error-format", "Secret error responses, standardized");

    let ask = |words: &[&str]| run_in(&api, &[&["library", "search"], words, &["--library", &arg(&lib)]].concat());
    let (out, _, code) = ask(&["standardized", "error", "responses"]);
    assert_eq!(code, 0, "{out}");
    let (full, near) = out.split_once("These hold only some of the words, nearest first:").expect(&out);
    assert!(!full.contains("projects/"), "{out}");
    assert_eq!(near.matches(&format!("projects/{id_api}/")).count(), 5, "five at most from here: {out}");
    assert!(near.contains(&format!("[project: Portal] projects/{id_portal}/findings/error-format.md")), "{out}");
    assert!(near.contains("address per Error kind"), "lines keep their capitals: {out}");
    assert!(!out.contains(&id_secret) && out.contains("left out: 1 separate\n"), "a separate project is never named: {out}");
    assert!(out.contains("verdict: ok: 0 files match; 6 hold some of the words"), "{out}");

    // A file that holds every word stays in the first list only.
    let (out, _, _) = ask(&["error", "responses"]);
    let (full, near) = out.split_once("These hold only some of the words, nearest first:").expect(&out);
    assert!(full.contains("error-format.md") && !near.contains("error-format.md"), "{out}");

    // Five full matches are enough, one word has no nearest, and `--project` keeps to its project.
    for words in [&["api", "responses"][..], &["standardized"][..]] {
        assert!(!ask(words).0.contains("only some of the words"), "{words:?}");
    }
    let (out, _, _) = ask(&["standardized", "error", "responses", "--project", "Portal"]);
    assert!(out.contains("1 hold some of the words") && !out.contains(&id_api), "{out}");
}

#[test]
fn lib_5_a_long_answer_is_cut_with_conclusions_first_and_places_kept_for_other_projects() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let (press, rights) = (t.path().join("press"), t.path().join("rights"));
    let id_press = start_project(&press, &lib, &["--name", "Press"]);
    let id_rights = start_project(&rights, &lib, &["--name", "Rights"]);
    let note = |id: &str, day: usize| {
        let file = lib.join(format!("projects/{id}/research/memory-2026-03-{day:02}.md"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, format!("# Day {day}: audio talk\n")).unwrap();
    };
    (1..=20).for_each(|d| note(&id_press, d));
    (1..=6).for_each(|d| note(&id_rights, d));
    finding(&lib, &id_rights, "2026-01-05-narration", "Audio rights are not in the standard agreement");

    let (out, _, code) = run_in(&press, &["library", "search", "audio", "--library", &arg(&lib)]);
    assert_eq!(code, 0, "{out}");
    let shown: Vec<&str> = out.lines().filter(|l| l.contains("(origin: ")).collect();
    assert_eq!(shown.len(), 12, "{out}");
    assert!(shown[0].contains("memory-2026-03-20.md") && shown[7].contains("memory-2026-03-13.md"), "newest first: {out}");
    assert!(shown[8].contains("[project: Rights]") && shown[8].contains("2026-01-05-narration.md"), "the finding before newer notes: {out}");
    assert!(out.contains("not shown: 12 more in this project, 3 elsewhere."), "{out}");
    assert!(out.contains("verdict: ok: 27 files match, 12 shown"), "{out}");

    // One project alone gets every place.
    let (out, _, _) = run_in(&press, &["library", "search", "audio", "--project", "Press", "--library", &arg(&lib)]);
    assert_eq!(out.lines().filter(|l| l.contains("(origin: ")).count(), 12, "{out}");
    assert!(out.contains("not shown: 8 more in this project, 0 elsewhere."), "{out}");
    // It still says who else holds the words, by the file to read first, and never names a separate project.
    assert!(out.contains("also in other projects: Rights (7; first: Audio rights are not in the standard agreement). Search again without `--project`"), "{out}");
    let sealed = t.path().join("sealed");
    let id_sealed = start_project(&sealed, &lib, &["--name", "Sealed bid", "--separate"]);
    finding(&lib, &id_sealed, "2026-02-01-audio", "Audio bid");
    let (out, _, _) = run_in(&press, &["library", "search", "audio", "bundle", "price", "--project", "Press", "--library", &arg(&lib)]);
    assert!(out.contains("also in other projects: Rights (1; first: Audio rights"), "one word is enough for a finding: {out}");
    assert!(!out.contains("Sealed"), "{out}");
    let (out, _, _) = run_in(&press, &["library", "search", "zeppelin", "--project", "Press", "--library", &arg(&lib)]);
    assert!(!out.contains("also in other projects"), "{out}");
}
