//! Contract tests for `library search` (LIB-5) on frozen, invented files.

use delphi_next::library::sha256_hex;
use std::path::{Path, PathBuf};
use std::process::Command;

const FILES: &str = include_str!("fixtures/search/files.md");
const QUESTIONS: &str = include_str!("fixtures/search/questions.txt");
const SHORT: &str = include_str!("fixtures/search/short.txt");

fn library() -> (tempfile::TempDir, PathBuf) {
    let t = tempfile::tempdir().unwrap();
    let lib = t.path().join("library");
    std::fs::create_dir_all(lib.join(".captures")).unwrap();
    std::fs::create_dir_all(lib.join("projects/unfiled/sources")).unwrap();
    (t, lib)
}

fn frozen() -> (tempfile::TempDir, PathBuf) {
    let (t, lib) = library();
    for file in FILES.split("=== ").filter(|f| !f.is_empty()) {
        let (name, text) = file.split_once('\n').unwrap();
        let path = lib.join("projects/unfiled").join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    (t, lib)
}

fn search(lib: &Path, words: &str) -> (String, serde_json::Value) {
    let run = |more: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_delphi"))
            .current_dir(std::env::temp_dir())
            .env_remove("DELPHI_NEXT_HOME")
            .env("HOME", "/nonexistent-delphi-home")
            .args(["library", "search", words, "--library"])
            .arg(lib)
            .args(more)
            .output()
            .unwrap();
        assert!(out.status.success(), "{words}: {}", String::from_utf8_lossy(&out.stdout));
        String::from_utf8(out.stdout).unwrap()
    };
    (run(&[]), serde_json::from_str(&run(&["--json"])).unwrap())
}

fn names(list: &serde_json::Value) -> Vec<String> {
    list.as_array().into_iter().flatten().map(|h| Path::new(h["path"].as_str().unwrap()).file_stem().unwrap().to_string_lossy().into_owned()).collect()
}

/// A source with its saved text, as `capture` files it.
fn source(lib: &Path, id: &str, title: &str, address: &str, day: u32, text: &str) {
    let hash = sha256_hex(text.as_bytes());
    std::fs::write(lib.join(format!(".captures/{hash}.txt")), text).unwrap();
    let saved = format!("2026-04-{day:02}T09:15:00Z");
    std::fs::write(
        lib.join(format!("projects/unfiled/sources/{id}.md")),
        format!("---\ntitle: {title}\naddress: {address}\ncaptured: {saved}\nproject: unfiled\nsha256: {hash}\nreader: html\ncitable: yes\ncaptures:\n  - {hash} {saved}\n---\n"),
    )
    .unwrap();
}

#[test]
fn lib_5_bookkeeping_is_not_searched() {
    let (_t, lib) = library();
    source(&lib, "tide", "The estuary tide", "https://harbour.example/tide-table", 17, "High water stood at 4107 millimetres.\n");
    let hash = sha256_hex("High water stood at 4107 millimetres.\n".as_bytes());
    let finding = lib.join("projects/unfiled/findings/lag.md");
    std::fs::create_dir_all(finding.parent().unwrap()).unwrap();
    std::fs::write(&finding, "---\ntitle: \"Lag\"\nproject: \"unfiled\"\nstatus: likely\ndate: 2026-04-19\nquestion: \"How long?\"\nconclusion: \"An hour in 1938\"\n---\nBody of 2026-05-02.\n").unwrap();
    for hidden in [&hash[..6], "2026-04-17", "09:15", "2026-04-19", "html", "unfiled"] {
        let (out, found) = search(&lib, hidden);
        assert!(names(&found["hits"]).is_empty(), "{hidden}: {out}");
    }
    // The same kinds of number in the text, and the title and address of the record, are found with their line in the file.
    for (seen, file, line) in [("4107", "tide", 13), ("estuary", "tide", 2), ("tide-table", "tide", 3), ("1938", "lag", 7), ("2026-05-02", "lag", 9)] {
        let (out, found) = search(&lib, seen);
        assert_eq!(names(&found["hits"]), [file], "{seen}: {out}");
        assert_eq!(found["hits"][0]["lines"][0]["line"], line, "{seen}: {out}");
    }
}

#[test]
fn lib_5_whole_questions_do_not_fall() {
    let (_t, lib) = frozen();
    let kept: usize = QUESTIONS.lines().find_map(|l| l.strip_prefix("# right file among the first five: ")).unwrap().parse().unwrap();
    let asked: Vec<(&str, &str)> = QUESTIONS.lines().filter(|l| !l.starts_with('#')).map(|l| l.split_once(" | ").unwrap()).collect();
    assert_eq!(asked.len(), 20);
    let missed: Vec<&str> = asked
        .iter()
        .filter(|(question, file)| {
            let found = search(&lib, question).1;
            !names(&found["hits"]).iter().chain(&names(&found["nearest"])).take(5).any(|n| n == file)
        })
        .map(|(question, _)| *question)
        .collect();
    assert!(20 - missed.len() >= kept, "{} of 20, and {kept} is the count kept; missed: {missed:#?}", 20 - missed.len());
}

