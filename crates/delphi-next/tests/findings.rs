//! Contract tests for `delphi finding save` (LIB-10, LIB-3, LIB-18 to LIB-22, GUARD-4).

use delphi_next::index_note;
use delphi_next::project;
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const ARTICLE: &str = "# The estuary tide\n\nThe tide in the estuary turns later than on the open coast. Engineers who measured it at the harbour wall found a lag of about 62 minutes in 2004.\n";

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
    (
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
        o.status.code().unwrap_or(-1),
    )
}

fn run_in_with_stdin(dir: &Path, args: &[&str], stdin: &str) -> (String, String, i32) {
    let mut child = bin()
        .current_dir(dir)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn delphi");
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    let o = child.wait_with_output().unwrap();
    (
        String::from_utf8_lossy(&o.stdout).into_owned(),
        String::from_utf8_lossy(&o.stderr).into_owned(),
        o.status.code().unwrap_or(-1),
    )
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

fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    if !dir.exists() {
        return BTreeMap::new();
    }
    walkdir::WalkDir::new(dir)
        .into_iter()
        .flatten()
        .filter(|e| e.file_type().is_file())
        .map(|e| (e.path().strip_prefix(dir).unwrap().to_path_buf(), std::fs::read(e.path()).unwrap()))
        .collect()
}

fn write_source(lib: &Path, project_id: &str, source_id: &str) {
    let hash = delphi_next::library::sha256_hex(ARTICLE.as_bytes());
    std::fs::create_dir_all(lib.join(".captures")).unwrap();
    std::fs::write(lib.join(format!(".captures/{hash}.txt")), ARTICLE).unwrap();
    let src_dir = lib.join(format!("projects/{project_id}/sources"));
    std::fs::create_dir_all(&src_dir).unwrap();
    std::fs::write(
        src_dir.join(format!("{source_id}.md")),
        format!("---\naddress: https://example.org/tide\ntitle: \"The estuary tide\"\nproject: \"{project_id}\"\nsha256: {hash}\nhttp_status: 200\nread_full: \"2026-12-01T10:00:00Z; text {}\"\n---\n", &hash[..16]),
    )
    .unwrap();
}

#[test]
fn lib_10_saved_finding_passes_check_appears_in_search_and_index_note_and_json_is_id_free() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("estuary-study");
    let id = start_project(&proj, &lib, &["--name", "Estuary study"]);
    let lib_s = arg(&lib);

    write_source(&lib, &id, "tide-1");
    std::fs::create_dir_all(proj.join("src")).unwrap();
    std::fs::write(proj.join("src/tide.rs"), "const LAG_MINUTES: usize = 62;\nconst YEAR: usize = 2004;\n").unwrap();

    let (help_out, _, help_code) = run_in(&proj, &["finding", "save", "--help"]);
    assert_eq!(help_code, 0, "{help_out}");
    assert!(help_out.contains("Usage: delphi finding save"), "{help_out}");

    let (out, err, code) = run_in(
        &proj,
        &[
            "finding",
            "save",
            "--question",
            "Why does the estuary tide lag?",
            "--conclusion",
            "Harbour wall records a 62-minute lag.",
            "--status",
            "confirmed",
            "--evidence",
            "s-tide-1",
            "--evidence",
            "src/tide.rs#L1-L2",
            "--title",
            "Estuary lag",
            "--library",
            &lib_s,
        ],
    );
    assert_eq!(code, 0, "{out}{err}");
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(
        lines[0],
        "Saved finding: \"Harbour wall records a 62-minute lag.\" (confirmed, project Estuary study)",
        "{out}"
    );
    let saved_path = PathBuf::from(lines[1]);
    assert!(saved_path.is_file(), "expected finding at {}: {out}", saved_path.display());
    let path_str = saved_path.to_string_lossy();
    assert!(path_str.contains(&format!("projects/{id}/findings/")) && path_str.ends_with("-estuary-lag.md"), "{path_str}");

    let raw = std::fs::read_to_string(&saved_path).unwrap();
    let (front, body) = delphi_next::frontmatter::split(&raw);
    assert_eq!(front.text("title"), Some("Estuary lag"));
    assert_eq!(front.text("project"), Some(id.as_str()));
    assert_eq!(front.text("status"), Some("confirmed"));
    assert!(front.text("date").is_some_and(|d| d.len() == 10), "{raw}");
    assert_eq!(front.text("question"), Some("Why does the estuary tide lag?"));
    assert_eq!(front.text("conclusion"), Some("Harbour wall records a 62-minute lag."));
    assert_eq!(
        front.list("evidence"),
        vec!["[s-tide-1]".to_string(), "[source: src/tide.rs#L1-L2]".to_string()]
    );
    assert_eq!(body, "# Estuary lag\n\nHarbour wall records a 62-minute lag.\n");

    // Passes `check`.
    let (chk_out, chk_err, chk_code) = run_in(&proj, &["check", &arg(&saved_path), "--library", &lib_s]);
    assert_eq!(chk_code, 0, "{chk_out}{chk_err}");
    assert!(chk_out.contains("LIB-10 checked") && chk_out.contains("2 evidence pointers that resolve"), "{chk_out}");

    // Shows up in `library search`.
    let (srch_out, srch_err, srch_code) = run_in(&proj, &["library", "search", "Harbour", "62-minute", "--library", &lib_s]);
    assert_eq!(srch_code, 0, "{srch_out}{srch_err}");
    assert!(srch_out.contains(&format!("projects/{id}/findings/")) && srch_out.contains("-estuary-lag.md"), "{srch_out}");
    assert!(srch_out.contains("origin: agent"), "{srch_out}");

    // Shows up in `DELPHI-INDEX.md`.
    let note = std::fs::read_to_string(proj.join(index_note::FILE)).unwrap();
    assert!(
        note.contains("## Findings\n")
            && note.contains("- Harbour wall records a 62-minute lag. (confirmed, findings/")
            && note.contains("-estuary-lag.md)"),
        "{note}"
    );

    // `--json` with stdin body (`-`), already-bracketed pointers, and no `--title` (slug from conclusion, cut at word <= 60).
    let long_conclusion = "Spring discharge raises channel volume across the upper estuary and extends the tidal delay noticeably";
    let custom_body = "# Detailed spring analysis\n\nMeasured across four stations.\n";
    let (jout, jerr, jcode) = run_in_with_stdin(
        &proj,
        &[
            "finding",
            "save",
            "--question",
            "Does spring runoff lengthen the lag?",
            "--conclusion",
            long_conclusion,
            "--status",
            "likely",
            "--evidence",
            "[s-tide-1]",
            "--evidence",
            "[source: src/tide.rs#L1]",
            "-",
            "--library",
            &lib_s,
            "--json",
        ],
        custom_body,
    );
    assert_eq!(jcode, 0, "{jout}{jerr}");
    let v: serde_json::Value = serde_json::from_str(&jout).unwrap();
    assert_eq!(v["verdict"], "ok");
    assert!(v.get("id").is_none(), "JSON output must be id-free: {v}");
    assert_eq!(v["status"], "likely");
    assert_eq!(v["conclusion"], long_conclusion);
    assert_eq!(v["project"], id);
    let json_path = PathBuf::from(v["path"].as_str().unwrap());
    assert!(json_path.is_file(), "{v}");
    let file_stem = json_path.file_stem().unwrap().to_string_lossy();
    let slug_part = &file_stem[11..];
    assert!(slug_part.len() <= 60, "slug exceeded 60 chars: {slug_part}");
    assert_eq!(slug_part, "spring-discharge-raises-channel-volume-across-the-upper");

    let raw2 = std::fs::read_to_string(&json_path).unwrap();
    let (_, body2) = delphi_next::frontmatter::split(&raw2);
    assert_eq!(body2, custom_body);

    let (chk2_out, _, chk2_code) = run_in(&proj, &["check", &arg(&json_path), "--library", &lib_s]);
    assert_eq!(chk2_code, 0, "{chk2_out}");
    assert!(chk2_out.contains("LIB-10 checked"), "{chk2_out}");
}

