//! Sound work that the checks used to stop (CHK-3, CHK-6, CHK-13): a page that prints its numbers twice, the paper's own number and date,
//! a heading's label, a pointer shown as an example, and a library that cannot be read. Beside each, the wrong work that must still fail.

use std::path::{Path, PathBuf};
use std::process::Command;

const PAGE: &str = "Results\nThe score rose from 0.770.77 to 0.880.88 over 1212 runs.\nThe model answered 16 questions.\n";

struct Desk {
    t: tempfile::TempDir,
}

impl Desk {
    fn new() -> Desk {
        let d = Desk { t: tempfile::tempdir().unwrap() };
        std::fs::create_dir_all(d.at("work")).unwrap();
        let hash = delphi_next::library::sha256_hex(PAGE.as_bytes());
        std::fs::create_dir_all(d.at("library/.captures")).unwrap();
        std::fs::create_dir_all(d.at("library/projects/unfiled/sources")).unwrap();
        std::fs::write(d.at(&format!("library/.captures/{hash}.txt")), PAGE).unwrap();
        std::fs::write(d.at("library/projects/unfiled/sources/p-1.md"), format!("---\naddress: https://example.org/p\ntitle: \"P\"\nproject: \"unfiled\"\nsha256: {hash}\nhttp_status: 200\n---\n")).unwrap();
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
    fn answer(&self, text: &str) -> (String, i32) {
        std::fs::write(self.at("work/answer.md"), text).unwrap();
        self.run(&["check", "answer.md", "--answer"])
    }
    /// A page: with front matter, so that a `[source:` in it does not make it an answer.
    fn page(&self, body: &str) -> (String, i32) {
        std::fs::write(self.at("work/notes.md"), "The tide turns later.\nBoats wait at the old quay until noon.\n").unwrap();
        std::fs::write(self.at("work/page.md"), format!("---\ntitle: Tide\n---\n{body}")).unwrap();
        self.run(&["check", "page.md"])
    }
    fn save(&self, conclusion: &str) -> (String, i32) {
        self.run(&["finding", "save", "--question", "q", "--conclusion", conclusion, "--status", "confirmed", "--evidence", "[s-p-1]"])
    }
}

#[test]
fn chk_6_a_number_the_page_prints_twice_is_held() {
    let d = Desk::new();
    let sound = "The score rose from 0.77 to 0.88.";
    let (out, code) = d.answer(&format!("{sound} [s-p-1]\n"));
    assert_eq!(code, 0, "{out}");
    let (out, code) = d.save(sound);
    assert_eq!(code, 0, "{out}");
    // Only a run that is no number as it stands is read as two: 1212 is not 12.
    for wrong in ["The score rose to 0.78.", "It took 12 runs.", "The score was 7.77."] {
        assert_eq!(d.answer(&format!("{wrong} [s-p-1]\n")).1, 1, "{wrong}");
        assert_eq!(d.save(wrong).1, 1, "{wrong}");
    }
}

#[test]
fn chk_6_a_papers_number_its_date_and_a_headings_label_are_not_numbers_of_the_statement() {
    let d = Desk::new();
    for sound in [
        "The model answered 16 questions (M, 2026-08-26, 2608.25553).",
        "The model answered 16 questions (arXiv:2608.25553v2).",
        "The model answered 16 questions (doi 10.1038/s41562-025-02194-6).",
        "A3. The model answered 16 questions.",
        "**A3** The model answered 16 questions.",
    ] {
        let (out, code) = d.answer(&format!("- {sound} [s-p-1]\n"));
        assert_eq!(code, 0, "{sound}: {out}");
        let (out, code) = d.save(sound);
        assert_eq!(code, 0, "{sound}: {out}");
    }
    // The statement's own number is still looked for beside them.
    let wrong = "It answered 17 questions (2608.25553).";
    assert_eq!(d.answer(&format!("{wrong} [s-p-1]\n")).1, 1, "{wrong}");
}

#[test]
fn chk_13_a_pointer_shown_as_an_example_fails_nothing() {
    let d = Desk::new();
    std::fs::write(d.at("work/notes.md"), "The tide turns later.\n").unwrap();
    let sound = "Write each pointer as `[source: path#L10-L20]` or `[s-<id>]`, never `[source:` alone; `[s-example-1]` is one too.\n\nThe tide turns later [source: notes.md#L1].\n";
    let (out, code) = d.answer(sound);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("as an example"), "it is said, not passed over: {out}");
    // In backticks or not, a pointer into a file that is there, one whose marks only dress the path, and any outside them, is held to what it names.
    for wrong in ["The tide turns `[source: notes.md#L90]`.\n", "The tide turns [source: notes.md#L90].\n", "The tide turns [source: `notes.md#L90`].\n", "The tide turns [source: path#L10-L20].\n", "The tide turns [s-example-1].\n"] {
        let (out, code) = d.answer(wrong);
        assert_eq!(code, 1, "{wrong}: {out}");
    }
}

