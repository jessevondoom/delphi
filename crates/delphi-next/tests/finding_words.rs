//! A finding's own words are held to what its evidence names (CHK-3, CHK-4, CHK-6, CHK-8), recall finds it by rule and path (LIB-10), and a
//! mark typed as a status is reported (CHK-2).

use std::path::{Path, PathBuf};
use std::process::Command;

struct Desk {
    _t: tempfile::TempDir,
    lib: PathBuf,
    proj: PathBuf,
    id: String,
}

const TIDE: &str = "The tide in the estuary turns later than on the open coast. Engineers found a lag of about 62 minutes in 2004.\n";

impl Desk {
    fn new() -> Desk {
        let t = tempfile::tempdir().unwrap();
        let (lib, proj) = (t.path().join("library"), t.path().join("glaciers"));
        std::fs::create_dir_all(proj.join("src")).unwrap();
        std::fs::write(proj.join("src.md"), "The glacier rose 4.5 metres in 1950.\n\n\n\n\n\n\n\n\n\nThe operator said: \"never round the figures up\".\n").unwrap();
        std::fs::write(proj.join("results.txt"), "run 1: 40 of 60\nrun 2: 44 of 60\n").unwrap();
        let mut d = Desk { _t: t, lib, proj, id: String::new() };
        let (out, code) = d.run(&["project", "start", "--json"]);
        assert_eq!(code, 0, "{out}");
        d.id = serde_json::from_str::<serde_json::Value>(&out).unwrap()["id"].as_str().unwrap().into();
        let hash = delphi_next::library::sha256_hex(TIDE.as_bytes());
        std::fs::create_dir_all(d.lib.join(".captures")).unwrap();
        std::fs::write(d.lib.join(format!(".captures/{hash}.txt")), TIDE).unwrap();
        d.put("sources/tide-1.md", &format!("---\naddress: https://example.org/tide\ntitle: \"Tide\"\nproject: \"{}\"\nsha256: {hash}\nhttp_status: 200\n---\n", d.id));
        d
    }

    fn put(&self, rel: &str, text: &str) -> String {
        let path = self.lib.join("projects").join(&self.id).join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path.to_string_lossy().into_owned()
    }

    fn run_in(&self, dir: &Path, args: &[&str]) -> (String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_delphi"))
            .current_dir(dir)
            .env("HOME", "/nonexistent-delphi-home")
            .env_remove("DELPHI_NEXT_HOME")
            .env_remove("XDG_CONFIG_HOME")
            .args(args)
            .args(["--library", &self.lib.to_string_lossy()])
            .output()
            .unwrap();
        (String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr), o.status.code().unwrap_or(-1))
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        self.run_in(&self.proj, args)
    }

    fn save(&self, conclusion: &str, status: &str, evidence: &[&str], more: &[&str]) -> (String, i32) {
        let mut args = vec!["finding", "save", "--question", "What was found?", "--conclusion", conclusion, "--status", status];
        evidence.iter().for_each(|e| args.extend(["--evidence", e]));
        args.extend(more);
        self.run(&args)
    }

    fn saved(&self) -> usize {
        std::fs::read_dir(self.lib.join("projects").join(&self.id).join("findings")).map_or(0, |d| d.count())
    }
}

const WRONG: &str = "It rose 99 metres in 1850: \"the glacier rose 99 metres in 1850\" [s-doesnotexist]";