#[test]
fn lib_10_ruled_out_finding_shows_up_in_decision_list_and_index_note() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("outreach");
    let _id = start_project(&proj, &lib, &["--name", "Outreach"]);
    let lib_s = arg(&lib);

    std::fs::create_dir_all(proj.join("src")).unwrap();
    std::fs::write(proj.join("src/budget.txt"), "Print mailer quote: $40,000\n").unwrap();

    let (out, err, code) = run_in(
        &proj,
        &[
            "finding",
            "save",
            "--question",
            "Should we send print mailers?",
            "--conclusion",
            "Print mailers cost too much",
            "--status",
            "ruled_out",
            "--evidence",
            "src/budget.txt#L1",
            "--library",
            &lib_s,
        ],
    );
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.starts_with("Saved finding: \"Print mailers cost too much\" (ruled_out, project Outreach)\n"), "{out}");

    let (list_out, list_err, list_code) = run_in(&proj, &["decision", "list", "--library", &lib_s]);
    assert_eq!(list_code, 0, "{list_out}{list_err}");
    assert!(list_out.contains("Ruled out here (from findings):\n"), "{list_out}");
    assert!(list_out.contains("- Print mailers cost too much (findings/"), "{list_out}");

    let note = std::fs::read_to_string(proj.join(index_note::FILE)).unwrap();
    assert!(note.contains("## Ruled out\n") && note.contains("- Print mailers cost too much (findings/"), "{note}");
    assert!(!note.contains("## Findings\n"), "a ruled_out finding belongs under Ruled out, not Findings:\n{note}");
}

#[test]
fn lib_10_each_hypothesis_ruled_out_is_saved_with_the_evidence_against_it() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("tides");
    let id = start_project(&proj, &lib, &["--name", "Tides"]);
    std::fs::write(proj.join("clock.txt"), "The clock was checked against the harbour signal: no drift.\n").unwrap();
    write_source(&lib, &id, "tide-1");
    let lib_s = arg(&lib);
    let save = |ruled_out: &[&str]| {
        let mut args = vec!["finding", "save", "--question", "Why does the tide turn late?", "--conclusion", "The wall slows it", "--status", "likely", "--evidence", "clock.txt#L1", "--library", &lib_s];
        ruled_out.iter().for_each(|r| args.extend(["--ruled-out", r]));
        run_in(&proj, &args)
    };
    let findings = lib.join("projects").join(&id).join("findings");
    let saved = || std::fs::read_dir(&findings).map_or(0, |d| d.count());

    // With no evidence against it, or none that is there, nothing is written.
    for (given, why) in [("A slow clock", "ruled-out hypothesis 1 has no evidence pointer"), ("A slow clock: gone.txt#L1", "`gone.txt#L1` does not resolve"), ("clock.txt#L1", "ruled-out hypothesis 1 has no substantive hypothesis text"),
        ("What [s-tide-1] says of the clock: gone.txt#L1", "`gone.txt#L1` does not resolve"), ("What [s-tide-1] says of it (gone.txt#L1).", "`gone.txt#L1` does not resolve"),
        ("What [source: clock.txt#L1] says: s-gone", "`s-gone` names no source"), ("By [s-tide-1] the curve is s-shaped.", "`s-shaped` names no source in the library. A last word of `--ruled-out` that opens with `s-` is read as a source id"), ("A slow clock: gone.txt#L9 and clock.txt#L1", "`gone.txt#L9` does not resolve"), ("A slow clock: gone.txt#L9, clock.txt#L1", "`gone.txt#L9` does not resolve"),
        ("A slow clock: gone.txt#L9 & [source: clock.txt#L1]", "`gone.txt#L9` does not resolve"), ("A slow clock: s-gone, clock.txt#L1.", "`s-gone` names no source"), ("A slow clock (gone.txt#L9) and (clock.txt#L1)", "`gone.txt#L9` does not resolve"), ("δε: clock.txt#L1", "no substantive hypothesis text"), ("時: clock.txt#L1", "no substantive hypothesis text")] {
        let (out, err, code) = save(&[given]);
        assert!(code != 0 && (out.clone() + &err).contains(why) && saved() == 0, "{given}: {out}{err}");
    }

    let (out, err, code) = save(&["A slow clock: clock.txt#L1", "The moon's phase: s-tide-1", "A misread table [source: clock.txt#L1], as \"noted\""]);
    assert_eq!(code, 0, "{out}{err}");
    let path = PathBuf::from(out.lines().find(|l| l.ends_with(".md")).unwrap());
    let text = std::fs::read_to_string(&path).unwrap();
    let want = ["A slow clock: [source: clock.txt#L1]", "The moon's phase: [s-tide-1]", "A misread table [source: clock.txt#L1], as \"noted\""];
    assert_eq!(delphi_next::frontmatter::split(&text).0.list("ruled_out"), want, "{text}");
    let (out, err, code) = run_in(&proj, &["check", &arg(&path), "--library", &lib_s]);
    assert_eq!(code, 0, "{out}{err}");
    let (out, _, _) = run_in(&proj, &["decision", "list", "--library", &lib_s]);
    assert!(out.contains("- A slow clock: [source: clock.txt#L1] (findings/"), "{out}");

    // Every pointer is looked up, a time is none, and a hypothesis may stand in any script.
    let given = ["What [s-tide-1] says of the clock (clock.txt#L1).", "[s-tide-1] puts it at 12:30", "The s-shaped curve on localhost:80 (s-tide-1, clock.txt#L1 and clock.txt:1)", "No answer from localhost:80: clock.txt#L1", "Αργό ρολόι: clock.txt#L1", "時計: clock.txt#L1", "캐시 문제: clock.txt#L1", "घड़ी: clock.txt#L1", "นาฬิกาช้า: s-tide-1"];
    let (out, err, code) = save(&given);
    assert_eq!(code, 0, "{out}{err}");
    let text = std::fs::read_to_string(out.lines().find(|l| l.ends_with(".md")).unwrap()).unwrap();
    let want = ["What [s-tide-1] says of the clock ([source: clock.txt#L1]).", "[s-tide-1] puts it at 12:30", "The s-shaped curve on localhost:80 ([s-tide-1], [source: clock.txt#L1] and [source: clock.txt:1])", "No answer from localhost:80: [source: clock.txt#L1]", "Αργό ρολόι: [source: clock.txt#L1]", "時計: [source: clock.txt#L1]", "캐시 문제: [source: clock.txt#L1]", "घड़ी: [source: clock.txt#L1]", "นาฬิกาช้า: [s-tide-1]"];
    assert_eq!(delphi_next::frontmatter::split(&text).0.list("ruled_out"), want, "{text}");
}

