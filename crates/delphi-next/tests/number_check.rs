//! Numbers and rounding (CHK-6), pointers shown as examples (CHK-13) and the strict look (CHK-24), through the program as people run it.

use std::path::PathBuf;
use std::process::Command;

/// Line 1 holds what the words speak of; line 32 holds bare figures far away from them.
fn page() -> String {
    let far: String = (0..30u8).map(|n| {
        let (a, b) = ((b'a' + n % 26) as char, (b'a' + n * 7 % 26) as char);
        format!("Then {a}{b}{a} went with {b}{a}{b}{n} to look for {b}{b}{a} by the old {a}{a}{b} wall.\n", n = ["um", "or", "ix"][usize::from(n % 3)])
    }).collect();
    format!("Careful readers reached an accuracy of 72.9 in the trial, a share of 0.235.\n{}Rooms: 5 and 41 and 4096.\n", far)
}

struct Desk {
    t: tempfile::TempDir,
}

impl Desk {
    fn new() -> Desk {
        let d = Desk { t: tempfile::tempdir().unwrap() };
        for dir in ["work", "library/.captures", "library/projects/unfiled/sources", "library/projects/unfiled/claims", "library/projects/unfiled/pages"] {
            std::fs::create_dir_all(d.at(dir)).unwrap();
        }
        let hash = delphi_next::library::sha256_hex(page().as_bytes());
        std::fs::write(d.at(&format!("library/.captures/{hash}.txt")), page()).unwrap();
        for (id, hash) in [("p-1", hash.as_str()), ("gone-1", "00000000000000000000000000000000000000000000000000000000000000aa")] {
            std::fs::write(d.at(&format!("library/projects/unfiled/sources/{id}.md")), format!("---\naddress: https://example.org/{id}\ntitle: \"P\"\nproject: \"unfiled\"\nsha256: {hash}\nhttp_status: 200\nread_full: \"2026-12-01T10:00:00Z; text {}\"\n---\n", &hash[..16])).unwrap();
        }
        std::fs::write(d.at("work/sum.md"), "72.9 + 10.1 = 83\n").unwrap();
        d
    }
    fn at(&self, name: &str) -> PathBuf {
        self.t.path().join(name)
    }
    fn run(&self, args: &[&str]) -> (String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_delphi"))
            .current_dir(self.at("work"))
            .env("HOME", self.at("home"))
            .env_remove("DELPHI_NEXT_HOME")
            .env_remove("XDG_CONFIG_HOME")
            .args(args)
            .arg("--library")
            .arg(self.at("library"))
            .output()
            .unwrap();
        (String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr), o.status.code().unwrap_or(-1))
    }
    fn answer(&self, text: &str, more: &[&str]) -> (String, i32) {
        std::fs::write(self.at("work/answer.md"), text).unwrap();
        self.run(&[&["check", "answer.md", "--answer"], more].concat())
    }
    fn page(&self, text: &str, more: &[&str]) -> (String, i32) {
        std::fs::write(self.at("work/page.md"), text).unwrap();
        self.run(&[&["check", "page.md"], more].concat())
    }
    fn claim(&self, statement: &str, source: &str, more: &[&str]) -> (String, i32) {
        let file = self.at("library/projects/unfiled/claims/one.md");
        std::fs::write(&file, format!("---\nstatement: \"{statement}\"\nsources: [{source}]\nquote: \"Careful readers reached an accuracy\"\n---\n")).unwrap();
        self.run(&[&["check", file.to_str().unwrap()], more].concat())
    }
    fn save(&self, conclusion: &str, status: &str, evidence: &[&str]) -> (String, i32) {
        let mut args = vec!["finding", "save", "--question", "q", "--conclusion", conclusion, "--status", status];
        evidence.iter().for_each(|e| args.extend(["--evidence", e]));
        self.run(&args)
    }
}

/// The marks and the verdict, without the notes.
fn marks(out: &str) -> Vec<&str> {
    out.lines().filter(|l| ["failed:", "noted:", "checked:", "verdict:"].iter().any(|w| l.contains(w))).collect()
}