#[test]
fn lib_5_only_common_words_still_search() {
    let (_t, lib) = frozen();
    let (out, found) = search(&lib, "who would could");
    assert!(!names(&found["nearest"]).is_empty(), "{out}");
    // Beside a word that tells something, the common ones count for nothing.
    let (out, found) = search(&lib, "who would could slewing");
    assert_eq!(names(&found["nearest"]), ["glossary", "quay-crane-repair"], "{out}");
}

#[test]
fn lib_5_a_word_matches_its_other_forms_at_the_start_of_a_word() {
    let (_t, lib) = library();
    let dir = lib.join("projects/unfiled/research");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.md"), "# One\nSeveral studies agreed.\n").unwrap();
    std::fs::write(dir.join("b.md"), "# Two\nIt was understudied.\n").unwrap();
    let (out, found) = search(&lib, "study zeppelin");
    assert_eq!(names(&found["nearest"]), ["a"], "{out}");
}

#[test]
fn lib_5_versions_take_one_place() {
    let (_t, lib) = library();
    for day in 1..=7 {
        source(&lib, &format!("table-{day}"), "Tide table", &format!("/home/someone/{day}/table.txt"), day, &format!("Quay readings, version {day}.\n"));
    }
    source(&lib, "other", "Quay plan", "https://harbour.example/plan", 9, "Quay drawings.\n");
    for (words, list) in [("quay", "hits"), ("quay zeppelin", "nearest")] {
        let (out, found) = search(&lib, words);
        let mut shown = names(&found[list]);
        shown.sort();
        assert_eq!(shown, ["other", "table-7"], "the newest stands there: {out}");
        assert!(out.contains("  other saved copies: projects/unfiled/sources/table-6.md, projects/unfiled/sources/table-5.md, projects/unfiled/sources/table-4.md, 3 more\n"), "{out}");
    }
    // One that holds every word, and older versions that hold some: the older ones are named there and take no place in the second list.
    let (out, found) = search(&lib, "quay readings 7.");
    assert_eq!((names(&found["hits"]), names(&found["nearest"])), (vec!["table-7".to_string()], vec!["other".to_string()]), "{out}");
    assert!(out.contains("table-6.md") && out.contains(", 3 more"), "{out}");
}

#[test]
fn lib_5_the_same_saved_text_takes_one_place_whatever_its_name() {
    let (_t, lib) = library();
    source(&lib, "first", "Weed report", "https://harbour.example/weed", 1, "Weed grew in the well.\n");
    source(&lib, "mirror", "A copy", "https://mirror.example/x", 2, "Weed grew in the well.\n");
    let (out, found) = search(&lib, "weed grew");
    assert!(names(&found["hits"]) == ["mirror"] && out.contains("other saved copies: projects/unfiled/sources/first.md\n"), "{out}");
}

#[test]
fn lib_5_same_title_other_name_stays_apart() {
    let (_t, lib) = library();
    source(&lib, "north", "Minutes", "/home/someone/north.txt", 1, "Weed at the north quay.\n");
    source(&lib, "south", "Minutes", "/home/someone/south.txt", 2, "Weed at the south quay.\n");
    // Two front pages with one title have no file name to compare.
    source(&lib, "a", "Home", "https://a.example/", 1, "Weed news from A.\n");
    source(&lib, "b", "Home", "https://b.example/", 2, "Weed news from B.\n");
    let (out, found) = search(&lib, "weed");
    assert!(names(&found["hits"]).len() == 4 && !out.contains("other saved copies"), "{out}");
}

#[test]
fn lib_5_short_searches_find_the_same_files() {
    let (_t, lib) = frozen();
    let mut asked = 0;
    for line in SHORT.lines().filter(|l| !l.starts_with('#')) {
        let (words, files) = line.split_once(" | ").unwrap();
        let (out, found) = search(&lib, words);
        assert_eq!(names(&found["hits"]).join(" "), files, "{words}: {out}");
        asked += 1;
    }
    assert!(asked >= 10);
}