/// Runs `delphi` with the clock of a time zone. Zones 26 hours apart never share a day, so in the eastern one it is always later.
fn run_at(zone: &str, dir: &Path, args: &[&str], stdin: &str) -> (String, i32) {
    let mut child = bin().env("TZ", zone).current_dir(dir).args(args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    let o = child.wait_with_output().unwrap();
    (String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr), o.status.code().unwrap_or(-1))
}

const WEST: &str = "Etc/GMT+12";
const EAST: &str = "Etc/GMT-14";

/// The day it is now in a time zone, by the system's own clock.
fn day_in(zone: &str) -> String {
    String::from_utf8(Command::new("/bin/date").env("TZ", zone).arg("+%F").output().unwrap().stdout).unwrap().trim().to_string()
}

#[test]
fn lib_10_the_last_valid_day_is_a_day_that_exists_and_not_before_today_here() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("ferry");
    let id = start_project(&proj, &lib, &["--name", "Ferry"]);
    std::fs::write(proj.join("fares.txt"), "The crossing costs what the board says.\n").unwrap();
    let lib_s = arg(&lib);
    let args = |day: &str| ["finding", "save", "--question", "What does it cost?", "--conclusion", "The board has the fare", "--status", "likely", "--evidence", "fares.txt#L1", "--valid-until", day, "--library", &lib_s].map(String::from);
    let save = |zone: &str, day: &str| run_at(zone, &proj, &args(day).each_ref().map(String::as_str), "");
    let save_here = |day: &str| {
        let (out, err, code) = run_in(&proj, &args(day).each_ref().map(String::as_str));
        (out + &err, code)
    };
    let findings = lib.join("projects").join(&id).join("findings");
    let saved = || std::fs::read_dir(&findings).map_or(0, |d| d.count());
    let near = |days: i64| {
        let now = std::time::SystemTime::now();
        let by = std::time::Duration::from_secs(days.unsigned_abs() * 86_400);
        delphi_next::status::format_date(if days < 0 { now - by } else { now + by })
    };
    // Check 1.
    for bad in [near(-1).as_str(), "2027-02-29", "soon", ""] {
        let (out, code) = save_here(bad);
        assert!(code == 2 && out.contains("YYYY-MM-DD, no earlier than today") && saved() == 0, "{bad}: {out}");
    }
    for (n, day) in [near(0), near(1)].iter().enumerate() {
        let (out, code) = save_here(day);
        assert!(code == 0 && out.contains(&format!("valid until {day})")) && saved() == n + 1, "{day}: {out}");
        let text = std::fs::read_to_string(out.lines().find(|l| l.ends_with(".md")).unwrap()).unwrap();
        assert!(text.contains(&format!("\nvalid_until: {day}\n")), "{text}");
    }
    // Check 3: today in the west is yesterday or earlier in the east, whatever the day in UTC is.
    let day = day_in(WEST);
    assert_eq!(save(EAST, &day).1, 2);
    let (out, code) = save(WEST, &day);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn lib_10_lib_17_a_passed_last_day_is_said_in_one_line_and_changes_no_verdict() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("ferry");
    let id = start_project(&proj, &lib, &["--name", "Ferry"]);
    write_source(&lib, &id, "tide-1");
    let (lib_s, day) = (arg(&lib), day_in(WEST));
    let section = lib.join("projects").join(&id);
    let write = |day: &str| {
        for (kind, text) in [
            ("findings", format!("---\nquestion: Why?\nconclusion: The harbour wall slows the tide\nstatus: likely\nvalid_until: {day}\nevidence:\n  - \"[s-tide-1]\"\n---\n")),
            ("claims", format!("---\nstatement: The estuary tide has a lag of about 62 minutes at the harbour wall.\nsources: [tide-1]\nquote: \"found a lag of about 62 minutes\"\nvalid_until: {day}\n---\n")),
        ] {
            std::fs::create_dir_all(section.join(kind)).unwrap();
            std::fs::write(section.join(kind).join("wall.md"), text).unwrap();
        }
    };
    let (passed, no_day) = (format!("valid until {day}, which has passed: due for another look"), "`valid_until` is not a day (YYYY-MM-DD): soon".to_string());
    for kind in ["findings", "claims"] {
        let file = arg(&section.join(kind).join("wall.md"));
        let check = |zone: &str| {
            let (out, code) = run_at(zone, &proj, &["check", &file, "--library", &lib_s], "");
            let verdict = out.lines().find(|l| l.starts_with("verdict: ")).unwrap().to_string();
            (out, verdict, code)
        };
        write(&day);
        let (on, verdict, code) = check(WEST);
        assert!(code == 0 && !on.contains("valid until") && !on.contains("passed"), "{on}");
        let (after, v, c) = check(EAST);
        assert!((v, c) == (verdict.clone(), code) && after.matches(&passed).count() == 1, "{after}");
        // Check 5: what is no day is named and never passed.
        write("soon");
        let (out, v, c) = check(EAST);
        assert!((v, c) == (verdict, code) && out.contains(&no_day) && !out.contains("has passed"), "{out}");
    }
    // A value that is empty, and one that is a list.
    for (given, said) in [("", "it is empty".to_string()), (&format!("[{day}]"), format!("a list, {day}"))] {
        write(given);
        let named = format!("`valid_until` is not a day (YYYY-MM-DD): {said}\n");
        for kind in ["findings", "claims"] {
            let (out, code) = run_at(EAST, &proj, &["check", &arg(&section.join(kind).join("wall.md")), "--library", &lib_s], "");
            assert!(code == 0 && out.contains(&named), "{given}: {out}");
        }
        let (out, _) = run_at(EAST, &proj, &["library", "search", "harbour", "wall", "--library", &lib_s], "");
        assert_eq!(out.matches(&named).count(), 2, "{given}: {out}");
    }
    write("soon");
    let search = |zone: &str| {
        let (out, code) = run_at(zone, &proj, &["library", "search", "harbour", "wall", "--library", &lib_s], "");
        assert_eq!(code, 0, "{out}");
        out
    };
    assert_eq!(search(EAST).matches(&format!("\n  {no_day}\n")).count(), 2, "{}", search(EAST));
    write(&day);
    let (on, after) = (search(WEST), search(EAST));
    assert_eq!(on.matches(&format!("\n  valid until {day}\n")).count(), 2, "{on}");
    assert_eq!(after, on.replace(&format!("valid until {day}\n"), &format!("{passed}\n")), "the place, the mark and the rest stay");
    // Only a finding and a claim have a last day.
    std::fs::create_dir_all(section.join("pages")).unwrap();
    std::fs::write(section.join("pages/wall.md"), format!("---\ntitle: Wall\nvalid_until: {day}\n---\n# Wall\n\nBuilt of stone.\n")).unwrap();
    let (out, _) = run_at(EAST, &proj, &["check", &arg(&section.join("pages/wall.md")), "--library", &lib_s], "");
    assert!(out.contains("pages/wall.md") && !out.contains("LIB-10") && !out.contains("valid until"), "{out}");
}