#[test]
fn chk_13_a_pointer_in_backticks_that_names_what_is_there_is_checked() {
    let d = Desk::new();
    std::fs::write(d.at("work/notes.md"), "The tide turns later.\n").unwrap();
    let page = |body: &str| {
        std::fs::write(d.at("work/page.md"), format!("---\ntitle: P\n---\n\n# Tide\n\n{body}\n")).unwrap();
        d.run(&["check", "page.md"])
    };
    let finding = |conclusion: &str, evidence: &str| {
        let (out, _) = d.run(&["finding", "save", "--question", "q", "--conclusion", conclusion, "--status", "open", "--evidence", evidence]);
        let code = i32::from(out.contains(" failed: "));
        (out, code)
    };
    let reply = |body: &str| {
        std::fs::write(d.at("work/of.md"), "The tide turns later [source: notes.md#L1].\n").unwrap();
        let (out, _) = d.run(&["check", "of.md"]);
        let print = out.split_once("Fingerprint: ").unwrap().1.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap().to_string();
        std::fs::write(d.at("work/reply.md"), format!("Read: {print}\n\n1. Holds. {body}\n\nReady: yes\n")).unwrap();
        d.run(&["check", "reply", "reply.md", "--of", "of.md"])
    };
    // An invented quotation beside a real file or a real source in backticks fails in each kind of work.
    let invented = "The office writes \"the tide never turns\"";
    for (kind, (out, code)) in [
        ("answer", d.answer(&format!("{invented} `[source: notes.md#L1]`.\n"))),
        ("answer, source", d.answer(&format!("{invented} `[s-p-1]`.\n"))),
        ("page", page(&format!("{invented} `[source: notes.md#L1]` [s-p-1]."))),
        ("page, source", page(&format!("{invented} `[s-p-1]`."))),
        ("finding", finding(&format!("{invented} `[s-p-1]`."), "[source: notes.md#L1]")),
        ("reply", reply(&format!("{invented} `[source: notes.md#L1]`."))),
    ] {
        assert!(code == 1 && out.contains("CHK-4 failed"), "{kind}: {out}");
        assert!(!out.contains("as an example"), "{kind}: {out}");
    }
    // A true one is checked and holds, and one beside it that names nothing stays an example.
    let two = "The office writes \"the tide turns later\" `[source: notes.md#L1] or [source: gone.md#L1]`.";
    for (kind, (out, code)) in [("answer", d.answer(&format!("{two}\n"))), ("reply", reply(two))] {
        assert!(code == 0 && out.contains("1 pointer in code was read as an example"), "{kind}: {out}");
    }
    // What names nothing fails nothing on a page, a form such as `[s-your id]` too, and it cites nothing.
    let (out, code) = page("Write `[s-nope]`, `[s-your id]` or `[source: gone.md#L1]`: the model answered 16 questions [s-p-1].");
    assert!(code == 0 && out.contains("3 pointers in code were read as an example"), "{out}");
    let (out, _) = d.run(&["check", "sources", "page.md"]);
    assert!(out.contains("s-p-1") && !out.contains("nope") && !out.contains("gone.md"), "{out}");
    let (out, code) = page("The model answered `[s-nope]`.");
    assert!(code == 1 && out.contains("no citation"), "{out}");
    let (out, code) = finding("The model answered 16 questions, as `[c-nope]` shows.", "[s-p-1]");
    assert_eq!(code, 0, "{out}");
}

#[test]
fn chk_3_chk_13_a_library_that_cannot_be_read_is_not_called_missing() {
    let d = Desk::new();
    std::fs::create_dir_all(d.at("library/.local")).unwrap();
    std::fs::write(d.at("library/.local/projects.toml"), "this is = = not toml").unwrap();
    let (out, code) = d.answer("The model answered 16 questions [s-p-1].\n");
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("no library is set up"), "{out}");
    assert!(out.contains("the library could not be read") && out.contains("projects.toml"), "{out}");
    std::fs::remove_file(d.at("library/.local/projects.toml")).unwrap();
    // A folder this program may not open.
    use std::os::unix::fs::PermissionsExt;
    let lock = |mode| std::fs::set_permissions(d.at("library"), std::fs::Permissions::from_mode(mode)).unwrap();
    lock(0o000);
    let readable = std::fs::read_dir(d.at("library")).is_ok();
    let (out, _) = d.answer("The model answered 16 questions [s-p-1].\n");
    lock(0o755);
    // The administrator's account reads every folder.
    if !readable {
        assert!(out.contains("the library could not be read") && !out.contains("names no source"), "{out}");
    }
    assert!(Path::new(&d.at("library/.captures")).is_dir());
}