#[test]
fn chk_6_a_page_a_claim_a_finding_and_an_answer_agree() {
    let d = Desk::new();
    let quote = "\"Careful readers reached an accuracy\"";
    for (statement, code, said) in [
        ("Careful readers reached an accuracy of 73.", 0, "73 (72.9)"),
        ("Careful readers reached an accuracy of 72.9.", 0, ""),
        ("Careful readers reached a share of 24%.", 0, "24% (0.235)"),
        ("Careful readers reached a share of 23.5%.", 0, ""),
        ("Careful readers reached an accuracy of 80.", 1, "80 is not in what this cites: read the source again, or cite the file that holds the sum"),
        ("Careful readers reached a range of 72.9-99%.", 1, "99% is not in what this cites"),
    ] {
        for (kind, (out, got)) in [
            ("answer", d.answer(&format!("{statement} {quote} [s-p-1]\n"), &[])),
            ("page", d.page(&format!("# P\n\n{} {quote} [s-p-1].\n", statement.trim_end_matches('.')), &[])),
            ("claim", d.claim(statement, "p-1", &[])),
            ("finding", d.save(statement, "confirmed", &["s-p-1"])),
        ] {
            assert_eq!(got, code, "{kind}: {statement}: {out}");
            assert!(out.contains(said), "{kind}: {statement}: {out}");
            assert_eq!(out.contains("CHK-6"), !said.is_empty(), "{kind}: {statement}: {out}");
        }
    }
}

/// Checks (9) and (10) of CHK-6, and (10) of CHK-24.
#[test]
fn chk_6_a_doubtful_number_is_noted_everywhere_and_fails_nothing() {
    let d = Desk::new();
    let asks = "72.9% (the source has 72.9; it has no percent sign): is that what the source means?";
    for (statement, code) in [("Careful readers reached an accuracy of 72.9%", 0), ("Careful readers reached an accuracy of 72.9% and 80", 1), ("Careful readers reached 80 and an accuracy of 72.9%", 1)] {
        for more in [&[][..], &["--strict"]] {
            for (kind, (out, got)) in [
                ("answer", d.answer(&format!("{statement}. [s-p-1]\n"), more)),
                ("page", d.page(&format!("# P\n\n{statement} [s-p-1].\n"), more)),
                ("claim", d.claim(&format!("{statement}."), "p-1", more)),
                ("finding", d.save(&format!("{statement}."), "confirmed", &["s-p-1"])),
            ] {
                assert!(got == code && out.lines().filter(|l| l.contains("CHK-6") && l.contains(asks)).count() == 1, "{kind}: {statement}: {out}");
                assert_eq!((out.contains("80 is not in "), out.contains("CHK-6 noted")), (code == 1, code == 0), "{kind}: {statement}: {out}");
            }
        }
    }
    // CHK-2: what fails comes before what is noted.
    let file = d.at("library/projects/unfiled/claims/two.md");
    std::fs::write(&file, "---\nstatement: \"Careful readers reached an accuracy of 72.9%.\"\nsources: [p-1]\nquote: \"Careless readers reached nothing\"\n---\n").unwrap();
    let (out, code) = d.run(&["check", file.to_str().unwrap()]);
    assert!(code == 1 && out.contains("CHK-4 failed") && !out.contains(" noted: "), "{out}");
    let (out, code) = d.save("Careful readers reached 41 rooms and an accuracy of 72.9%.", "confirmed", &["s-p-1"]);
    let (doubtful, far) = (out.find(asks).unwrap(), out.find("41 (s-p-1, line 32)").unwrap());
    assert!(code == 0 && doubtful < far, "{out}");
}