#[test]
fn lib_10_lib_20_lib_21_host_15_what_was_ruled_out_leaves_the_lists_the_day_after() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().join("home");
    let lib = home.join("library");
    let proj = t.path().join("ferry");
    std::fs::create_dir_all(&home).unwrap();
    start_project(&proj, &lib, &["--name", "Ferry"]);
    std::fs::write(proj.join("fares.txt"), "No night boat before spring.\n").unwrap();
    let (home_s, day) = (arg(&home), day_in(WEST));
    let save = |conclusion: &str, status: &str, more: &[&str]| {
        let args = [&["finding", "save", "--question", "Is there a night boat?", "--conclusion", conclusion, "--status", status, "--evidence", "fares.txt#L1", "--home", &home_s], more].concat();
        let (out, code) = run_at(WEST, &proj, &args, "");
        assert_eq!(code, 0, "{out}");
    };
    save("NIGHTBOAT does not sail", "ruled_out", &["--valid-until", &day]);
    save("The day boat is enough", "likely", &["--ruled-out", "SEAPLANE runs: fares.txt#L1", "--valid-until", &day]);
    save("TUNNEL was never dug", "ruled_out", &[]);
    let lists = |zone: &str| {
        let hook = serde_json::json!({"session_id": "s1", "cwd": arg(&proj), "source": "startup"}).to_string();
        let start = run_at(zone, &proj, &["status", "--hook", "session-start", "--host", "claude-code", "--home", &home_s], &hook).0;
        let list = run_at(zone, &proj, &["decision", "list", "--home", &home_s], "").0;
        [start, list, std::fs::read_to_string(proj.join(index_note::FILE)).unwrap()]
    };
    for text in lists(WEST) {
        assert!(["NIGHTBOAT", "SEAPLANE", "TUNNEL"].iter().all(|w| text.contains(w)), "{text}");
    }
    for text in lists(EAST) {
        assert!(!text.contains("NIGHTBOAT") && !text.contains("SEAPLANE") && text.contains("TUNNEL"), "{text}");
    }
    // A finding that ruled nothing out as a whole stays in the note, and says that its day has passed.
    let [west, east] = [WEST, EAST].map(|zone| lists(zone)[2].lines().find(|l| l.starts_with("- The day boat is enough (")).unwrap().to_string());
    assert!(west.starts_with("- The day boat is enough (likely, findings/") && east == west.replace("(likely, ", "(likely, due for another look, "), "{west}\n{east}");
    let (out, _) = run_at(EAST, &proj, &["library", "search", "NIGHTBOAT", "--home", &home_s], "");
    assert!(out.contains("nightboat-does-not-sail.md") && out.contains("which has passed: due for another look"), "{out}");
}

