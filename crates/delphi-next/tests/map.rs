//! Contract tests for `library map` (LIB-26), on a library made for each test.

use delphi_next::library::sha256_hex;
use std::path::PathBuf;
use std::process::Command;

struct World {
    _temp: tempfile::TempDir,
    root: PathBuf,
}

impl World {
    fn new() -> World {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        std::fs::create_dir_all(root.join("project")).unwrap();
        std::fs::create_dir_all(root.join("library/.captures")).unwrap();
        World { root, _temp: temp }
    }

    fn write(&self, rel: &str, text: &str) {
        let path = self.root.join("library").join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// A source with `text`; `read` is a `read_…` kind for this text, or nothing for `read: none`.
    fn source(&self, id: &str, address: &str, text: &str, read: &str, more: &str) {
        let sha = sha256_hex(text.as_bytes());
        self.write(&format!(".captures/{sha}.txt"), text);
        let read = match read {
            "" => "read: none".to_string(),
            "read_part" => format!("read_part: \"2026-12-01T10:00:00Z; text {}; lines 1-1 of 2\"", &sha[..16]),
            kind => format!("{kind}: \"2026-12-01T10:00:00Z; text {}\"", &sha[..16]),
        };
        self.write(&format!("projects/unfiled/sources/{id}.md"), &format!("---\ntitle: \"The {id} page\"\naddress: \"{address}\"\ncaptured: 2026-11-30\nsha256: {sha}\ncitable: yes\n{more}{read}\n---\n"));
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        let out = Command::new(env!("CARGO_BIN_EXE_delphi")).args(["library", "map"]).args(args).arg("--library").arg(self.root.join("library")).current_dir(self.root.join("project")).env("HOME", "/nonexistent-delphi-home").env_remove("DELPHI_NEXT_HOME").env_remove("XDG_CONFIG_HOME").output().unwrap();
        (String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr), out.status.code().unwrap_or(-1))
    }

    fn ok(&self, args: &[&str]) -> String {
        let (out, code) = self.run(args);
        assert_eq!(code, 0, "{args:?}: {out}");
        out
    }

    /// Every file but the cache, and the ignore file that comes with it.
    fn files(&self) -> Vec<(PathBuf, Vec<u8>)> {
        let mut all: Vec<_> = walkdir::WalkDir::new(self.root.join("library")).into_iter().flatten().filter(|e| e.file_type().is_file() && !e.path().to_string_lossy().contains("/.cache/") && e.file_name() != ".gitignore").map(|e| (e.path().to_path_buf(), std::fs::read(e.path()).unwrap())).collect();
        all.sort();
        all
    }
}

const TIDE: &str = "The tide in the estuary turns 62 minutes later than on the open coast, as the engineers at the harbour wall recorded.\nThe lag grows in spring.\n";

/// One source with a claim, a finding and a page on it, and a page on the claim.
fn cited() -> World {
    let w = World::new();
    w.source("tide", "https://harbour.example/tide", TIDE, "read_part", "licence: \"https://l.example/by\"\nlicence_from: \"a licence link in the page\"\nlicence_seen: \"2026-11-30\"\npublished: \"2024-02-03\"\npublisher: \"The Harbour Office\"\noriginal: \"https://doi.org/10.1000/tide.7\"\noriginal_from: \"the caller's word\"\n");
    w.write("projects/unfiled/claims/lag.md", "---\nstatement: \"The tide turns 62 minutes later.\"\nquote: \"The tide in the estuary turns 62 minutes later than on the open coast\"\nsources: [tide]\n---\n");
    w.write("projects/unfiled/findings/lag.md", "---\ntitle: \"Lag\"\nstatus: likely\nquestion: \"How long?\"\nconclusion: \"The lag is 62 minutes.\"\nevidence:\n  - \"[s-tide]\"\n---\nThe lag is 62 minutes.\n");
    w.write("projects/unfiled/pages/tides.md", "---\ntitle: \"Tides\"\n---\nThe tide turns 62 minutes later than on the open coast [s-tide].\n");
    w.write("projects/unfiled/pages/quay.md", "---\ntitle: \"The quay\"\n---\nThe tide turns later here [c-lag].\n");
    w
}

