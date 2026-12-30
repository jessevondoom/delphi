//! What `recall check` says of a stale lesson (LIB-14, LIB-15): always true, never to remove a file, and a command only where it loses
//! nothing. From a bug hunt of these words.
use std::path::{Path, PathBuf};
use std::process::Command;

struct W {
    t: tempfile::TempDir,
    repo: PathBuf,
    lib: PathBuf,
    project: String,
}

impl W {
    fn new() -> W {
        let t = tempfile::tempdir().unwrap();
        let (repo, lib) = (t.path().join("project"), t.path().join("library"));
        for d in [lib.join("projects/unfiled/findings"), t.path().join("home"), repo.join("src"), repo.join("spec"), repo.join("reviews")] {
            std::fs::create_dir_all(d).unwrap();
        }
        std::fs::write(repo.join("src/capture.rs"), "fn capture_url() {}\n").unwrap();
        std::fs::write(repo.join("spec/CORE.md"), "**CAP-5 (v0) Capture files are immutable.**\n").unwrap();
        let mut w = W { t, repo, lib, project: String::new() };
        let (out, err, code) = w.at(&w.repo, &["project", "start", "--json"]);
        assert_eq!(code, 0, "{out}{err}");
        w.project = serde_json::from_str::<serde_json::Value>(&out).unwrap()["id"].as_str().unwrap().into();
        w
    }
    fn at(&self, folder: &Path, args: &[&str]) -> (String, String, i32) {
        let o = Command::new(env!("CARGO_BIN_EXE_delphi"))
            .args(args)
            .arg("--library").arg(&self.lib)
            .arg("--home").arg(self.t.path().join("home"))
            .arg("--repo").arg(folder)
            .env("HOME", self.t.path().join("home"))
            .current_dir(folder)
            .output()
            .unwrap();
        (String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned(), o.status.code().unwrap_or(-1))
    }
    fn review(&self, folder: &Path, name: &str, head: &str, words: &str) {
        std::fs::create_dir_all(folder.join("reviews")).unwrap();
        std::fs::write(folder.join(format!("reviews/{name}.md")), format!("---\nkind: code-review\n{head}---\n{words}\n")).unwrap();
    }
    fn record(&self, folder: &Path, args: &[&str]) -> PathBuf {
        let (out, err, code) = self.at(folder, &[&["recall", "record"], args].concat());
        assert_eq!(code, 0, "{out}{err}");
        self.lib.join(out.lines().next().unwrap())
    }
    fn check(&self, folder: &Path) -> (String, i32) {
        let (out, _, code) = self.at(folder, &["recall", "check"]);
        assert!(!["state: retired", "retire it", "remove", "gone", "by hand"].iter().any(|w| out.contains(w)), "advice that can lose a lesson: {out}");
        (out, code)
    }
    fn git(&self, folder: &Path, args: &[&str]) -> String {
        let o = Command::new("git").args(["-c", "user.name=T", "-c", "user.email=t@example.org", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"]).args(args).current_dir(folder).output().unwrap();
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).trim().into()
    }
    fn run_printed(&self, out: &str) {
        let line = out.lines().find_map(|l| l.strip_prefix("  again: ")).expect("a command");
        let bin = Path::new(env!("CARGO_BIN_EXE_delphi")).parent().unwrap();
        let o = Command::new("/bin/sh").args(["-c", line]).current_dir("/").env("HOME", self.t.path().join("home")).env("PATH", format!("{}:/usr/bin:/bin", bin.display())).output().unwrap();
        assert!(o.status.success(), "{line}: {}", String::from_utf8_lossy(&o.stdout));
    }
}

fn edit(path: &Path, from: &str, to: &str) {
    let text = std::fs::read_to_string(path).unwrap();
    assert!(text.contains(from), "{text}");
    std::fs::write(path, text.replace(from, to)).unwrap();
}

fn old(path: &Path) {
    let text = std::fs::read_to_string(path).unwrap();
    let day = text.lines().find(|l| l.starts_with("review_after: ")).unwrap().to_string();
    edit(path, &day, "review_after: 2020-01-01");
}

fn lessons(w: &W) -> usize {
    std::fs::read_dir(w.lib.join(format!("projects/{}/lessons", w.project))).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "md")).count()
}