#[test]
fn lib_10_hard_characters_survive_round_trip_and_controls_are_refused() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("hard-chars");
    let id = start_project(&proj, &lib, &["--name", "Hard chars"]);
    let lib_s = arg(&lib);

    std::fs::create_dir_all(proj.join("src")).unwrap();
    std::fs::write(proj.join("src/a.rs"), "fn main() {}\n").unwrap();

    let title = "- Title: \"quoted\" \\ C:\\dir";
    let question = "- Why: \"a:b\" \\ C:\\q?";
    let conclusion = "- Result: \"ok\" \\ C:\\out\\";
    let (out, err, code) = run_in(
        &proj,
        &[
            "finding",
            "save",
            "--title",
            title,
            "--question",
            question,
            "--conclusion",
            conclusion,
            "--status",
            "open",
            "--evidence",
            "src/a.rs#L1",
            "--library",
            &lib_s,
        ],
    );
    assert_eq!(code, 0, "{out}{err}");
    let saved_path = PathBuf::from(out.lines().nth(1).unwrap());
    let raw = std::fs::read_to_string(&saved_path).unwrap();
    let (front, _) = delphi_next::frontmatter::split(&raw);
    assert_eq!(front.text("title"), Some(title));
    assert_eq!(front.text("question"), Some(question));
    assert_eq!(front.text("conclusion"), Some(conclusion));
    assert_eq!(front.text("status"), Some("open"));
    assert_eq!(front.text("project"), Some(id.as_str()));
    assert_eq!(front.list("evidence"), vec!["[source: src/a.rs#L1]".to_string()]);

    let (chk_out, _, chk_code) = run_in(&proj, &["check", &arg(&saved_path), "--library", &lib_s]);
    assert_eq!(chk_code, 0, "{chk_out}");

    // Line breaks and control characters in any frontmatter value are refused without writing.
    let before = snapshot(&lib);
    let bad_cases = [
        vec!["finding", "save", "--question", "Line1\nLine2", "--conclusion", "C", "--status", "open", "--evidence", "src/a.rs#L1", "--library", &lib_s],
        vec!["finding", "save", "--question", "Q", "--conclusion", "Line1\r\nLine2", "--status", "open", "--evidence", "src/a.rs#L1", "--library", &lib_s],
        vec!["finding", "save", "--question", "Q", "--conclusion", "C", "--title", "Tab\there", "--status", "open", "--evidence", "src/a.rs#L1", "--library", &lib_s],
        vec!["finding", "save", "--question", "Q", "--conclusion", "C", "--status", "open", "--evidence", "src/a.rs#L1\nstatus: confirmed", "--library", &lib_s],
        vec!["finding", "save", "--question", "Q", "--conclusion", "C", "--status", "open\x07", "--evidence", "src/a.rs#L1", "--library", &lib_s],
    ];
    for args in bad_cases {
        let (bad_out, _, bad_code) = run_in(&proj, &args);
        assert_eq!(bad_code, 2, "{args:?}: {bad_out}");
    }
    assert_eq!(snapshot(&lib), before, "refused control-character saves must write nothing");
}

#[test]
fn lib_10_unresolved_pointer_writes_nothing() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("strict");
    let id = start_project(&proj, &lib, &["--name", "Strict"]);
    let lib_s = arg(&lib);

    std::fs::create_dir_all(proj.join("src")).unwrap();
    std::fs::write(proj.join("src/only.rs"), "fn one_line() {}\n").unwrap();

    // Also add a failed (uncitable) source record.
    let src_dir = lib.join(format!("projects/{id}/sources"));
    std::fs::create_dir_all(&src_dir).unwrap();
    std::fs::write(
        src_dir.join("gone-1.md"),
        "---\naddress: https://example.org/gone\ntitle: \"Gone\"\ncapture: failed\nreason: HTTP 404\n---\n",
    )
    .unwrap();

    let lib_before = snapshot(&lib);
    let proj_before = snapshot(&proj);

    for (args, expected_reason) in [
        (
            vec!["finding", "save", "--question", "Q", "--conclusion", "C", "--status", "confirmed", "--evidence", "s-missing-1", "--library", &lib_s],
            "names no source in the library",
        ),
        (
            vec!["finding", "save", "--question", "Q", "--conclusion", "C", "--status", "confirmed", "--evidence", "s-gone-1", "--library", &lib_s],
            "cannot be cited",
        ),
        (
            vec!["finding", "save", "--question", "Q", "--conclusion", "C", "--status", "confirmed", "--evidence", "src/missing.rs#L1-L2", "--library", &lib_s],
            "does not resolve inside",
        ),
        (
            vec!["finding", "save", "--question", "Q", "--conclusion", "C", "--status", "confirmed", "--evidence", "src/only.rs#L1-L99", "--library", &lib_s],
            "does not resolve inside",
        ),
        (
            vec!["finding", "save", "--question", "Q", "--conclusion", "C", "--status", "confirmed", "--evidence", "not-a-pointer", "--library", &lib_s],
            "has no evidence pointer",
        ),
        (
            vec!["finding", "save", "--question", "Q", "--conclusion", "C", "--status", "certain", "--evidence", "src/only.rs#L1", "--library", &lib_s],
            "status must be one of confirmed, likely, ruled_out or open",
        ),
    ] {
        let (out, _, code) = run_in(&proj, &args);
        assert_eq!(code, 1, "{args:?}: {out}");
        assert!(out.contains(expected_reason), "{args:?}: expected `{expected_reason}` in:\n{out}");
    }

    assert!(!lib.join(format!("projects/{id}/findings")).exists(), "failed checks must not create findings/");
    assert_eq!(snapshot(&lib), lib_before, "failed checks must write nothing to the library");
    assert_eq!(snapshot(&proj), proj_before, "failed checks must not touch the project folder");
}

#[test]
fn lib_10_same_title_does_not_overwrite_existing_finding() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("dupes");
    let _id = start_project(&proj, &lib, &["--name", "Dupes"]);
    let lib_s = arg(&lib);

    std::fs::create_dir_all(proj.join("src")).unwrap();
    std::fs::write(proj.join("src/a.rs"), "const N: usize = 1;\n").unwrap();

    let save_one = |conclusion: &str| {
        let (out, err, code) = run_in(
            &proj,
            &[
                "finding",
                "save",
                "--title",
                "Same Title",
                "--question",
                "What happened?",
                "--conclusion",
                conclusion,
                "--status",
                "confirmed",
                "--evidence",
                "src/a.rs#L1",
                "--library",
                &lib_s,
            ],
        );
        assert_eq!(code, 0, "{out}{err}");
        PathBuf::from(out.lines().nth(1).unwrap())
    };

    let p1 = save_one("First conclusion");
    let p2 = save_one("Second conclusion");
    let p3 = save_one("Third conclusion");

    assert!(p1.to_string_lossy().ends_with("-same-title.md"), "{}", p1.display());
    assert!(p2.to_string_lossy().ends_with("-same-title-2.md"), "{}", p2.display());
    assert!(p3.to_string_lossy().ends_with("-same-title-3.md"), "{}", p3.display());
    assert_ne!(p1, p2);
    assert_ne!(p2, p3);

    let first_text = std::fs::read_to_string(&p1).unwrap();
    assert!(first_text.contains("First conclusion") && !first_text.contains("Second conclusion"), "{first_text}");
    assert!(std::fs::read_to_string(&p2).unwrap().contains("Second conclusion"));
    assert!(std::fs::read_to_string(&p3).unwrap().contains("Third conclusion"));
}

