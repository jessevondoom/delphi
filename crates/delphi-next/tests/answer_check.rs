//! `check` on work as people write it (CHK-13): pointers wherever they stand, and no claim about support.

use std::path::Path;
use std::process::Command;

fn run(dir: &Path, text: &str, args: &[&str]) -> (String, i32) {
    std::fs::write(dir.join("a.py"), "# limits\nMAX_RETRIES = 3\nTIMEOUT = 30\n\n\n\n\n\n\n\n# far below\nFAR = 99\n").unwrap();
    std::fs::write(dir.join("work.md"), text).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_delphi"))
        .current_dir(dir)
        .env("HOME", "/nonexistent-delphi-home")
        .env_remove("DELPHI_NEXT_HOME")
        .env_remove("XDG_CONFIG_HOME")
        .args(["check", "work.md"])
        .args(args)
        .output()
        .expect("run delphi");
    (String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr), o.status.code().unwrap_or(-1))
}

#[test]
fn chk_13_ordinary_prose_is_checked_where_its_pointers_stand() {
    let d = tempfile::tempdir().unwrap();
    let text = "# Retries\n\nIt tries 3 times, \"MAX_RETRIES = 3\" [source: a.py#L2], then waits.\n\n- Waits 30 seconds [source: a.py#L2-L3; L3].\n";
    let (out, code) = run(d.path(), text, &[]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("2 checked") && out.contains("whether the source supports it is not judged"), "{out}");
    assert!(!out.contains("required shape"), "{out}");
}

#[test]
fn chk_13_each_planted_fault_is_found() {
    let d = tempfile::tempdir().unwrap();
    for (line, level, want) in [
        ("Three tries [source: gone.py#L2].", "failed", "file not found"),
        ("Three tries [source: a.py#L200].", "failed", "past the end"),
        ("It says \"retries are never capped\" [source: a.py#L2].", "failed", "the quote is not in the cited file"),
        ("The far value is \"FAR = 99\" [source: a.py#L2].", "noted", "the quote stands near line 9 of that file"),
        ("The limit is 5 [source: a.py#L2].", "noted", "5 is not in the cited lines: read the source again, or cite the file that holds the sum"),
        ("The limit is 3 [source: a.py].", "noted", "names no lines"),
        ("The limit is 3 [source: somewhere in the code].", "failed", "no readable pointer"),
        ("The limit is 3 [source: none].", "noted", "no source"),
        ("Known from the paper [s-tides].", "failed", "names no source in the library"),
    ] {
        let (out, code) = run(d.path(), line, &["--answer"]);
        assert!(out.contains(want) && out.contains(&format!(" {level}: ")), "{line}: {out}");
        assert_eq!(code, i32::from(level == "failed"), "{line}: {out}");
    }
}

#[test]
fn chk_13_work_with_no_pointer_is_told_so_and_code_blocks_are_left_alone() {
    let d = tempfile::tempdir().unwrap();
    let (out, code) = run(d.path(), "It fell by 40% in 2019.\n", &["--answer"]);
    assert!(code == 0 && out.contains("nothing was checked"), "{out}");
    let (out, _) = run(d.path(), "Three tries [source: a.py#L2].\n\nIt fell by 40%.\n\n```\nx [source: gone.py#L1] 7\n```\n", &["--answer"]);
    assert!(out.contains("1 line with a number points to no source") && !out.contains("gone.py"), "{out}");
}

#[test]
fn chk_13_in_the_claims_shape_a_number_its_lines_do_not_hold_is_not_a_pass() {
    let d = tempfile::tempdir().unwrap();
    let text = "ANSWER: Five.\n\nCLAIMS:\n1. The limit is 5. [source: a.py#L2-L2] \"MAX_RETRIES = 3\"\n2. The limit is 3. [source: a.py#L2-L2] \"MAX_RETRIES = 3\"\n";
    let (out, _) = run(d.path(), text, &[]);
    assert!(out.contains("claim 1: 5 is not in the cited lines") && !out.contains("checked: claim 1") && out.contains("checked: claim 2"), "{out}");
}

// CHK-13's looser match: a sentence a PDF broke is found, a changed figure is not, in a plain answer and in the `CLAIMS:` shape alike.
#[test]
fn chk_13_a_broken_sentence_is_found_and_a_changed_figure_or_sign_is_not() {
    let d = tempfile::tempdir().unwrap();
    for (source, quote, found) in [
        ("The har- bour tide lag ged by sixty minutes.", "The harbour tide lagged by sixty minutes", true),
        ("The tide lagged, by 1 .5 percent , in 20 04.", "The tide lagged by 1.5 percent in 2004", true),
        ("the differ- ence was p<0.05 in both groups", "the difference was p < 0.05 in both groups", true),
        ("the differ- ence was p > 0.05 in both groups", "the difference was p < 0.05 in both groups", false),
        ("p > 0.05 was found", "p < 0.05 was found", false),
        ("p = 0.05 was found", "p < 0.05 was found", false),
        ("p 0.05 was found", "p < 0.05 was found", false),
        ("p ≥ 0.05 was found", "p ≤ 0.05 was found", false),
        ("p <= 0.05 was found", "p ≤ 0.05 was found", true),
        ("a rate of 15 percent was seen", "a rate of 1.5 percent was seen", false),
        ("a rate of 1.5 percent was seen", "a rate of 15 percent was seen", false),
        ("a rate of 1·5 percent was seen", "a rate of 1.5 percent was seen", true),
        ("a rate of 1.5 per- cent was seen", "5 percent was seen", false),
        ("the change was 3 de- grees overall", "the change was -3 degrees overall", false),
        ("the change was \u{2212}3 de- grees overall", "the change was 3 degrees overall", false),
        ("the change was \u{2212} 3 de- grees overall", "the change was -3 degrees overall", true),
        ("a mean of 12 ± 3 de- grees", "a mean of 12 3 degrees", false),
        ("a mean of 12±3 de- grees", "a mean of 12 ± 3 degrees", true),
        ("the share fell by 12 in total", "the share fell by 12% in total", false),
        ("the share fell by 12 % in to- tal", "the share fell by 12% in total", true),
        ("cases of COVID -19 were re- ported", "cases of COVID-19 were reported", true),
        ("the boats \u{2013} 15 in all \u{2013} sa nk", "the boats\u{2014}15 in all\u{2014}sank", true),
        ("> the harbour tide\n> lags by an hour", "the harbour tide lags by an hour", true),
    ] {
        std::fs::write(d.path().join("page.md"), format!("{source}\n")).unwrap();
        let end = source.lines().count();
        for text in [format!("It says \"{quote}\" [source: page.md#L1-L{end}].\n"), format!("ANSWER: So it says.\n\nCLAIMS:\n1. It says so. [source: page.md#L1-L{end}] \"{quote}\"\n")] {
            let (out, code) = run(d.path(), &text, &["--answer"]);
            assert_eq!((code, out.contains("the quote is not in ")), (i32::from(!found), !found), "{source} / {quote}: {out}");
        }
    }
}