/// Recording the same finding and cue writes the same file. Where a command cannot keep the whole of it, the file is named and nothing more.
#[test]
fn lib_15_a_lesson_whose_paths_or_commit_changed_is_named_with_what_changed_and_no_command() {
    let w = W::new();
    w.git(&w.repo, &["init", "-q", "-b", "main"]);
    for (name, head) in [("lost", "paths: [src/capture.rs]\n"), ("came", ""), ("commit", "")] {
        w.review(&w.repo, name, head, "Words.");
    }
    w.git(&w.repo, &["add", "-A", "-f"]);
    w.git(&w.repo, &["commit", "-qm", "one"]);
    let from = format!("git:{}:reviews/commit.md", w.git(&w.repo, &["rev-parse", "HEAD"]));
    let lost = w.record(&w.repo, &["--from", "reviews/lost.md", "--cue", "lost"]);
    let came = w.record(&w.repo, &["--from", "reviews/came.md", "--cue", "came", "--path", "src/later.rs"]);
    let commit = w.record(&w.repo, &["--from", &from, "--cue", "commit"]);
    w.review(&w.repo, "lost", "", "Words.");
    old(&came);
    std::fs::write(w.repo.join("src/later.rs"), "x\n").unwrap();
    w.review(&w.repo, "commit", "", "The opposite.");
    let (out, code) = w.check(&w.repo);
    assert_eq!((code, out.contains("again: ")), (1, false), "{out}");
    let at = |rel: &str| w.repo.canonicalize().unwrap().join(rel).display().to_string();
    for (file, cue, why) in [
        (&lost, "lost", format!("`{}` has changed from what the lesson was recorded from", at("reviews/lost.md"))),
        (&came, "came", "its review date 2020-01-01 is past".into()),
        (&commit, "commit", format!("`{}` differs from the commit the lesson names", at("reviews/commit.md"))),
    ] {
        assert!(out.contains(&format!("{} \"{cue}\": no longer holds: {why}\n", file.display())), "{cue}: {out}");
    }
    assert_eq!(lessons(&w), 3);
}

/// Outside a project too: a finding that lost its paths.
#[test]
fn lib_15_an_unfiled_lesson_whose_finding_lost_its_paths_gets_no_advice() {
    let w = W::new();
    let outside = w.t.path().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    let finding = w.lib.join("projects/unfiled/findings/f.md");
    std::fs::write(w.lib.join("projects/unfiled/findings/other.md"), "x\n").unwrap();
    std::fs::write(&finding, "---\nkind: finding\npaths: [projects/unfiled/findings/other.md]\n---\nWords.\n").unwrap();
    w.record(&outside, &["--from", "projects/unfiled/findings/f.md", "--cue", "Keep the query"]);
    std::fs::write(&finding, "---\nkind: finding\n---\nWords.\n").unwrap();
    let (out, code) = w.check(&outside);
    assert!(code == 1 && out.contains("findings/f.md` has changed from what the lesson was recorded from") && !out.contains("again: "), "{out}");
}

/// A day is a day of the calendar, or it counts as missing.
#[test]
fn lib_15_a_review_date_that_is_no_day_counts_as_missing_and_says_so() {
    let w = W::new();
    w.review(&w.repo, "r", "", "Words.");
    let file = w.record(&w.repo, &["--from", "reviews/r.md", "--cue", "Keep the query"]);
    let whole = std::fs::read_to_string(&file).unwrap();
    let day = whole.lines().find(|l| l.starts_with("review_after: ")).unwrap();
    for bad in ["soon", "2999-02-30", "9999", "2999-1-1"] {
        std::fs::write(&file, whole.replace(day, &format!("review_after: {bad}"))).unwrap();
        let (out, code) = w.check(&w.repo);
        assert!(code == 1 && out.contains(&format!("its review date `{bad}` is no day written YYYY-MM-DD, so it counts as missing")), "{out}");
    }
    w.run_printed(&w.check(&w.repo).0);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), whole);
}

/// What a person wrote into the lesson is nowhere else, so nothing that writes over it is offered.
#[test]
fn lib_15_a_lesson_with_anything_added_by_hand_gets_no_command() {
    let w = W::new();
    w.review(&w.repo, "r", "", "Words.");
    let file = w.record(&w.repo, &["--from", "reviews/r.md", "--cue", "Keep the query"]);
    old(&file);
    let whole = std::fs::read_to_string(&file).unwrap();
    assert!(w.check(&w.repo).0.contains("  again: "), "as recorded it gets one");
    for (from, to) in [
        ("rules: []", "rules: [CAP-5]"),
        ("rules: []", "rules: []\nnote: \"told to me by Maya\""),
        ("rules: []", "rules: []\n# told to me by Maya"),
        ("roles: []", "roles: []\nroles: [scout]\nroles: []"),
        ("reviews/r.md\"\nrules", "reviews/r.md\"\n  # by Maya\nrules"),
        ("Keep the query\n", "Keep the query\nTold to me by Maya.\n"),
        ("state: active", "state: Retired"),
        ("review_after: 2020-01-01", "review_after: 2020-01-01 # after the release, says Maya"),
        ("\"\nrule_hashes", "\" # by Maya\nrule_hashes"),
    ] {
        edit(&file, from, to);
        let (out, code) = w.check(&w.repo);
        assert!(code == 1 && !out.contains("again: "), "{to}: {out}");
        std::fs::write(&file, &whole).unwrap();
    }
}

