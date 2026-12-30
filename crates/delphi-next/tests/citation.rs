//! Contract tests for a verified citation (LIB-28), through `check reply` and `library map`. Every library is temporary.

use delphi_next::library::sha256_hex;
use std::path::PathBuf;
use std::process::Command;

struct World {
    _temp: tempfile::TempDir,
    root: PathBuf,
}

const TIDE: &str = "The tide in the estuary turns 62 minutes later than on the open coast, as the engineers at the harbour wall recorded.\n";
const CLAIM: &str = "The tide turns 62 minutes later in the estuary.";
const QUOTE: &str = "The tide in the estuary turns 62 minutes later than on the open coast";

impl World {
    /// A claim on `s-tide`, whose text was read in full, and a page that a reader was given.
    fn new() -> World {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().canonicalize().unwrap();
        std::fs::create_dir_all(root.join("project")).unwrap();
        std::fs::create_dir_all(root.join("library/.captures")).unwrap();
        let w = World { root, _temp: temp };
        w.source("tide", "https://harbour.example/tide", TIDE, true);
        w.claim(CLAIM, QUOTE, &["tide"]);
        std::fs::write(w.root.join("project/work.md"), "The work that was read.\n").unwrap();
        w
    }

    fn write(&self, rel: &str, text: &str) {
        let path = self.root.join("library").join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn source(&self, id: &str, address: &str, text: &str, full: bool) {
        let sha = sha256_hex(text.as_bytes());
        self.write(&format!(".captures/{sha}.txt"), text);
        let read = if full { format!("read_full: \"2026-12-01T10:00:00Z; text {}\"", &sha[..16]) } else { "read: none".into() };
        self.write(&format!("projects/unfiled/sources/{id}.md"), &format!("---\ntitle: \"The {id} page\"\naddress: \"{address}\"\ncaptured: 2026-11-30\nsha256: {sha}\ncitable: yes\n{read}\n---\n"));
    }

    fn claim(&self, words: &str, quote: &str, sources: &[&str]) {
        self.write("projects/unfiled/claims/lag.md", &format!("---\nstatement: \"{words}\"\nquote: \"{quote}\"\nsources: [{}]\n---\n", sources.join(", ")));
    }

    fn run(&self, args: &[&str]) -> (String, i32) {
        let out = Command::new(env!("CARGO_BIN_EXE_delphi")).args(args).arg("--library").arg(self.root.join("library")).current_dir(self.root.join("project")).env("HOME", "/nonexistent-delphi-home").env_remove("DELPHI_NEXT_HOME").env_remove("XDG_CONFIG_HOME").output().unwrap();
        (String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr), out.status.code().unwrap_or(-1))
    }

    /// File a reply through `check reply`: `sources` are its `Source:` lines, each an id and the text the reader had.
    fn reply(&self, list: &str, sources: &[(&str, &str)], answers: &str) -> String {
        let read = delphi_next::reply::fingerprint(b"The work that was read.\n");
        let lines: String = sources.iter().map(|(id, text)| format!("Source: s-{id} {}\n", &sha256_hex(text.as_bytes())[..16])).collect();
        std::fs::write(self.root.join("project/list.md"), list).unwrap();
        std::fs::write(self.root.join("project/reply.md"), format!("Read: {read}\n{lines}\n{answers}\n")).unwrap();
        let (out, code) = self.run(&["check", "reply", "reply.md", "--of", "work.md", "--claims", "list.md"]);
        assert!(code == 0 && out.contains("Filed: "), "{out}");
        out
    }

    /// The map's answer about the claim.
    fn map(&self) -> String {
        let (out, code) = self.run(&["library", "map", "c-lag"]);
        assert_eq!(code, 0, "{out}");
        out
    }
}

fn list() -> String {
    format!("1. {CLAIM} [s-tide]\n")
}