#[test]
fn lib_5_a_third_copy_joins_two() {
    // `one` and `two` share neither text nor name; `join` has the text of one and the name of the other.
    let (_t, lib) = library();
    source(&lib, "one", "Weed report", "https://harbour.example/weed.html", 1, "Weed grew in the well.\n");
    source(&lib, "two", "Weed notes", "https://harbour.example/notes.html", 2, "Weed was cut back in March.\n");
    let (out, found) = search(&lib, "weed");
    assert_eq!(names(&found["hits"]).len(), 2, "{out}");
    source(&lib, "join", "Weed notes", "https://harbour.example/old/notes.html", 3, "Weed grew in the well.\n");
    for (words, list) in [("weed", "hits"), ("weed zeppelin", "nearest")] {
        let (out, found) = search(&lib, words);
        assert_eq!(names(&found[list]), ["join"], "{words}: {out}");
        assert!(out.contains("other saved copies: projects/unfiled/sources/two.md, projects/unfiled/sources/one.md\n"), "{out}");
    }
    // The one that joins them counts whether or not it holds the words: here only `one` holds both, and `join` has just the text of it.
    let (out, found) = search(&lib, "cut march");
    assert_eq!((names(&found["hits"]), names(&found["nearest"])), (vec!["two".to_string()], vec![]), "{out}");
    assert!(out.contains("one.md") && out.contains("join.md"), "{out}");
}

#[test]
fn lib_5_seven_copies_still_get_the_second_list() {
    let (_t, lib) = library();
    for day in 1..=7 {
        source(&lib, &format!("table-{day}"), "Tide table", &format!("/home/someone/{day}/table.txt"), day, &format!("Quay readings, version {day}.\n"));
    }
    source(&lib, "other", "Quay plan", "https://harbour.example/plan", 9, "Quay drawings.\n");
    // Seven files hold both words and take one place, which is fewer than five.
    let (out, found) = search(&lib, "quay readings");
    assert_eq!((names(&found["hits"]), names(&found["nearest"])), (vec!["table-7".to_string()], vec!["other".to_string()]), "{out}");
}

#[test]
fn lib_5_copies_stand_where_the_nearest_of_them_stood() {
    let (_t, lib) = library();
    source(&lib, "table-1", "Tide table", "/home/someone/1/table.txt", 1, "Quay readings by lamplight.\n");
    source(&lib, "table-2", "Tide table", "/home/someone/2/table.txt", 2, "Quay plans.\n");
    source(&lib, "other", "Lamplight plan", "https://harbour.example/plan", 9, "Drawings by lamplight.\n");
    let (out, found) = search(&lib, "readings lamplight zeppelin");
    assert_eq!(names(&found["nearest"])[0], "table-1", "{out}");
    let (out, found) = search(&lib, "quay readings lamplight zeppelin");
    assert_eq!(names(&found["nearest"]), ["table-2", "other"], "the older copy is the nearest, and the newest stands in its place: {out}");
}

#[test]
fn lib_5_a_readers_name_in_bookkeeping_finds_nothing() {
    let (_t, lib) = library();
    std::fs::create_dir_all(lib.join("projects/unfiled/research")).unwrap();
    std::fs::write(lib.join("projects/unfiled/research/read.md"), "---\ntitle: Quay read\nreader: Zebulon\nproject: wharfside\n---\nThe quay was read by Perpetua.\n").unwrap();
    for hidden in ["zebulon", "wharfside"] {
        let (out, found) = search(&lib, hidden);
        assert!(names(&found["hits"]).is_empty(), "{hidden}: {out}");
        let (out, found) = search(&lib, &format!("{hidden} zeppelin"));
        assert!(names(&found["nearest"]).is_empty(), "{hidden}: {out}");
    }
    assert_eq!(names(&search(&lib, "perpetua").1["hits"]), ["read"]);
}

#[test]
fn lib_5_1_the_days_of_asking_the_registries_are_not_searched_and_their_answers_are() {
    let (_t, lib) = library();
    source(&lib, "tide", "The estuary tide", "https://harbour.example/tide-table", 17, "High water stood at 4107 millimetres.\n");
    let path = lib.join("projects/unfiled/sources/tide.md");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("citable: yes\n", "citable: yes\nregistry:\n  - \"Crossref 2026-05-03: found; withdrawn\"\nlooked_up: 2026-05-03\nlast_asked: 2026-05-04\n")).unwrap();
    for hidden in ["2026-05-04", "looked_up", "last_asked"] {
        let (out, found) = search(&lib, hidden);
        assert!(names(&found["hits"]).is_empty(), "{hidden}: {out}");
    }
    for seen in ["withdrawn", "crossref", "2026-05-03"] {
        let (out, found) = search(&lib, seen);
        assert!(names(&found["hits"]) == ["tide"] && found["hits"][0]["lines"].as_array().unwrap().len() == 1, "{seen}: {out}");
    }
}