#[test]
fn chk_13_chk_5_a_pointer_in_backticks_that_names_what_is_there_is_checked() {
    let d = Desk::new();
    // (3), in an answer, on a page, and in a line outside every statement.
    let invented = "The office writes \"the tide never turns\" `[source: notes.md#L1]`.";
    for (out, code) in [d.page(&format!("# Tide\n\n{invented}\n")), d.page(&format!("# Tide\n\n## Open questions\n\n- {invented}\n")), d.answer(&format!("{invented}\n"))] {
        assert!(code == 1 && out.contains("CHK-4 failed"), "{out}");
    }
    for (body, sound) in [
        ("The office writes \"the tide turns later\" `[source: notes.md#L1]`.", true),
        ("The model answered 16 questions `[s-p-1]`.", true),
        ("The model answered 17 questions `[s-p-1]`.", false),
        ("## Results in 2031 `[s-p-1]`", false),
        // One beside it that names nothing stays an example.
        ("The tide turns later `[source: notes.md#L1] or [source: gone.md#L1]`.", true),
    ] {
        let (out, code) = d.page(&format!("# Tide\n\n{body}\n"));
        assert_eq!(code == 0, sound, "{body}: {out}");
        assert_eq!(out.contains("as an example"), body.contains("gone"), "{body}: {out}");
    }
    // (4) Any file without front matter names such a block too, for the reader.
    let (out, code) = d.answer(&format!("The tide turns later [source: notes.md#L1].\n\n```\n{invented}\n```\n"));
    assert!(code == 0 && out.lines().any(|l| l.contains("noted") && l.ends_with("not read by code: lines 3-5 (a code block)")) && out.contains("1 pointer in code"), "{out}");
    // In a claim of the measured shape an example is checked all the same.
    let (out, code) = d.answer("ANSWER: It turns.\n\nCLAIMS:\n1. The tide turns later `[source: gone.md#L1]` \"the tide turns later\"\n");
    assert!(code == 1 && out.contains("gone.md"), "{out}");
    // Under a heading the check passes over, a marker at the end of a statement is held to what it names.
    let (out, code) = d.page("# Tide\n\n## Open questions\n\n- Does the cache expire [s-999]?\n");
    assert!(code == 1 && out.contains("s-999"), "{out}");
    // In a code block nothing is checked, whatever it names.
    let (out, code) = d.page(&format!("# Tide\n\n```\n{invented}\n```\n"));
    assert!(code == 0 && out.contains("1 pointer in code"), "{out}");
}

const S: &str = "The model answered 16 questions [s-p-1].";

#[test]
fn chk_5_what_code_does_not_read_is_one_note_and_no_failure() {
    let d = Desk::new();
    // (1)
    let (out, code) = d.page(&format!("# Tide\n\nWith `x` for <name>: {S}\n\n```sh\nls <dir>\n```\n\n## Open questions\n\n- Does it turn?\n- When?\n\n## After\n\n{S}\n"));
    assert_eq!(code, 0, "{out}");
    let notes: Vec<&str> = out.lines().filter(|l| l.contains("CHK-5")).collect();
    assert!(notes.len() == 1 && notes[0].contains("noted") && notes[0].contains("lines 8-10 (a code block)") && notes[0].contains("lines 12-15 (the section \"Open questions\")"), "{notes:?}\n{out}");
    // A block that nothing closes runs to the end, and the note shows it; `~~~` opens one too, and a mark of the other kind closes none.
    let (out, code) = d.page(&format!("# Tide\n\n{S}\n\n~~~\nls\n```\n\nBoats wait.\n"));
    assert!(code == 0 && out.contains("lines 8-12 (a code block that is never closed)") && !out.contains("Boats wait"), "{out}");
}

#[test]
fn chk_5_chk_13_what_names_nothing_fails_wherever_it_stands() {
    let d = Desk::new();
    // (2)
    for (body, line) in [
        ("The tide turns at <name> [s-nope].\n", 6),
        ("## Results [s-nope]\n", 6),
        ("| Place [s-nope] | Lag |\n| :-- | :-- |\n", 6),
        ("The main parts are: [s-nope]\n\n- The model answered 16 questions [s-p-1]\n", 6),
        ("## Open questions\n\n- Does it turn [s-nope]?\n", 8),
        ("The tide turns later [source: gone.md#L1] [s-p-1].\n", 6),
        ("The tide turns later [source: notes.md#L90] [s-p-1].\n", 6),
        ("## Results [source: gone.md#L1]\n", 6),
        ("## Open questions\n\n- Does it turn [source: gone.md#L1]?\n", 8),
        ("![The lag grew after the dredging of the old harbour quay.](notes.md) [s-nope]\n", 6),
        ("The tide turns.[^1] [s-p-1]\n\n[^1]: By the office [s-nope].\n", 8),
    ] {
        let (out, code) = d.page(&format!("# Tide\n\n{body}"));
        assert!(code == 1 && out.lines().any(|l| l.starts_with(&format!("page.md:{line}: CHK-3 failed"))), "{body}: {out}");
    }
    // What resolves passes there.
    let (out, code) = d.page(&format!("# Tide\n\n{S}\n\n## The runs [s-p-1]\n\n## Open questions\n\n- Does it turn [source: notes.md#L1]?\n"));
    assert_eq!(code, 0, "{out}");
}

