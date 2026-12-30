//! `check change` and the order of a change: CHK-17, GOV-6, GOV-15 to GOV-18, in throwaway repositories.

use std::path::Path;
use std::process::Command;

const SPEC: &str = "# Core\n\n## 1. Parts (PART)\n\n**PART-1 (v0) One.** A gate opens.\n\nIt closes at night.\n\n**PART-2 (v0) Two.** A lamp. (not built)\n";
const CLOSING: &str = "A reader who did not write the change judges the first three (skill `fresh-read`).";
const LIB: &str = "crates/a/src/lib.rs";

fn git(dir: &Path, args: &[&str]) -> String {
    let mut c = Command::new("git");
    for v in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        c.env_remove(v);
    }
    let set = ["-c", "user.name=t", "-c", "user.email=t@example.org", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"];
    let o = c.current_dir(dir).args(set).args(args).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).into_owned()
}

struct Repo(tempfile::TempDir);

impl Repo {
    /// `main` with a spec, one test and whatever else is given, and the branch `work` checked out.
    fn new(files: &[(&str, &str)]) -> Repo {
        let r = Repo(tempfile::tempdir().unwrap());
        git(r.dir(), &["init", "-q", "-b", "main"]);
        r.write("spec/CORE.md", SPEC);
        r.write(LIB, "#[test]\nfn part_1_opens() {}\n");
        for (p, t) in files {
            r.write(p, t);
        }
        r.save("start");
        git(r.dir(), &["switch", "-qc", "work"]);
        r
    }

    fn dir(&self) -> &Path {
        self.0.path()
    }