#[test]
fn lib_26_1_a_claim_a_finding_and_a_page_on_one_source() {
    let w = cited();
    let before = w.files();
    let out = w.ok(&["s-tide"]);
    assert!(out.contains("claims that rest on it: 1\n- c-lag (quote found"), "{out}");
    assert!(out.contains("findings that rest on it: 1\n- projects/unfiled/findings/lag.md (likely) The lag is 62 minutes."), "{out}");
    assert!(out.contains("pages that rest on it: 2\n") && out.contains("- projects/unfiled/pages/tides.md (check: ") && out.contains("- projects/unfiled/pages/quay.md (check: "), "one of them through the claim: {out}");
    for line in ["how far read: in part, lines 1 of 2, on 2026-12-01", "published: 2024-02-03", "publisher: The Harbour Office", "licence: https://l.example/by (a licence link in the page, seen 2026-11-30)", "goes back to: https://doi.org/10.1000/tide.7 (the caller's word; not held here)", "registries: not looked up"] {
        assert!(out.contains(line), "{line}: {out}");
    }
    let out = w.ok(&["projects/unfiled/pages/quay.md"]);
    assert!(out.contains("sources behind it: 1\n") && out.contains("s-tide: in part") && out.contains("s-tide through c-lag"), "{out}");
    let out = w.ok(&["harbour", "engineers"]);
    assert!(out.contains("by how far they were read: 1\n") && out.contains("4 works rest on it"), "{out}");
    assert_eq!(w.files(), before, "it writes only the cache");
    assert_eq!(w.run(&["s-nothing"]).1, 2);
    assert_eq!(w.run(&[]).1, 2);
}

#[test]
fn lib_26_2_an_abstract_page_and_the_full_text_are_one_paper() {
    let w = World::new();
    w.source("abs", "https://arxiv.org/abs/3101.00005v1", "We weigh the weed in stilling wells and find a shorter lag than others did before us.\n", "read_abstract", "");
    w.source("full", "https://arxiv.org/pdf/3101.00005v2", "We weigh the weed in stilling wells, all of it, and this is the whole of the paper on it.\n", "", "");
    w.write("projects/unfiled/pages/weed.md", "---\ntitle: \"Weed\"\n---\nWeed shortens the lag [s-abs] [s-full].\n");
    for args in [vec!["weed"], vec!["--unread"], vec!["projects/unfiled/pages/weed.md"]] {
        let out = w.ok(&args);
        let lines: Vec<&str> = out.lines().filter(|l| l.contains("s-abs") || l.contains("s-full")).collect();
        assert!(lines.len() == 1 && lines[0].contains("(arXiv:3101.00005)") && lines[0].contains("s-abs: abstract, on 2026-12-01") && lines[0].contains("s-full: unread"), "{out}");
    }
    // Once the full text is read the paper is.
    w.source("full", "https://arxiv.org/pdf/3101.00005v2", "We weigh the weed in stilling wells, all of it, and this is the whole of the paper on it.\n", "read_full", "");
    assert!(w.ok(&["--unread"]).contains("cited and not read in full, the most used first: none"));
}

