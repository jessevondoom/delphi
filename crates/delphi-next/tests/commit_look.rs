//! `check change --staged`, `--hook` and the git hook `commit-msg` (CHK-21), in throwaway repositories with real commits.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SPEC: &str = "# Core\n\n## 1. Parts (PART)\n\n**PART-1 (v0) One.** A gate opens.\n\n**PART-2 (v0) Two.** A lamp. (not built)\n";
const CODES: [&str; 4] = ["stray", "link", "no-rule", "no-kind"];
const SCISSORS: &str = "# ------------------------ >8 ------------------------";

/// A repository with the hook in place, a library, and a folder that holds the program `delphi`.
struct Repo {
    t: tempfile::TempDir,
    path: String,
}

impl Repo {
    /// One commit with these files, made without the hook.
    fn new(files: &[(&str, &str)]) -> Repo {
        let r = Repo::bare();
        for (p, text) in files {
            r.write(p, text);
        }
        r.write("start.md", "start\n");
        assert!(r.commit("start", &["--no-verify"]).status.success());
        r
    }

    /// With no commit yet.
    fn bare() -> Repo {
        let t = tempfile::tempdir().unwrap();
        for d in ["r", "bin", "home/library"] {
            std::fs::create_dir_all(t.path().join(d)).unwrap();
        }
        std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_delphi"), t.path().join("bin/delphi")).unwrap();
        let path = format!("{}:/usr/bin:/bin", t.path().join("bin").display());
        let r = Repo { t, path };
        r.git(&["init", "-q", "-b", "main"]);
        for (k, v) in [("user.name", "t"), ("user.email", "t@example.org"), ("commit.gpgsign", "false")] {
            r.git(&["config", k, v]);
        }
        // As its own `next:` line says to put it there.
        let o = r.delphi(&["--hook"]);
        let hook = r.dir().join(".git/hooks/commit-msg");
        std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
        std::fs::write(&hook, &o.stdout).unwrap();
        executable(&hook);
        r
    }

    fn dir(&self) -> PathBuf {
        self.t.path().join("r")
    }

    fn log(&self) -> PathBuf {
        self.t.path().join("home/library/.local/commit-looks.txt")
    }

    fn command(&self, program: &str) -> Command {
        let mut c = Command::new(program);
        for (k, _) in std::env::vars().filter(|(k, _)| k.starts_with("GIT_")) {
            c.env_remove(k);
        }
        c.current_dir(self.dir()).env("PATH", &self.path).env("HOME", self.t.path().join("home")).env("DELPHI_NEXT_HOME", self.t.path().join("home")).env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_EDITOR", "true");
        c
    }

    fn git(&self, args: &[&str]) -> String {
        let o = self.command("git").args(args).output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", said(&o));
        String::from_utf8_lossy(&o.stdout).into_owned()
    }

    fn delphi(&self, args: &[&str]) -> Output {
        self.command(env!("CARGO_BIN_EXE_delphi")).args(["check", "change"]).args(args).output().unwrap()
    }

    fn write(&self, path: &str, text: &str) {
        let p = self.dir().join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    fn commit(&self, message: &str, more: &[&str]) -> Output {
        self.git(&["add", "-A"]);
        self.command("git").args(["commit", "-qm", message]).args(more).output().unwrap()
    }

    fn commits(&self) -> usize {
        self.command("git").args(["rev-list", "--count", "HEAD"]).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().parse().unwrap_or(0)).unwrap()
    }

    /// The commit is stopped for this one code, says how to go past the look, and is made that way.
    fn stops(&self, code: &str, message: &str) -> String {
        let before = self.commits();
        let out = self.commit(message, &[]);
        let text = said(&out);
        let failed: Vec<&str> = text.lines().filter(|l| l.contains(" CHK-21 failed: ")).collect();
        assert!(!out.status.success() && self.commits() == before, "{code} did not stop: {text}");
        assert!(!failed.is_empty() && failed.iter().all(|l| l.contains(&format!(" CHK-21 failed: {code}: ")) && l.contains("; next: ")), "{code}: {text}");
        assert!(text.contains("`git commit --no-verify` makes this commit without the look and needs no permission"), "{text}");
        text
    }

    /// The commit is made and nothing is said.
    fn passes(&self, message: &str) {
        let before = self.commits();
        let out = self.commit(message, &[]);
        assert!(out.status.success() && self.commits() == before + 1 && said(&out).is_empty(), "`{message}`: {}", said(&out));
    }
}