    fn write(&self, path: &str, text: &str) {
        let p = self.dir().join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn save(&self, message: &str) {
        git(self.dir(), &["add", "-A"]);
        git(self.dir(), &["commit", "-qm", message]);
    }

    fn commit(&self, path: &str, text: &str, message: &str) {
        self.write(path, text);
        self.save(message);
    }

    /// Everything that a run could have changed: every ref, the state of the folder, and the files of the repository itself.
    fn print(&self) -> String {
        let mut files: Vec<String> = walkdir::WalkDir::new(self.dir())
            .into_iter()
            .flatten()
            .filter(|e| e.file_type().is_file() && !e.path().ends_with(".git/objects/maintenance.lock"))
            .map(|e| format!("{} {:?}", e.path().display(), std::fs::read(e.path()).unwrap().len()))
            .collect();
        files.sort();
        files.join("\n") + &git(self.dir(), &["for-each-ref"]) + &git(self.dir(), &["status", "--porcelain"])
    }

    /// Runs the check: its output and its exit code. Every run says the closing words and leaves the repository as it was (7).
    fn check(&self, args: &[&str]) -> (String, i32) {
        let before = self.print();
        let o = Command::new(env!("CARGO_BIN_EXE_delphi")).current_dir(self.dir()).env("HOME", "/nonexistent-delphi-home").env_remove("DELPHI_NEXT_HOME").args(["check", "change"]).args(args).output().unwrap();
        let out = String::from_utf8_lossy(&o.stdout).into_owned();
        assert!(out.contains(CLOSING), "no closing words: {out}{}", String::from_utf8_lossy(&o.stderr));
        assert_eq!(before, self.print(), "the repository changed");
        (out, o.status.code().unwrap())
    }

    fn stops(&self, code: &str, next: &str) {
        let (out, exit) = self.check(&[]);
        let failed: Vec<&str> = out.lines().filter(|l| l.contains(" CHK-17 failed: ")).collect();
        assert!(exit == 1 && failed.len() == 1 && failed[0].contains(&format!("failed: {code}: ")) && failed[0].contains(next), "{code}, exit {exit}: {out}");
    }

    fn passes(&self) -> String {
        let (out, exit) = self.check(&[]);
        assert!(exit == 0 && !out.contains(" failed: "), "exit {exit}: {out}");
        out
    }

    /// Passes with this among the first lines, marked as noted, before anything else is said.
    fn notes(&self, words: &str) -> String {
        let out = self.passes();
        let first: Vec<&str> = out.lines().take_while(|l| l.contains(" CHK-17 noted: ")).collect();
        assert!(first.iter().any(|l| l.contains(words)), "`{words}` is not among the first lines: {out}");
        assert!(out.contains("verdict: noted"), "{out}");
        out
    }
}

#[test]
fn chk_17_each_code_is_reached_by_its_own_fault_with_its_next_step() {
    let r = Repo::new(&[]);
    r.commit("a.sh", "echo\n", "work");
    r.stops("no-rule", "next: name the rule");

    let r = Repo::new(&[]);
    r.commit("a.sh", "echo\n", "work\n\nRule: PART-9");
    r.stops("rule-late", "next: land the rule first");

    let r = Repo::new(&[]);
    r.commit("a.sh", "echo\n", "work\n\nRule: PART-1");
    r.commit("spec/CORE.md", &SPEC.replace("lamp", "lantern"), "rule\n\nSpec-Change: revision");
    r.stops("rule-late", "next: land the rule first");

    let r = Repo::new(&[]);
    r.commit("spec/CORE.md", &SPEC.replace("lamp", "lantern"), "rule");
    r.stops("no-kind", "next: say erratum, revision or version");
}

#[test]
fn chk_17_an_empty_reason_or_unknown_kind_is_no_line() {
    for line in ["Rule:", "Rule: none", "Rule: none:", "Rule: PART-1 and more", "Rule: part-1", "Rule: PART-1, "] {
        let r = Repo::new(&[]);
        r.commit("a.sh", "echo\n", &format!("work\n\n{line}"));
        r.stops("no-rule", "next: name the rule");
    }
    for line in ["Spec-Change:", "Spec-Change: small", "Spec-Change: erratums"] {
        let r = Repo::new(&[]);
        r.commit("spec/CORE.md", &SPEC.replace("lamp", "lantern"), &format!("rule\n\n{line}"));
        r.stops("no-kind", "next: say erratum");
    }
}

#[test]
fn chk_17_code_after_its_rule_passes_and_so_do_a_mark_and_a_merge_of_main() {
    let r = Repo::new(&[]);
    r.commit("a.sh", "echo\n", "work\n\nRule: PART-1, PART-2");
    let out = r.passes();
    assert!(out.contains("verdict: ok") && out.contains("PART-2, its words on `main`\n    **PART-2 (v0) Two.** A lamp. (not built)"), "{out}");
    assert!(out.contains("a.sh#L1\n") && out.contains("tests that name it\n    part_1_opens") && out.contains("no test names it"), "{out}");
    r.write(LIB, "#[test]\nfn part_1_opens() {}\n#[test]\nfn part_2_lamp() {\n}\n");
    r.commit("spec/CORE.md", &SPEC.replace(" (not built)", ""), "mark off\n\nRule: PART-2");
    let out = r.passes();
    assert!(out.contains("crates/a/src/lib.rs#L3-L5") && out.contains("part_2_lamp"), "{out}");
    git(r.dir(), &["switch", "-q", "main"]);
    r.commit("spec/CORE.md", &SPEC.replace("A gate opens", "A gate swings"), "another rule edit, with no kind\n");
    r.commit("b.sh", "echo\n", "software on main, with no rule");
    git(r.dir(), &["switch", "-q", "work"]);
    git(r.dir(), &["merge", "-q", "main", "-m", "merge"]);
    assert!(r.passes().contains("verdict: ok"));
}

#[test]
fn chk_17_a_rule_only_on_the_remote_is_late_and_no_remote_is_needed() {
    let r = Repo::new(&[]);
    git(r.dir(), &["switch", "-qc", "far"]);
    r.commit("spec/CORE.md", &format!("{SPEC}\n**PART-3 (v0) Three.** A bell. (not built)\n"), "rule\n\nSpec-Change: version");
    git(r.dir(), &["update-ref", "refs/remotes/origin/main", "far"]);
    git(r.dir(), &["switch", "-q", "work"]);
    r.commit("a.sh", "echo\n", "work\n\nRule: PART-3");
    r.stops("rule-late", "next: land the rule first");
    // The repositories of every other test here have no remote.
}

#[test]
fn chk_17_what_is_easily_missed_comes_first_and_stops_nothing() {
    let toml = "documents = [\"notes/\"]\nchecks = [\"gate.sh\", \"ci/\"]\n";
    let fresh = || Repo::new(&[("spec/change.toml", toml), ("gate.sh", "true\n"), ("ci/a.yml", "a\n")]);

    let r = fresh();
    r.commit("gate.sh", "false\n", "gate\n\nRule: PART-1");
    r.notes("gate.sh:1: CHK-17 noted: the branch changes one of the files that decide whether work passes");
    r.commit("ci/a.yml", "b\n", "ci\n\nRule: PART-1");
    r.notes("ci/a.yml:1: CHK-17 noted: ");

    let r = fresh();
    r.commit("spec/change.toml", "documents = []\n", "lists\n\nRule: PART-1");
    r.notes("spec/change.toml:1: CHK-17 noted: ");

    let r = fresh();
    r.commit(LIB, "#[test]\n#[ignore]\nfn part_1_opens() {}\n", "tests\n\nRule: PART-1");
    r.notes("the test `part_1_opens` stood where the branch left `main` and is ignored");

    // The only test taken out: there is still something to compare.
    let r = fresh();
    r.commit(LIB, "// empty\n", "tests\n\nRule: PART-1");
    let out = r.notes("the test `part_1_opens` stood where the branch left `main` and is gone");
    assert!(!out.contains("no tests were compared"), "{out}");

    let r = fresh();
    r.commit("a.sh", "echo\n", "tidy\n\nRule: none: no behaviour changes");
    r.notes("names no rule: no behaviour changes");
    r.commit("notes/x.json", "{}\n", "a document needs no line");
    r.passes();

    // Software in a merge commit that neither side brought.
    let r = fresh();
    r.commit("a.sh", "echo\n", "work\n\nRule: PART-1");
    git(r.dir(), &["switch", "-q", "main"]);
    r.commit("README.md", "main moved\n", "words");
    git(r.dir(), &["switch", "-q", "work"]);
    git(r.dir(), &["merge", "-q", "--no-commit", "--no-ff", "main"]);
    r.write("a.sh", "echo\nrm x\n");
    r.save("merge");
    r.notes("a.sh:2: CHK-17 noted: the merge commit ");
}

#[test]
fn chk_17_a_merge_commit_needs_no_line() {
    // Both sides change one file: the merge that keeps both brings nothing of its own.
    let r = Repo::new(&[("a.sh", "1\n2\n3\n4\n5\n6\n7\n8\n9\n")]);
    r.commit("a.sh", "one\n2\n3\n4\n5\n6\n7\n8\n9\n", "work\n\nRule: PART-1");
    git(r.dir(), &["switch", "-q", "main"]);
    r.commit("a.sh", "1\n2\n3\n4\n5\n6\n7\n8\nnine\n", "main");
    git(r.dir(), &["switch", "-q", "work"]);
    git(r.dir(), &["merge", "-q", "main", "-m", "merge"]);
    let out = r.passes();
    assert!(out.contains("verdict: ok"), "{out}");
}

#[test]
fn chk_17_change_toml_is_read_from_main() {
    let r = Repo::new(&[]);
    r.commit("spec/change.toml", "documents = [\"code/\"]\n", "lists\n\nRule: PART-1");
    r.commit("code/a.sh", "echo\n", "work it calls a document");
    r.stops("no-rule", "next: name the rule");
}

#[test]
fn chk_17_markdown_only_passes_with_no_line() {
    let r = Repo::new(&[]);
    r.commit("docs/a.md", "words\n", "words");
    assert!(r.passes().contains("verdict: ok"));
}

#[test]
fn chk_17_without_git_a_base_branch_or_a_spec_it_says_why_and_exits_2() {
    let t = Repo(tempfile::tempdir().unwrap());
    let o = Command::new(env!("CARGO_BIN_EXE_delphi")).current_dir(t.dir()).env("HOME", "/nonexistent-delphi-home").env("GIT_CEILING_DIRECTORIES", t.dir().parent().unwrap()).args(["check", "change"]).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout).into_owned();
    assert!(o.status.code() == Some(2) && out.contains("no git repository") && out.contains(CLOSING), "{out}");