#[test]
fn lib_26_3_a_paper_named_and_not_held_is_a_lead_and_in_no_search() {
    let w = World::new();
    w.source("review", "https://journal.example/review", "A review of the lag of estuary tides over many years.\nReferences: arXiv:3101.00007v2; doi:10.1000/lag.3; https://pubmed.ncbi.nlm.nih.gov/99000001/; arXiv:3101.00008\n", "read_full", "");
    w.source("half", "https://journal.example/half", "Another review, of which only the start was read by anyone.\nReferences: arXiv:3101.00009\n", "read_part", "");
    w.source("held", "https://arxiv.org/abs/3101.00008", "The paper that is held here, on the lag of tides at the harbour wall.\n", "", "");
    let out = w.ok(&["--unread"]);
    assert!(out.contains("not held here: 3\n") && ["arXiv:3101.00007", "doi:10.1000/lag.3", "PMID:99000001"].iter().all(|id| out.contains(&format!("- {id}, named by s-review"))), "{out}");
    assert!(!out.contains("3101.00008") && !out.contains("3101.00009") && out.contains("are no evidence"), "{out}");
    let named = w.ok(&["s-review"]);
    assert!(named.contains("held sources that its text names: 1\n") && named.contains("s-held: unread"), "{named}");
    let found = Command::new(env!("CARGO_BIN_EXE_delphi")).args(["library", "search", "3101.00007", "--library"]).arg(w.root.join("library")).current_dir(w.root.join("project")).env("HOME", "/nonexistent-delphi-home").output().unwrap();
    let found = String::from_utf8_lossy(&found.stdout).into_owned();
    assert!(!found.contains("lead") && found.contains("1 files match") && found.contains("sources/review.md"), "only the page that names it: {found}");
}

#[test]
fn lib_26_4_a_separate_projects_records_are_left_out_and_counted() {
    let w = cited();
    std::fs::create_dir_all(w.root.join("hidden")).unwrap();
    let made = Command::new(env!("CARGO_BIN_EXE_delphi")).args(["project", "start", "--separate", "--name", "Hidden", "--json", "--library"]).arg(w.root.join("library")).current_dir(w.root.join("hidden")).env("HOME", "/nonexistent-delphi-home").output().unwrap();
    let made: serde_json::Value = serde_json::from_slice(&made.stdout).unwrap();
    let id = made["id"].as_str().unwrap();
    w.write(&format!("projects/{id}/sources/secret.md"), "---\ntitle: \"Secret tide\"\naddress: \"https://secret.example/tide\"\n---\n");
    w.write(&format!("projects/{id}/pages/secret.md"), "---\ntitle: \"Secret\"\n---\nThe tide [s-tide].\n");
    for args in [vec!["tide"], vec!["s-tide"], vec!["--unread"], vec!["--unread", "--all"]] {
        let out = w.ok(&args);
        assert!(!out.to_lowercase().contains("secret") && out.contains("left out: 2 records of separate projects\n"), "{out}");
    }
    assert_eq!(w.run(&["s-secret"]).1, 2);
    let (out, _) = w.run(&[&format!("projects/{id}/pages/secret.md")]);
    assert!(!out.contains("s-tide"), "{out}");
}

#[test]
fn lib_26_5_the_same_answer_without_an_index() {
    let w = cited();
    let ask = |w: &World| (w.ok(&["tide"]), w.ok(&["s-tide"]), w.ok(&["--unread"]));
    Command::new(env!("CARGO_BIN_EXE_delphi")).args(["library", "search", "tide", "--library"]).arg(w.root.join("library")).current_dir(w.root.join("project")).env("HOME", "/nonexistent-delphi-home").output().unwrap();
    assert!(w.root.join("library/.cache/index.json").is_file());
    let with = ask(&w);
    std::fs::remove_dir_all(w.root.join("library/.cache")).unwrap();
    assert_eq!(ask(&w), with);
}

#[test]
fn lib_26_6_a_correction_on_record_shows_with_its_day() {
    let w = World::new();
    w.source("paper", "https://doi.org/10.1000/tide.7", TIDE, "", "registry:\n  - \"Crossref 2026-12-20: found; a correction of 2025-03-01, https://doi.org/10.1000/tide.7c\"\nlooked_up: 2026-12-20\n");
    let out = w.ok(&["s-paper"]);
    assert!(out.contains("registries, asked on 2026-12-20:\n- Crossref 2026-12-20: found; a correction of 2025-03-01, https://doi.org/10.1000/tide.7c\n"), "{out}");
}