#[test]
fn lib_10_no_project_and_unsettled_copy_refuse_and_name_project_start() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let plain = t.path().join("plain-dir");
    std::fs::create_dir_all(plain.join("src")).unwrap();
    std::fs::write(plain.join("src/a.rs"), "fn a() {}\n").unwrap();
    let lib_s = arg(&lib);

    // No project (`Place::None`): saved in `unfiled`, naming the folder its pointers are read from, and found from anywhere.
    let (out, _, code) = run_in(
        &plain,
        &[
            "finding",
            "save",
            "--question",
            "Q",
            "--conclusion",
            "C",
            "--status",
            "open",
            "--evidence",
            "src/a.rs#L1",
            "--library",
            &lib_s,
        ],
    );
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("projects/unfiled/findings/"), "{out}");
    let saved = std::fs::read_dir(lib.join("projects/unfiled/findings")).unwrap().next().unwrap().unwrap().path();
    let saved = std::fs::read_to_string(saved).unwrap();
    assert!(saved.contains(&format!("folder: \"{}\"", plain.canonicalize().unwrap().display())), "{saved}");
    assert!(!plain.join(project::FILE).exists(), "saving must not start a project");

    // Unsettled copy (`Place::Copy`): refuses naming `--as` and `--new`, writing nothing.
    let orig = t.path().join("orig");
    let _id = start_project(&orig, &lib, &["--name", "Orig"]);
    let copy = t.path().join("copy");
    std::fs::create_dir_all(copy.join("src")).unwrap();
    std::fs::copy(orig.join(project::FILE), copy.join(project::FILE)).unwrap();
    std::fs::write(copy.join("src/a.rs"), "fn a() {}\n").unwrap();

    let lib_before = snapshot(&lib);
    let (cout, _, ccode) = run_in(
        &copy,
        &[
            "finding",
            "save",
            "--question",
            "Q",
            "--conclusion",
            "C",
            "--status",
            "open",
            "--evidence",
            "src/a.rs#L1",
            "--library",
            &lib_s,
        ],
    );
    assert_eq!(ccode, 2, "{cout}");
    assert!(cout.contains("a copy of") && cout.contains("project start --as") && cout.contains("project start --new"), "{cout}");
    assert_eq!(snapshot(&lib), lib_before, "refused save in unsettled copy must write nothing");
}

#[test]
fn lib_10_oversized_stdin_body_is_refused_without_writing() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("big-body");
    let _id = start_project(&proj, &lib, &["--name", "Big body"]);
    let lib_s = arg(&lib);

    std::fs::create_dir_all(proj.join("src")).unwrap();
    std::fs::write(proj.join("src/a.rs"), "fn a() {}\n").unwrap();

    let before = snapshot(&lib);
    let oversized = "x".repeat(64 * 1024 + 1);
    let (out, _, code) = run_in_with_stdin(
        &proj,
        &[
            "finding",
            "save",
            "--question",
            "Q",
            "--conclusion",
            "C",
            "--status",
            "open",
            "--evidence",
            "src/a.rs#L1",
            "-",
            "--library",
            &lib_s,
        ],
        &oversized,
    );
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("too large"), "{out}");
    assert_eq!(snapshot(&lib), before, "oversized stdin must write nothing");
}

#[test]
fn lib_10_lib_3_evidence_may_be_a_library_record_but_never_one_of_a_separate_project() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let (here, open, secret) = (t.path().join("here"), t.path().join("open"), t.path().join("secret"));
    let id_here = start_project(&here, &lib, &["--name", "Here"]);
    let id_open = start_project(&open, &lib, &["--name", "Open"]);
    let id_secret = start_project(&secret, &lib, &["--name", "Secret", "--separate"]);
    for id in [&id_here, &id_open, &id_secret] {
        let dir = lib.join(format!("projects/{id}/research"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("note.md"), "# Note\n\nThe banner got almost no clicks.\n").unwrap();
    }
    std::os::unix::fs::symlink(lib.join(format!("projects/{id_secret}/research/note.md")), lib.join(format!("projects/{id_open}/research/link.md"))).unwrap();
    let save = |pointer: &str| {
        let args = ["finding", "save", "--question", "Banner?", "--conclusion", "No clicks", "--status", "ruled_out", "--evidence", pointer, "--library", &arg(&lib)];
        run_in(&here, &args)
    };
    for id in [&id_here, &id_open] {
        let (out, _, code) = save(&format!("projects/{id}/research/note.md#L3"));
        assert_eq!(code, 0, "{out}");
        let file = out.lines().nth(1).unwrap();
        let (out, _, code) = run_in(&here, &["check", file, "--library", &arg(&lib)]);
        assert_eq!(code, 0, "{out}");
    }
    let before = snapshot(&lib);
    for pointer in [
        format!("projects/{id_secret}/research/note.md#L3"),
        format!("projects/{id_open}/../{id_secret}/research/note.md#L3"),
        format!("projects/{id_open}/research/link.md#L3"),
        format!("projects/{id_here}/research/note.md#L99"),
        ".local/projects.toml#L1".to_string(),
    ] {
        let (out, _, code) = save(&pointer);
        assert!(code != 0 && out.contains("nothing written"), "{pointer}: {out}");
    }
    assert_eq!(snapshot(&lib), before, "a refused finding writes nothing");
}