#[test]
fn chk_6_a_miss_is_noted_when_a_file_is_cited_or_text_is_unread() {
    let d = Desk::new();
    let wrong = "Careful readers reached an accuracy of 64.";
    for (kind, (out, code)) in [
        ("a file beside the source", d.answer(&format!("{wrong} [s-p-1] [source: sum.md#L1]\n"), &[])),
        ("a file alone", d.answer(&format!("{wrong} [source: sum.md#L1]\n"), &[])),
        ("a file with no lines", d.answer(&format!("{wrong} [s-p-1] [source: sum.md]\n"), &[])),
        ("an unread source", d.answer(&format!("{wrong} [s-p-1, s-gone-1]\n"), &[])),
        ("a page with an unread source", d.page(&format!("# P\n\n{} [s-p-1, s-gone-1].\n", wrong.trim_end_matches('.')), &[])),
        ("a page with a file", d.page(&format!("---\ntitle: P\n---\n\n# P\n\n{wrong} [s-p-1] [source: sum.md#L1]\n"), &[])),
        ("a page with a file and no lines", d.page(&format!("---\ntitle: P\n---\n\n# P\n\n{wrong} [s-p-1] [source: sum.md]\n"), &[])),
        ("a claim with an unread source", d.claim(wrong, "p-1, gone-1", &[])),
        ("a finding with an unread source", d.save(wrong, "confirmed", &["s-p-1", "s-gone-1"])),
        ("a finding with a file", d.save(wrong, "confirmed", &["s-p-1", "sum.md#L1"])),
    ] {
        assert_eq!(code, 0, "{kind}: {out}");
        assert!(out.contains("64 is not in ") && !out.contains("failed: "), "{kind}: {out}");
    }
}