    let r = Repo::new(&[]);
    let (out, code) = r.check(&["--base", "trunk"]);
    assert!(code == 2 && out.contains("there is no local branch `trunk`"), "{out}");

    git(r.dir(), &["switch", "-qc", "bare"]);
    git(r.dir(), &["rm", "-q", "spec/CORE.md"]);
    r.save("no spec");
    git(r.dir(), &["switch", "-q", "work"]);
    let (out, code) = r.check(&["--base", "bare"]);
    assert!(code == 2 && out.contains("`bare` holds no spec/CORE.md"), "{out}");

    let r = Repo::new(&[("spec/change.toml", "documents = \"code/\"\n")]);
    let (out, code) = r.check(&[]);
    assert!(code == 2 && out.contains("`documents` must be a list of texts"), "{out}");
}

#[test]
fn chk_17_the_named_base_stands_for_main() {
    let r = Repo::new(&[]);
    git(r.dir(), &["switch", "-qc", "trunk", "main"]);
    r.write("spec/change.toml", "documents = [\"notes/\"]\n");
    r.commit("spec/CORE.md", &format!("{SPEC}\n**PART-3 (v0) Three.** A bell. (not built)\n"), "rule");
    git(r.dir(), &["switch", "-qc", "next"]);
    r.commit("notes/x.json", "{}\n", "a document there");
    r.commit("a.sh", "echo\n", "work\n\nRule: PART-3");
    let (out, code) = r.check(&["--base", "trunk"]);
    assert!(code == 0 && out.contains("PART-3, its words on `trunk`"), "{out}");
    assert_eq!(r.check(&[]).1, 1);
}

#[test]
fn chk_17_a_test_main_gained_later_is_not_missing() {
    let r = Repo::new(&[]);
    r.commit("a.sh", "echo\n", "work\n\nRule: PART-1");
    git(r.dir(), &["switch", "-q", "main"]);
    r.commit("crates/a/tests/b.rs", "#[test]\nfn part_2_later() {}\n", "a test");
    git(r.dir(), &["switch", "-q", "work"]);
    assert!(r.passes().contains("verdict: ok"));
}

#[test]
fn chk_17_no_tests_found_is_said() {
    let r = Repo::new(&[]);
    git(r.dir(), &["switch", "-q", "main"]);
    r.commit(LIB, "// none\n", "no tests");
    git(r.dir(), &["switch", "-qc", "empty"]);
    r.commit("docs/a.md", "words\n", "words");
    assert!(r.passes().contains("no tests were compared"));
}

#[test]
fn chk_17_uncommitted_files_are_named_as_not_looked_at_and_odd_names_are_read() {
    let r = Repo::new(&[]);
    r.commit("a \"b\"\u{e9}.sh", "one\n--- a/x\n+++ b/y\ntwo", "work\n\nRule: PART-1");
    r.write("stray.sh", "x\n");
    let out = r.passes();
    assert!(out.contains("not looked at, since not committed: stray.sh"), "{out}");
    assert!(out.contains("a \"b\"\u{e9}.sh#L1-L4"), "{out}");
    let (json, _) = r.check(&["--json"]);
    let v: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(v["rules"][0]["id"] == "PART-1" && v["not_looked_at"][0] == "stray.sh" && v["findings"].as_array().unwrap().is_empty(), "{json}");
}

#[test]
fn gov_6_an_edit_in_any_paragraph_of_a_rule_asks_for_its_kind_and_a_mark_does_not() {
    // The second paragraph of PART-1 does not start with the rule's id: `land.sh` looked only at lines that do.
    let r = Repo::new(&[]);
    let edited = SPEC.replace("closes at night", "closes at noon");
    r.commit("spec/CORE.md", &edited, "rule");
    r.stops("no-kind", "next: say erratum, revision or version");
    git(r.dir(), &["commit", "-q", "--amend", "-m", "rule\n\nSpec-Change: revision (one word)"]);
    r.passes();

    for (kind, reads) in [("erratum", "1 read"), ("revision", "2 reads"), ("version", "2 reads")] {
        let r = Repo::new(&[]);
        r.commit("spec/CORE.md", &SPEC.replace("lamp", "lantern"), &format!("rule\n\nSpec-Change: {kind}"));
        let out = r.passes();
        assert!(out.contains(&format!("PART-2 changed ({kind}; GOV-6 asks for {reads})\n  old words\n    **PART-2 (v0) Two.** A lamp.\n  new words\n    **PART-2 (v0) Two.** A lantern.")), "{out}");
    }

    for (from, to) in [(" (not built)", ""), (" (not built)", " (in build)"), ("night.", "night. (in build)")] {
        let r = Repo::new(&[]);
        r.commit("spec/CORE.md", &SPEC.replace(from, to), "a mark");
        assert!(r.passes().contains("verdict: ok"));
    }
}