#[test]
fn chk_5_chk_7_chk_13_in_code_it_is_an_example() {
    let d = Desk::new();
    // (3)
    for (body, n) in [
        ("```\n[s-nope] and [source: gone.md#L1]\n```\n", 2),
        ("~~~\n[s-nope]\n~~~\n", 1),
        ("- Step [s-p-1]:\n  ```md\n  [c-nope]\n  [the plan](gone.md) and [s-bad marker]\n  ```\n  ends [s-p-1]\n", 2),
        ("The model answered 16 questions, as `[s-nope]` says and `[source: gone.md#L1]` too [s-p-1].\n", 2),
        ("## How to write `[s-nope]`\n", 1),
        ("## Open questions\n\n- Is it `[s-bad marker]` or `[the plan](gone.md)`?\n", 1),
        ("```\n[s-nope]\n", 1),
    ] {
        let (out, code) = d.page(&format!("# Tide\n\n{body}"));
        assert!(code == 0 && out.contains(&format!("{n} pointer")) && out.contains("as an example"), "{body}: {out}");
    }
    // An example cites nothing.
    let (out, code) = d.page("# Tide\n\nThe model answered `[s-nope]`.\n");
    assert!(code == 1 && out.contains("a statement with no citation"), "{out}");
    // Outside code, a link that leads nowhere and a marker that is none still fail (CHK-7), in a passed-over section too.
    for wrong in ["See [the plan](gone.md) [s-p-1].", "A [s-bad marker] here [s-p-1].", "## Open questions\n\n- [the plan](gone.md)"] {
        let (out, code) = d.page(&format!("# Tide\n\n{wrong}\n"));
        assert!(code == 1 && out.contains("CHK-7 failed"), "{wrong}: {out}");
    }
}

#[test]
fn chk_5_raw_html_a_footnote_and_an_image_text_are_words() {
    let d = Desk::new();
    // (4)
    for body in ["Run it with <name> at noon.", "<div>Boats wait.</div>", "Boats wait at noon.[^1]", "![The chart shows that the lag doubled after the dredging.](notes.md)", "Boats ![Chart](notes.md) wait."] {
        let (out, code) = d.page(&format!("# Tide\n\n{body}\n"));
        assert!(code == 1 && out.matches("CHK-5 failed").count() == 1 && out.contains("a statement with no citation") && out.contains("verdict: failed: 1 failed, 0 noted"), "{body}: {out}");
    }
    // A sound pointer to a file is a citation; one that says there is none is not, and a broken one fails.
    for (pointer, failed) in [("notes.md#L1", None), ("none", Some("a statement with no citation")), ("gone.md#L1", Some("does not resolve"))] {
        let (out, code) = d.page(&format!("# Tide\n\nRun it with <name> at noon [source: {pointer}].\n"));
        assert_eq!(code, i32::from(failed.is_some()), "{out}");
        assert!(failed.is_none_or(|why| out.contains(why)) && (pointer == "none" || !out.contains("no citation")), "{out}");
    }
    // The marker of the next sentence does not cover one that ends in a footnote's number.
    let (out, _) = d.page(&format!("# Tide\n\nBoats wait at noon.[^1] {S}\n"));
    assert!(out.contains("a statement with no citation: Boats wait at noon.[^1]"), "{out}");
}

#[test]
fn chk_5_chk_13_a_statement_is_read_whole_and_no_further() {
    let d = Desk::new();
    // (5)
    let (out, code) = d.page("# Tide\n\nThe office writes \"the tide never\nturns at all\" [source: notes.md#L1] [s-p-1]. The model answered 16 questions [s-p-1].\n");
    assert!(code == 1 && out.contains("CHK-4 failed") && out.contains("page.md:6:"), "{out}");
    // By its pointer alone: no marker stands in the sentence that could fail it.
    let (out, code) = d.page("# Tide\n\nThe office writes \"the tide never\nturns at all\" [source: notes.md#L1]. The model answered 16 questions [s-p-1].\n");
    assert!(code == 1 && out.contains("verdict: failed: 1 failed") && out.contains("page.md:6: CHK-4 failed") && !out.contains("16 is not in the cited lines"), "{out}");
    let (out, code) = d.page("# Tide\n\nThe office writes \"the tide\nturns later\". [source: notes.md#L1] The model answered 16 questions [s-p-1].\n");
    assert!(code == 0 && !out.contains("CHK-4") && !out.contains("16 is not in the cited lines"), "{out}");
}