#[test]
fn lib_28_three_facts_make_a_verified_citation() {
    let w = World::new();
    let out = w.reply(&list(), &[("tide", TIDE)], "1. holds: it says so.");
    assert!(!out.contains("LIB-28"), "{out}");
    let out = w.map();
    assert!(out.contains("c-lag: citation verified (quote found; read in full, on 2026-12-01; a reader said \"holds\" on 20") && out.contains("verified citations of this claim: 1"), "{out}");
    w.reply(&list(), &[("tide", TIDE)], "1. holds, but only in spring.");
    assert!(w.map().contains("a reader said \"holds\" on 20") && w.map().contains("\"holds, but\" on 20"), "{}", w.map());
}

#[test]
fn lib_28_1_with_two_of_the_three_the_missing_one_is_named() {
    let missing = |w: &World, what: &str| {
        let out = w.map();
        assert!(out.contains(&format!("citation not verified; missing: {what} (")) && !out.contains("citation verified") && out.contains("verified citations of this claim: 0"), "{what}: {out}");
    };
    let w = World::new();
    missing(&w, "a reader's verdict on the text saved now that it holds");
    w.reply(&list(), &[("tide", TIDE)], "1. holds");
    w.source("tide", "https://harbour.example/tide", TIDE, false);
    missing(&w, "a full read");
    let w = World::new();
    w.claim(CLAIM, "The tide in the estuary turns 90 minutes later", &["tide"]);
    w.reply(&list(), &[("tide", TIDE)], "1. holds");
    missing(&w, "the quote");
}

#[test]
fn lib_28_2_6_a_verdict_against_it_is_shown_and_it_is_not_verified() {
    for against in ["stretched", "wrong"] {
        let w = World::new();
        w.reply(&list(), &[("tide", TIDE)], &format!("1. {against}: the page says more."));
        let out = w.map();
        assert!(out.contains(&format!("a reader said \"{against}\" on 20")) && out.contains("citation not verified"), "{out}");
        // Another reader's `holds` does not undo it.
        w.reply(&list(), &[("tide", TIDE)], "1. holds");
        let out = w.map();
        assert!(out.contains(&format!("\"{against}\" on 20")) && out.contains("\"holds\" on 20") && out.contains("citation not verified; a verdict counts against it"), "{out}");
    }
}

#[test]
fn lib_28_3_two_citations_of_one_site_count_as_one() {
    let more = "The tide in the estuary turns 62 minutes later than on the open coast, says the page on the port as well.\n";
    for (address, count) in [("https://news.harbour.example/port", 1), ("https://port.example/a", 2)] {
        let w = World::new();
        w.source("port", address, more, true);
        w.claim(CLAIM, QUOTE, &["tide", "port"]);
        w.reply(&format!("1. {CLAIM} [s-tide] [s-port]\n"), &[("tide", TIDE), ("port", more)], "1. holds");
        let out = w.map();
        assert!(out.matches("citation verified").count() == 2 && out.contains(&format!("verified citations of this claim: {count} (those of one site or one text count as one)")), "{address}: {out}");
    }
}

#[test]
fn lib_28_4_a_changed_claim_source_or_text_takes_the_verdict_away() {
    let other = "Another page says that the tide in the estuary turns 62 minutes later than on the open coast.\n";
    let new = format!("{TIDE}The gauge was moved in 2025.\n");
    for verdict in ["holds", "wrong"] {
        let w = World::new();
        w.reply(&list(), &[("tide", TIDE)], &format!("1. {verdict}"));
        assert!(w.map().contains(&format!("a reader said \"{verdict}\"")));
        // The same text saved again is the same text.
        let page = w.root.join("project/page.txt");
        std::fs::write(&page, TIDE).unwrap();
        w.source("tide", "https://harbour.example/tide", TIDE, true);
        assert!(w.map().contains(&format!("a reader said \"{verdict}\" on")));

        w.claim("The tide turns 62 minutes later in this estuary.", QUOTE, &["tide"]);
        assert!(w.map().contains("no reader's verdict on file"), "one changed word: {}", w.map());
        w.source("other", "https://other.example/a", other, true);
        w.claim(CLAIM, QUOTE, &["tide", "other"]);
        assert!(w.map().contains("no reader's verdict on file"), "another source beside it: {}", w.map());
        w.claim(CLAIM, QUOTE, &["tide"]);
        w.source("tide", "https://harbour.example/tide", &new, true);
        let out = w.map();
        assert!(out.contains(&format!("\"{verdict}\" on")) && out.contains("about another text than the one saved now, which counts neither for nor against") && out.contains("citation not verified; missing: a reader's verdict") && !out.contains("counts against it"), "{out}");
    }
    // The reader began before the new text was saved, and the reply is filed after it.
    let w = World::new();
    w.source("tide", "https://harbour.example/tide", &new, true);
    let out = w.reply(&list(), &[("tide", TIDE)], "1. holds");
    assert!(out.contains("LIB-28") && out.contains("the digits given for s-tide are not those of the text saved now"), "{out}");
    assert!(w.map().contains("citation not verified") && w.map().contains("another text than the one saved now"), "{}", w.map());
}

