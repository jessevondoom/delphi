//! Contract tests for the reading state where a source is shown: in `library search` (LIB-17) and in `check sources` (CHK-20).

use delphi_next::library::sha256_hex;
use std::path::PathBuf;
use std::process::Command;

const TIDE: &str = "The tide in the estuary turns 62 minutes later than on the open coast.\nThe lag grows in spring, when the river runs high.\n";

struct World {
    _temp: tempfile::TempDir,
    lib: PathBuf,
}

impl World {
    /// Two sources: `s-tide` with this front matter besides, and `s-quay`, read in full.
    fn new(more: &str) -> World {
        let temp = tempfile::tempdir().unwrap();
        let lib = temp.path().canonicalize().unwrap().join("library");
        let w = World { lib, _temp: temp };
        let sha = sha256_hex(TIDE.as_bytes());
        w.source("tide", "https://harbour.example/tide", TIDE, &more.replace("<text>", &sha[..16]));
        let quay = "The quay was built in 1904, says the office of the harbour, and rebuilt after the flood.\n";
        w.source("quay", "https://quay.example/a", quay, &format!("read_full: \"2026-12-01T10:00:00Z; text {}\"\n", &sha256_hex(quay.as_bytes())[..16]));
        w
    }

    fn write(&self, rel: &str, text: &str) -> PathBuf {
        let path = self.lib.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }

    fn source(&self, id: &str, address: &str, text: &str, more: &str) {
        let sha = sha256_hex(text.as_bytes());
        self.write(&format!(".captures/{sha}.txt"), text);
        self.write(&format!("projects/unfiled/sources/{id}.md"), &format!("---\ntitle: \"The {id} page\"\naddress: \"{address}\"\ncaptured: 2026-11-30\nsha256: {sha}\ncitable: yes\n{more}---\n"));
    }

    fn run(&self, args: &[&str]) -> String {
        let out = Command::new(env!("CARGO_BIN_EXE_delphi")).args(args).arg("--library").arg(&self.lib).current_dir(&self.lib).env("HOME", "/nonexistent-delphi-home").env_remove("DELPHI_NEXT_HOME").env_remove("XDG_CONFIG_HOME").output().unwrap();
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        String::from_utf8(out.stdout).unwrap()
    }

    fn sources(&self, body: &str) -> String {
        let page = self.write("projects/unfiled/pages/p.md", &format!("---\ntitle: \"P\"\n---\n{body}\n"));
        self.run(&["check", "sources", page.to_str().unwrap()])
    }
}

const PART: &str = "read_part: \"2026-12-02T10:00:00Z; text <text>; lines 1 of 2\"\n";

#[test]
fn lib_17_a_search_shows_how_far_a_source_was_read() {
    for (more, want) in [("", "not known"), ("read: none\n", "unread"), (PART, "in part, lines 1 of 2, on 2026-12-02"), ("read_full: \"2026-12-03T10:00:00Z; text <text>\"\n", "in full, on 2026-12-03"), ("read_full: \"2026-12-03T10:00:00Z; text 0011223344556677\"\n", "unread: the text has changed since it was read in full on 2026-12-03")] {
        let out = World::new(more).run(&["library", "search", "tide", "coast"]);
        assert!(out.contains(&format!("  how far read: {want}\n")), "{want}: {out}");
    }
    // The lines themselves are the record's bookkeeping, never what somebody looks for.
    assert!(World::new(PART).run(&["library", "search", "2026-12-02t10:00:00z"]).contains("0 files match"));
}

#[test]
fn chk_20_7_a_source_read_in_part_is_named_with_the_passage_and_the_command() {
    let w = World::new(PART);
    let note = |out: &str| out.lines().filter(|l| l.starts_with("note: s-tide")).map(String::from).collect::<Vec<_>>();
    let out = w.sources("The office says \"turns 62 minutes later than on the open coast\" [s-tide] [s-quay].");
    assert_eq!(note(&out), ["note: s-tide was not read far enough: in part, lines 1 of 2, on 2026-12-02; the passage quoted from it stands in a part that was read; read it with `delphi library read s-tide`"], "{out}");
    assert!(out.contains("1 source was not read far enough") && !out.contains("s-quay was"), "{out}");
    let out = w.sources("The office says \"The lag grows in spring\" [s-tide] [s-quay].");
    assert!(note(&out)[0].contains("stands outside the parts that were read"), "{out}");
    let out = World::new("").sources("The office says \"The lag grows in spring\" [s-tide] [s-quay].");
    assert!(note(&out)[0].contains("not known") && note(&out)[0].contains("whether that part was read is not known"), "{out}");
    let out = World::new("read: none\n").sources("The lag grows in spring [s-tide] [s-quay].");
    assert_eq!(note(&out), ["note: s-tide was not read far enough, as far as is known: unread; read it with `delphi library read s-tide`"], "{out}");
}

#[test]
fn chk_20_7_a_source_held_as_a_summary_is_named_once_as_that() {
    let w = World::new("summary_only: yes\nread: none\n");
    let out = w.sources("The lag grows in spring [s-tide] [s-quay].");
    assert!(out.matches("note: ").count() == 1 && out.contains("note: s-tide holds only a summary"), "{out}");
    let w = World::new("");
    let sum = "We weigh the weed in stilling wells and find a shorter lag than others did.\n";
    w.source("abs", "https://arxiv.org/abs/3101.00005", sum, &format!("read_abstract: \"2026-12-01T10:00:00Z; text {}\"\n", &sha256_hex(sum.as_bytes())[..16]));
    let out = w.sources("Weed shortens the lag [s-abs] [s-quay].");
    assert!(out.matches("note: ").count() == 1 && out.contains("note: s-abs is the summary page of a paper"), "{out}");
}