#[test]
fn chk_13_what_stands_outside_the_claims_of_the_measured_shape_is_checked_too() {
    let d = Desk::new();
    d.page("# Tide\n");
    const CLAIMS: &str = "Claims\n1. The tide turns later. [source: notes.md#L1] \"the tide turns later\"\n";
    let (out, code) = d.answer(&format!("ANSWER: It turns at 5 [source: notes.md#L1].\n\n{CLAIMS}"));
    assert_eq!(code, 0, "{out}");
    for wrong in ["It turns [source: gone.md#L1].", "It says \"the tide never comes at all\" [source: notes.md#L1].", "It turns [s-nope].", "It turns [s-p-1 p. 4]."] {
        let (out, code) = d.answer(&format!("{wrong}\n\n{CLAIMS}"));
        assert!(code == 1 && out.contains("answer.md:1: "), "{wrong}: {out}");
        // After a claim with no source it is no part of that claim.
        let (out, code) = d.answer(&format!("{CLAIMS}2. Boats wait. [source: none]\n\n{wrong}\n"));
        assert!(code == 1 && out.contains("answer.md:5: "), "{wrong}: {out}");
    }
    // The shape in a code block is still the shape, and a block beside it is named.
    let (out, code) = d.answer(&format!("```\n[s-nope]\n```\n\n```\n{CLAIMS}```\n"));
    assert!(out.contains("not read by code: lines 1-3 (a code block)") && !out.contains("s-nope"), "{code} {out}");
}

#[test]
fn chk_5_chk_4_a_quotation_of_two_sentences_is_one() {
    let d = Desk::new();
    for (body, sound) in [
        ("\"The tide never comes at all. Boats sink at noon every day\" [s-p-1].", false),
        ("“The tide never comes at all. Boats sink at noon every day” [s-p-1].", false),
        ("It says: \"The tide turns later. Boats wait at the old quay until noon.\" [source: notes.md#L1-L2]", true),
        ("He said \"it does.\" The model answered 16 questions [s-p-1].", false),
        ("A mark \" that no other closes [s-p-1]. The model answered 16 questions [s-p-1].", true),
    ] {
        let (out, code) = d.page(&format!("# Tide\n\n{body}\n"));
        assert_eq!(code == 0, sound, "{body}: {out}");
        assert_eq!(out.contains("CHK-4 failed"), body.contains("never comes"), "{body}: {out}");
        assert_eq!(out.contains("no citation"), body.contains("He said"), "{body}: {out}");
    }
}

#[test]
fn chk_4_a_block_quotation_is_noted_as_not_compared() {
    let d = Desk::new();
    for (out, code) in [d.page("# Tide\n\n> The tide never comes\n> at all [s-p-1].\n"), d.answer("As it says:\n\n> The tide never comes\n> at all [s-p-1].\n")] {
        assert!(code == 0 && out.contains("a block quotation is not compared with its source: lines "), "{out}");
    }
    let (out, _) = d.page("# Tide\n\n```\n> The tide never comes\n```\n");
    assert!(!out.contains("block quotation"), "{out}");
}

#[test]
fn chk_7_chk_13_a_malformed_citation_is_told_in_an_answer_too() {
    let d = Desk::new();
    d.page("# Tide\n");
    let (out, code) = d.answer("The tide turns [s-p-1 p. 4].\n");
    assert!(code == 1 && out.contains("a marker left as raw text"), "{out}");
    let (out, code) = d.answer("Write `[s-<id>]`.\n");
    assert_eq!(code, 0, "{out}");
    let (out, code) = d.answer("The tide turns later [source: notes.md#L1\n");
    assert!(code == 1 && out.contains("CHK-3 failed") && out.contains("no `]` closes"), "{out}");
    let (out, code) = d.page("# Tide\n\nThe tide turns later [s-p-1], as in [source: notes.md\n");
    assert!(code == 0 && out.contains("CHK-13 noted") && out.contains("no `]` closes"), "{out}");
}

#[test]
fn chk_13_a_capital_that_grows_when_small_moves_no_pointer() {
    let d = Desk::new();
    d.page("# Tide\n");
    for before in ["İstanbul İİİ", "ẞẞẞẞ", "KKK"] {
        let (out, code) = d.answer(&format!("{before} \"the tide turns later\" [source: notes.md#L1]é\n"));
        assert!(code == 0 && !out.contains("no pointer"), "{before}: {out}");
        assert_eq!(d.answer(&format!("{before} [Source: gone.md#L1]\n")).1, 1, "{before}");
    }
}

#[test]
fn chk_3_a_range_that_ends_past_the_file_fails_and_its_lines_are_still_read() {
    let d = Desk::new();
    d.page("# Tide\n");
    for (words, invented) in [("the tide turns later", false), ("the tide never comes at all", true)] {
        let text = format!("It says \"{words}\" at 7 [source: notes.md#L1-L90].\n");
        for (out, code) in [d.answer(&text), d.page(&format!("# Tide\n\n{text}"))] {
            assert!(code == 1 && out.contains("line 90 is past the end of the file"), "{out}");
            assert_eq!(out.contains("CHK-4 failed"), invented, "{out}");
            assert!(out.contains("7 is not in the cited lines"), "{out}");
        }
    }
    let (out, code) = d.answer("CLAIMS:\n1. It turns. [source: notes.md#L1-L9] \"the tide turns later\"\n");
    assert!(code == 1 && out.contains("line 9 is past the end of the file"), "{out}");
}