#[test]
fn lib_26_a_list_has_twelve_lines_and_files_of_this_computer_are_counted() {
    let w = World::new();
    let mut page = String::from("---\ntitle: \"All\"\n---\n");
    for i in 0..15 {
        w.source(&format!("p{i:02}"), &format!("https://p{i}.example/a"), &format!("Tide table number {i} of the harbour office, with the times of high water for the whole year.\n"), "", "");
        page.push_str(&format!("Table {i} says so [s-p{i:02}].\n\n"));
    }
    w.source("mine", "file:///home/x/notes.txt", "My own notes on the tide table of the harbour office, from the first year on.\n", "", "");
    w.write("projects/unfiled/pages/all.md", &(page + "My notes [s-mine]. More [s-p14].\n"));
    w.write("projects/unfiled/pages/one.md", "---\ntitle: \"One\"\n---\nTable 14 [s-p14].\n");
    for args in [vec!["tide", "table"], vec!["--unread"], vec!["projects/unfiled/pages/all.md"]] {
        let out = w.ok(&args);
        assert!(out.lines().filter(|l| l.starts_with("- ")).count() == 12 && out.contains("  3 more left out; add --all to see them\n") && out.contains("files of this computer, not listed: 1") && !out.contains("s-mine"), "{out}");
        let all = w.ok(&args.iter().copied().chain(["--all"]).collect::<Vec<_>>());
        assert_eq!(all.lines().filter(|l| l.starts_with("- ")).count(), 15, "{all}");
    }
    let out = w.ok(&["--unread"]);
    assert!(out.lines().find(|l| l.starts_with("- ")).unwrap().contains("s-p14"), "the most used first: {out}");
    assert!(w.ok(&["s-mine"]).contains("how far read: unread"), "named, it is shown");
}

#[test]
fn lib_26_lib_28_citations_that_are_not_checked_are_counted_and_unknown_pointers_named() {
    let w = cited();
    let sha = sha256_hex(TIDE.as_bytes());
    let id = delphi_next::capture::source_id("https://port.example/a");
    w.source(&id, "https://port.example/a", "The port says that the tide turns later in the estuary than on the coast.\n", "", "");
    w.write("projects/unfiled/pages/mixed.md", &format!("---\ntitle: \"Mixed\"\n---\nThe tide turns later [source: https://port.example/a].\n\nIt is an hour [source: .captures/{sha}.txt#L1-L2].\n\nThe tide turns 90 minutes later [c-lag].\n\nThe lag grows [s-tide].\n\nNobody has this [source: https://gone.example/x] [source: .captures/{}.txt#L1-L2] [source: notes/none.md#L3-L4].\n", "0".repeat(64)));
    let out = w.ok(&["projects/unfiled/pages/mixed.md"]);
    assert!(out.contains("3 more cited in a form that is not checked: 2 by a web address or a file, 1 by one of our own claims or findings, with which the sentence was not compared"), "{out}");
    assert!(out.contains("named, and not held here: 3\n") && out.contains("- https://gone.example/x\n") && out.contains(&format!("- .captures/{}.txt#L1-L2\n", "0".repeat(64))) && out.contains("- notes/none.md#L3-L4\n"), "{out}");
    assert!(out.contains(" of 2 citations verified, 3 more not checked"), "the claim's own and the page's: {out}");
    let out = w.ok(&["c-lag"]);
    assert!(!out.contains("not checked"), "{out}");
}

#[test]
fn lib_26_records_that_cannot_be_read_are_counted_and_named() {
    let w = cited();
    assert!(!w.ok(&["tide"]).contains("could not be read"));
    let bad = w.root.join("library/projects/unfiled/sources/bad.md");
    std::fs::write(&bad, b"---\ntitle: \"\xff\xfe\"\n---\n").unwrap();
    for args in [vec!["tide"], vec!["s-tide"], vec!["--unread"]] {
        let out = w.ok(&args);
        assert!(out.contains("could not be read, so left out: 1\n- projects/unfiled/sources/bad.md\n"), "{out}");
    }
}