#[test]
fn lib_28_5_nothing_but_a_citation_is_called_verified() {
    let w = World::new();
    w.write("projects/unfiled/pages/tides.md", &format!("---\ntitle: \"Tides\"\n---\nThe harbour office says \"{QUOTE}\" [s-tide].\n\n{CLAIM} [c-lag]\n"));
    w.reply(&list(), &[("tide", TIDE)], "1. holds");
    for args in [vec!["library", "map", "c-lag"], vec!["library", "map", "s-tide"], vec!["library", "map", "tide"], vec!["library", "map", "--unread"], vec!["library", "map", "projects/unfiled/pages/tides.md"], vec!["library", "search", "tide"], vec!["library", "health"], vec!["check", "sources", "../library/projects/unfiled/claims/lag.md"]] {
        let out = w.run(&args).0;
        for (at, _) in out.match_indices("verified") {
            let (before, after) = (&out[..at], &out[at..]);
            assert!(before.ends_with("citation ") || before.ends_with("citations ") || before.ends_with("citation not ") || after.starts_with("verified citations"), "{args:?}: {out}");
        }
    }
}

#[test]
fn lib_28_7_a_reply_that_names_no_text_verifies_nothing_and_its_wrong_counts() {
    let w = World::new();
    let out = w.reply(&list(), &[], "1. holds");
    assert!(out.contains("LIB-28") && out.contains("s-tide has no line `Source: s-tide "), "{out}");
    let out = w.map();
    assert!(out.contains("citation not verified; missing: a reader's verdict") && out.contains("which settles nothing"), "{out}");

    let w = World::new();
    w.reply(&list(), &[("tide", TIDE)], "1. holds");
    w.reply(&list(), &[], "1. wrong");
    assert!(w.map().contains("citation not verified; a verdict counts against it"), "{}", w.map());
    w.reply(&list(), &[("tide", TIDE)], "1. holds: I read it again.");
    let out = w.map();
    assert!(out.contains("citation verified") && out.contains("\"wrong\" on 20"), "a later reply settles it, and both are shown: {out}");
}

#[test]
fn lib_28_the_map_names_numbers_that_differ_for_one_claim() {
    let w = World::new();
    w.write("projects/unfiled/pages/a.md", "---\ntitle: \"A\"\n---\nThe tide turns 62 minutes later [c-lag].\n");
    w.write("projects/unfiled/pages/b.md", "---\ntitle: \"B\"\n---\nThe tide turns 75 minutes later [c-lag].\n");
    let out = w.map();
    assert!(out.contains("numbers that differ where this claim is cited: 1\n") && out.contains("states 62 citing `c-lag`; projects/unfiled/pages/b.md:4 states 75"), "{out}");
}

#[test]
fn lib_28_holds_with_a_condition_is_no_verdict() {
    for (answer, verified) in [("holds, in part: only the first half", false), ("holds: only for adults", false), ("holds: it says so", true)] {
        let w = World::new();
        w.reply(&list(), &[("tide", TIDE)], &format!("1. {answer}"));
        assert_eq!(w.map().contains("citation verified"), verified, "{answer}: {}", w.map());
    }
}