/// The rule a review named in its words, taken out of the spec: there is nothing to read first.
#[test]
fn lib_15_a_rule_no_longer_in_the_spec_is_said_to_be_missing_and_not_to_be_read() {
    let w = W::new();
    w.review(&w.repo, "r", "", "It bears on CAP-5.");
    w.record(&w.repo, &["--from", "reviews/r.md", "--cue", "Keep the query"]);
    std::fs::write(w.repo.join("spec/CORE.md"), "**CAP-6 (v0) New.**\n").unwrap();
    let (out, _) = w.check(&w.repo);
    let spec = w.repo.canonicalize().unwrap().join("spec/CORE.md");
    assert!(out.contains(&format!("rule `CAP-5` is not found in `{}`", spec.display())) && !out.contains("  read "), "{out}");
}

/// A second worktree of the project: a lesson just recorded there from a file on its branch.
#[test]
fn lib_14_a_lesson_recorded_in_a_second_worktree_holds_from_every_folder_of_the_project() {
    let w = W::new();
    w.git(&w.repo, &["init", "-q", "-b", "main"]);
    w.git(&w.repo, &["add", "-A", "-f"]);
    w.git(&w.repo, &["commit", "-qm", "one"]);
    let tree = w.t.path().join("tree");
    w.git(&w.repo, &["worktree", "add", "-q", "-b", "work", tree.to_str().unwrap()]);
    w.review(&tree, "r", "", "Words.");
    w.record(&tree, &["--from", "reviews/r.md", "--cue", "Keep the query"]);
    std::fs::write(tree.join("task.md"), "Anything.\n").unwrap();
    for folder in [&tree, &w.repo] {
        let (out, code) = w.check(folder);
        assert_eq!(code, 0, "{}: {out}", folder.display());
        let (brief, err, _) = w.at(folder, &["recall", "brief", "--role", "scout", "--task-file", tree.join("task.md").to_str().unwrap(), "--path", "reviews/r.md"]);
        assert!(brief.contains("Keep the query") && !err.contains("stale"), "{brief}{err}");
    }
    // Only when no folder has it is it missing, and each one looked in is named.
    std::fs::remove_file(tree.join("reviews/r.md")).unwrap();
    let (out, code) = w.check(&tree);
    let real = |p: &Path| p.canonicalize().unwrap().display().to_string();
    assert!(code == 1 && out.contains("`reviews/r.md` is no file in the library") && out.contains(&real(&tree)) && out.contains(&real(&w.repo)), "{out}");
}

/// A listed folder that is not here now is said to be so: its files may be sound.
#[test]
fn lib_14_a_project_folder_that_is_not_here_is_named() {
    let w = W::new();
    let b = w.t.path().join("b");
    std::fs::create_dir_all(&b).unwrap();
    assert_eq!(w.at(&b, &["project", "start"]).2, 0);
    w.review(&w.repo, "r", "", "Words.");
    w.record(&w.repo, &["--from", "reviews/r.md", "--cue", "Keep the query"]);
    std::fs::rename(&w.repo, w.t.path().join("unplugged")).unwrap();
    let (out, code) = w.check(&b);
    assert!(code == 1 && out.contains("/project` cannot be found now") && !out.contains("again: "), "{out}");
}

/// The same file differs in the two worktrees. The words say what to read; whoever stands in the second reads the second's.
#[test]
fn lib_14_the_folder_in_use_is_looked_in_first() {
    let w = W::new();
    w.review(&w.repo, "r", "", "Words.");
    w.git(&w.repo, &["init", "-q", "-b", "main"]);
    w.git(&w.repo, &["add", "-A", "-f"]);
    w.git(&w.repo, &["commit", "-qm", "one"]);
    let tree = w.t.path().join("tree");
    w.git(&w.repo, &["worktree", "add", "-q", "-b", "work", tree.to_str().unwrap()]);
    w.review(&tree, "r", "", "Words, and more of them.");
    w.record(&tree, &["--from", "reviews/r.md", "--cue", "Keep the query"]);
    let (out, code) = w.check(&tree);
    let folder = w.repo.canonicalize().unwrap();
    assert!(code == 0 || out.lines().any(|l| l.starts_with("  read ") && l.contains(folder.to_str().unwrap())), "it does not say whose `reviews/r.md`: {out}");
}