#[test]
fn chk_3_chk_4_a_confirmed_finding_with_a_false_quote_or_marker_is_not_saved() {
    let d = Desk::new();
    let (out, code) = d.save(WRONG, "confirmed", &["src.md#L1"], &[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("CHK-3 failed: `s-doesnotexist` names no source"), "{out}");
    assert!(out.contains("CHK-4 failed: the quotation is in nothing the finding cites"), "{out}");
    assert!(out.contains("99, 1850 are not in what this cites"), "{out}");
    assert!(out.contains("nothing written") && out.contains("--status likely"), "{out}");
    assert_eq!(d.saved(), 0);

    // It can still be kept as likely, and then the check goes on saying what is wrong.
    let (out, code) = d.save(WRONG, "likely", &["src.md#L1"], &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("CHK-4 failed"), "{out}");
    let file = out.lines().nth(1).unwrap().to_string();
    let (out, code) = d.run(&["check", &file]);
    assert_eq!(code, 1, "{out}");
}

#[test]
fn chk_6_a_number_no_captured_source_holds_fails_and_one_from_a_file_is_noted() {
    let d = Desk::new();
    let (out, code) = d.save("The lag is 75 minutes.", "confirmed", &["s-tide-1"], &[]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("CHK-6 failed: 75 is not in"), "{out}");
    let (out, code) = d.save("The lag is 62 minutes.", "confirmed", &["s-tide-1"], &[]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("CHK-6"), "{out}");
    // Worked out from our own results: said, and saved.
    let (out, code) = d.save("Runs passed 70% of the time.", "confirmed", &["results.txt#L1-L2"], &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("CHK-6 noted: 70% is not in"), "{out}");
}

#[test]
fn chk_4_chk_6_sound_findings_are_not_stopped() {
    let d = Desk::new();
    // Each number needs one of the sources, not all of them.
    let (out, code) = d.save("The glacier rose 4.5 metres, and the tide lags 62 minutes.", "confirmed", &["src.md#L1", "s-tide-1"], &[]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("CHK-6") && !out.contains("CHK-4"), "{out}");
    // The operator's words, at the lines named and elsewhere in that file.
    let said = "The operator wants raw figures: \"never round the figures up\"";
    let (out, code) = d.save(said, "confirmed", &["src.md#L11"], &[]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("CHK-4"), "{out}");
    let (out, code) = d.save(said, "confirmed", &["src.md#L1"], &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("CHK-4 noted: the quote stands elsewhere"), "{out}");
}

#[test]
fn chk_8_two_findings_with_different_figures_for_one_passage_name_both_places() {
    let d = Desk::new();
    let front = |c: &str| format!("---\nstatus: likely\nquestion: \"q\"\nconclusion: \"{c}\"\nevidence:\n  - \"[s-tide-1]\"\n---\nNotes.\n");
    let quote = "\\\"Engineers found a lag of about\\\"";
    let a = d.put("findings/a.md", &front(&format!("The lag is 62: {quote}")));
    d.put("findings/b.md", &front(&format!("The lag is 71: {quote}")));
    let (out, _) = d.run(&["check", &a]);
    assert!(out.contains("CHK-8 noted: states 62") && out.contains("findings/b.md:1 states 71"), "{out}");
}

#[test]
fn lib_10_a_finding_names_its_rules_and_paths_and_recall_finds_it_by_them() {
    let d = Desk::new();
    std::fs::create_dir_all(d.proj.join("spec")).unwrap();
    std::fs::write(d.proj.join("spec/CORE.md"), "**ICE-4 (v0)** Heights are never rounded.\n").unwrap();
    std::fs::write(d.proj.join("src/height.rs"), "fn height() {}\n").unwrap();
    let (out, code) = d.save("Heights are kept raw.", "confirmed", &["src.md#L1"], &["--rule", "ICE-4", "--path", "src/nowhere.rs"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("the project has no `src/nowhere.rs`"), "{out}");
    let (out, code) = d.save("Heights are kept raw.", "confirmed", &["src.md#L1"], &["--rule", "ICE-4", "--path", "./src/height.rs"]);
    assert_eq!(code, 0, "{out}");
    let file = out.lines().nth(1).unwrap().to_string();
    let front = delphi_next::frontmatter::split(&std::fs::read_to_string(&file).unwrap()).0;
    assert_eq!((front.list("rules"), front.list("paths")), (vec!["ICE-4".to_string()], vec!["src/height.rs".to_string()]));

    let rel = file[file.find("projects/").unwrap()..].to_string();
    let (out, code) = d.run(&["recall", "record", "--from", &rel, "--cue", "Keep raw values"]);
    assert_eq!(code, 0, "{out}");
    let task = d.proj.join("task.md");
    for (words, path) in [("Mend ICE-4 now.\n", "elsewhere.md"), ("Tidy up.\n", "src/height.rs")] {
        std::fs::write(&task, words).unwrap();
        let (out, code) = d.run(&["recall", "brief", "--role", "builder", "--task-file", &task.to_string_lossy(), "--path", path]);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains(&rel), "{words}{out}");
    }
}

#[test]
fn lib_10_a_file_pointer_is_read_from_the_projects_folder_wherever_it_is_run() {
    let d = Desk::new();
    let args = ["finding", "save", "--question", "q", "--conclusion", "It rose.", "--status", "confirmed", "--evidence", "src.md#L1"];
    let (out, code) = d.run_in(&d.proj.join("src"), &args);
    assert_eq!(code, 0, "{out}");
    let file = out.lines().nth(1).unwrap().to_string();
    let (out, code) = d.run_in(&d.lib, &["check", &file]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn chk_2_a_mark_typed_as_a_claims_status_is_reported() {
    let d = Desk::new();
    let claim = d.put("claims/lag.md", "---\nstatement: \"The lag is 62 minutes.\"\nsources: [tide-1]\nquote: \"a lag of about 62 minutes\"\nstatus: checked\n---\n");
    let (out, code) = d.run(&["check", &claim]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("CHK-2 ignored: a mark typed into the file (`status: checked`)") && out.contains("1 typed marks ignored"), "{out}");
}