fn said(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

fn executable(p: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// The first test in the register (MEAS-4): twelve planted faults, three for each code. Check 1.
#[test]
fn chk_21_each_code_is_reached_by_its_own_fault_and_no_verify_makes_the_commit() {
    type Fault = (&'static str, &'static str, fn(&Repo));
    let faults: [Fault; 12] = [
        ("stray", "tools", |r| r.write("app/node_modules/x/index.md", "x\n")),
        ("stray", "build\n\nRule: PART-1", |r| {
            r.write("app/Cargo.toml", "[package]\n");
            r.write("app/target/debug/x", "x\n");
        }),
        ("stray", "large\n\nRule: PART-1", |r| {
            let f = std::fs::File::create(r.dir().join("film.bin")).unwrap();
            f.set_len(50_000_001).unwrap();
        }),
        ("link", "a page", |r| r.write("docs/a.md", "See [b](b.md).\n")),
        ("link", "taken away", |r| std::fs::remove_file(r.dir().join("docs/target.md")).unwrap()),
        ("link", "moved", |r| {
            r.write("other/place/page.md", "Words.\n\nSee [there](target.md).\n");
            std::fs::remove_file(r.dir().join("docs/page.md")).unwrap();
        }),
        ("no-rule", "code", |r| r.write("a.sh", "echo\n")),
        ("no-rule", "code\n\nRule: the first one", |r| r.write("a.sh", "echo\n")),
        ("no-rule", "code\n\nRule: none:", |r| r.write("lib/a.rs", "fn a() {}\n")),
        ("no-kind", "spec", |r| r.write("spec/CORE.md", &SPEC.replace("gate", "door"))),
        ("no-kind", "spec\n\nSpec-Change: small", |r| r.write("spec/CORE.md", &(SPEC.to_string() + "\n**PART-3 (v0) Three.** A bell.\n"))),
        ("no-kind", "spec", |r| r.write("spec/CORE.md", &SPEC.replace("(not built)", "(guidance)"))),
    ];
    assert!(CODES.iter().all(|c| faults.iter().filter(|f| f.0 == *c).count() == 3));
    for (code, message, plant) in faults {
        let r = Repo::new(&[("spec/CORE.md", SPEC), ("docs/target.md", "t\n"), ("docs/page.md", "Words.\n\nSee [there](target.md).\n")]);
        plant(&r);
        let before = r.commits();
        r.stops(code, message);
        let line = std::fs::read_to_string(r.log()).unwrap();
        let fields: Vec<&str> = line.trim_end().split(" | ").collect();
        assert!(line.lines().count() == 1 && fields.len() == 3 && fields[0].len() == 10 && fields[1] == "r" && fields[2] == code, "the log: {line}");
        assert!(r.commit(message, &["--no-verify"]).status.success() && r.commits() == before + 1);
    }
}

/// Each next step names whom to ask; several faults make one stop and one line in the log.
#[test]
fn chk_21_a_stop_names_place_next_step_and_whom_to_ask() {
    let r = Repo::new(&[("spec/CORE.md", SPEC)]);
    r.write("spec/CORE.md", &SPEC.replace("gate", "door"));
    r.write("a.sh", "echo\n");
    r.write("b.md", "One.\n\n[x](gone.md)\n");
    let text = said(&r.commit("work", &[]));
    assert!(text.contains("b.md:3: CHK-21 failed: link: `gone.md`"), "{text}");
    assert!(text.lines().any(|l| l.contains("failed: no-kind") && l.ends_with("ask the architect")), "{text}");
    assert_eq!(text.lines().filter(|l| l.ends_with("ask the builder")).count(), 2, "{text}");
    let log = std::fs::read_to_string(r.log()).unwrap();
    assert!(log.ends_with(" | r | link, no-rule, no-kind\n") && log.lines().count() == 1, "{log}");
}

/// Check 2.
#[test]
fn chk_21_a_fault_that_was_there_before_is_not_named() {
    let page = "[old](gone.md)\n";
    let r = Repo::new(&[("a.md", page), ("node_modules/x.js", "x\n"), ("deep/b.md", "[old](../nowhere/b.md)\n")]);
    r.write("a.md", &format!("More.\n\n{page}"));
    r.write("node_modules/y.js", "y\n");
    r.passes("more in a page and in a folder that was there");
    // A page that moves with its broken link, and one whose broken link stays broken while other things go.
    std::fs::create_dir_all(r.dir().join("far")).unwrap();
    r.git(&["mv", "deep/b.md", "far/b.md"]);
    r.git(&["rm", "-q", "start.md"]);
    r.passes("moved");
    // The same broken link once more is new.
    r.write("a.md", &format!("More.\n\n{page}\n{page}"));
    r.stops("link", "again");
}

/// Check 3.
#[test]
fn chk_21_it_reads_what_git_holds_and_not_the_folder() {
    let r = Repo::new(&[("b.md", "b\n")]);
    r.write("a.md", "[x](gone.md)\n");
    r.git(&["add", "a.md"]);
    r.write("a.md", "mended\n");
    let commit = |args: &[&str]| r.command("git").arg("commit").args(args).output().unwrap();
    let out = commit(&["-qm", "staged"]);
    assert!(!out.status.success() && said(&out).contains("failed: link: "), "{}", said(&out));
    // `git commit <file>` takes the file as it stands in the folder, by an index of its own.
    let out = commit(&["-qm", "by name", "a.md"]);
    assert!(out.status.success(), "{}", said(&out));
    r.write("b.md", "[x](gone.md)\n");
    let out = commit(&["-qm", "by name", "b.md"]);
    assert!(!out.status.success() && said(&out).contains("b.md:1: CHK-21 failed: link: "), "{}", said(&out));
    // A file that is only announced, or not added, is not in the commit: a link to it stops, and says why.
    r.git(&["checkout", "-q", "b.md"]);
    r.write("new.md", "new\n");
    r.git(&["add", "-N", "new.md"]);
    r.write("c.md", "[x](new.md)\n");
    r.git(&["add", "c.md"]);
    let out = commit(&["-qm", "to a file not added"]);
    assert!(said(&out).contains("it stands in the folder and is not in this commit"), "{}", said(&out));
    // In a worktree, and with `--amend`, which sees only what is added.
    r.git(&["reset", "-q"]);
    r.git(&["worktree", "add", "-q", "../w"]);
    let w = r.t.path().join("w");
    std::fs::write(w.join("z.md"), "[x](gone.md)\n").unwrap();
    r.git(&["-C", w.to_str().unwrap(), "add", "z.md"]);
    let out = r.command("git").current_dir(&w).args(["commit", "-qm", "in a worktree"]).output().unwrap();
    assert!(!out.status.success() && said(&out).contains("z.md:1: CHK-21 failed: link: "), "{}", said(&out));
    let out = r.command("git").current_dir(&w).args(["commit", "-q", "--no-verify", "-m", "past it"]).output().unwrap();
    assert!(out.status.success());
    let out = r.command("git").current_dir(&w).args(["commit", "-q", "--amend", "-m", "other words"]).output().unwrap();
    assert!(out.status.success() && said(&out).is_empty(), "{}", said(&out));
}

/// Check 4.
#[test]
fn chk_21_without_a_delphi_that_can_look_the_commit_is_made_and_one_line_says_why() {
    let r = Repo::new(&[("spec/CORE.md", SPEC)]);
    let program = r.t.path().join("bin/delphi");
    let made = |name: &str, why: &str| {
        r.write(&format!("{name}.sh"), "echo\n");
        let before = r.commits();
        let begun = std::time::Instant::now();
        let out = r.commit(name, &[]);
        let text = said(&out);
        assert!(out.status.success() && r.commits() == before + 1, "{name}: {text}");
        assert!(text.lines().count() == 1 && text.starts_with("delphi: this commit was not looked at: ") && text.contains(why), "{name}: {text}");
        begun.elapsed()
    };
    let fake = |body: &str| {
        let _ = std::fs::remove_file(&program);
        std::fs::write(&program, format!("#!/bin/sh\n{body}\n")).unwrap();
        executable(&program);
    };
    fake("echo 'a.md:1: CHK-17 failed: no-rule: words'; echo 'verdict: failed: 1 failed'; exit 1");
    made("old", "it may be older than this hook");
    fake("echo 'verdict: error: unknown option --staged'; exit 2");
    made("error", "exit 2 (error: unknown option --staged)");
    fake("exec sleep 60");
    let took = made("slow", "delphi took longer than 10 seconds");
    assert!((10..30).contains(&took.as_secs()), "{took:?}");
    std::fs::remove_file(&program).unwrap();
    made("none", "delphi was not found on PATH");
    assert!(!r.log().exists(), "the hook itself writes no line");
    // An error that Delphi itself can report is in the log, with no name and no text.
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_delphi"), &program).unwrap();
    r.write("spec/change.toml", "documents = 1\n");
    r.commit("a list that cannot be read", &["--no-verify"]);
    made("unread", "exit 2 (error: this commit was not looked at: ");
    let log = std::fs::read_to_string(r.log()).unwrap();
    assert!(log.ends_with(" | r | the project's list of documents could not be read\n") && log.lines().count() == 1, "{log}");
}

/// Check 5, and what is said when there is no message.
#[test]
fn chk_21_without_a_spec_only_stray_and_link_and_without_a_message_two_are_named() {
    let r = Repo::new(&[]);
    r.write("a.sh", "echo\n");
    r.passes("code, and no spec");
    r.write("b.sh", "echo\n");
    r.write("c.md", "[x](gone.md)\n");
    r.stops("link", "code and a link");
    let r = Repo::new(&[("spec/CORE.md", SPEC)]);
    r.write("a.sh", "echo\n");
    r.git(&["add", "-A"]);
    let o = r.delphi(&["--staged"]);
    assert!(o.status.success() && said(&o).contains("not looked at: no-rule and no-kind, since no message was given"), "{}", said(&o));
    r.write("m", "work\n");
    let o = r.delphi(&["--staged", "--message", "m"]);
    assert!(o.status.code() == Some(1) && said(&o).contains("a.sh:1: CHK-21 failed: no-rule: "), "{}", said(&o));
    // Documents are taken from the last commit, and a commit that names its rule passes.
    r.write("spec/change.toml", "documents = [\"plan/\"]\n");
    r.passes("the list\n\nRule: none: a list");
    r.write("plan/count.py", "x\n");
    r.write("spec/CORE.md", &SPEC.replace(" (not built)", ""));
    r.passes("a document, and a mark");
}

/// Check 6.
#[test]
fn chk_21_hook_prints_and_writes_nothing() {
    let r = Repo::new(&[]);
    let hook = r.dir().join(".git/hooks/commit-msg");
    std::fs::remove_file(&hook).unwrap();
    let files = || {
        let mut all: Vec<String> = walkdir::WalkDir::new(r.t.path()).into_iter().flatten().map(|e| format!("{} {}", e.path().display(), e.metadata().unwrap().len())).collect();
        all.sort();
        all
    };
    let before = files();
    let o = r.delphi(&["--hook"]);
    assert_eq!(before, files());
    assert!(o.status.success());
    let kept = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/hooks/commit-msg")).unwrap();
    assert_eq!(o.stdout, kept, "what it prints is the hook and nothing else");
    let words = String::from_utf8_lossy(&o.stderr).into_owned();
    let to = hook.canonicalize().unwrap_or(r.dir().canonicalize().unwrap().join(".git/hooks/commit-msg"));
    assert!(words.contains(&format!("> '{}' && chmod +x", to.display())) && words.contains(&format!("to take it out again, `rm '{}'`", to.display())), "{words}");
    // Where the user keeps hooks in a folder of their own, that one is named.
    r.git(&["config", "core.hooksPath", "own-hooks"]);
    assert!(String::from_utf8_lossy(&r.delphi(&["--hook"]).stderr).contains("own-hooks/commit-msg"));
}

/// Check 7.
#[test]
fn chk_21_a_log_that_cannot_be_written_changes_nothing() {
    let r = Repo::new(&[]);
    r.write("home-of-no-library", "x");
    r.write("a.md", "[x](gone.md)\n");
    r.git(&["add", "-A"]);
    let with = r.delphi(&["--staged"]);
    std::fs::remove_file(r.log()).unwrap();
    std::fs::create_dir(r.log()).unwrap();
    let without = r.delphi(&["--staged"]);
    let last = |o: &Output| said(o).lines().filter(|l| l.starts_with("verdict: ")).map(String::from).collect::<Vec<_>>();
    assert!(with.status.code() == Some(1) && without.status.code() == Some(1) && last(&with) == last(&without), "{}{}", said(&with), said(&without));
    r.stops("link", "with the hook");
    // With no library at all none is made for it.
    std::fs::remove_dir_all(r.t.path().join("home/library")).unwrap();
    r.stops("link", "and with no library");
    assert!(!r.t.path().join("home/library").exists());
}

/// Check 8, and folders that only look like one that a tool fills.
#[test]
fn chk_21_a_first_commit_with_node_modules_stops() {
    let r = Repo::bare();
    r.write("node_modules/x/a.js", "x\n");
    r.write("node_modules/y/node_modules/z.js", "x\n");
    r.write("README.md", "[here](src)\n");
    r.write("src/a.js", "x\n");
    let text = r.stops("stray", "first");
    assert!(text.contains("node_modules:1: CHK-21 failed: stray: the commit adds 2 files") && text.contains("git rm -r --cached -- 'node_modules'"), "{text}");
    r.write(".gitignore", "node_modules\n");
    r.git(&["rm", "-rq", "--cached", "node_modules"]);
    r.write("target/notes.md", "a target with no Cargo.toml beside it\n");
    r.passes("first, mended");
}

/// Check 9.
#[test]
fn chk_21_which_links_lead_somewhere() {
    let r = Repo::new(&[("docs/a b.md", "a\n"), ("docs/README.md", "x\n")]);
    std::os::unix::fs::symlink("docs", r.dir().join("d")).unwrap();
    r.write("README.md", "# Setup\n\n[a](README.md#setup) [b](docs) [c](docs/) [d](https://example.org/x.md) [e](docs/a%20b.md) [f](./docs/../docs/README.md?plain=1) [g](d/README.md) `[h](h.md)`\n");
    r.passes("links that lead somewhere");
    r.write("docs/page.md", "One of many words that make this page long enough to be known again.\n\n[there](README.md)\n");
    r.passes("a page");
    std::fs::create_dir(r.dir().join("away")).unwrap();
    r.git(&["mv", "docs/page.md", "away/page.md"]);
    let text = r.stops("link", "moved away from the file it links to");
    assert!(text.contains("away/page.md:3: "), "{text}");
    r.write("away/page.md", "[there](../docs/README.md) [out](../../elsewhere.md)\n");
    assert!(r.stops("link", "out of the project").contains("`../../elsewhere.md`"));
}

/// Check 10.
#[test]
fn chk_21_a_first_cargo_config_passes() {
    let r = Repo::new(&[]);
    r.write(".cargo/config.toml", "[build]\n");
    r.passes("a setting");
    r.write(".cargo/registry/x", "x\n");
    r.stops("stray", "what cargo fetched");
}

/// Check 11.
#[test]
fn chk_21_a_rule_below_the_scissors_or_in_a_comment_does_not_count() {
    let r = Repo::new(&[("spec/CORE.md", SPEC)]);
    r.write("a.sh", "echo\n");
    r.stops("no-rule", &format!("work\n\n# Rule: PART-1\n{SCISSORS}\nRule: PART-1"));
    r.passes(&format!("work\n\nRule: PART-1\n{SCISSORS}\nmore"));
}

/// Check 12.
#[test]
fn chk_21_deleting_the_spec_asks_for_its_kind() {
    let r = Repo::new(&[("spec/CORE.md", SPEC)]);
    r.git(&["rm", "-q", "spec/CORE.md"]);
    r.stops("no-kind", "away with it");
    r.passes("away with it\n\nSpec-Change: version");
}

#[test]
fn chk_21_a_merge_and_a_rebase_are_not_looked_at() {
    let r = Repo::new(&[("spec/CORE.md", SPEC), ("a.sh", "0\n")]);
    let look = |words: &str| {
        let o = r.delphi(&["--staged"]);
        assert!(o.status.success() && said(&o).contains(words), "{}", said(&o));
    };
    r.git(&["switch", "-qc", "side"]);
    r.write("a.sh", "side\n");
    r.commit("side", &["--no-verify"]);
    r.git(&["switch", "-q", "main"]);
    r.write("b.sh", "main\n");
    r.write("a.sh", "main\n");
    r.commit("main", &["--no-verify"]);
    for (how, words) in [(["merge", "-q", "side"], "this commit is a merge"), (["rebase", "-q", "side"], "in the middle of a rebase")] {
        assert!(!r.command("git").args(how).output().unwrap().status.success());
        r.write("a.sh", "both\n");
        r.git(&["add", "-A"]);
        look(words);
        if how[0] == "merge" {
            let out = r.command("git").args(["commit", "-qm", "joined"]).output().unwrap();
            assert!(out.status.success() && said(&out).is_empty(), "{}", said(&out));
            r.git(&["reset", "-q", "--hard", "HEAD^"]);
        } else {
            r.git(&["rebase", "--continue"]);
            assert_eq!(r.git(&["log", "-1", "--format=%s"]), "main\n");
        }
    }
    // A merge with no conflict runs the hook too.
    r.git(&["switch", "-qc", "third", "HEAD^"]);
    r.write("c.sh", "c\n");
    r.commit("third", &["--no-verify"]);
    r.git(&["merge", "-q", "main", "-m", "code, and no rule"]);
}

/// What it was not meant for: `--staged` with a branch, and a folder without git.
#[test]
fn chk_21_misuse_is_an_error_and_not_a_stop() {
    let r = Repo::new(&[]);
    assert_eq!(r.delphi(&["--staged", "--base", "main"]).status.code(), Some(2));
    assert_eq!(r.delphi(&["--staged", "--message", "gone"]).status.code(), Some(2));
    let o = r.command(env!("CARGO_BIN_EXE_delphi")).current_dir(r.t.path()).args(["check", "change", "--staged"]).output().unwrap();
    assert!(o.status.code() == Some(2) && said(&o).contains("no git repository"), "{}", said(&o));
}

/// The command in the next step of a stop, run as an agent would run it.
fn obey(r: &Repo, text: &str) {
    let line = text.lines().find(|l| l.contains(" CHK-21 failed: ")).unwrap();
    let step = line.split("; next: ").nth(1).and_then(|n| n.split('`').nth(1)).unwrap_or_else(|| panic!("no command in: {line}"));
    let o = r.command("sh").args(["-c", step]).output().unwrap();
    assert!(o.status.success(), "`{step}`: {}", said(&o));
}

#[test]
fn chk_21_the_next_step_for_a_file_that_grew_keeps_it_in_git() {
    let grow = |r: &Repo, path: &str, size: u64| std::fs::OpenOptions::new().write(true).open(r.dir().join(path)).unwrap().set_len(size).unwrap();
    let commit = |r: &Repo| r.command("git").args(["commit", "-qm", "the rest"]).output().unwrap();
    let r = Repo::new(&[("film.bin", "small\n")]);
    r.write("a.md", "a\n");
    grow(&r, "film.bin", 50_000_001);
    let text = r.stops("stray", "grown");
    obey(&r, &text);
    assert!(commit(&r).status.success());
    assert_eq!(r.git(&["show", "HEAD:film.bin"]), "small\n", "it was taken away for everybody");
    assert_eq!(r.git(&["show", "HEAD:a.md"]), "a\n");
    // A new one leaves the commit and stays in the folder.
    let r = Repo::new(&[]);
    r.write("a.md", "a\n");
    r.write("film.bin", "");
    grow(&r, "film.bin", 50_000_001);
    let text = r.stops("stray", "new");
    obey(&r, &text);
    assert!(commit(&r).status.success() && r.dir().join("film.bin").exists());
    assert!(!r.git(&["ls-tree", "--name-only", "HEAD"]).contains("film.bin"));
}

#[test]
fn chk_21_the_next_step_for_a_link_never_brings_back_what_was_taken_out() {
    // Taken out of git and kept in the folder: linked to before, and from a page that is new.
    for page in ["page.md", "new.md"] {
        let r = Repo::new(&[("private.md", "p\n"), ("page.md", if page == "page.md" { "[p](private.md)\n" } else { "p\n" })]);
        r.git(&["rm", "-q", "--cached", "private.md"]);
        r.write(".gitignore", "private.md\n");
        r.write(page, "[p](private.md)\n");
        let text = r.stops("link", "private");
        assert!(text.contains("this commit takes it away; next: change the link") && !text.contains("git add"), "{text}");
        r.write(page, "p\n");
        r.passes("private, and the link changed");
        assert!(!r.git(&["ls-tree", "--name-only", "HEAD"]).contains("private.md") && r.dir().join("private.md").exists());
    }
    // Other capitals: `git add` could not mend it.
    let r = Repo::new(&[("README.md", "x\n")]);
    r.write("a.md", "[r](readme.md)\n");
    let text = r.stops("link", "capitals");
    assert!(text.contains("git holds it as `README.md`; next: write the link with the same capitals") && !text.contains("git add"), "{text}");
    r.write("a.md", "[r](README.md)\n");
    r.passes("capitals");
    // Never held: to add it is right.
    r.write("b.md", "[n](notes.md)\n");
    r.git(&["add", "b.md"]);
    r.write("notes.md", "n\n");
    let out = r.command("git").args(["commit", "-qm", "new"]).output().unwrap();
    assert!(said(&out).contains("next: change the link, or, if everyone should have that file, add it with `git add`"), "{}", said(&out));
    r.passes("new, with what it points to");
}

#[test]
fn chk_21_a_commit_that_goes_into_an_earlier_one_is_not_asked_for_its_lines() {
    let r = Repo::new(&[("spec/CORE.md", SPEC)]);
    r.write("a.sh", "0\n");
    r.passes("code\n\nRule: PART-1");
    for (n, how) in ["--fixup=HEAD", "--squash=HEAD", "--fixup=amend:HEAD"].iter().enumerate() {
        r.write("a.sh", &format!("{how}\n"));
        r.write("spec/CORE.md", &SPEC.replace("gate", &format!("gate{n}")));
        r.git(&["add", "-A"]);
        let o = r.command("git").args(["commit", "-q", how]).output().unwrap();
        assert!(o.status.success(), "{how}: {}", said(&o));
        r.git(&["reset", "-q", "--soft", "HEAD^"]);
    }
    r.write("m", "fixup! code\n");
    let o = r.delphi(&["--staged", "--message", "m"]);
    assert!(o.status.success() && said(&o).contains("not looked at: no-rule and no-kind, since this commit is to go into an earlier one"), "{}", said(&o));
    // The other two are looked for all the same.
    r.write("b.md", "[x](gone.md)\n");
    r.stops("link", "fixup! code");
    std::fs::remove_file(r.dir().join("b.md")).unwrap();
    std::fs::remove_file(r.dir().join("m")).unwrap();
    assert!(said(&r.commit("fixup the code", &[])).contains("failed: no-rule: "));
}

#[test]
fn chk_21_a_hooks_folder_for_every_repository_is_said() {
    let r = Repo::new(&[]);
    let words = |global: &str| {
        let o = r.command(env!("CARGO_BIN_EXE_delphi")).env("GIT_CONFIG_GLOBAL", global).args(["check", "change", "--hook"]).output().unwrap();
        String::from_utf8_lossy(&o.stderr).into_owned()
    };
    assert!(!words("/dev/null").contains("every repository"));
    let file = r.t.path().join("gitconfig");
    std::fs::write(&file, "[core]\n\thooksPath = /tmp/of-all\n").unwrap();
    let said = words(file.to_str().unwrap());
    assert!(said.contains("/tmp/of-all/commit-msg") && said.contains("runs in every repository"), "{said}");
}

#[test]
fn chk_21_the_next_step_for_a_tool_folder_keeps_what_git_holds() {
    // Files in git, what the commit adds, a file moved with it, what is then to be ignored.
    type Case = (&'static [(&'static str, &'static str)], &'static [(&'static str, &'static str)], Option<(&'static str, &'static str)>, &'static str);
    let cases: [Case; 4] = [
        (&[(".cargo/config.toml", "[build]\n")], &[(".cargo/registry/x", "x\n")], None, "`/.cargo/registry`"),
        (&[("app/target/kept.txt", "k\n")], &[("app/Cargo.toml", "[package]\n"), ("app/target/debug/x", "x\n")], None, "`/app/target`"),
        (&[("notes.txt", "one\ntwo\nthree\n")], &[], Some(("notes.txt", "node_modules/notes.txt")), "`/node_modules`"),
        (&[("notes.txt", "n\n")], &[("node_modules/x", "x\n")], None, "`/node_modules`"),
    ];
    for (held, added, moved, ignored) in cases {
        let r = Repo::new(held);
        r.write("a.md", "a\n");
        for (p, text) in added {
            r.write(p, text);
        }
        if let Some((from, to)) = moved {
            r.write(to, "");
            std::fs::rename(r.dir().join(from), r.dir().join(to)).unwrap();
        }
        let text = r.stops("stray", "tools");
        assert!(text.contains(&format!("name {ignored} in .gitignore")), "{text}");
        assert_eq!(text.contains("the old name is then missing from the folder"), moved.is_some(), "{text}");
        obey(&r, &text);
        let o = r.command("git").args(["commit", "-qm", "the rest"]).output().unwrap();
        assert!(o.status.success(), "{}", said(&o));
        for (p, text) in held {
            assert_eq!(r.git(&["show", &format!("HEAD:{p}")]), *text, "{p} was taken away for everybody");
        }
        let now = r.git(&["ls-tree", "-r", "--name-only", "HEAD"]);
        assert!(now.contains("a.md") && !now.contains("registry") && !now.contains("debug") && !now.contains("node_modules"), "{now}");
    }
}

#[test]
fn chk_21_the_next_step_for_a_large_file_under_a_new_name_keeps_the_old_one_in_git() {
    let size = |r: &Repo, path: &str, n: u64| std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(r.dir().join(path)).unwrap().set_len(n).unwrap();
    // Git sees the first as a rename, and the second, more than twice as large, as another file.
    for (was, seen) in [(40_000_000, true), (20_000_000, false)] {
        for others in [0, 4] {
            let r = Repo::new(&[]);
            size(&r, "old.bin", was);
            for n in 0..others {
                r.write(&format!("other{n}.txt"), &format!("{n}\n"));
            }
            assert!(r.commit("film", &["--no-verify"]).status.success());
            for n in 0..others {
                std::fs::remove_file(r.dir().join(format!("other{n}.txt"))).unwrap();
            }
            std::fs::rename(r.dir().join("old.bin"), r.dir().join("new.bin")).unwrap();
            size(&r, "new.bin", 60_000_000);
            r.write("a.md", "a\n");
            let text = r.stops("stray", "film");
            assert!(text.contains("the old name is then missing from the folder, so `git commit -a` would take it out of git"), "{text}");
            if seen {
                obey(&r, &text);
            } else {
                let (names, first) = if others == 0 { ("'old.bin' out of git: if this is that file", "'old.bin'") } else { ("'old.bin', ", "<old name>") };
                assert!(text.contains(&format!("this commit also takes {names}")) && text.contains(&format!("first run `git restore --staged -- {first}`")), "{text}");
                assert_eq!(text.contains(" and 2 more out of git: if this is one of those"), others == 4, "{text}");
                let text = text.replace("<old name>", "'old.bin'");
                obey(&r, &text);
                obey(&r, text.split_once("; then ").map(|(_, t)| format!("x CHK-21 failed: x; next: {t}")).unwrap().as_str());
            }
            let o = r.command("git").args(["commit", "-qm", "the rest"]).output().unwrap();
            assert!(o.status.success(), "{}", said(&o));
            let now = r.git(&["ls-tree", "-r", "-l", "HEAD"]);
            assert!(now.contains(&format!("{was}\told.bin")) && !now.contains("new.bin") && now.contains("a.md") && !now.contains("other"), "{now}");
            assert!(r.dir().join("new.bin").exists());
        }
    }
}

#[test]
fn chk_21_what_git_ignores_or_the_commit_takes_out_is_never_to_be_added() {
    // Taken out of git in an earlier commit, and named in .gitignore.
    let r = Repo::new(&[(".gitignore", "private*\n")]);
    r.write("private.md", "p\n");
    r.write("private/x.md", "p\n");
    r.write("a.md", "[p](private.md)\n");
    r.write("b.md", "[p](private/)\n");
    let text = r.stops("link", "ignored");
    assert_eq!(text.matches("it stands in the folder, and git is told to ignore it; next: change the link, or take it out").count(), 2, "{text}");
    assert!(!text.contains("git add"), "{text}");
    // Taken out by this commit, and linked to in other capitals.
    let r = Repo::new(&[("Private.md", "p\n")]);
    r.git(&["rm", "-q", "--cached", "Private.md"]);
    r.write("a.md", "[p](private.md)\n");
    r.git(&["add", "a.md"]);
    let o = r.command("git").args(["commit", "-qm", "capitals"]).output().unwrap();
    assert!(!o.status.success() && said(&o).contains("this commit takes `Private.md` away; next: change the link") && !said(&o).contains("git add"), "{}", said(&o));
    // A folder: to change the link comes first.
    let r = Repo::new(&[]);
    r.write("a.md", "[d](drafts/)\n");
    r.git(&["add", "a.md"]);
    r.write("drafts/x.md", "x\n");
    let o = r.command("git").args(["commit", "-qm", "folder"]).output().unwrap();
    assert!(said(&o).contains("next: change the link, or, if everyone should have what lies in that folder, add it with `git add`"), "{}", said(&o));
}

#[test]
fn chk_21_the_next_step_reads_a_name_with_brackets_as_it_stands() {
    let grow = |r: &Repo, path: &str| std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(r.dir().join(path)).unwrap().set_len(50_000_001).unwrap();
    let commit = |r: &Repo| assert!(r.command("git").args(["commit", "-qm", "the rest"]).output().unwrap().status.success());
    // A new file whose name, as a pattern, is that of another one.
    let r = Repo::new(&[("film1.bin", "one\n")]);
    grow(&r, "film[1].bin");
    r.write("a.md", "a\n");
    let text = r.stops("stray", "new");
    obey(&r, &text);
    commit(&r);
    assert_eq!(r.git(&["show", "HEAD:film1.bin"]), "one\n", "it was taken away for everybody");
    // One that grew, and a tool folder: the work in the other one stays in the commit.
    let r = Repo::new(&[("film1.bin", "one\n"), ("film[1].bin", "small\n"), ("app1/node_modules/x", "one\n")]);
    grow(&r, "film[1].bin");
    r.write("film1.bin", "two\n");
    let text = r.stops("stray", "grown");
    obey(&r, &text);
    r.write("app[1]/node_modules/x", "x\n");
    r.write("app1/node_modules/x", "two\n");
    r.git(&["add", "app[1]", "app1"]);
    let o = r.command("git").args(["commit", "-qm", "tools"]).output().unwrap();
    assert!(said(&o).contains("CHK-21 failed: stray: the commit adds 1 file in a folder"), "{}", said(&o));
    obey(&r, &said(&o));
    commit(&r);
    assert_eq!(r.git(&["show", "HEAD:film1.bin"]) + &r.git(&["show", "HEAD:app1/node_modules/x"]), "two\ntwo\n");
    assert_eq!(r.git(&["show", "HEAD:film[1].bin"]), "small\n");
    assert!(!r.git(&["ls-tree", "-r", "--name-only", "HEAD"]).contains("app[1]"));
}

#[test]
fn chk_21_a_file_moved_into_a_tool_folder_and_changed_much_is_not_lost_unawares() {
    let commit = |r: &Repo| assert!(r.command("git").args(["commit", "-qm", "the rest"]).output().unwrap().status.success());
    for more in [0, 1] {
        let r = Repo::new(&[("notes.txt", "one\ntwo\nthree\n"), ("other.txt", "o\n")]);
        std::fs::remove_file(r.dir().join("notes.txt")).unwrap();
        if more == 1 {
            std::fs::remove_file(r.dir().join("other.txt")).unwrap();
            r.write("node_modules/x", "x\n");
        }
        r.write("node_modules/notes.txt", "nothing of what stood here before\n");
        r.write("a.md", "a\n");
        let text = r.stops("stray", "moved");
        let words = if more == 0 {
            "this commit also takes 'notes.txt' out of git: if this is that file under a new name, first run `git restore --staged -- 'notes.txt'`; the old name is then missing from the folder"
        } else {
            "this commit also takes 'notes.txt', 'other.txt' out of git: if one of these files is one of those under a new name, first run `git restore --staged -- <old name>`; the old name is then missing from the folder"
        };
        assert!(text.contains(words), "{text}");
        let text = text.replace("<old name>", "'notes.txt'");
        obey(&r, &text);
        obey(&r, &format!("x CHK-21 failed: x; next: {}", text.split_once("; then ").unwrap().1));
        commit(&r);
        assert_eq!(r.git(&["show", "HEAD:notes.txt"]), "one\ntwo\nthree\n", "it was taken away for everybody");
        assert!(!r.git(&["ls-tree", "-r", "--name-only", "HEAD"]).contains("node_modules") && r.dir().join("node_modules/notes.txt").exists());
    }
    // What went from the folder itself comes back with it, and is not named.
    let r = Repo::new(&[("app/target/kept.txt", "k\n")]);
    std::fs::remove_file(r.dir().join("app/target/kept.txt")).unwrap();
    r.write("app/Cargo.toml", "[package]\n");
    r.write("app/target/debug/x", "quite another thing\n");
    let text = r.stops("stray", "within");
    let words = "; what git holds there is then missing from the folder, so `git commit -a` would take it out of git";
    assert!(!text.contains("this commit also takes") && text.contains(words), "{text}");
    obey(&r, &text);
    commit(&r);
    assert_eq!(r.git(&["show", "HEAD:app/target/kept.txt"]), "k\n");
    // Likewise a file whose name the folder has taken.
    let r = Repo::new(&[("node_modules", "a file\n")]);
    std::fs::remove_file(r.dir().join("node_modules")).unwrap();
    r.write("node_modules/x", "quite another thing\n");
    r.write("a.md", "a\n");
    let text = r.stops("stray", "same name");
    assert!(!text.contains("this commit also takes") && text.contains(words), "{text}");
    obey(&r, &text);
    commit(&r);
    assert_eq!(r.git(&["show", "HEAD:node_modules"]), "a file\n");
}

#[test]
fn chk_21_the_line_for_gitignore_means_the_folder_as_written() {
    // The folder, and another one that the bare name would also mean, or mean instead.
    let cases = [
        ("app[1]/node_modules", "app1/node_modules"),
        ("a*b/node_modules", "axb/node_modules"),
        ("a?b/node_modules", "axb/node_modules"),
        ("a\\b/node_modules", "ab/node_modules"),
        ("#a/node_modules", "a/node_modules"),
        ("!a/node_modules", "a/node_modules"),
        (".cargo/registry  ", ".cargo/registry"),
        ("it's/node_modules", "its/node_modules"),
        ("target", "tests/target"),
    ];
    for (folder, other) in cases {
        let r = Repo::new(&[("Cargo.toml", "[workspace]\n")]);
        r.write(&format!("{folder}/x"), "x\n");
        let text = r.stops("stray", "tools");
        let line = text.split_once(", and name `").and_then(|(_, t)| t.split_once("` in .gitignore")).unwrap_or_else(|| panic!("no line in: {text}")).0;
        r.write(&format!("{other}/x"), "x\n");
        let ignored = |path: &str| r.command("git").args(["check-ignore", "-q", "--no-index", "--", path]).output().unwrap().status.code();
        let read = |line: &str| {
            r.write(".gitignore", &format!("{line}\n"));
            (ignored(&format!("{folder}/x")), ignored(&format!("{other}/x")))
        };
        assert_eq!(read(folder) == (Some(0), Some(1)), folder.starts_with("it's"), "the bare name `{folder}` would do");
        assert_eq!(read(line), (Some(0), Some(1)), "`{line}` for `{folder}`");
        obey(&r, &text);
        assert!(!r.git(&["status", "--porcelain", "-uall", "-z"]).split('\0').any(|l| l.get(3..) == Some(&format!("{folder}/x"))), "{folder}");
    }
}

#[test]
fn chk_21_staged_catches_broken_titleless_reference_links() {
    let r = Repo::new(&[("docs/ok.md", "# Ok\n")]);
    // Broken titleless reference-style link must be stopped by `check change --staged`.
    r.write("docs/a.md", "See [guide].\n\n[guide]: missing.md\n");
    let text = r.stops("link", "broken titleless ref link");
    assert!(text.contains("missing.md"), "{text}");

    // Valid titleless reference-style link, titled valid link, and unused label must pass.
    r.write("docs/a.md", "See [guide] and [titled].\n\n[guide]: ok.md\n[titled]: ok.md \"Title\"\n[unused]: does-not-exist.md\n");
    r.passes("valid titleless and titled ref links");
}

#[test]
fn chk_21_ignored_path_through_a_symlink_never_offers_git_add() {
    // An ignored symlink pointing to a folder.
    let r = Repo::new(&[(".gitignore", "link\n")]);
    r.write("real/x.md", "x\n");
    std::os::unix::fs::symlink(r.dir().join("real"), r.dir().join("link")).unwrap();
    r.write("a.md", "[p](link/x.md)\n");
    r.git(&["add", "a.md"]);
    let o = r.command("git").args(["commit", "-qm", "ignored-symlink"]).output().unwrap();
    let text = said(&o);
    assert!(!o.status.success() && text.contains("it stands in the folder, and git is told to ignore it; next: change the link, or take it out"), "{text}");
    assert!(!text.contains("git add"), "{text}");

    // An unignored symlink pointing into an ignored folder.
    let r = Repo::new(&[(".gitignore", "private/\n")]);
    r.write("private/x.md", "x\n");
    std::os::unix::fs::symlink(r.dir().join("private"), r.dir().join("link")).unwrap();
    r.write("a.md", "[p](link/x.md)\n");
    r.git(&["add", "a.md"]);
    let o = r.command("git").args(["commit", "-qm", "symlink-to-ignored"]).output().unwrap();
    let text = said(&o);
    assert!(!o.status.success() && text.contains("it stands in the folder, and git is told to ignore it; next: change the link, or take it out"), "{text}");
    assert!(!text.contains("git add"), "{text}");
}

#[test]
fn chk_21_path_behind_an_unknown_symlink_never_offers_git_add() {
    let mut all = String::new();
    // Out of the repository; to a folder git holds; to a file git holds that an ignore line names.
    for (name, target, ignore) in [("outside", "", ""), ("held", "real", ""), ("held though named", "real", "real/\n")] {
        let r = Repo::new(&[("keep.md", "k\n")]);
        let away = tempfile::tempdir().unwrap();
        std::fs::write(away.path().join("x.md"), "x\n").unwrap();
        r.write("real/x.md", "x\n");
        r.git(&["add", "-A"]);
        r.command("git").args(["commit", "-qm", "real"]).output().unwrap();
        r.write(".gitignore", ignore);
        let to = if target.is_empty() { away.path().to_path_buf() } else { r.dir().join(target) };
        std::os::unix::fs::symlink(to, r.dir().join("link")).unwrap();
        r.write("a.md", "[p](link/x.md)\n");
        r.git(&["add", "a.md", ".gitignore"]);
        let o = r.command("git").args(["commit", "-qm", "x"]).output().unwrap();
        let text = said(&o);
        assert!(!o.status.success() && text.contains("it lies behind a symbolic link that git does not know; next: change the link, or take it out"), "{name}: {text}");
        all.push_str(&format!("{name}: {text}\n"));
    }
    assert!(!all.contains("git add"), "{all}");
}