/// From project B, a lesson of project A: the file to read is A's, and B has one of the same name.
#[test]
fn lib_15_what_to_read_is_named_by_its_full_path() {
    let w = W::new();
    let b = w.t.path().join("b");
    std::fs::create_dir_all(&b).unwrap();
    assert_eq!(w.at(&b, &["project", "start"]).2, 0);
    w.review(&w.repo, "r", "", "Words.");
    w.record(&w.repo, &["--from", "reviews/r.md", "--cue", "Keep the query"]);
    w.review(&w.repo, "r", "", "The opposite.");
    w.review(&b, "r", "", "Something else.");
    let (out, _) = w.check(&b);
    let folder = w.repo.canonicalize().unwrap();
    assert!(out.lines().any(|l| l.starts_with("  read ") && l.contains(folder.to_str().unwrap())), "{out}");
}

#[test]
fn lib_15_a_missing_file_is_called_missing_whatever_its_name() {
    let w = W::new();
    w.review(&w.repo, "cannot-parse", "", "Words.");
    w.record(&w.repo, &["--from", "reviews/cannot-parse.md", "--cue", "Keep the query"]);
    std::fs::remove_file(w.repo.join("reviews/cannot-parse.md")).unwrap();
    let (out, _) = w.check(&w.repo);
    assert!(out.contains("`reviews/cannot-parse.md` is no file in the library"), "{out}");
}

#[test]
fn lib_15_a_lesson_that_cannot_be_opened_is_said_to_be_so() {
    use std::os::unix::fs::PermissionsExt;
    let w = W::new();
    w.review(&w.repo, "r", "", "Words.");
    let file = w.record(&w.repo, &["--from", "reviews/r.md", "--cue", "Keep the query"]);
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
    let (out, _) = w.check(&w.repo);
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert!(out.contains(&format!("{}: no longer holds: the file cannot be read: ", file.display())), "{out}");
}

/// Odd words in a cue and a folder reach the shell whole.
#[test]
fn lib_15_odd_words_go_through_the_shell_whole() {
    let w = W::new();
    w.review(&w.repo, "a $(touch x) `b` é", "", "Words.");
    let file = w.record(&w.repo, &["--from", "reviews/a $(touch x) `b` é.md", "--cue", "--json isn't $HOME `x` \"q\" \\ é"]);
    let before = std::fs::read_to_string(&file).unwrap();
    old(&file);
    let (out, _) = w.check(&w.repo);
    w.run_printed(&out);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
}

/// What a lesson supersedes stays, and lines may end in CRLF.
#[test]
fn lib_15_supersedes_stays_and_crlf_is_read() {
    let w = W::new();
    w.review(&w.repo, "r", "", "Words.");
    let file = w.record(&w.repo, &["--from", "reviews/r.md", "--cue", "Keep the query"]);
    edit(&file, "supersedes: []", "supersedes: [abc]");
    edit(&file, "\n", "\r\n");
    let (out, code) = w.check(&w.repo);
    assert_eq!(code, 0, "{out}");
    old(&file);
    let (out, _) = w.check(&w.repo);
    w.run_printed(&out);
    assert!(std::fs::read_to_string(&file).unwrap().contains("supersedes:\n  - \"abc\""));
}

/// A file that no folder has is what is said to be missing, before anything about which folder has the rest.
#[test]
fn lib_15_a_file_missing_from_every_folder_is_named_before_a_split() {
    let w = W::new();
    let b = w.t.path().join("b");
    std::fs::create_dir_all(b.join("src")).unwrap();
    w.git(&w.repo, &["init", "-q", "-b", "main"]);
    w.git(&w.repo, &["add", "-A", "-f"]);
    w.git(&w.repo, &["commit", "-qm", "one"]);
    std::fs::remove_dir_all(&b).unwrap();
    w.git(&w.repo, &["worktree", "add", "-q", b.to_str().unwrap(), "-b", "b"]);
    assert_eq!(w.at(&b, &["project", "start"]).2, 0);
    w.review(&b, "r", "", "Words.");
    std::fs::write(b.join("src/two.rs"), "x\n").unwrap();
    w.record(&b, &["--from", "reviews/r.md", "--cue", "Keep the query", "--path", "src/two.rs"]);
    std::fs::rename(b.join("src/two.rs"), w.repo.join("src/two.rs")).unwrap();
    let (out, code) = w.check(&w.repo);
    assert!(code == 1 && out.contains("no one folder has every file it points to"), "{out}");
    std::fs::remove_file(w.repo.join("src/two.rs")).unwrap();
    let (out, code) = w.check(&w.repo);
    assert!(code == 1 && out.contains("`src/two.rs` is no file in the library") && !out.contains("no one folder"), "{out}");
}