#[test]
fn chk_5_a_marker_in_front_matter_is_held_to_what_it_names() {
    let d = Desk::new();
    d.page("# Tide\n");
    let page = |front: &str| {
        std::fs::write(d.at("work/page.md"), format!("---\ntitle: Tide\n{front}\n---\n# Tide\n")).unwrap();
        d.run(&["check", "page.md"])
    };
    for wrong in ["summary: \"It lags [s-nope]\"", "notes:\n  - \"It lags [s-nope]\"", "sources: [s-nope]", "summary: It turns [source: gone.md#L1]"] {
        let (out, code) = page(wrong);
        let line = if wrong.contains('\n') { 4 } else { 3 };
        assert!(code == 1 && out.contains(&format!("page.md:{line}: CHK-3 failed")), "{wrong}: {out}");
    }
    // The marks around a value are no quotation of it.
    for sound in ["summary: \"The model has answered all 16 questions [s-p-1]\"", "sources: [s-p-1]", "sources: [p-9]", "summary: \"Write `[s-nope]`\""] {
        let (out, code) = page(sound);
        assert_eq!(code, 0, "{sound}: {out}");
    }
}

#[test]
fn chk_5_sentences_split_lowercase_tail_and_backtick_opener_and_keep_abbreviations() {
    // 1. Lowercase single letter before period ends a sentence.
    let s1 = delphi_next::units::sentences("The value equals x. The lag grows in spring [c-1].");
    assert_eq!(s1, vec!["The value equals x.", "The lag grows in spring [c-1]."]);

    // 2. Backtick and single-quoted openers start a new sentence.
    let s2 = delphi_next::units::sentences("Tides lag in winter. `delphi check` verifies pages [c-1].");
    assert_eq!(s2, vec!["Tides lag in winter.", "`delphi check` verifies pages [c-1]."]);
    let s2b = delphi_next::units::sentences("Tides lag in winter. 'Spring tides' are measured [c-1].");
    assert_eq!(s2b, vec!["Tides lag in winter.", "'Spring tides' are measured [c-1]."]);

    // 3. Parenthesized initial does NOT split.
    let s3 = delphi_next::units::sentences("(J. Smith measured it [c-1].)");
    assert_eq!(s3, vec!["(J. Smith measured it [c-1].)"]);

    // End-to-end via `delphi check`: uncited sentences before cited ones MUST fail CHK-5.
    let d = Desk::new();
    let (out1, code1) = d.page("# Tide\n\nThe value equals x. The tide turns later [s-p-1].\n");
    assert!(code1 == 1 && out1.contains("CHK-5 failed") && out1.contains("a statement with no citation"), "{out1}");
    let (out2, code2) = d.page("# Tide\n\nTides lag in winter. `delphi check` verifies pages [s-p-1].\n");
    assert!(code2 == 1 && out2.contains("CHK-5 failed") && out2.contains("a statement with no citation"), "{out2}");

    // Harmless cited sentences that must NOT be falsely split or stopped.
    for (label, body) in [
        ("parenthesized initial", "(J. Smith measured the tide in the estuary [s-p-1].)\n"),
        ("page abbreviation before number", "See p. 12 for the estuary tide survey [s-p-1].\n"),
        ("e.g. before backtick code", "Tools such as e.g. `delphi check` inspect pages [s-p-1].\n"),
        ("dotted identifier in backticks", "Run `foo.bar` and `baz` on the tide data [s-p-1].\n"),
    ] {
        let (out, code) = d.page(&format!("# Tide\n\n{body}"));
        assert!(code == 0 && !out.contains("a statement with no citation"), "{label}: {out}");
    }
}

#[test]
fn lib_1_chk_5_frontmatter_handles_empty_fences_dashes_and_body_line() {
    use delphi_next::frontmatter;

    // 1. Empty frontmatter must not swallow body up to the next horizontal rule.
    let (f1, b1) = frontmatter::split("---\n---\n# Title\nBody\n\n---\nFooter\n");
    assert!(f1.fields.is_empty());
    assert_eq!(b1, "# Title\nBody\n\n---\nFooter\n");
    assert_eq!(f1.body_line, 3);

    // 2. A `----` line inside frontmatter must not abort closing-fence search.
    let (f2, b2) = frontmatter::split("---\ntitle: X\n----\n---\nBody\n");
    assert_eq!(f2.text("title"), Some("X"));
    assert_eq!(b2, "Body\n");
    assert_eq!(f2.body_line, 5);

    // 3. Trailing blank line inside frontmatter must keep body_line exact.
    let (f3, b3) = frontmatter::split("---\ntitle: A\n\n---\nBody\n");
    assert_eq!(f3.text("title"), Some("A"));
    assert_eq!(b3, "Body\n");
    assert_eq!(f3.body_line, 5);

    // Ordinary frontmatter and CRLF frontmatter continue to work.
    let (f4, b4) = frontmatter::split("---\r\ntitle: B\r\n---\r\nBody\r\n");
    assert_eq!(f4.text("title"), Some("B"));
    assert_eq!(b4, "Body\r\n");
    assert_eq!(f4.body_line, 4);
}

