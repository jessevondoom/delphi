//! `delphi check council <folder>` (CHK-16): sealing, replies, and an answer that leaves nobody out.

use std::path::Path;
use std::process::Command;

fn run(folder: &Path) -> (String, i32) {
    let o = Command::new(env!("CARGO_BIN_EXE_delphi"))
        .env("HOME", "/nonexistent-delphi-home")
        .env_remove("DELPHI_NEXT_HOME")
        .env_remove("XDG_CONFIG_HOME")
        .args(["check", "council", folder.to_str().unwrap(), "--library"])
        .arg(folder.join("library"))
        .output()
        .expect("run delphi");
    (String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr), o.status.code().unwrap_or(-1))
}

fn put(folder: &Path, name: &str, text: &str) {
    let p = folder.join(name);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, text).unwrap();
}

fn paper(seat: char) -> String {
    format!("## Position\nSell.\n\n## Reasons\n### {seat}1 The roof\nIt leaks.\n\n### {seat}2 The money\nThere is none.\n\n## Case against\nIt is loved.\n\n## What would change it\nA grant.\n\n## Not known\nThe price.\n")
}

fn council() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("library")).unwrap();
    put(d.path(), "brief.md", "# Sell the hall?\nLength: 60 words\n");
    for (f, s) in [("a", 'A'), ("b", 'B'), ("c", 'C')] {
        put(d.path(), &format!("round1/{f}.md"), &paper(s));
    }
    d
}

fn replies(folder: &Path) {
    put(folder, "round2/a.md", "- B1: agree, the survey says so\n- B2: agree, the accounts say so\n- C1: agree, the survey says so\n- C2: unsure, nobody asked the council\n");
    put(folder, "round2/b.md", "- **A1:** agree, the survey says so\n- A2: disagree, the reserve is not counted\n- C1: agree, the survey says so\n- C2: agree, the accounts say so\n- B2: I now keep this\n");
    put(folder, "round2/c.md", "- A1: agree, the survey says so\n- A2: agree, the accounts say so\n- B1: agree, the survey says so\n- B2: agree, the accounts say so\n");
}

#[test]
fn chk_16_round_one_is_sealed_once_whole_and_a_later_change_is_found() {
    let d = council();
    put(d.path(), "round1/c.md", &paper('C').replace("## Not known\nThe price.\n", ""));
    let (out, code) = run(d.path());
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("round1/c.md:1: CHK-16 failed: no heading `## Not known`"), "{out}");
    assert!(!d.path().join("seals.txt").exists());
    put(d.path(), "round1/c.md", &paper('C'));
    let (out, code) = run(d.path());
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("round 1 is sealed: 3 papers"), "{out}");
    put(d.path(), "round1/a.md", &paper('A').replace("Sell.", "Keep."));
    let (out, code) = run(d.path());
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("round1/a.md:1: CHK-16 failed: added, removed or changed after round 1 was sealed"), "{out}");
}

#[test]
fn chk_16_length_ids_and_numbers_of_seats_are_held() {
    let d = council();
    put(d.path(), "round1/b.md", &(paper('B') + &"word ".repeat(60)));
    put(d.path(), "round1/c.md", &paper('A'));
    let (out, _) = run(d.path());
    assert!(out.contains("the brief allows 60"), "{out}");
    assert!(out.contains("`A1` is not this seat's"), "{out}");
    std::fs::remove_file(d.path().join("round1/c.md")).unwrap();
    assert!(run(d.path()).0.contains("2 papers; a Council has three to five"));
}