/// What the lesson will rest on is what is to be read, also a rule the review names only now.
#[test]
fn lib_15_what_to_read_first_names_a_rule_the_changed_review_brings() {
    let w = W::new();
    w.review(&w.repo, "r", "", "Words.");
    w.record(&w.repo, &["--from", "reviews/r.md", "--cue", "Keep the query"]);
    w.review(&w.repo, "r", "", "Words on CAP-5.");
    let (out, _) = w.check(&w.repo);
    assert!(out.lines().any(|l| l.starts_with("  read ") && l.contains("CAP-5 in `") && l.contains("spec/CORE.md`")), "{out}");
    w.run_printed(&out);
}

/// Lines of a second file, and a file by its commit, are recorded again as they were.
#[test]
fn lib_15_a_lesson_that_points_to_lines_or_a_commit_gets_its_command() {
    let w = W::new();
    w.git(&w.repo, &["init", "-q", "-b", "main"]);
    w.review(&w.repo, "r", "", "Words.");
    w.git(&w.repo, &["add", "-A", "-f"]);
    w.git(&w.repo, &["commit", "-qm", "one"]);
    let at = format!("git:{}:src/capture.rs", w.git(&w.repo, &["rev-parse", "HEAD"]));
    let file = w.record(&w.repo, &["--from", "reviews/r.md", "--cue", "Keep the query", "--path", "src/capture.rs#L1-L1", "--path", &at]);
    let whole = std::fs::read_to_string(&file).unwrap();
    old(&file);
    w.run_printed(&w.check(&w.repo).0);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), whole);
}

/// A brief sends to `recall check` for the command: any form of it here could write over what the lesson holds.
#[test]
fn lib_14_the_brief_prints_no_command_that_could_write_over_a_lesson() {
    let w = W::new();
    w.review(&w.repo, "r", "", "Words.");
    let file = w.record(&w.repo, &["--from", "reviews/r.md", "--cue", "Keep the query", "--role", "scout", "--everywhere"]);
    old(&file);
    std::fs::write(w.repo.join("task.md"), "Anything.\n").unwrap();
    let brief = || w.at(&w.repo, &["recall", "brief", "--role", "scout", "--task-file", w.repo.join("task.md").to_str().unwrap()]).1;
    let err = brief();
    assert!(err.contains("1 skipped as stale") && err.contains("`delphi recall check` names each stale lesson and what changed, and prints the command that records one again where there is one"), "{err}");
    assert!(!err.contains("recall record"), "{err}");
    // The command it sends to keeps the role and the reach.
    w.run_printed(&w.check(&w.repo).0);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("reach: everywhere") && text.contains("scout") && !brief().contains("stale"), "{text}");
}

/// Two worktrees, a changed file and a past date: the change is said, and the files named are those the command records.
#[test]
fn lib_15_the_change_is_said_before_the_date_and_the_files_named_are_those_recorded() {
    let w = W::new();
    w.review(&w.repo, "r", "", "It bears on CAP-5.");
    w.git(&w.repo, &["init", "-q", "-b", "main"]);
    w.git(&w.repo, &["add", "-A", "-f"]);
    w.git(&w.repo, &["commit", "-qm", "one"]);
    let tree = w.t.path().join("tree");
    w.git(&w.repo, &["worktree", "add", "-q", "-b", "work", tree.to_str().unwrap()]);
    let file = w.record(&w.repo, &["--from", "reviews/r.md", "--cue", "Keep the query"]);
    old(&file);
    w.review(&tree, "r", "", "The opposite, by CAP-5.");
    for (folder, why) in [(&tree, "has changed from"), (&w.repo, "its review date 2020-01-01 is past")] {
        let real = folder.canonicalize().unwrap();
        let (out, code) = w.check(folder);
        assert!(code == 1 && out.contains(why), "{out}");
        let read = out.lines().find(|l| l.starts_with("  read ")).unwrap();
        assert!(read.contains(real.join("reviews/r.md").to_str().unwrap()) && read.contains("CAP-5 in") && read.contains(real.join("spec/CORE.md").to_str().unwrap()), "{read}");
        assert!(out.contains(&format!("--repo '{}'", real.display())), "{out}");
    }
    w.run_printed(&w.check(&tree).0);
    assert_eq!((w.check(&tree).1, lessons(&w)), (0, 1));
}