#[test]
fn lib_1_chk_5_chk_6_frontmatter_quoted_commas_and_said_list_items_with_colons() {
    use delphi_next::frontmatter;

    let (f, _) = frontmatter::split(
        "---\ntopics: [\"Smith, 2024\", \"Jones\"]\npointer: [source: notes.md#L1]\nsources: [s-p-1]\nlinks:\n  - exit-interviews.md:4\n  - https://example.com/2024 [s-p-1]\n---\nBody\n",
    );
    // 1. Quoted commas stay inside their list element.
    assert_eq!(f.list("topics"), vec!["Smith, 2024", "Jones"]);
    // 2. `[source: ...]` stays Text rather than being split as a list, while YAML `sources: [s-p-1]` stays List.
    assert_eq!(f.text("pointer"), Some("[source: notes.md#L1]"));
    assert_eq!(f.list("sources"), vec!["s-p-1"]);
    // 3. `said()` keeps the full `- ` list item rather than stripping before `:`.
    assert!(f.said.iter().any(|(_, s)| s == "exit-interviews.md:4"), "said={:?}", f.said);
    assert!(f.said.iter().any(|(_, s)| s == "https://example.com/2024 [s-p-1]"), "said={:?}", f.said);

    // End-to-end via `delphi check`: `- exit-interviews.md:4 [s-p-1]` must not fail CHK-6 on `4`.
    let d = Desk::new();
    d.page("# Tide\n");
    std::fs::write(
        d.at("work/page.md"),
        "---\ntitle: Tide\nlinks:\n  - exit-interviews.md:4 [s-p-1]\n  - https://example.com/2024 [s-p-1]\n---\n\nThe tide turns later [s-p-1].\n",
    )
    .unwrap();
    let (out, code) = d.run(&["check", "page.md"]);
    assert_eq!(code, 0, "list item with colon must not falsely fail CHK-6:\n{out}");
}

#[test]
fn lib_1_chk_5_inline_list_with_apostrophe_inch_or_pointer_stays_a_list() {
    use delphi_next::frontmatter;

    for (v, want) in [
        ("[Bob's rule, other]", ["Bob's rule", "other"]),
        ("[don't panic, it's fine]", ["don't panic", "it's fine"]),
        ("[5\" pipe, valve]", ["5\" pipe", "valve"]),
        ("['90s trade, sailors' wages]", ["'90s trade", "sailors' wages"]),
        ("[\"[source: a.md#L1]\", \"[s-tide]\"]", ["[source: a.md#L1]", "[s-tide]"]),
        ("[[source: a.md#L1], [s-tide]]", ["[source: a.md#L1]", "[s-tide]"]),
    ] {
        assert_eq!(frontmatter::split(&format!("---\nk: {v}\n---\nx\n")).0.list("k"), want, "{v}");
    }
    // Only a value that is wholly one `[source: ...]` stays text.
    let (f, _) = frontmatter::split("---\np: [source: a.md#L1]\n---\nx\n");
    assert_eq!(f.text("p"), Some("[source: a.md#L1]"));
}

#[test]
fn lib_1_chk_5_frontmatter_inline_lists_match_main_table() {
    use delphi_next::frontmatter;

    let cases: [(&str, Vec<&str>); 10] = [
        ("[a, b]", vec!["a", "b"]),
        ("[Bob's rule, other]", vec!["Bob's rule", "other"]),
        ("[don't panic, it's fine]", vec!["don't panic", "it's fine"]),
        ("[5\" pipe, valve]", vec!["5\" pipe", "valve"]),
        ("[\"[source: a.md#L1]\", \"[s-tide]\"]", vec!["[source: a.md#L1]", "[s-tide]"]),
        ("[[source: a.md#L1], [s-tide]]", vec!["[source: a.md#L1]", "[s-tide]"]),
        ("[s-a, s-b]", vec!["s-a", "s-b"]),
        ("[a [b], c]", vec!["a [b]", "c"]),
        ("[]", vec![]),
        ("[one, two, ]", vec!["one", "two"]),
    ];
    for (v, want) in cases {
        assert_eq!(frontmatter::split(&format!("---\nk: {v}\n---\nx\n")).0.list("k"), want, "{v}");
    }
}