#[test]
fn lib_28_sources_below_an_empty_line_count_and_an_item_without_one_is_named() {
    let w = World::new();
    let out = w.reply(&format!("1. {CLAIM}\n\n   Sources: s-tide\n\n2. The quay is dry.\n3. Boats wait, says c-lag.\n\n## Notes\n\nSource: s-other\n"), &[], "1. holds\n2. holds\n3. holds");
    assert!(out.contains("s-tide has no line `Source: s-tide "), "its source is seen: {out}");
    assert!(out.contains("claims 2, 3 on the list name no source (`s-…`)") && !out.contains("s-other"), "{out}");
    let w = World::new();
    let out = w.reply(&format!("1. {CLAIM}\n\n   Sources: s-tide\n"), &[("tide", TIDE)], "1. holds");
    assert!(!out.contains("LIB-28") && w.map().contains("citation verified"), "{out} {}", w.map());
}

/// LIB-27: a source that only backs a finding up needs the passage it is quoted for, and one it would fall without needs all of it.
#[test]
fn lib_28_a_citation_is_judged_by_the_part_its_source_has() {
    let text = format!("{TIDE}The keeper wrote it down each week.\n");
    let sha = sha256_hex(text.as_bytes());
    let line = "The tide in the estuary turns 62 minutes later than on the open coast, he wrote.";
    for (part, body, asks) in [
        ("evidence", "", Some("a full read")),
        ("corroborates", "", None),
        ("corroborates", "The lag was \"62 minutes later than on the open coast\" [s-tide].", None),
        ("evidence:\n  - \"[s-tide]\"\ncorroborates", "", Some("a full read")),
    ] {
        let w = World::new();
        w.source("tide", "https://harbour.example/tide", &text, false);
        let rel = "projects/unfiled/sources/tide.md";
        let record = std::fs::read_to_string(w.root.join("library").join(rel)).unwrap();
        w.write(rel, &record.replace("read: none", &format!("read_part: \"2026-12-01T10:00:00Z; text {}; lines 1 of 2\"", &sha[..16])));
        w.write("projects/unfiled/findings/lag.md", &format!("---\ntitle: \"Lag\"\nstatus: likely\nquestion: \"How long?\"\nconclusion: \"He wrote: \\\"{}\\\"\"\n{part}:\n  - \"[s-tide]\"\n---\n{body}\n", &line[..70]));
        let (out, _) = w.run(&["library", "map", "projects/unfiled/findings/lag.md"]);
        assert!(out.contains("read in part") && out.contains("citation not verified"), "{part}: {out}");
        match asks {
            Some(what) => assert!(out.contains(what), "{part}: {out}"),
            None => assert!(!out.contains("a full read") && !out.contains("a read of the passage"), "{part} {body}: {out}"),
        }
    }
}

#[test]
fn lib_28_a_summary_mark_on_another_record_of_the_text_counts() {
    let w = World::new();
    w.reply(&list(), &[("tide", TIDE)], "1. holds");
    assert!(w.map().contains("citation verified"), "{}", w.map());
    w.source("abstract", "https://harbour.example/abstract", TIDE, true);
    let rel = "projects/unfiled/sources/abstract.md";
    let record = std::fs::read_to_string(w.root.join("library").join(rel)).unwrap();
    w.write(rel, &record.replace("citable: yes\n", "citable: yes\nsummary_only: yes\n"));
    let out = w.map();
    assert!(out.contains("citation not verified; missing: a full read") && out.contains("another record of the same text says that it is only a summary"), "{out}");
}