#[test]
fn chk_6_a_finding_with_a_rounded_figure_is_confirmed() {
    let d = Desk::new();
    let (out, code) = d.save("Careful readers reached an accuracy of 73.", "confirmed", &["s-p-1"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("CHK-6 note: rounded, with the source's number in brackets: 73 (72.9)"), "{out}");
    // The note changes no verdict.
    let (out, code) = d.answer("Careful readers reached an accuracy of 73, \"readers reached an accuracy\" [s-p-1].\n", &[]);
    assert!(code == 0 && out.contains("verdict: ok: 0 failed, 0 noted, 1 checked"), "{out}");
}

#[test]
fn chk_6_a_file_with_the_sum_lets_a_finding_be_confirmed() {
    let d = Desk::new();
    let worked_out = "Careful readers reached an accuracy of 83 with ten more.";
    assert_eq!(d.save(worked_out, "confirmed", &["s-p-1"]).1, 1);
    let (out, code) = d.save(worked_out, "confirmed", &["s-p-1", "sum.md#L1"]);
    assert!(code == 0 && !out.contains("CHK-6"), "{out}");
}

#[test]
fn chk_6_a_thin_space_in_a_number_is_read_alike_everywhere() {
    let d = Desk::new();
    for (n, code) in [("4\u{202f}096", 0), ("4\u{a0}096", 0), ("4\u{2009}097", 1)] {
        let statement = format!("Careful readers filled {n} rooms.");
        for (kind, (out, got)) in [
            ("answer", d.answer(&format!("{statement} [s-p-1]\n"), &[])),
            ("page", d.page(&format!("# P\n\n{statement} [s-p-1]\n"), &[])),
            ("table", d.page(&format!("# P\n\n| a | b |\n| :-- | :-- |\n| {} | [s-p-1] |\n", statement), &[])),
            ("claim", d.claim(&statement, "p-1", &[])),
            ("finding", d.save(&statement, "confirmed", &["s-p-1"])),
        ] {
            assert_eq!(got, code, "{kind}: {statement}: {out}");
        }
    }
}

#[test]
fn chk_6_a_bare_decimal_under_a_percent_heading_in_the_work_is_doubtful() {
    let d = Desk::new();
    std::fs::write(d.at("work/rates.md"), "Careful readers made few errors, 0.5% of them.\n").unwrap();
    let front = "---\ntitle: P\n---\n\n# P\n\n";
    let table = |heading: &str, n: &str| format!("| Group | {heading} |\n| :-- | :-- |\n| Careful readers | {n} [s-gone-1] [source: rates.md#L1] |\n");
    for (text, answer, missing) in [
        (table("Error rate (%)", "0.5"), false, false),
        (table("Error rate", "0.5"), false, true),
        (table("Error rate (%)", "0.7"), false, true),
        (table("Error rate (%)", "0.5"), true, false),
        (table("Error rate", "0.5"), true, true),
        // An encoded space in an address is no percent sign.
        (table("Error [rate](https://example.org/a%20b)", "0.5"), true, true),
    ] {
        let (out, _) = if answer { d.answer(&text, &[]) } else { d.page(&format!("{front}{text}"), &[]) };
        assert_eq!((out.contains("not in what"), out.contains("is that what the source means?")), (missing, !missing), "{text}{out}");
    }
    let (out, _) = d.page(&format!("{front}Of all errors we count the rate (%) here [s-gone-1]. Careful readers made 0.5 [s-gone-1] [source: rates.md#L1].\n"), &[]);
    assert!(!out.contains("not in what"), "the sentence before it on the same line: {out}");
}

#[test]
fn chk_6_a_page_finds_the_sum_in_the_file_it_cites() {
    let d = Desk::new();
    let page = |cited: &str| format!("---\ntitle: P\n---\n\n# P\n\nCareful readers reached an accuracy of 83 with ten more [s-p-1]{cited}.\n");
    assert_eq!(d.page(&page(""), &[]).1, 1);
    let (out, code) = d.page(&page(" [source: sum.md#L1]"), &[]);
    assert!(code == 0 && !out.contains("CHK-6"), "{out}");
    let (out, code) = d.page(&page(" `[source: sum.md#L1]`"), &[]);
    assert!(code == 0 && !out.contains("CHK-6"), "in backticks it is a pointer all the same: {out}");
    // A pointer to nothing saves no number, shown as an example or not.
    for none in [" [source: nowhere.md#L1]", " `[source: nowhere.md#L1]`"] {
        let (out, code) = d.page(&page(none), &[]);
        assert!(code == 1 && out.contains("83 is not in what this cites"), "{none}: {out}");
    }
}

/// Check (8), for pointers that name two places, or more lines than the file has.
#[test]
fn chk_6_pointers_are_split_and_clipped_alike_everywhere() {
    let d = Desk::new();
    std::fs::write(d.at("work/two.md"), "The first half: 41.\n\n\n\n\n\nThe second half: 42.\n").unwrap();
    for pointer in ["[source: sum.md#L1, two.md#L1]", "[source: two.md#L1; sum.md#L1]", "[source: two.md#L1, sum.md#L1-L40]", "[source: sum.md#L1-L40]", "[Sources: two.md#L7, L1, sum.md:1]"] {
        for (n, there) in [("83", true), ("84", false)] {
            let statement = format!("Careful readers reached an accuracy of {n} with ten more");
            for (kind, (out, code)) in [
                ("answer", d.answer(&format!("{statement} [s-p-1] {pointer}\n"), &[])),
                ("page", d.page(&format!("---\ntitle: P\n---\n\n# P\n\n{statement} [s-p-1] {pointer}.\n"), &[])),
            ] {
                assert!(out.contains("is not in ") != there, "{kind}: {n}: {pointer}: {out}");
                // A range past the end of its file fails for that alone, and the lines that are there are read all the same.
                let past = pointer.contains("L40");
                assert!(code == i32::from(past) && out.contains("is past the end of the file") == past, "{kind}: {n}: {pointer}: {out}");
            }
        }
    }
    for pointer in ["sum.md#L1, two.md#L1", "two.md#L1; sum.md#L1"] {
        let (out, code) = d.save("Careful readers reached an accuracy of 83 with ten more.", "confirmed", &["s-p-1", &format!("[source: {pointer}]")]);
        assert!(code == 0 && !out.contains("CHK-6"), "finding: {pointer}: {out}");
    }
    // Each place a finding rests on has to be there, all of it (LIB-10).
    for pointer in ["sum.md#L1, nowhere.md#L1", "sum.md#L1-L40"] {
        let (out, code) = d.save("Careful readers reached an accuracy of 83 with ten more.", "confirmed", &["s-p-1", &format!("[source: {pointer}]")]);
        assert!(code == 1 && out.contains("does not resolve"), "finding: {pointer}: {out}");
    }
}

#[test]
fn chk_24_a_taken_finding_and_a_teams_finding_are_looked_at() {
    let d = Desk::new();
    let taken = |n: &str, source: &str| format!("---\ntitle: T\nquestion: q\nconclusion: Careful readers reached an accuracy of {n}.\nstatus: confirmed\n---\n\n# T\n\n## Sources\n\n- [{source}] P: https://example.org/p-1\n");
    let team = |n: &str| format!("---\ntitle: T\nquestion: q\nconclusion: Careful readers reached an accuracy of {n}.\nstatus: confirmed\nevidence: [\"[s-p-1]\"]\n---\n\n# T\n");
    let claim = |n: &str| format!("---\nstatement: Careful readers reached an accuracy of {n}.\nsources: [p-1]\n---\n");
    std::fs::create_dir_all(d.at("library/team/crew/findings")).unwrap();
    for (kind, file, of) in [("taken", "work/f.md", &(|n: &str| taken(n, "s-p-1")) as &dyn Fn(&str) -> String), ("team", "library/team/crew/findings/f.md", &team), ("team claim", "library/team/crew/findings/c.md", &claim)] {
        let file = d.at(file);
        std::fs::write(&file, of("73")).unwrap();
        let (out, code) = d.run(&["check", file.to_str().unwrap(), "--strict"]);
        assert!(code == 0 && out.lines().any(|l| l.contains("CHK-24") && l.contains("73 (72.9)")), "{kind}: {out}");
        std::fs::write(&file, of("80")).unwrap();
        let (out, code) = d.run(&["check", file.to_str().unwrap()]);
        assert!(code == 1 && out.contains("80 is not in what this cites"), "{kind}: {out}");
    }
    // A source this library does not hold, or a file that stayed with its author, may hold the number.
    for text in [taken("80", "s-other-1"), taken("80", "s-p-1") + "- 1 of the author's own files, not included\n"] {
        std::fs::write(d.at("work/f.md"), text).unwrap();
        let (out, _) = d.run(&["check", "f.md"]);
        assert!(!out.contains("CHK-6 failed"), "{out}");
    }
}

#[test]
fn chk_13_a_pointer_in_code_marks_is_an_example_and_counted() {
    let d = Desk::new();
    let shown = "Write `[source: nowhere.md#L1-L2]` or ``[s-nowhere-1]``.\n\n```\n[source: nowhere.md#L3] [s-nowhere-2]\n```\n\nThe sum [source: sum.md#L1].\n";
    let (out, code) = d.answer(shown, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("4 pointers in code were read as an example and not checked"), "{out}");
    // Without the marks, and in the `CLAIMS:` shape with them, each is checked.
    for bare in ["Write [source: nowhere.md#L1-L2].\n", "Write [s-nowhere-1].\n", "ANSWER: x\n\nCLAIMS:\n1. It holds `[source: nowhere.md#L1-L2]` \"the sum\"\n"] {
        let (out, code) = d.answer(bare, &[]);
        assert_eq!(code, 1, "{bare}: {out}");
    }
}

#[test]
fn chk_24_a_figure_far_from_its_words_is_named_with_its_line() {
    let d = Desk::new();
    let text = "Careful readers filled 41 rooms, \"readers reached an accuracy\" [s-p-1].\n";
    let (out, _) = d.answer(text, &[]);
    assert!(!out.contains("CHK-24") && !out.contains(" note: "), "{out}");
    let (out, _) = d.answer(text, &["--strict"]);
    assert!(out.contains("answer.md:1: CHK-24 note:") && out.contains("41 (s-p-1, line 32)"), "{out}");
}

#[test]
fn chk_24_a_threshold_beside_the_exact_figure_does_not_hide_it() {
    let d = Desk::new();
    std::fs::write(d.at("work/limit.md"), "Judges needed 4.96 minutes, where the limit is 5.\n").unwrap();
    let text = "Judges needed 5 minutes, \"where the limit is\" [source: limit.md#L1].\n";
    let (out, _) = d.answer(text, &[]);
    assert!(!out.contains("4.96"), "{out}");
    let (out, _) = d.answer(text, &["--strict"]);
    assert!(out.contains("5 (4.96)") && out.contains("Does the exact figure change the conclusion? Look at limits, comparisons and sums."), "{out}");
}

#[test]
fn chk_24_two_rounded_figures_in_one_statement_show_both_exact_ones() {
    let d = Desk::new();
    let (out, _) = d.answer("Careful readers reached an accuracy of 73 and a share of 24% [s-p-1].\n", &["--strict"]);
    assert!(out.lines().any(|l| l.contains("CHK-24") && l.contains("73 (72.9), 24% (0.235)")), "{out}");
    assert!(!out.contains("CHK-6 note"), "{out}");
}

#[test]
fn chk_24_a_statement_with_no_quote_is_named_once() {
    let d = Desk::new();
    let bare = "Careful readers took part [source: sum.md#L1].\n";
    assert!(!d.answer(bare, &[]).0.contains("no quote"));
    assert_eq!(d.answer(bare, &["--strict"]).0.matches("no quote").count(), 1);
    // A page's own mark says it already.
    assert_eq!(d.page("# P\n\nCareful readers took part [s-p-1].\n", &["--strict"]).0.matches("no quote").count(), 1);
}

#[test]
fn chk_24_changes_no_mark_and_no_exit_code() {
    let d = Desk::new();
    for (text, code) in [("Careful readers filled 41 rooms and reached 73 [s-p-1].\n", 0), ("Careful readers reached 80 [s-p-1].\n", 1)] {
        let ((plain, a), (strict, b)) = (d.answer(text, &[]), d.answer(text, &["--strict"]));
        assert_eq!((a, b), (code, code), "{strict}");
        assert_eq!(marks(&plain), marks(&strict));
        assert!(strict.contains("CHK-24") || code == 1, "{strict}");
        let page = format!("# P\n\n{text}");
        let ((plain, a), (strict, b)) = (d.page(&page, &[]), d.page(&page, &["--strict"]));
        assert_eq!((a, b), (code, code), "{strict}");
        assert_eq!(marks(&plain), marks(&strict));
    }
}

#[test]
fn chk_24_a_finding_saved_as_confirmed_gets_the_strict_look() {
    let d = Desk::new();
    let far = "Careful readers filled 41 rooms.";
    let (out, code) = d.save(far, "confirmed", &["s-p-1"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("CHK-24 note:") && out.contains("41 (s-p-1, line 32)"), "{out}");
    let (at, offer) = (out.find("CHK-24").unwrap(), out.find("fresh-read").unwrap());
    assert!(at < offer, "the notes stand before the reader's line: {out}");
    let (out, code) = d.save(far, "likely", &["s-p-1"]);
    assert!(code == 0 && !out.contains("CHK-24"), "{out}");
}

#[test]
fn chk_24_the_tool_and_the_command_agree() {
    use delphi_next::mcp::argv_for;
    let args = serde_json::json!({"file": "a.md", "answer": true, "strict": true});
    assert_eq!(argv_for("check", &args).unwrap(), ["check", "a.md", "--answer", "--strict"]);
    let tools = delphi_next::mcp::tools();
    assert_eq!(tools[0]["inputSchema"]["properties"]["strict"]["type"], "boolean");
}

#[test]
fn chk_24_the_validator_and_the_skill_name_the_strict_look() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    for file in ["skills/fresh-read/SKILL.md", "roles/validator/AGENT.md", "plugins/claude-code/agents/validator.md", "plugins/copilot/agents/validator.md", "plugins/antigravity/agents/validator.md"] {
        let text = std::fs::read_to_string(root.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        assert!(text.contains("check <file> --strict"), "{file}");
    }
}

/// The newline that ends a file begins no line of its own.
#[test]
fn chk_3_lib_10_a_range_one_line_past_the_end_fails() {
    let d = Desk::new();
    for (name, text) in [("ends.md", "The tide turns later.\nIt lags.\n"), ("bare.md", "The tide turns later.\nIt lags."), ("blank.md", "The tide turns later.\n\n")] {
        std::fs::write(d.at(&format!("work/{name}")), text).unwrap();
        for (end, there) in [(2, true), (3, false)] {
            let pointer = format!("[source: {name}#L1-L{end}]");
            let (out, code) = d.answer(&format!("The tide turns later {pointer}.\n"), &[]);
            assert!(code == i32::from(!there) && out.contains(&format!("line {end} is past the end of the file (2 lines)")) != there, "{pointer}: {out}");
            let (out, code) = d.page(&format!("---\ntitle: P\n---\n\n# P\n\nThe tide turns later {pointer}.\n"), &[]);
            assert_eq!(code, i32::from(!there), "{pointer}: {out}");
            let (out, code) = d.save("The tide turns later.", "confirmed", &[&pointer]);
            assert!(code == i32::from(!there) && out.contains("does not resolve") != there, "{pointer}: {out}");
        }
    }
}

fn in_a_page(line: &str) -> String {
    format!("---\ntitle: P\n---\n\n# P\n\n{line}\n")
}

#[test]
fn chk_13_a_pointer_that_names_nothing_at_all_fails() {
    let d = Desk::new();
    for line in ["The tide turns later [source: ].", "The tide turns later [source: ;].", "The tide turns later [source: sum.md#L1] [source: ].", "Careful readers reached an accuracy [s-p-1] [source: ]."] {
        for (kind, (out, code)) in [("answer", d.answer(&format!("{line}\n"), &[])), ("page", d.page(&in_a_page(line), &[]))] {
            assert!(code == 1 && out.contains("CHK-3 failed") && out.contains("no readable pointer"), "{kind}: {line}: {out}");
        }
    }
}

/// Beside a source that was read, a file cited without lines, or words that stand elsewhere in the cited file, leave a note.
#[test]
fn chk_4_chk_13_a_quotation_that_a_cited_file_may_hold_is_noted_and_not_failed() {
    let d = Desk::new();
    std::fs::write(d.at("work/notes.md"), "The office says the tide turns later in spring.\n\n\n\n\n\n\n\nBoats wait outside.\n").unwrap();
    let words = "The office writes \"the tide turns later in spring\"";
    for (cited, said) in [
        ("[s-p-1] [source: notes.md]", "names no lines"),
        ("[source: sum.md#L1] [source: notes.md]", "names no lines"),
        ("[s-p-1] [source: notes.md#L9]", "near line 1 of that file"),
        ("[source: sum.md#L1, notes.md#L9]", "near line 1 of that file"),
    ] {
        for (kind, (out, code)) in [("answer", d.answer(&format!("{words} {cited}.\n"), &[])), ("page", d.page(&in_a_page(&format!("{words} {cited}.")), &[]))] {
            assert!(code == 0 && out.contains("CHK-4 noted") && out.contains(said), "{kind}: {cited}: {out}");
        }
    }
    // Words the source itself has need no note, and words that are nowhere still fail.
    let (out, code) = d.answer("They reached \"an accuracy of 72.9 in the trial\" [s-p-1] [source: notes.md#L9].\n", &[]);
    assert!(code == 0 && !out.contains("CHK-4"), "{out}");
    for cited in ["[s-p-1] [source: notes.md#L9]", "[source: sum.md#L1, notes.md#L9]"] {
        let (out, code) = d.answer(&format!("The office writes \"the tide never turns at all\" {cited}.\n"), &[]);
        assert!(code == 1 && out.contains("CHK-4 failed"), "{cited}: {out}");
    }
}

#[test]
fn chk_3_lib_10_two_sources_in_one_marker_are_two_in_a_finding_too() {
    let d = Desk::new();
    for (evidence, bad) in [("[s-p-1, s-gone-1]", ""), ("[s-p-1; s-gone-1]", ""), ("[s-p-1, s-nope]", "`s-nope` names no source"), ("[s-p-1, c-one]", "`c-one`")] {
        let (out, code) = d.save("Careful readers reached an accuracy of 72.9.", "confirmed", &[evidence]);
        assert!(code == i32::from(!bad.is_empty()) && out.contains(bad), "{evidence}: {out}");
    }
}

#[test]
fn chk_4_an_inch_mark_does_not_shift_the_quotations_of_a_page() {
    let d = Desk::new();
    let (out, code) = d.page(&in_a_page("The 5\" pipe is \"never cleaned at all\" [s-p-1]."), &[]);
    assert!(code == 1 && out.contains("CHK-4 failed") && out.contains("never cleaned at all"), "{out}");
    let (out, code) = d.page(&in_a_page("The accuracy after the 5\" pipe: \"Careful readers reached an accuracy\" [s-p-1]."), &[]);
    assert!(code == 0 && !out.contains("CHK-4"), "{out}");
}

#[test]
fn chk_6_mixed_unit_lists_keep_each_items_own_unit_and_propagate_properly() {
    use delphi_next::numbers::{self, Signs, Stand, Text};

    // 1. "10, 20 million, and 30%": 20 million keeps million, so 10 does NOT inherit % as under_percent.
    let t1 = [Text::new("s", 1, "Results were 10, 20 million, and 30%.")];
    let r1 = numbers::read("Results were 10%.", Signs::default(), &t1);
    assert!(matches!(r1.as_slice(), [(n, Stand::Doubtful { exact, .. })] if n == "10%" && exact == "10"), "10% must be Doubtful (not Near): {r1:?}");
    let r1b = numbers::read("Results were 10 million.", Signs::default(), &t1);
    assert!(matches!(r1b.as_slice(), [(n, Stand::Doubtful { .. })] if n == "10 million"), "10 million must be Doubtful: {r1b:?}");
    let t1c = [Text::new("s", 1, "Results were 0.5, 20 million, and 30%.")];
    let r1c = numbers::read("Results were 0.5%.", Signs::default(), &t1c);
    assert!(matches!(r1c.as_slice(), [(n, Stand::Missing)] if n == "0.5%"), "0.5% must be Missing across 20 million: {r1c:?}");

    // 2. "0.5, 0.8%, and 30 million": 0.8% keeps %, so 0.5 inherits %, NOT million.
    let t2 = [Text::new("s", 1, "Values were 0.5, 0.8%, and 30 million.")];
    let r2 = numbers::read("Values were 0.5%.", Signs::default(), &t2);
    assert!(matches!(r2.as_slice(), [(n, Stand::Doubtful { .. })] if n == "0.5%"), "0.5% must be Doubtful: {r2:?}");
    let r2b = numbers::read("Values were 0.5 million.", Signs::default(), &t2);
    assert!(matches!(r2b.as_slice(), [(n, Stand::Missing)] if n == "0.5 million"), "0.5 million must be Missing: {r2b:?}");

    // 3. "10, 20%, and 30 million": 20% keeps %, so 10 inherits %, NOT million.
    let t3 = [Text::new("s", 1, "Counts were 10, 20%, and 30 million.")];
    let r3 = numbers::read("Counts were 10 million.", Signs::default(), &t3);
    assert!(matches!(r3.as_slice(), [(n, Stand::Missing)] if n == "10 million"), "10 million must be Missing: {r3:?}");

    // 4. Ordinary single-unit lists continue to propagate leftward.
    let t4 = [Text::new("s", 1, "Shares were 0.5, 0.8 and 1.2%.")];
    let r4 = numbers::read("Shares were 0.5%.", Signs::default(), &t4);
    assert!(matches!(r4.as_slice(), [(n, Stand::Doubtful { .. })] if n == "0.5%"), "ordinary % list: {r4:?}");
    let t5 = [Text::new("s", 1, "Totals were 5, 10 and 20 million.")];
    let r5 = numbers::read("Totals were 5 million.", Signs::default(), &t5);
    assert!(matches!(r5.as_slice(), [(n, Stand::Doubtful { .. })] if n == "5 million"), "ordinary scale list: {r5:?}");
}