#[test]
fn lib_20_chk_15_lib_21_delphi_adds_to_the_projects_own_files_and_leaves_nothing_of_its_own_in_finished_work() {
    let t = tempfile::tempdir().unwrap();
    let (lib, proj) = (t.path().join("library"), t.path().join("picker"));
    std::fs::create_dir_all(proj.join("sources")).unwrap();
    std::fs::create_dir_all(proj.join(".hidden")).unwrap();
    for i in 1..=9 {
        std::fs::write(proj.join(format!("sources/s{i}.txt")), "The proxy closes idle connections after 45 seconds.\n").unwrap();
    }
    std::fs::write(proj.join("brief.md"), "# Brief\n").unwrap();
    let id = start_project(&proj, &lib, &["--name", "Picker"]);
    let lib_s = arg(&lib);

    // The project's own files come first in the index note.
    let save = ["decision", "save", "Ping every 20 seconds on upgraded connections.", "--also-called", " WebSocket,, live socket ", "--library", &lib_s];
    let (out, err, code) = run_in(&proj, &save);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.starts_with("Saved D-1 for this project (Picker): \"Ping every 20 seconds on upgraded connections.\" [also called: WebSocket, live socket] State: open.\n"), "{out}");
    let note = std::fs::read_to_string(proj.join(index_note::FILE)).unwrap();
    let files = note.find("- brief.md\n- sources/: s1.txt, s2.txt, s3.txt, s4.txt, s5.txt, s6.txt, s7.txt, s8.txt and 1 more\n").expect(&note);
    assert!(files < note.find("## Decisions in force").unwrap() && !note.contains(".hidden"), "{note}");

    // Another name finds a decision and a finding whose own words differ; a bad list of names writes nothing.
    let finding = ["finding", "save", "--question", "Why do screens go stale?", "--conclusion", "The proxy drops quiet connections", "--status", "confirmed", "--evidence", "sources/s1.txt#L1", "--also-called", "WebSocket timeout", "--library", &lib_s];
    let (out, err, code) = run_in(&proj, &finding);
    assert_eq!(code, 0, "{out}{err}");
    let (out, _, code) = run_in(&proj, &["library", "search", "websocket", "--library", &lib_s]);
    assert!(code == 0 && out.contains("decisions.md") && out.contains("Ping every 20 seconds") && out.contains("findings/"), "{out}");
    let before = snapshot(&lib);
    for bad in ["", "a [b]", &"x".repeat(121)] {
        let (_, _, code) = run_in(&proj, &["decision", "save", "Something else.", "--also-called", bad, "--library", &lib_s]);
        assert_eq!(code, 2, "{bad}");
    }
    assert_eq!(snapshot(&lib), before);

    // Replacing keeps the old entry's names with it.
    let (out, err, code) = run_in(&proj, &["decision", "save", "Ping every 15 seconds.", "--replaces", "D-1", "--library", &lib_s]);
    assert_eq!(code, 0, "{out}{err}");
    let list = std::fs::read_to_string(lib.join("projects").join(&id).join("decisions.md")).unwrap();
    assert!(list.contains("replaced by D-2): \"Ping every 20 seconds on upgraded connections.\" [also called: WebSocket, live socket]"), "{list}");

    // Another project finds the decision in force and not the one it replaced; a project marked separate gives none.
    let (other, apart) = (t.path().join("depot"), t.path().join("apart"));
    start_project(&other, &lib, &["--name", "Depot"]);
    start_project(&apart, &lib, &["--name", "Apart", "--separate"]);
    let (out, _, code) = run_in(&apart, &["decision", "save", "Ping the sealed bidder every hour.", "--library", &lib_s]);
    assert_eq!(code, 0, "{out}");
    let (out, _, code) = run_in(&other, &["library", "search", "ping", "--library", &lib_s]);
    assert!(code == 0 && out.contains("[project: Picker]") && out.contains("every 15 seconds"), "{out}");
    assert!(!out.contains("every 20 seconds") && !out.contains("sealed bidder"), "{out}");

    // Words spread over two decisions, or found only inside a longer word, are not a match.
    let (out, _, _) = run_in(&other, &["decision", "save", "We are dropping the paper forms.", "--library", &lib_s]);
    assert!(out.starts_with("Saved D-1"), "{out}");
    let (out, _, _) = run_in(&other, &["library", "search", "ping", "--project", "Depot", "--library", &lib_s]);
    assert!(!out.contains("paper forms"), "{out}");
    let (out, _, _) = run_in(&proj, &["library", "search", "seconds", "bidder", "--library", &lib_s]);
    assert!(out.contains("0 files match"), "{out}");

    // Finished work: an id this library holds and a phrase about its records are reported; an unknown id is not.
    let work = proj.join("brief.md");
    std::fs::write(&work, "Ping every 15 seconds (D-2).\nHolders of a D-3 visa may apply.\nOur notes show it works.\n").unwrap();
    let (out, _, code) = run_in(&proj, &["check", "brief.md", "--finished", "--library", &lib_s]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("brief.md:1: CHK-15 failed: `D-2`") && out.contains("brief.md:3: CHK-15 failed: `our notes show`") && !out.contains("D-3"), "{out}");
    std::fs::write(&work, "Ping every 15 seconds.\n").unwrap();
    assert_eq!(run_in(&proj, &["check", "brief.md", "--finished", "--library", &lib_s]).2, 0);
}

#[test]
fn chk_15_finished_catches_punctuated_delphi_and_allows_harmless_words() {
    let t = tempfile::tempdir().unwrap();
    let (lib, proj) = (t.path().join("library"), t.path().join("work"));
    std::fs::create_dir_all(&proj).unwrap();
    start_project(&proj, &lib, &["--name", "Work"]);
    let lib_s = arg(&lib);

    // Every standalone or punctuated mention of Delphi must fail CHK-15.
    for (label, text) in [
        ("period", "Recorded in Delphi.\n"),
        ("possessive", "Per Delphi's notes.\n"),
        ("parenthesized", "See (Delphi) for details.\n"),
        ("end of line", "Stored in Delphi\n"),
        ("index file once", "See DELPHI-INDEX.md for links.\n"),
    ] {
        let p = proj.join("doc.md");
        std::fs::write(&p, text).unwrap();
        let (out, _, code) = run_in(&proj, &["check", "doc.md", "--finished", "--library", &lib_s]);
        assert_eq!(code, 1, "{label}: expected failure:\n{out}");
        assert!(out.contains("CHK-15 failed"), "{label}: {out}");
        if label == "index file once" {
            assert_eq!(out.matches("CHK-15 failed").count(), 1, "delphi-index.md should fail once: {out}");
        }
    }

    // Harmless words containing "delphi" as a substring must NOT be stopped.
    for (label, text) in [
        ("Adelphi", "Graduated from Adelphi University in 2020.\n"),
        ("Philadelphia", "The harbour meeting was held in Philadelphia this spring.\n"),
        ("Delphic", "The forecast sounded Delphic rather than concrete.\n"),
    ] {
        let p = proj.join("clean.md");
        std::fs::write(&p, text).unwrap();
        let (out, _, code) = run_in(&proj, &["check", "clean.md", "--finished", "--library", &lib_s]);
        assert_eq!(code, 0, "{label}: harmless text must pass:\n{out}");
        assert!(out.contains("no decision id or record phrase left in"), "{label}: {out}");
    }
}