#[test]
fn lib_1_cap_12_source_record_last_field_survives_eof_fence_and_body_line_matches_main() {
    use delphi_next::frontmatter;

    // Finding 5: table of frontmatter body_line cases matching main (plus empty EOF fence).
    let cases: [(&str, usize, &str); 9] = [
        ("---\na: 1\n---\nBody\n", 4, "Body\n"),
        ("---\na: 1\n---\n", 4, ""),
        ("---\na: 1\n---", 4, ""),
        ("---\na: 1\nb: 2\n---", 5, ""),
        ("---\na: 1\nb: 2\n---\nLine 1\nLine 2\n", 5, "Line 1\nLine 2\n"),
        ("---\r\na: 1\r\n---\r\nBody\r\n", 4, "Body\r\n"),
        ("---\r\na: 1\r\n---", 4, ""),
        ("# No frontmatter\nBody\n", 1, "# No frontmatter\nBody\n"),
        ("---\n---", 3, ""),
    ];
    for (text, want_line, want_body) in cases {
        let (f, body) = frontmatter::split(text);
        assert_eq!((f.body_line, body), (want_line, want_body), "{text:?}");
    }

    // Hunter test h7: a source record whose last line is `---` with no line end keeps its last field at the next capture.
    let t = tempfile::tempdir().unwrap();
    let w = t.path().canonicalize().unwrap();
    let release = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap();
    std::fs::create_dir_all(w.join("p")).unwrap();
    std::fs::write(w.join("p/study.txt"), "# Study\n\nThe court held it in 1973.\n").unwrap();
    let run = |args: &[&str]| {
        let mut o = Command::new(env!("CARGO_BIN_EXE_delphi"));
        o.current_dir(w.join("p")).env("HOME", "/nonexistent-delphi-home").env_remove("DELPHI_NEXT_HOME").args(args);
        let o = o.arg("--home").arg(w.join("h")).arg("--library").arg(w.join("l")).arg("--release-dir").arg(&release).output().unwrap();
        assert!(o.status.success(), "{args:?}: {}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    };
    std::fs::create_dir_all(w.join("l")).unwrap();
    run(&["project", "start"]);
    run(&["capture", "study.txt"]);
    let rec = walkdir::WalkDir::new(w.join("l/projects")).into_iter().flatten().map(|e| e.into_path()).find(|p| p.to_string_lossy().contains("/sources/") && p.extension().is_some_and(|x| x == "md")).unwrap();
    let text = std::fs::read_to_string(&rec).unwrap();
    std::fs::write(&rec, format!("{}my_note: ask Ana about the second copy\n---", text.strip_suffix("---\n").unwrap())).unwrap();
    run(&["capture", "study.txt"]);
    let after = std::fs::read_to_string(&rec).unwrap();
    assert!(after.contains("my_note: ask Ana"), "{after}");
}

#[test]
fn chk_5_lowercase_abbreviation_before_digit_or_v_before_capital_keeps_sentence() {
    for s in [
        "In Roe v. Wade the court held it [s-a].",
        "The mill was built c. 1850 by monks [s-a].",
        "Ada, b. 1815, wrote it [s-a].",
        "Under s. 12 of the Act it is so [s-a].",
        "See n. 5 of the report [s-a].",
    ] {
        assert_eq!(delphi_next::units::sentences(s), [s]);
    }
    // Lowercase letter before capital (not `v.`) still splits.
    assert_eq!(
        delphi_next::units::sentences("Rich in vitamin c. It helps [s-a]."),
        ["Rich in vitamin c.", "It helps [s-a]."]
    );
}

#[test]
fn chk_5_sentences_match_main_table() {
    let cases: [(&str, Vec<&str>); 10] = [
        ("In Roe v. Wade the court held it [s-a].", vec!["In Roe v. Wade the court held it [s-a]."]),
        ("The mill was built c. 1850 by monks [s-a].", vec!["The mill was built c. 1850 by monks [s-a]."]),
        ("Ada, b. 1815, wrote it [s-a].", vec!["Ada, b. 1815, wrote it [s-a]."]),
        ("Under s. 12 of the Act it is so [s-a].", vec!["Under s. 12 of the Act it is so [s-a]."]),
        ("See n. 5 of the report [s-a].", vec!["See n. 5 of the report [s-a]."]),
        ("See p. 12 of the report [s-a].", vec!["See p. 12 of the report [s-a]."]),
        ("See e.g. the gauge at St. Ives. It is 1.5 m deep [c-2].", vec!["See e.g. the gauge at St. Ives.", "It is 1.5 m deep [c-2]."]),
        ("J. Smith measured it. \"It lags,\" he said.", vec!["J. Smith measured it.", "\"It lags,\" he said."]),
        ("Tides lag. [s-1] The lag is an hour [c-1].", vec!["Tides lag. [s-1]", "The lag is an hour [c-1]."]),
        ("No. 7 ran first. Cf. Table 2 [s-a].", vec!["No. 7 ran first.", "Cf. Table 2 [s-a]."]),
    ];
    for (input, want) in cases {
        assert_eq!(delphi_next::units::sentences(input), want, "{input:?}");
    }
}