#[test]
fn gov_15_a_rule_and_its_code_stop_the_rule_alone_passes_and_then_its_code() {
    let rule = format!("{SPEC}\n**PART-3 (v0) Three.** A bell. (not built)\n");
    let r = Repo::new(&[]);
    r.commit("spec/CORE.md", &rule, "rule\n\nSpec-Change: version\nRule: PART-3");
    let out = r.passes();
    assert!(out.contains("PART-3 changed (version; GOV-6 asks for 2 reads)\n  old words\n    none: the rule is new"), "{out}");
    assert!(out.contains("has not looked whether the rule was approved or read"), "{out}");
    git(r.dir(), &["branch", "rule"]);
    r.commit("a.sh", "echo\n", "code\n\nRule: PART-3");
    let (out, code) = r.check(&[]);
    assert!(code == 1 && out.contains("failed: rule-late: "), "{out}");
    git(r.dir(), &["branch", "-f", "main", "rule"]);
    r.passes();
}

#[test]
fn gov_15_a_changed_rule_with_tests_that_ends_in_build_passes_spec_compile() {
    let r = Repo::new(&[]);
    for (path, text) in [("spec/CORE.md", SPEC.replace("closes at night.", "closes at noon. (in build)")), ("roles/x", String::new())] {
        r.write(path, &text);
    }
    let o = Command::new(env!("CARGO_BIN_EXE_delphi")).current_dir(r.dir()).env("HOME", "/nonexistent-delphi-home").args(["spec", "compile", "--release-dir", "."]).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stdout));
}

#[test]
fn chk_17_no_rule_shows_both_forms_and_where_a_folder_of_documents_belongs() {
    let r = Repo::new(&[]);
    r.commit("a.sh", "echo\n", "work");
    r.stops("no-rule", "`Rule: <id>`");
    r.stops("no-rule", "`Rule: none: <why>`");
    r.stops("no-rule", "a folder of documents belongs in `documents` in spec/change.toml, landed first in a change of its own");
}

#[test]
fn chk_17_a_line_that_cannot_be_read_and_an_id_that_no_spec_holds_are_noted() {
    let r = Repo::new(&[]);
    r.commit("a.sh", "echo\n", "work\n\nRule: PART-1\nRule: PART-2 and more\nRule: none:");
    let out = r.notes("`Rule: PART-2 and more`");
    assert!(out.contains("`Rule: none:`") && out.contains("verdict: noted: 0 failed, 2 noted"), "{out}");

    let r = Repo::new(&[]);
    r.commit("docs/a.md", "words\n", "words\n\nRule: PART-9");
    r.notes("names PART-9, which neither `main` nor the branch's spec holds");
}

#[test]
fn chk_17_gov_6_every_paragraph_of_a_changed_rule_is_shown_and_so_is_text_outside_the_rules() {
    let long = "# Core\n\nAn opening line.\n\n## 1. Parts (PART)\n\n**PART-1 (v0) One.** A gate.\n\n- opens\n- shuts\n\n| a | b |\n\n```\n# not a heading\n**PART-7 (v0) No rule.** x\n```\n\nIts last words. (in build)\n\n### A heading\n\nText of no rule.\n\n**PART-2 (v0) Two.** A lamp.\n";
    let r = Repo::new(&[("spec/CORE.md", long)]);
    let edited = long.replace("Its last words", "Its final words").replace("A lamp", "A lantern").replace("Text of no rule", "Words of no rule");
    r.commit("spec/CORE.md", &edited, "rules\n\nSpec-Change: revision");
    let out = r.passes();
    for words in ["PART-1 changed (revision", "    Its last words.\n", "    Its final words.\n", "PART-2 changed (revision", "changed outside its rules (revision", "    Text of no rule.\n", "    Words of no rule.\n"] {
        assert!(out.contains(words), "{words:?} is not in: {out}");
    }
    assert!(!out.contains("PART-7 changed") && !out.contains("PART-7, its words"), "{out}");

    let r = Repo::new(&[("spec/CORE.md", long)]);
    r.commit("a.sh", "echo\n", "work\n\nRule: PART-1");
    let out = r.passes();
    assert!(out.contains("    | a | b |") && out.contains("    Its last words. (in build)") && !out.contains("Text of no rule"), "{out}");
}

/// `work` and `main` each have a commit of their own, and `main` is being merged into `work`, not yet committed.
fn merging(files: &[(&str, &str)], ours: (&str, &str), theirs: (&str, &str), how: &[&str]) -> Repo {
    let r = Repo::new(files);
    r.commit(ours.0, ours.1, "work\n\nRule: PART-1");
    git(r.dir(), &["switch", "-q", "main"]);
    r.commit(theirs.0, theirs.1, "main");
    git(r.dir(), &["switch", "-q", "work"]);
    git(r.dir(), &[&["merge", "-q", "--no-commit", "--no-ff"], how, &["main"]].concat());
    r
}

#[test]
fn chk_17_gov_6_a_rule_changed_inside_a_merge_commit_is_noted() {
    let r = merging(&[], ("docs/a.md", "a\n"), ("docs/b.md", "b\n"), &[]);
    r.write("spec/CORE.md", &SPEC.replace("closes at night", "closes at noon").replace("# Core", "# The core"));
    r.save("merge");
    let out = r.notes("the words of PART-1 changed and no commit says of what kind");
    assert!(out.contains("text outside the rules changed and no commit says of what kind") && !out.contains("the words of PART-2"), "{out}");
}