#[test]
fn lib_10_a_word_of_the_hypothesis_beside_its_evidence_is_no_pointer() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("tides");
    start_project(&proj, &lib, &["--name", "Tides"]);
    std::fs::write(proj.join("clock.txt"), "The clock was checked: no drift.\n").unwrap();
    let lib_s = arg(&lib);
    for given in ["No answer from localhost:8080 [source: clock.txt#L1]", "The curve is s-shaped [source: clock.txt#L1]", "No answer from localhost:8080 - clock.txt#L1", "The old name was gone.rs:12, not clock.txt#L1", "The curve is s-shaped ([source: clock.txt#L1])", "The curve is s-shaped (in clock.txt#L1)"] {
        let (out, err, code) = run_in(&proj, &["finding", "save", "--question", "Why late?", "--conclusion", "The wall slows it", "--status", "likely", "--evidence", "clock.txt#L1", "--ruled-out", given, "--library", &lib_s]);
        assert_eq!(code, 0, "refused, though the evidence it names is there: {given}\n{out}{err}");
    }
}

#[test]
fn lib_10_lib_27_corroborates_ruled_out_and_the_last_day_are_all_kept_and_found() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("ferry");
    let id = start_project(&proj, &lib, &["--name", "Ferry"]);
    std::fs::write(proj.join("fares.txt"), "The crossing costs what the board says.\nThe board is read each morning.\nNo seaplane runs here.\n").unwrap();
    let lib_s = arg(&lib);
    let day = delphi_next::status::format_date(std::time::SystemTime::now() + std::time::Duration::from_secs(10 * 86_400));
    let args = ["finding", "save", "--question", "What does it cost?", "--conclusion", "The board has the fare", "--status", "likely", "--evidence", "fares.txt#L1", "--corroborates", "fares.txt#L2", "--ruled-out", "SEAPLANE runs: fares.txt#L3", "--valid-until", &day, "--library", &lib_s];
    let (out, err, code) = run_in(&proj, &args);
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains(&format!("valid until {day}")), "{out}");
    let dir = lib.join("projects").join(&id).join("findings");
    let file = std::fs::read_dir(&dir).unwrap().flatten().next().unwrap().path();
    let text = std::fs::read_to_string(&file).unwrap();
    for part in ["evidence:\n  - ", "corroborates:\n  - ", "ruled_out:\n  - ", &format!("valid_until: {day}\n"), "fares.txt#L2", "SEAPLANE runs"] {
        assert!(text.contains(part), "{part}: {text}");
    }
    let (found, err, code) = run_in(&proj, &["library", "search", "SEAPLANE", "--library", &lib_s]);
    assert_eq!(code, 0, "{found}{err}");
    assert!(found.contains(file.file_name().unwrap().to_str().unwrap()) && found.contains(&day), "{found}");
    let (found, _, _) = run_in(&proj, &["library", "search", "fare", "--library", &lib_s]);
    assert!(found.contains(&day), "the last day is shown on a hit for the conclusion too: {found}");
}

#[test]
fn lib_10_comma_before_ruled_out_pointer_and_hints_on_auto_bracketed_words() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("tides");
    let id = start_project(&proj, &lib, &["--name", "Tides"]);
    std::fs::write(proj.join("clock.txt"), "The clock was checked: no drift.\n").unwrap();
    write_source(&lib, &id, "tide-1");
    let lib_s = arg(&lib);
    let save = |given: &str| run_in(&proj, &["finding", "save", "--question", "Why late?", "--conclusion", "The wall slows it", "--status", "likely", "--evidence", "clock.txt#L1", "--ruled-out", given, "--library", &lib_s]);
    for given in ["A slow clock,clock.txt#L1", "A slow clock: s-tide-1,clock.txt#L1"] {
        let (out, err, code) = save(given);
        assert_eq!(code, 0, "{given}: {out}{err}");
    }
    let (out, err, code) = save("No answer from localhost:8080, clock.txt#L1");
    let all = out + &err;
    assert!(code != 0 && all.contains("`localhost:8080` does not resolve") && all.contains("read as a pointer"), "{all}");
}

#[test]
fn lib_10_what_a_comma_or_semicolon_does_in_ruled_out() {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    let proj = t.path().join("tides");
    let id = start_project(&proj, &lib, &["--name", "Tides"]);
    std::fs::write(proj.join("clock.txt"), "The clock was checked: no drift.\n").unwrap();
    std::fs::write(proj.join("tides,2026.txt"), "The clock was checked: no drift.\n").unwrap();
    std::fs::write(proj.join("tides;2026.txt"), "The clock was checked: no drift.\n").unwrap();
    write_source(&lib, &id, "tide-1");
    let lib_s = arg(&lib);
    let mut said = String::new();
    let mut bad = false;
    for (given, want) in [
        ("A slow clock: tides,2026.txt#L1", true),
        ("A slow clock: tides;2026.txt#L1", true),
        ("The curve is not straight,s-shaped", false),
        ("Fog, rain; and \"wind,waves\"", false),
        ("Mr Ito, Ms Li,Bob", false),
        ("Rain (as she said, \"never\"); s-tide-1,clock.txt#L1", true),
        ("Ratio 1,000:1", false),
        ("Slow clock,[source: clock.txt#L1]", true),
        ("Slow clock,s-tide-1;", true),
    ] {
        let (out, err, code) = run_in(&proj, &["finding", "save", "--question", "Why late?", "--conclusion", "The wall slows it", "--status", "likely", "--evidence", "clock.txt#L1", "--ruled-out", given, "--library", &lib_s]);
        let kept = out.lines().find(|l| l.ends_with(".md") && l.starts_with('/')).map(|p| std::fs::read_to_string(p).unwrap().split_once("ruled_out:\n").unwrap().1.lines().next().unwrap().to_string());
        bad |= (code == 0) != want;
        said.push_str(&format!("{given} => {code} {kept:?} {}\n", if code == 0 { String::new() } else { out + &err }));
    }
    assert!(!bad, "{said}");
}