#[test]
fn chk_16_round_two_must_follow_the_seal_and_answer_every_point() {
    let d = council();
    replies(d.path());
    assert!(run(d.path()).0.contains("round 2 began before round 1 was sealed"));
    std::fs::remove_dir_all(d.path().join("round2")).unwrap();
    run(d.path());
    replies(d.path());
    let (out, code) = run(d.path());
    assert_eq!(code, 0, "{out}");
    put(d.path(), "round2/c.md", "- A1: agree, the survey says so\n- A2: perhaps, if the accounts say so\n- B1: agree\n- D4: agree, the accounts say so\n");
    let (out, code) = run(d.path());
    assert_eq!(code, 1, "{out}");
    for want in ["no reply to A2, B1, B2", "the reply to A2 must begin with", "the reply to B1 gives no reason", "`D4` is nobody's point"] {
        assert!(out.contains(want), "{want}: {out}");
    }
}

#[test]
fn chk_16_the_answer_names_every_point_and_claimed_agreement_is_held_to_the_replies() {
    let d = council();
    run(d.path());
    replies(d.path());
    let answer = "## Decision needed\nSell?\n\n## Recommendation\nSell. Every seat holds A1 and A2.\n\n## How the seats split\nB1, B2 and C1 stood.\nThere was consensus.\n\n## Strongest dissent\nB on the reserve.\n\n## Still unknown\nThe price.\n";
    put(d.path(), "answer.md", answer);
    let (out, code) = run(d.path());
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("says nothing of C2"), "{out}");
    put(d.path(), "answer.md", &answer.replace("and C1", "C1 and C2"));
    let (out, code) = run(d.path());
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("`every seat` stands beside A2, which B disputed"), "{out}");
    assert!(out.contains("`consensus`: name the points it rests on"), "{out}");
    assert!(!out.contains("beside A1"), "{out}");
}

#[test]
fn chk_16_a_quotation_is_looked_up_in_the_source_it_names() {
    let d = council();
    put(d.path(), "round1/a.md", &paper('A').replace("It leaks.", "\"the roof has leaked since nineteen eighty\" [s-nowhere]\n\"the roof has leaked since nineteen eighty\""));
    let (out, code) = run(d.path());
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("round1/a.md:6: CHK-16 failed") && out.contains("names no source in the library"), "{out}");
    assert!(out.contains("round1/a.md:7: CHK-16 noted: a quotation names no captured source"), "{out}");
}

#[test]
fn chk_16_a_sealed_round_is_never_sealed_again() {
    let d = council();
    let seal = || std::fs::read(d.path().join("seals.txt")).unwrap();
    assert!(run(d.path()).0.contains("round 1 is sealed"));
    let first = seal();
    let (out, code) = run(d.path());
    assert!(code == 0 && !out.contains("is sealed:") && seal() == first, "{out}");
    // Sound in itself, but not what was sealed: it fails however often it is checked, and the seal stays as it was.
    put(d.path(), "round1/a.md", &paper('A').replace("Sell.", "Keep."));
    for _ in 0..2 {
        assert_eq!(run(d.path()).1, 1);
        assert_eq!(seal(), first);
    }
    put(d.path(), "round1/a.md", &paper('A'));
    assert_eq!(run(d.path()).1, 0);
}

#[test]
fn chk_16_round_two_ignores_non_bullet_prose_with_upper_digits_colon() {
    let d = council();
    assert_eq!(run(d.path()).1, 0);
    replies(d.path());
    put(
        d.path(),
        "round2/a.md",
        "- B1: agree, the survey says so\n- B2: agree, the accounts say so\n- C1: agree, the survey says so\n- C2: unsure, nobody asked the council\n\nQ4: revenue fell by twelve percent.\nP1: repair priorities stay urgent.\n**H1**: hypothesis one still holds.\n",
    );
    let (out, code) = run(d.path());
    assert_eq!(code, 0, "ordinary prose lines must not fail as replies:\n{out}");
    assert!(!out.contains("nobody's point"), "{out}");

    // Bullet replies with unknown seat IDs still fail.
    put(
        d.path(),
        "round2/a.md",
        "- B1: agree, the survey says so\n- B2: agree, the accounts say so\n- C1: agree, the survey says so\n- C2: unsure, nobody asked the council\n- D9: agree, an unknown point\n",
    );
    let (out2, code2) = run(d.path());
    assert!(code2 == 1 && out2.contains("`D9` is nobody's point"), "{out2}");
}