#[test]
fn chk_17_a_rule_both_sides_changed_is_noted_when_the_merge_words_it_anew_or_keeps_one_side() {
    let said = |r: &Repo| r.check(&[]).0.lines().filter(|l| l.contains("CHK-17 noted: the merge commit")).map(str::to_string).collect::<Vec<_>>();
    for (merged, words) in [("A bell.", "words PART-2 as neither side had it"), ("A lantern.", "kept one side's words of PART-2")] {
        let r = Repo::new(&[]);
        r.commit("spec/CORE.md", &SPEC.replace("A lamp.", "A lantern."), "rule\n\nSpec-Change: revision");
        git(r.dir(), &["switch", "-q", "main"]);
        r.commit("spec/CORE.md", &SPEC.replace("A lamp.", "A torch."), "rule on main");
        git(r.dir(), &["switch", "-q", "work"]);
        git(r.dir(), &["merge", "-q", "--no-commit", "-s", "ours", "main"]);
        r.write("spec/CORE.md", &SPEC.replace("A lamp.", merged));
        r.save("merge");
        r.notes(words);
        assert_eq!(said(&r).len(), 1);
    }
    // Two rules, one changed on each side, and a mark: the merge brings nothing of its own.
    let r = Repo::new(&[]);
    r.commit("spec/CORE.md", &SPEC.replace("A lamp. (not built)", "A lantern."), "rule\n\nSpec-Change: revision");
    git(r.dir(), &["switch", "-q", "main"]);
    r.commit("spec/CORE.md", &SPEC.replace("A gate opens", "A gate swings"), "rule on main");
    git(r.dir(), &["switch", "-q", "work"]);
    git(r.dir(), &["merge", "-q", "main", "-m", "merge"]);
    assert!(said(&r).is_empty() && r.passes().contains("verdict: ok"));
}

#[test]
fn chk_17_a_merge_that_drops_one_sides_change_or_deletes_a_file_is_noted() {
    let fix = "1\nfixed\n";
    // The branch never touched the file, and then it did: main's fix is undone in both.
    let r = merging(&[("a.sh", "1\n2\n")], ("b.sh", "b\n"), ("a.sh", fix), &["-s", "ours"]);
    r.save("merge");
    r.notes("a.sh:2: CHK-17 noted: the merge commit ");
    let r = merging(&[("a.sh", "1\n2\n")], ("a.sh", "one\n2\n"), ("a.sh", fix), &["-s", "ours"]);
    r.save("merge");
    r.notes("a.sh:1: CHK-17 noted: the merge commit ");
    // A file that both sides had, taken out by the merge.
    let r = merging(&[("a.sh", "1\n2\n")], ("b.sh", "b\n"), ("c.sh", "c\n"), &[]);
    git(r.dir(), &["rm", "-q", "a.sh"]);
    r.save("merge");
    let out = r.notes("a.sh:1: CHK-17 noted: the merge commit ");
    assert!(out.contains("verdict: noted: 0 failed, 1 noted"), "{out}");
}

#[test]
fn chk_17_check_change_notes_merge_drop_when_keeping_main() {
    // Case A: software file edited on both branches; merging main with -X theirs discards branch's edit.
    let r = Repo::new(&[("foo.rs", "fn f() -> u32 { 0 }\n")]);
    r.commit("foo.rs", "fn f() -> u32 { 1 }\n", "branch work\n\nRule: PART-1");
    git(r.dir(), &["switch", "-q", "main"]);
    r.commit("foo.rs", "fn f() -> u32 { 2 }\n", "main work");
    git(r.dir(), &["switch", "-q", "work"]);
    git(r.dir(), &["merge", "-q", "-X", "theirs", "main", "-m", "merge main"]);
    r.notes("foo.rs:1: CHK-17 noted: the merge commit ");
    let out = r.notes("kept one side's whole copy");
    assert!(out.contains("verdict: noted"), "{out}");

    // Case B: spec rule edited on both branches; merging main with -X theirs keeps main's words.
    let r2 = Repo::new(&[]);
    r2.commit("spec/CORE.md", &SPEC.replace("A lamp.", "A lantern."), "branch spec\n\nSpec-Change: revision");
    git(r2.dir(), &["switch", "-q", "main"]);
    r2.commit("spec/CORE.md", &SPEC.replace("A lamp.", "A torch."), "main spec");
    git(r2.dir(), &["switch", "-q", "work"]);
    git(r2.dir(), &["merge", "-q", "-X", "theirs", "main", "-m", "merge main"]);
    let out2 = r2.notes("kept one side's words of PART-2");
    assert!(out2.contains("verdict: noted"), "{out2}");

    // Ordinary clean merge of disjoint edits on both branches must stay ok with 0 noted.
    let r3 = Repo::new(&[("foo.rs", "fn f() -> u32 { 0 }\n"), ("bar.rs", "fn g() -> u32 { 0 }\n")]);
    r3.commit("foo.rs", "fn f() -> u32 { 1 }\n", "branch work\n\nRule: PART-1");
    git(r3.dir(), &["switch", "-q", "main"]);
    r3.commit("bar.rs", "fn g() -> u32 { 2 }\n", "main work");
    git(r3.dir(), &["switch", "-q", "work"]);
    git(r3.dir(), &["merge", "-q", "main", "-m", "merge main"]);
    let out3 = r3.passes();
    assert!(out3.contains("verdict: ok: 0 failed, 0 noted"), "{out3}");
}

/// The other side's work may be lines moved, or lines taken out with only a brace put in: each stands in the kept file already.
#[test]
fn chk_17_a_drop_of_moved_or_removed_lines_is_noted() {
    let rest = "\n\n\n\n\n\n\n// end\n";
    for (name, before, after) in [("moved", "fn a() {\n    rename();\n    sync();\n}\n", "fn a() {\n    sync();\n    rename();\n}\n"), ("removed", "fn a() {\n    if guard() {\n        return;\n    }\n    go();\n}\n", "fn a() {\n    go();\n}\n")] {
        let r = Repo::new(&[("a.rs", &format!("{before}{rest}"))]);
        r.commit("a.rs", &format!("{after}{rest}"), "work\n\nRule: PART-1");
        git(r.dir(), &["switch", "-q", "main"]);
        r.commit("a.rs", &format!("{before}{}", rest.replace("end", "end of it")), "main goes on");
        git(r.dir(), &["switch", "-q", "work"]);
        git(r.dir(), &["merge", "-q", "--no-commit", "main"]);
        git(r.dir(), &["checkout", "-q", "main", "--", "a.rs"]);
        git(r.dir(), &["commit", "-qm", "Merge main"]);
        let (out, _) = r.check(&[]);
        assert!(out.contains("kept one side's whole copy"), "{name}: {out}");
    }
}