#[test]
fn lib_28_8_only_the_finding_a_link_belongs_to_says_which_part_the_source_has() {
    let text = format!("{TIDE}The keeper wrote it down each week.\n");
    let w = World::new();
    w.source("tide", "https://harbour.example/tide", &text, false);
    let rel = "projects/unfiled/sources/tide.md";
    let record = std::fs::read_to_string(w.root.join("library").join(rel)).unwrap();
    w.write(rel, &record.replace("read: none", &format!("read_part: \"2026-12-01T10:00:00Z; text {}; lines 1 of 2\"", &sha256_hex(text.as_bytes())[..16])));
    let said = format!("He wrote \"{QUOTE}\"");
    let finding = |name: &str, key: &str, of: &str| w.write(&format!("projects/unfiled/findings/{name}.md"), &format!("---\ntitle: \"{name}\"\nstatus: likely\nquestion: \"How long?\"\nconclusion: \"{}\"\n{key}:\n  - \"[{of}]\"\n---\n", said.replace('"', "\\\"")));
    finding("backed", "corroborates", "s-tide");
    finding("founded", "evidence", "s-tide");
    finding("claimed", "corroborates", "c-lag");
    finding("both", "evidence:\n  - \"[c-lag]\"\ncorroborates", "c-lag");
    w.reply(&format!("1. {said} [s-tide]\n2. {CLAIM} [s-tide]\n"), &[("tide", &text)], "1. holds\n2. holds");
    let map = |name: &str| w.run(&["library", "map", &format!("projects/unfiled/findings/{name}.md")]).0;
    for (name, verified) in [("backed", true), ("founded", false), ("claimed", true), ("both", false)] {
        let out = map(name);
        assert!(out.contains("citation verified") == verified && out.contains("; read in part, lines 1 of 2") && out.contains("missing: a full read") != verified, "{name}: {out}");
    }
    assert!(w.map().contains("verified citations of this claim: 0") && w.map().contains("missing: a full read"), "{}", w.map());
}

#[test]
fn lib_28_a_text_read_in_full_in_another_record_counts_here_as_it_does_in_a_finding() {
    let w = World::new();
    w.reply(&list(), &[("tide", TIDE)], "1. holds");
    w.source("tide", "https://harbour.example/tide", TIDE, false);
    assert!(w.map().contains("missing: a full read"), "{}", w.map());
    w.source("copy", "https://copy.example/tide", TIDE, true);
    let out = w.map();
    assert!(out.contains("citation verified") && !out.contains("missing: a full read"), "{out}");
}

#[test]
fn lib_28_8_a_source_named_in_evidence_by_a_pointer_does_not_only_back_up_the_finding() {
    let text = format!("{TIDE}The keeper wrote it down each week.\n");
    let w = World::new();
    w.source("tide", "https://harbour.example/tide", &text, false);
    let rel = "projects/unfiled/sources/tide.md";
    let record = std::fs::read_to_string(w.root.join("library").join(rel)).unwrap();
    w.write(rel, &record.replace("read: none", &format!("read_part: \"2026-12-01T10:00:00Z; text {}; lines 1 of 2\"", &sha256_hex(text.as_bytes())[..16])));
    let said = format!("He wrote \"{QUOTE}\"");
    w.write("projects/unfiled/findings/pointed.md", &format!("---\ntitle: \"pointed\"\nstatus: likely\nquestion: \"How long?\"\nconclusion: \"{}\"\nevidence:\n  - \"[source: s-tide]\"\ncorroborates:\n  - \"[s-tide]\"\n---\n", said.replace('"', "\\\"")));
    w.reply(&format!("1. {said} [s-tide]\n"), &[("tide", &text)], "1. holds");
    let out = w.run(&["library", "map", "projects/unfiled/findings/pointed.md"]).0;
    assert!(out.contains("citation not verified") && out.contains("missing: a full read"), "{out}");
}

#[test]
fn lib_28_a_text_cut_at_capture_borrows_no_full_read_from_another_record() {
    let w = World::new();
    w.reply(&list(), &[("tide", TIDE)], "1. holds");
    w.source("tide", "https://harbour.example/tide", TIDE, false);
    let rel = "projects/unfiled/sources/tide.md";
    let record = std::fs::read_to_string(w.root.join("library").join(rel)).unwrap();
    w.write(rel, &record.replace("citable: yes\n", "citable: yes\ncut: yes\n"));
    w.source("copy", "https://copy.example/tide", TIDE, true);
    let out = w.map();
    assert!(out.contains("citation not verified") && out.contains("missing: a full read"), "{out}");
}