#[test]
fn chk_16_round_one_accepts_bold_backtick_and_double_spaced_point_headings() {
    for heading in ["### **A1** The roof", "### `A1` The roof", "###  A1 The roof"] {
        let d = council();
        put(d.path(), "round1/a.md", &paper('A').replace("### A1 The roof", heading));
        assert_eq!(run(d.path()).1, 0);
        replies(d.path());
        // If A1 was ignored in round 1, round 2 fails with "`A1` is nobody's point".
        let (out, code) = run(d.path());
        assert_eq!(code, 0, "{heading} in round 2: {out}");
        assert!(!out.contains("nobody's point"), "{heading}: {out}");

        // Also with a single-point round-1 paper, round 1 itself must find the point.
        let d2 = council();
        put(d2.path(), "round1/a.md", &paper('A').replace("### A1 The roof", heading).replace("### A2 The money\nThere is none.\n", ""));
        let (out2, code2) = run(d2.path());
        assert_eq!(code2, 0, "{heading} single point: {out2}");
        assert!(!out2.contains("no numbered point"), "{heading}: {out2}");
    }
}

#[test]
fn chk_16_answer_consensus_claim_notes_unsure_seat() {
    let d = council();
    assert_eq!(run(d.path()).1, 0);
    replies(d.path());
    // In `replies`, seat A replied `unsure` to C2, while all seats agreed on A1.
    let answer = "## Decision needed\nSell?\n\n## Recommendation\nAll seats agree on C2.\n\n## How the seats split\nA1, A2, B1, B2 and C1 were weighed.\n\n## Strongest dissent\nB on A2.\n\n## Still unknown\nThe price.\n";
    put(d.path(), "answer.md", answer);
    let (out, code) = run(d.path());
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("verdict: noted"), "expected noted warning for unsure seat:\n{out}");
    assert!(out.contains("stands beside C2, which A was unsure about"), "{out}");

    // When all seats genuinely agreed (A1), claiming agreement produces no note.
    put(d.path(), "answer.md", &answer.replace("All seats agree on C2.", "All seats agree on A1.").replace("A1, A2", "C2, A2"));
    let (out2, code2) = run(d.path());
    assert_eq!(code2, 0, "{out2}");
    assert!(out2.contains("verdict: ok"), "genuine agreement on A1 should pass cleanly:\n{out2}");
}

#[test]
fn chk_16_round_two_accepts_reply_without_bullet_for_known_point() {
    let d = tempfile::tempdir().unwrap();
    put(d.path(), "brief.md", "# Sell?\nLength: 60 words\n");
    for (f, s) in [("a", 'A'), ("b", 'B'), ("c", 'C')] {
        put(
            d.path(),
            &format!("round1/{f}.md"),
            &format!("## Position\nSell.\n\n## Reasons\n### {s}1 The roof\nIt leaks.\n\n## Case against\nLoved.\n\n## What would change it\nA grant.\n\n## Not known\nPrice.\n"),
        );
    }
    let none = Err("no library".to_string());
    delphi_next::council::check(d.path(), &none).unwrap();
    put(d.path(), "round2/a.md", "**B1**: agree, the survey says so\n**C1**: agree, the survey says so\n");
    put(d.path(), "round2/b.md", "A1: agree, the survey says so\nC1: agree, the survey says so\n");
    put(d.path(), "round2/c.md", "- A1: agree, the survey says so\n-B1: agree, the survey says so\n");
    let failed: Vec<String> = delphi_next::council::check(d.path(), &none)
        .unwrap()
        .into_iter()
        .map(|f| format!("{}: {}", f.path, f.reason))
        .filter(|l| l.contains("no reply to"))
        .collect();
    assert!(failed.is_empty(), "{failed:#?}");
}
