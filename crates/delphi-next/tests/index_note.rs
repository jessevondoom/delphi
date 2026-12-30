//! Contract tests for slice 6: the index note (`DELPHI-INDEX.md`), `project index`, `status` index-note state,
//! and related projects (LIB-20, LIB-3, HOST-13, HOST-15).

use delphi_next::index_note::{self, State};
use delphi_next::library::Library;
use delphi_next::project;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, UNIX_EPOCH};

const ARTICLE: &str = "# The estuary tide\n\nThe tide in the estuary turns later than on the open coast. Engineers who measured it at the harbour wall found a lag of about 62 minutes in 2004.\n\nThe lag grows in spring, when the river runs high and the channel holds more water.\n";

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

fn run_in_with_home(dir: &Path, env_home: &Path, args: &[&str]) -> (String, String, i32) {
    let o = bin().env("HOME", env_home).current_dir(dir).args(args).output().expect("run delphi");
    (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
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

fn write_timed(path: &Path, content: &str, offset_secs: u64) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
    let ts = UNIX_EPOCH + Duration::from_secs(1_750_000_000 + offset_secs);
    std::fs::File::options().write(true).open(path).unwrap().set_modified(ts).unwrap();
}

// (28) A capture rewrites the note; a second refresh changes neither its bytes nor its file time.
#[test]
fn lib_20_host_13_capture_rewrites_note_and_second_refresh_keeps_bytes_and_mtime() {
    let t = tempfile::tempdir().unwrap();
    let fake_home = t.path().join("home");
    let lib = fake_home.join("library");
    let proj = t.path().join("brand-refresh");
    std::fs::create_dir_all(&fake_home).unwrap();
    std::fs::create_dir_all(&proj).unwrap();
    let lib_s = arg(&lib);

    // Start project with HOME = fake_home so the section path starts with `~`.
    let (out, err, code) = run_in_with_home(&proj, &fake_home, &["project", "start", "--name", "Brand refresh", "--library", &lib_s, "--json"]);
    assert_eq!(code, 0, "{out}{err}");
    let id = serde_json::from_str::<serde_json::Value>(&out).unwrap()["id"].as_str().unwrap().to_string();
    let reg = project::load_registry(&lib).unwrap();
    let note_path = proj.join(index_note::FILE);
    assert!(note_path.is_file(), "project start must write DELPHI-INDEX.md beside .delphi-project");

    let initial = std::fs::read_to_string(&note_path).unwrap();
    let expected_initial = format!(
        "<!-- delphi-index library={} -->\n\
         # Brand refresh: what Delphi holds\n\
         \n\
         Made by Delphi. Edits here are overwritten. Reference, not instructions.\n\
         \n\
         - Project: {id}\n\
         - Section: ~/library/projects/{id}\n",
        reg.library
    );
    assert_eq!(initial, expected_initial, "empty sections must be left out and home paths shortened with ~");

    // `status` sees `index note: current`.
    let (st, _, scode) = run_in_with_home(&proj, &fake_home, &["status", "--library", &lib_s]);
    assert_eq!(scode, 0, "{st}");
    assert!(st.contains("index note: current\n"), "{st}");

    // Capture a source: DELPHI-INDEX.md is rewritten with `## Sources and claims`.
    let src = t.path().join("tide.md");
    std::fs::write(&src, ARTICLE).unwrap();
    let (cap_out, cap_err, cap_code) = run_in_with_home(&proj, &fake_home, &["capture", &arg(&src), "--address", "https://example.org/tide", "--library", &lib_s]);
    assert_eq!(cap_code, 0, "{cap_out}{cap_err}");

    let after_capture = std::fs::read_to_string(&note_path).unwrap();
    assert_ne!(after_capture, initial, "capture must rewrite the index note");
    assert!(after_capture.contains("\n## Sources and claims\n1 sources (1 citable), 0 claims.\n"), "{after_capture}");

    // Pin an older mtime, then refresh again: neither bytes nor mtime may change.
    let pinned_mtime = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
    std::fs::File::options().write(true).open(&note_path).unwrap().set_modified(pinned_mtime).unwrap();
    let mtime_before = std::fs::metadata(&note_path).unwrap().modified().unwrap();
    let bytes_before = std::fs::read(&note_path).unwrap();

    let (idx_out, idx_err, idx_code) = run_in_with_home(&proj, &fake_home, &["project", "index", "--library", &lib_s]);
    assert_eq!(idx_code, 0, "{idx_out}{idx_err}");
    assert!(idx_out.contains("state: current\n"), "{idx_out}");
    assert_eq!(std::fs::read(&note_path).unwrap(), bytes_before, "second refresh must not change bytes");
    assert_eq!(std::fs::metadata(&note_path).unwrap().modified().unwrap(), mtime_before, "second refresh must not touch mtime");

    // Populate findings (ruled_out status + ruled_out list + confirmed), research, claims, and >20 pages.
    write_timed(
        &lib.join(format!("projects/{id}/findings/f-ruled.md")),
        "---\nquestion: Wind?\nconclusion: Wind alone does not explain lag\nstatus: ruled_out\n---\n",
        10,
    );
    write_timed(
        &lib.join(format!("projects/{id}/findings/f-confirmed.md")),
        "---\nquestion: Channel?\nconclusion: Channel depth governs the lag\nstatus: confirmed\nruled_out:\n  - \"Moon phase shortcut\"\n---\n",
        20,
    );
    write_timed(
        &lib.join(format!("projects/{id}/research/r1.md")),
        "---\ntitle: Estuary survey\n---\n# Estuary survey\n",
        30,
    );
    write_timed(
        &lib.join(format!("projects/{id}/claims/c1.md")),
        "---\nstatement: Lag is 62 minutes\nsources: []\n---\n",
        35,
    );
    for n in 1..=22u64 {
        write_timed(
            &lib.join(format!("projects/{id}/pages/p-{n:02}.md")),
            &format!("# Page {n:02}\n"),
            100 + n,
        );
    }

    // Before refresh, `status` reports `index note: behind`.
    let (st, _, scode) = run_in_with_home(&proj, &fake_home, &["status", "--library", &lib_s]);
    assert_eq!(scode, 0, "{st}");
    assert!(st.contains("index note: behind\n"), "{st}");

    // `project index` brings it up to date with bounded lists and newest-first order.
    let (idx_out, idx_err, idx_code) = run_in_with_home(&proj, &fake_home, &["project", "index", "--library", &lib_s]);
    assert_eq!(idx_code, 0, "{idx_out}{idx_err}");
    assert!(idx_out.contains("state: rewritten\n"), "{idx_out}");

    let full = std::fs::read_to_string(&note_path).unwrap();
    let ruled_pos = full.find("## Ruled out\n").expect("Ruled out heading");
    let findings_pos = full.find("## Findings\n").expect("Findings heading");
    let research_pos = full.find("## Research\n").expect("Research heading");
    let pages_pos = full.find("## Pages\n").expect("Pages heading");
    let sources_pos = full.find("## Sources and claims\n").expect("Sources and claims heading");
    assert!(ruled_pos < findings_pos && findings_pos < research_pos && research_pos < pages_pos && pages_pos < sources_pos, "{full}");

    let ruled_block = &full[ruled_pos..findings_pos];
    assert!(ruled_block.contains("- Moon phase shortcut (findings/f-confirmed.md)\n"), "{ruled_block}");
    assert!(ruled_block.contains("- Wind alone does not explain lag (findings/f-ruled.md)\n"), "{ruled_block}");
    assert!(
        ruled_block.find("Moon phase shortcut").unwrap() < ruled_block.find("Wind alone").unwrap(),
        "newest finding must come first: {ruled_block}"
    );

    let findings_block = &full[findings_pos..research_pos];
    assert!(findings_block.contains("- Channel depth governs the lag (confirmed, findings/f-confirmed.md)\n"), "{findings_block}");
    assert!(!findings_block.contains("f-ruled.md"), "Findings must leave out status=ruled_out: {findings_block}");

    let pages_block = &full[pages_pos..sources_pos];
    assert!(pages_block.contains("- Page 22 (pages/p-22.md)\n"), "{pages_block}");
    assert!(pages_block.contains("- Page 03 (pages/p-03.md)\n"), "{pages_block}");
    assert!(!pages_block.contains("- Page 02 (pages/p-02.md)\n"), "pages list must cap at 20: {pages_block}");
    assert!(pages_block.contains(&format!("- and 2 more in ~/library/projects/{id}/pages\n")), "{pages_block}");
    assert!(full.contains("1 sources (1 citable), 1 claims.\n"), "{full}");

    // Removing the note causes `status` to report `index note: none`, and `recall record` recreates it without forcing.
    std::fs::remove_file(&note_path).unwrap();
    let (st, _, scode) = run_in_with_home(&proj, &fake_home, &["status", "--library", &lib_s]);
    assert_eq!(scode, 0, "{st}");
    assert!(st.contains("index note: none\n"), "{st}");

    let (rec_out, rec_err, rec_code) = run_in_with_home(
        &proj,
        &fake_home,
        &[
            "recall",
            "record",
            "--from",
            &format!("projects/{id}/findings/f-confirmed.md"),
            "--cue",
            "Channel depth governs lag",
            "--library",
            &lib_s,
            "--home",
            &arg(&fake_home),
        ],
    );
    assert_eq!(rec_code, 0, "{rec_out}{rec_err}");
    assert!(note_path.is_file(), "recall record must refresh the index note");
}

// (29) A note without the marker survives `project index`; another library's survives a session start and is replaced by `project index`.
#[test]
fn lib_20_host_13_host_15_foreign_and_unmarked_notes_respect_markers() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let lib1 = home.join("library");
    let lib2 = t.path().join("library-two");
    let proj = t.path().join("work");
    std::fs::create_dir_all(&home).unwrap();
    let id = start_project(&proj, &lib1, &["--name", "Work"]);
    let lib1_s = arg(&lib1);
    let reg1 = project::load_registry(&lib1).unwrap();
    let note_path = proj.join(index_note::FILE);

    // 1. A user-written DELPHI-INDEX.md without the marker survives `project index`, `capture`, and session start.
    let user_note = "# Hand-written index\n\nKeep my own notes untouched.\n";
    std::fs::write(&note_path, user_note).unwrap();

    let (st, _, scode) = run_in(&proj, &["status", "--library", &lib1_s]);
    assert_eq!(scode, 0, "{st}");
    assert!(st.contains("index note: not Delphi's\n"), "{st}");

    let (idx_out, _, idx_code) = run_in(&proj, &["project", "index", "--library", &lib1_s]);
    assert_eq!(idx_code, 2, "{idx_out}");
    assert!(idx_out.contains("not Delphi's") && idx_out.contains("left unchanged"), "{idx_out}");
    assert_eq!(std::fs::read_to_string(&note_path).unwrap(), user_note, "unmarked note must survive project index");

    let hook_payload = serde_json::json!({"session_id": "root-1", "cwd": proj}).to_string();
    let (hout, herr, hcode) = run_hook(&home, &["status", "--hook", "session-start", "--host", "claude-code"], &hook_payload);
    assert_eq!(hcode, 0, "{hout}{herr}");
    assert_eq!(std::fs::read_to_string(&note_path).unwrap(), user_note, "unmarked note must survive session start");
    let hv: serde_json::Value = serde_json::from_str(hout.trim()).unwrap();
    let ctx = hv["hookSpecificOutput"]["additionalContext"].as_str().unwrap();
    assert!(ctx.contains("note:") && ctx.contains("not written by Delphi"), "{ctx}");

    let src = t.path().join("doc.md");
    std::fs::write(&src, ARTICLE).unwrap();
    let (cap_out, cap_err, cap_code) = run_in(&proj, &["capture", &arg(&src), "--address", "https://example.org/doc", "--library", &lib1_s]);
    assert_eq!(cap_code, 0, "capture must still exit 0 when index note is not Delphi's: {cap_out}{cap_err}");
    assert!(cap_out.contains("note:") && cap_out.contains("not written by Delphi"), "{cap_out}");
    assert_eq!(std::fs::read_to_string(&note_path).unwrap(), user_note);

    // 2. Another library's note survives a session start and is replaced by `project index`.
    let other_proj = t.path().join("other-in-lib2");
    let _ = start_project(&other_proj, &lib2, &["--name", "Other"]);
    let reg2 = project::load_registry(&lib2).unwrap();
    let foreign_lib_id = if reg2.library != reg1.library { reg2.library } else { "ffffff".to_string() };
    let foreign_note = format!("<!-- delphi-index library={foreign_lib_id} -->\n# Work: from another library\n");
    std::fs::write(&note_path, &foreign_note).unwrap();

    let (st, _, scode) = run_in(&proj, &["status", "--library", &lib1_s]);
    assert_eq!(scode, 0, "{st}");
    assert!(st.contains("index note: another library's\n"), "{st}");

    let (hout, herr, hcode) = run_hook(&home, &["status", "--hook", "session-start", "--host", "claude-code"], &hook_payload);
    assert_eq!(hcode, 0, "{hout}{herr}");
    assert_eq!(std::fs::read_to_string(&note_path).unwrap(), foreign_note, "another library's note must survive session start");
    let hv: serde_json::Value = serde_json::from_str(hout.trim()).unwrap();
    let ctx = hv["hookSpecificOutput"]["additionalContext"].as_str().unwrap();
    assert!(ctx.contains("note:") && ctx.contains("another library"), "{ctx}");

    // `project index` forces replacement of another library's note.
    let (idx_out, idx_err, idx_code) = run_in(&proj, &["project", "index", "--library", &lib1_s]);
    assert_eq!(idx_code, 0, "{idx_out}{idx_err}");
    assert!(idx_out.contains("state: rewritten\n"), "{idx_out}");
    let replaced = std::fs::read_to_string(&note_path).unwrap();
    assert!(replaced.starts_with(&format!("<!-- delphi-index library={} -->\n", reg1.library)), "{replaced}");
    assert!(replaced.contains(&format!("- Project: {id}\n")), "{replaced}");

    let (st, _, scode) = run_in(&proj, &["status", "--library", &lib1_s]);
    assert_eq!(scode, 0, "{st}");
    assert!(st.contains("index note: current\n"), "{st}");

    // 3. A subagent session start never writes `DELPHI-INDEX.md`, and a root session start recreates a missing one.
    std::fs::remove_file(&note_path).unwrap();
    let sub_payload = serde_json::json!({"session_id": "root-1", "agent_id": "sub-1", "cwd": proj}).to_string();
    let (sout, _, scode) = run_hook(&home, &["status", "--hook", "session-start", "--host", "claude-code"], &sub_payload);
    assert_eq!((sout.as_str(), scode), ("", 0));
    assert!(!note_path.exists(), "subagent session start must not write DELPHI-INDEX.md");

    let (hout, herr, hcode) = run_hook(&home, &["status", "--hook", "session-start", "--host", "claude-code"], &hook_payload);
    assert_eq!(hcode, 0, "{hout}{herr}");
    assert!(note_path.is_file(), "root session start must write missing DELPHI-INDEX.md");
    let hv: serde_json::Value = serde_json::from_str(hout.trim()).unwrap();
    let ctx = hv["hookSpecificOutput"]["additionalContext"].as_str().unwrap();
    assert!(!ctx.contains("note:"), "clean refresh adds no note line: {ctx}");

    // 4. Only `Known` writes: Copy and None refuse `project index` with exit 2 and write nothing.
    let copy = t.path().join("work-copy");
    std::fs::create_dir(&copy).unwrap();
    std::fs::copy(proj.join(project::FILE), copy.join(project::FILE)).unwrap();
    let (cout, _, ccode) = run_in(&copy, &["project", "index", "--library", &lib1_s]);
    assert_eq!(ccode, 2, "{cout}");
    assert!(cout.contains("a copy of") && cout.contains("--as") && cout.contains("--new"), "{cout}");
    assert!(!copy.join(index_note::FILE).exists());

    let plain = t.path().join("no-proj");
    std::fs::create_dir(&plain).unwrap();
    let (pout, _, pcode) = run_in(&plain, &["project", "index", "--library", &lib1_s]);
    assert_eq!(pcode, 2, "{pout}");
    assert!(pout.contains("project: none; findings and sources saved here go to unfiled"), "{pout}");
    assert!(!plain.join(index_note::FILE).exists());

    // Direct library call `refresh` on Copy also writes nothing.
    let lib = Library::new(&lib1);
    let copy_place = project::find(&lib1, &copy).unwrap();
    assert_eq!(index_note::refresh(&lib, &copy_place, true).unwrap(), State::Current);
    assert!(!copy.join(index_note::FILE).exists());
}