#[test]
fn lib_26_files_behind_a_work_are_counted_with_how_many_were_not_read() {
    let w = World::new();
    w.source("mine", "file:///home/x/notes.txt", "My own notes on the tide table of the harbour office, from the first year on.\n", "", "");
    w.source("yours", "file:///home/x/yours.txt", "Your own notes on the tide table of the harbour office, from the second year on.\n", "read_full", "");
    w.source("tide", "https://harbour.example/tide", TIDE, "read_full", "");
    w.write("projects/unfiled/pages/one.md", "---\ntitle: \"One\"\n---\nThe tide table [s-mine].\n");
    w.write("projects/unfiled/pages/all.md", "---\ntitle: \"All\"\n---\nThe tide table [s-mine] [s-yours] [s-tide].\n");
    let out = w.ok(&["projects/unfiled/pages/one.md"]);
    assert!(out.contains("0 sources behind it, 0 not read in full, and 1 file, 1 not read in full; 0 of 1 citations verified") && out.contains("next: read them"), "{out}");
    let out = w.ok(&["projects/unfiled/pages/all.md"]);
    assert!(out.contains("1 source behind it, 0 not read in full, and 2 files, 1 not read in full; "), "{out}");
    assert!(!out.contains("s-mine:"), "still not listed: {out}");
    assert!(w.ok(&["--unread"]).contains("0 cited and not read in full, and 1 file; "), "{}", w.ok(&["--unread"]));
}

#[test]
fn lib_26_a_paper_saved_from_the_web_and_as_a_file_is_listed() {
    // Whichever of its records comes first.
    for (web, file) in [("a", "b"), ("b", "a")] {
        let w = World::new();
        w.source(web, "https://journal.example/lag", TIDE, "read_full", "paper: \"doi:10.1000/lag.3\"\n");
        w.source(file, "file:///nowhere/lag.pdf", "The engineers at the harbour wall recorded the lag.\n", "", "paper: \"doi:10.1000/lag.3\"\n");
        w.write("projects/unfiled/pages/lag.md", &format!("---\ntitle: \"Lag\"\n---\nThe tide turns later [s-{web}].\n"));
        let out = w.ok(&["projects/unfiled/pages/lag.md"]);
        assert!(out.contains("sources behind it: 1\n") && out.contains(&format!("s-{web} cited here")), "{out}");
        assert!(w.ok(&["harbour", "engineers"]).contains("by how far they were read: 1\n"), "{}", w.ok(&["harbour", "engineers"]));
    }
}

#[test]
fn lib_26_lines_named_in_a_source_pointer_lead_to_the_source() {
    let w = cited();
    w.write("projects/unfiled/pages/lines.md", "---\ntitle: \"Lines\"\n---\nThe tide turns later [source: s-tide#L1-L2].\n");
    let out = w.ok(&["projects/unfiled/pages/lines.md"]);
    assert!(out.contains("s-tide cited here") && !out.contains("not held here"), "{out}");
}

#[test]
fn lib_26_a_claim_that_names_lines_or_a_bracket_of_markers_rests_on_the_source() {
    let w = cited();
    w.write("projects/unfiled/claims/lines.md", "---\nstatement: \"The tide turns later.\"\nquote: \"The tide in the estuary turns 62 minutes later\"\nsources: [\"s-tide#L1-L2\"]\n---\n");
    w.write("projects/unfiled/claims/bracket.md", "---\nstatement: \"The tide turns later still.\"\nquote: \"The tide in the estuary turns 62 minutes later\"\nsources: [\"[s-tide]\"]\n---\n");
    let out = w.ok(&["s-tide"]);
    assert!(out.contains("claims that rest on it: 3\n"), "{out}");
    let out = w.ok(&["c-lines"]);
    assert!(!out.contains("not held here") && !out.contains("s-tide#L1-L2"), "{out}");
}

#[test]
fn lib_26_a_file_whose_name_begins_with_s_is_a_file_when_no_source_has_that_id() {
    let w = cited();
    w.write("s-notes.md", "Notes of the harbour office.\n");
    w.write("projects/unfiled/pages/notes.md", "---\ntitle: \"Notes\"\n---\nThe harbour keeps notes [source: s-notes.md].\n");
    let out = w.ok(&["projects/unfiled/pages/notes.md"]);
    assert!(!out.contains("not held here") && !out.contains("s-notes.md"), "{out}");
}