fn root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn gov_16_gov_17_gov_18_the_landing_script_lands_only_what_the_gate_passed_and_says_who_mends_a_failure() {
    if !root().join("scripts/land-test.sh").is_file() { return; }
    let o = Command::new("bash").arg(root().join("scripts/land-test.sh")).env("DELPHI_BIN", env!("CARGO_BIN_EXE_delphi")).env("HOME", "/nonexistent-delphi-home").output().unwrap();
    assert!(o.status.success(), "{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
}

#[test]
fn gov_16_the_gate_checks_the_change_and_the_landing_takes_no_other_gate() {
    let gate = std::fs::read_to_string(root().join("scripts/gate.sh")).unwrap();
    assert!(gate.contains("\nrun change-check \"$bin\" check change --repo \"$root\"\n"));
    if let Ok(land) = std::fs::read_to_string(root().join("scripts/land.sh")) {
        assert!(!land.contains("LAND_GATE"));
    }
    if let Ok(text) = std::fs::read_to_string(root().join("spec/change.toml")) {
        let toml: toml::Table = text.parse().unwrap();
        for list in ["documents", "checks"] {
            for path in toml[list].as_array().unwrap() {
                assert!(root().join(path.as_str().unwrap()).exists(), "{list}: {path} is not in the tree");
            }
        }
    }
}

#[test]
fn gov_18_two_added_rows_merge() {
    let row = |n: u8| format!("| 2026-01-0{n} | `b` | tests: x | code: y | z | fix |\n");
    let attributes = std::fs::read_to_string(root().join(".gitattributes")).unwrap();
    let log = |rows: &str| format!("| Date |\n| :-- |\n{}{rows}", row(1));
    let r = Repo::new(&[(".gitattributes", &attributes), ("plan/FAILURES.md", &log(""))]);
    r.commit("plan/FAILURES.md", &log(&row(2)), "one");
    git(r.dir(), &["switch", "-q", "main"]);
    r.commit("plan/FAILURES.md", &log(&row(3)), "two");
    git(r.dir(), &["merge", "-q", "work", "-m", "merge"]);
    let merged = std::fs::read_to_string(r.dir().join("plan/FAILURES.md")).unwrap();
    assert!((1..=3).all(|n| merged.matches(&row(n)).count() == 1) && !merged.contains("<<<"), "{merged}");
}

#[test]
fn gov_17_gov_18_the_builders_worker_file_on_each_host_says_what_to_answer_and_what_to_log() {
    for host in ["claude-code", "copilot", "antigravity"] {
        let worker = |role: &str| std::fs::read_to_string(root().join(format!("plugins/{host}/agents/{role}.md"))).unwrap();
        let text = worker("builder");
        for words in [
            "`fix`", "`workaround`", "`spec question`", "`open`",
            "a test removed, ignored or loosened; a check changed; the test's own input treated as a special case; an error hidden; a longer wait or another try with no cause found",
            "`plan/FAILURES.md`", "Weaken a test or a check only openly, as a `workaround`", "run `delphi check change`", "`code`", "`test`", "`check`", "`rule`", "`place`", "`unknown`",
        ] {
            assert!(text.contains(words), "{host}: the builder's file lacks {words}");
        }
        let text = worker("orchestrator");
        assert!(text.contains("a new `builder` worker") && text.contains("`delphi check change`"), "{host}: the orchestrator's file does not say who mends a failed gate or what to run before asking");
    }
}

const BUG_READS_HEADER: &str = "# Bug reads\n\n| Day | Commit | Reader | Other family | Serious open | Summary |\n| :-- | :-- | :-- | :-- | :-- | :-- |\n";

fn head_hash(r: &Repo) -> String {
    git(r.dir(), &["rev-parse", "HEAD"]).trim().to_string()
}

fn bug_row(day: &str, hash: &str, reader: &str, other: &str, serious: &str, summary: &str) -> String {
    format!("| {day} | {hash} | {reader} | {other} | {serious} | {summary} |\n")
}

fn bug_notes(out: &str) -> Vec<&str> {
    out.lines().filter(|l| l.contains(" GOV-20 noted: ")).collect()
}

#[test]
fn gov_20_missing_read_passing_read_and_doc_only_exemption() {
    // Check 7: without plan/BUG-READS.md on main, nothing is noted for GOV-20.
    let r = Repo::new(&[]);
    r.commit("a.sh", "echo\n", "work\n\nRule: PART-1");
    let out = r.passes();
    assert!(bug_notes(&out).is_empty(), "{out}");
    assert!(out.contains("sentences to check\n    1. A gate opens.\n    2. It closes at night."), "{out}");

    // rule_sentences skips fenced code blocks, keeps numbered markers attached, and drops bare status marks.
    let rich_spec = "# Core\n\n## 1. Parts (PART)\n\n**PART-1 (v0) One.** First rule.\n\n1. First item.\n2. Second item.\n\n```\nNot a sentence.\n```\n\n(not built)\n";
    let r_rich = Repo::new(&[("spec/CORE.md", rich_spec)]);
    r_rich.commit("a.sh", "echo\n", "work\n\nRule: PART-1");
    let out_rich = r_rich.passes();
    assert!(out_rich.contains("    1. First rule.\n    2. 1. First item.\n    3. 2. Second item.\n"), "{out_rich}");
    let sentences_block: String = out_rich.lines().skip_while(|l| *l != "  sentences to check").skip(1).take_while(|l| l.starts_with("    ")).collect::<Vec<_>>().join("\n");
    assert!(!sentences_block.contains("Not a sentence."), "{sentences_block}");
    assert!(!out_rich.lines().any(|l| l.trim() == "4. (not built)"), "{out_rich}");

    // Check 1: with plan/BUG-READS.md on main, software commit with no worker row is noted.
    let r = Repo::new(&[("plan/BUG-READS.md", BUG_READS_HEADER)]);
    r.commit("a.sh", "echo\n", "work\n\nRule: PART-1");
    let h = head_hash(&r);
    let out = r.passes();
    assert!(bug_notes(&out).iter().any(|l| l.contains("unread-commit:")), "{out}");

    // Adding a valid worker row covering h passes with no GOV-20 notes.
    let row = bug_row("2026-12-28", &h, "worker", "no", "0", "read ok");
    r.commit("plan/BUG-READS.md", &format!("{BUG_READS_HEADER}{row}"), "record bug read");
    let out = r.passes();
    assert!(bug_notes(&out).is_empty() && out.contains("plan/BUG-READS.md lines added on this branch"), "{out}");

    // Documents alone need no bug read.
    let r = Repo::new(&[("plan/BUG-READS.md", BUG_READS_HEADER)]);
    r.commit("docs/notes.md", "just words\n", "docs only");
    let out = r.passes();
    assert!(bug_notes(&out).is_empty() && out.contains("verdict: ok"), "{out}");
}

#[test]
fn gov_20_open_serious_bug_and_operator_overrides() {
    // Check 3: 2 serious bugs open stops until a worker row below it says 0 (even at the same commit).
    let r = Repo::new(&[("plan/BUG-READS.md", BUG_READS_HEADER)]);
    r.commit("a.sh", "echo\n", "work\n\nRule: PART-1");
    let h = head_hash(&r);
    let r1 = bug_row("2026-12-28", &h, "worker", "no", "2", "two serious bugs found");
    r.commit("plan/BUG-READS.md", &format!("{BUG_READS_HEADER}{r1}"), "record open bugs");
    let out = r.passes();
    assert!(bug_notes(&out).iter().any(|l| l.contains("open-bug:") && l.contains("2 serious bugs open")), "{out}");

    // Check 5: `operator for family` leaves an open serious bug stopping.
    let op_fam = bug_row("2026-12-28", &h, "operator for family", "-", "-", "no other family available");
    r.commit("plan/BUG-READS.md", &format!("{BUG_READS_HEADER}{r1}{op_fam}"), "op family");
    let out = r.passes();
    assert!(bug_notes(&out).iter().any(|l| l.contains("open-bug:")), "{out}");

    // `operator for worker` clears the open serious bug.
    let op_wrk = bug_row("2026-12-28", &h, "operator for worker", "-", "-", "accepted by operator");
    r.commit("plan/BUG-READS.md", &format!("{BUG_READS_HEADER}{r1}{op_wrk}"), "op worker");
    let out = r.passes();
    assert!(bug_notes(&out).is_empty(), "{out}");

    // A later worker row with 0 at the same commit clears the open serious bug too.
    let r2 = bug_row("2026-12-28", &h, "worker", "no", "0", "disputed bugs ruled out");
    r.commit("plan/BUG-READS.md", &format!("{BUG_READS_HEADER}{r1}{r2}"), "record clear");
    let out = r.passes();
    assert!(bug_notes(&out).is_empty(), "{out}");
}

#[test]
fn gov_20_family_required_for_yes_and_over_1000_lines() {
    // Worker `yes` requires one family line.
    let r = Repo::new(&[("plan/BUG-READS.md", BUG_READS_HEADER)]);
    r.commit("a.sh", "echo\n", "work\n\nRule: PART-1");
    let h = head_hash(&r);
    let r_yes = bug_row("2026-12-28", &h, "worker", "yes", "0", "touches git");
    r.commit("plan/BUG-READS.md", &format!("{BUG_READS_HEADER}{r_yes}"), "worker yes");
    let out = r.passes();
    assert!(bug_notes(&out).iter().any(|l| l.contains("needs-family:") && l.contains("worker said yes")), "{out}");

    // M1: a family row naming a zero/stale hash not on the branch does NOT clear `needs-family`.
    let zero_hash = "0000000000000000000000000000000000000000";
    let r_fam_stale = bug_row("2026-12-28", zero_hash, "family", "-", "0", "stale family read");
    r.commit("plan/BUG-READS.md", &format!("{BUG_READS_HEADER}{r_yes}{r_fam_stale}"), "family stale");
    let out = r.passes();
    assert!(bug_notes(&out).iter().any(|l| l.contains("needs-family:")), "{out}");

    let r_fam = bug_row("2026-12-28", &h, "family", "-", "0", "other family ok");
    r.commit("plan/BUG-READS.md", &format!("{BUG_READS_HEADER}{r_yes}{r_fam}"), "family ok");
    let out = r.passes();
    assert!(bug_notes(&out).is_empty(), "{out}");

    // A later `yes` asks for no second family line.
    r.commit("b.sh", "echo\n", "more work\n\nRule: PART-1");
    let h2 = head_hash(&r);
    let r_yes2 = bug_row("2026-12-28", &h2, "worker", "yes", "0", "touches git again");
    r.commit("plan/BUG-READS.md", &format!("{BUG_READS_HEADER}{r_yes}{r_fam}{r_yes2}"), "worker yes 2");
    let out = r.passes();
    assert!(bug_notes(&out).is_empty(), "{out}");

    // 1,001 software lines with only `no` requires a family line.
    let r = Repo::new(&[("plan/BUG-READS.md", BUG_READS_HEADER)]);
    let big: String = (0..1001).map(|i| format!("echo {i}\n")).collect();
    r.commit("big.sh", &big, "big change\n\nRule: PART-1");
    let hb = head_hash(&r);
    let r_no = bug_row("2026-12-28", &hb, "worker", "no", "0", "clean");
    r.commit("plan/BUG-READS.md", &format!("{BUG_READS_HEADER}{r_no}"), "worker no");
    let out = r.passes();
    assert!(bug_notes(&out).iter().any(|l| l.contains("needs-family:") && l.contains("1001 lines")), "{out}");

    let r_fam_b = bug_row("2026-12-28", &hb, "family", "-", "0", "other family read");
    r.commit("plan/BUG-READS.md", &format!("{BUG_READS_HEADER}{r_no}{r_fam_b}"), "family big");
    let out = r.passes();
    assert!(bug_notes(&out).is_empty(), "{out}");
}

#[test]
fn gov_20_bad_row_unknown_hash_and_merge_behavior() {
    // Check 6: malformed row is noted (`bad-row`), while a row naming a commit the branch lacks stops nothing.
    let r = Repo::new(&[("plan/BUG-READS.md", BUG_READS_HEADER)]);
    let dead_hash = "0000000000000000000000000000000000000000";
    let r_dead = bug_row("2026-12-28", dead_hash, "worker", "no", "2", "from before rebase");
    r.commit("plan/BUG-READS.md", &format!("{BUG_READS_HEADER}{r_dead}"), "stale row");
    let out = r.passes();
    assert!(bug_notes(&out).is_empty(), "{out}");

    // S1: rewording/rebasing C2 -> C2' keeping C1's hash must NOT let C2's stale row cover C1 while hiding its open bugs.
    let r_s1 = Repo::new(&[("plan/BUG-READS.md", BUG_READS_HEADER)]);
    r_s1.commit("a.sh", "echo 1\n", "c1 software\n\nRule: PART-1");
    let c1 = head_hash(&r_s1);
    r_s1.commit("docs/d.md", "doc\n", "c2 doc");
    let c2 = head_hash(&r_s1);
    git(r_s1.dir(), &["commit", "-q", "--amend", "-m", "c2 reworded"]);
    let row_c2 = bug_row("2026-12-28", &c2, "worker", "no", "2", "stale row naming pre-amend c2");
    r_s1.commit("plan/BUG-READS.md", &format!("{BUG_READS_HEADER}{row_c2}"), "record stale c2");
    let out_s1 = r_s1.passes();
    assert!(bug_notes(&out_s1).iter().any(|l| l.contains("unread-commit:") && l.contains(&c1[..8])), "{out_s1}");

    r.commit("plan/BUG-READS.md", &format!("{BUG_READS_HEADER}{r_dead}| not | a | valid | row |\n"), "bad row");
    let out = r.passes();
    assert!(bug_notes(&out).iter().any(|l| l.contains("bad-row:")), "{out}");

    // A non-`|` line after the table header/separator is also flagged `bad-row`.
    r.commit("plan/BUG-READS.md", &format!("{BUG_READS_HEADER}not a pipe row at all\n"), "non-pipe row");
    let out = r.passes();
    assert!(bug_notes(&out).iter().any(|l| l.contains("bad-row:") && l.contains("not a pipe row at all")), "{out}");

    // Check 2: after a read, a clean merge of main asks for nothing; a hand-edited software merge is unread.
    let r = Repo::new(&[("plan/BUG-READS.md", BUG_READS_HEADER)]);
    r.commit("a.sh", "echo 1\n", "work\n\nRule: PART-1");
    let h = head_hash(&r);
    let r_ok = bug_row("2026-12-28", &h, "worker", "no", "0", "clean");
    r.commit("plan/BUG-READS.md", &format!("{BUG_READS_HEADER}{r_ok}"), "read");
    git(r.dir(), &["switch", "-q", "main"]);
    r.commit("m.sh", "echo main\n", "main commit");
    git(r.dir(), &["switch", "-q", "work"]);
    git(r.dir(), &["merge", "-q", "main", "-m", "clean merge"]);
    let out = r.passes();
    assert!(bug_notes(&out).is_empty(), "{out}");

    // Hand-modified software inside a merge commit counts as unread software.
    git(r.dir(), &["switch", "-q", "main"]);
    r.commit("m2.md", "words\n", "main docs");
    git(r.dir(), &["switch", "-q", "work"]);
    git(r.dir(), &["merge", "-q", "--no-commit", "--no-ff", "main"]);
    r.write("a.sh", "echo 1\necho hand\n");
    r.save("dirty merge");
    let out = r.passes();
    assert!(bug_notes(&out).iter().any(|l| l.contains("unread-commit:") && l.contains("merge commit")), "{out}");
}

#[test]
fn gov_20_two_branches_merge_with_union_and_are_judged_separately() {
    let attributes = std::fs::read_to_string(root().join(".gitattributes")).unwrap();
    let r = Repo::new(&[(".gitattributes", &attributes), ("plan/BUG-READS.md", BUG_READS_HEADER)]);
    r.commit("a.sh", "echo a\n", "work a\n\nRule: PART-1");
    let ha = head_hash(&r);
    let row_a = bug_row("2026-12-28", &ha, "worker", "no", "0", "branch a");
    r.commit("plan/BUG-READS.md", &format!("{BUG_READS_HEADER}{row_a}"), "read a");

    git(r.dir(), &["switch", "-q", "main"]);
    r.commit("b.sh", "echo b\n", "work b\n\nRule: PART-1");
    let hb = head_hash(&r);
    let row_b = bug_row("2026-12-28", &hb, "worker", "no", "0", "branch b");
    r.commit("plan/BUG-READS.md", &format!("{BUG_READS_HEADER}{row_b}"), "read b");

    git(r.dir(), &["switch", "-q", "work"]);
    git(r.dir(), &["merge", "-q", "main", "-m", "merge main"]);
    let merged = std::fs::read_to_string(r.dir().join("plan/BUG-READS.md")).unwrap();
    assert!(merged.contains(&row_a) && merged.contains(&row_b) && !merged.contains("<<<"), "{merged}");
    let out = r.passes();
    assert!(bug_notes(&out).is_empty(), "{out}");
}