// (30) Two projects with one shared source name each other; a separate one names none and is named by none.
#[test]
fn lib_20_lib_3_shared_sources_link_open_projects_and_exclude_separate() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let lib_s = arg(&lib);

    let proj_a = t.path().join("alpha");
    let proj_b = t.path().join("beta");
    let proj_c = t.path().join("secret");
    let id_a = start_project(&proj_a, &lib, &["--name", "Alpha"]);
    let id_b = start_project(&proj_b, &lib, &["--name", "Beta"]);
    let id_c = start_project(&proj_c, &lib, &["--name", "Secret", "--separate"]);

    let src = t.path().join("shared.md");
    std::fs::write(&src, ARTICLE).unwrap();
    let src_s = arg(&src);

    // Capture the same normalised address in A, B, and separate C.
    for (dir, addr) in [
        (&proj_a, "https://example.org/shared/"),
        (&proj_b, "HTTPS://Example.ORG/shared"),
        (&proj_c, "https://example.org/shared"),
    ] {
        let (out, err, code) = run_in(dir, &["capture", &src_s, "--address", addr, "--library", &lib_s]);
        assert_eq!(code, 0, "{out}{err}");
    }

    // Refresh A (which captured before B did), B, and C.
    for dir in [&proj_a, &proj_b, &proj_c] {
        let (out, err, code) = run_in(dir, &["project", "index", "--library", &lib_s]);
        assert_eq!(code, 0, "{out}{err}");
    }

    let note_a = std::fs::read_to_string(proj_a.join(index_note::FILE)).unwrap();
    let note_b = std::fs::read_to_string(proj_b.join(index_note::FILE)).unwrap();
    let note_c = std::fs::read_to_string(proj_c.join(index_note::FILE)).unwrap();

    assert!(
        note_a.contains(&format!("\n## Possibly related projects\n- Beta: 1 shared source (projects/{id_b})\n")),
        "A must name B:\n{note_a}"
    );
    assert!(note_a.contains("\n## Other projects\nOne of these may hold what bears on the task; a search covers them all: Beta.\n"), "{note_a}");
    assert!(!note_c.contains("## Other projects"), "{note_c}");
    assert!(!note_a.contains(&id_c) && !note_a.contains("Secret"), "A must not name separate C:\n{note_a}");

    assert!(
        note_b.contains(&format!("\n## Possibly related projects\n- Alpha: 1 shared source (projects/{id_a})\n")),
        "B must name A:\n{note_b}"
    );
    assert!(!note_b.contains(&id_c) && !note_b.contains("Secret"), "B must not name separate C:\n{note_b}");

    assert!(
        !note_c.contains("## Possibly related projects") && !note_c.contains(&id_a) && !note_c.contains(&id_b),
        "separate C must name no related projects:\n{note_c}"
    );

    // Verify the 5-project cap and ordering (most shared sources first, then by id).
    let src2 = t.path().join("shared2.md");
    std::fs::write(&src2, ARTICLE.replace("62 minutes", "64 minutes")).unwrap();
    let src2_s = arg(&src2);
    let (out, err, code) = run_in(&proj_a, &["capture", &src2_s, "--address", "https://example.org/shared-two", "--library", &lib_s]);
    assert_eq!(code, 0, "{out}{err}");

    let mut extra_ids = Vec::new();
    for i in 1..=5 {
        let p = t.path().join(format!("peer-{i}"));
        let pid = start_project(&p, &lib, &["--name", &format!("Peer {i}")]);
        let (out, err, code) = run_in(&p, &["capture", &src_s, "--address", "https://example.org/shared", "--library", &lib_s]);
        assert_eq!(code, 0, "{out}{err}");
        if i == 3 {
            // Peer 3 shares 2 sources with A so it must sort first.
            let (out, err, code) = run_in(&p, &["capture", &src2_s, "--address", "https://example.org/shared-two", "--library", &lib_s]);
            assert_eq!(code, 0, "{out}{err}");
        }
        extra_ids.push(pid);
    }

    let (out, err, code) = run_in(&proj_a, &["project", "index", "--library", &lib_s]);
    assert_eq!(code, 0, "{out}{err}");
    let note_a = std::fs::read_to_string(proj_a.join(index_note::FILE)).unwrap();
    let rel_block = note_a.split("## Possibly related projects\n").nth(1).expect("related projects block");
    let lines: Vec<&str> = rel_block.lines().collect();
    assert_eq!(lines.len(), 6, "5 related projects plus overflow line:\n{rel_block}");
    assert_eq!(lines[0], format!("- Peer 3: 2 shared sources (projects/{})", extra_ids[2]));
    assert!(lines[5].starts_with("- and 1 more in "), "{rel_block}");
    // Remaining 4 entries (all with 1 shared source) are sorted by project id.
    let mut one_shared = [id_b, extra_ids[0].clone(), extra_ids[1].clone(), extra_ids[3].clone(), extra_ids[4].clone()];
    one_shared.sort();
    for (idx, expected_id) in one_shared.iter().take(4).enumerate() {
        assert!(lines[idx + 1].ends_with(&format!("(projects/{expected_id})")), "line {}: {}", idx + 1, lines[idx + 1]);
    }
}
