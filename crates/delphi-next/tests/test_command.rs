//! `delphi test` (CHK-19, ARCH-5): the project's one test command, run by code on the files as they stand.

use std::path::{Path, PathBuf};
use std::process::Command;

struct Project {
    t: tempfile::TempDir,
}

struct Ran {
    out: String,
    err: String,
    code: i32,
}

impl Ran {
    fn output_path(&self) -> PathBuf {
        PathBuf::from(self.out.lines().find_map(|l| l.strip_prefix("Output: ")).unwrap_or_else(|| panic!("no output path: {}{}", self.out, self.err)))
    }
    fn print(&self) -> String {
        let line = self.out.lines().find_map(|l| l.strip_prefix("Files tested: ")).unwrap_or_else(|| panic!("no fingerprint: {}{}", self.out, self.err));
        line.split(' ').next().unwrap().to_string()
    }
}

impl Project {
    fn new() -> Project {
        let p = Project { t: tempfile::tempdir().unwrap() };
        std::fs::create_dir_all(p.dir()).unwrap();
        p
    }
    fn dir(&self) -> PathBuf {
        self.t.path().join("work")
    }
    fn write(&self, rel: &str, text: &str) {
        let path = self.dir().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    /// The project's command runs this script with `sh`.
    fn script(&self, text: &str) {
        self.write("check.sh", text);
        self.write("spec/change.toml", "test = [\"sh\", \"check.sh\"]\n");
    }
    fn git(&self, args: &[&str]) {
        let o = Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.org", "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null"])
            .args(args)
            .current_dir(self.dir())
            .output()
            .unwrap();
        assert!(o.status.success(), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
    }
    fn commit_all(&self) {
        if !self.dir().join(".git").exists() {
            self.git(&["init", "-q", "-b", "main"]);
        }
        self.git(&["add", "-A"]);
        self.git(&["commit", "-qm", "work"]);
    }
    fn run_in(&self, dir: &Path, args: &[&str]) -> Ran {
        let lib = self.t.path().join("library");
        std::fs::create_dir_all(&lib).unwrap();
        let o = Command::new(env!("CARGO_BIN_EXE_delphi"))
            .current_dir(dir)
            .env("HOME", self.t.path().join("home"))
            .env_remove("DELPHI_NEXT_HOME")
            .env_remove("XDG_CONFIG_HOME")
            .arg("test")
            .args(args)
            .arg("--library")
            .arg(&lib)
            .output()
            .unwrap();
        Ran { out: String::from_utf8_lossy(&o.stdout).into(), err: String::from_utf8_lossy(&o.stderr).into(), code: o.status.code().unwrap_or(-1) }
    }
    fn run(&self, args: &[&str]) -> Ran {
        self.run_in(&self.dir(), args)
    }
}

#[test]
fn chk_19_pass_and_fail() {
    let p = Project::new();
    p.script("i=0; while [ $i -lt 60 ]; do i=$((i+1)); echo line $i; done; echo to the other stream >&2\n");
    p.commit_all();
    let r = p.run(&[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.starts_with("Command: sh check.sh\n"), "the command is printed first: {}", r.out);
    assert!(r.out.contains("passed, exit code 0") && r.out.contains("Passing shows only what the tests look at."), "{}", r.out);
    assert!(r.out.contains("line 60\n") && !r.out.contains("line 20\n"), "the last 40 lines: {}", r.out);
    let whole = std::fs::read_to_string(r.output_path()).unwrap();
    assert!(whole.starts_with("line 1\n") && whole.contains("to the other stream"), "{whole}");
    assert!(r.output_path().to_string_lossy().contains("library/.cache/tests/"), "{}", r.out);

    p.script("echo it broke; exit 7\n");
    let r = p.run(&[]);
    assert_eq!(r.code, 1, "{}{}", r.out, r.err);
    assert!(r.out.contains("failed, exit code 7") && r.out.contains("it broke\n"), "{}", r.out);
    assert!(r.output_path().is_file());

    // From a folder below, the command still runs in the project's folder.
    p.write("deep/er/x.txt", "x");
    p.script("test -f check.sh\n");
    assert_eq!(p.run_in(&p.dir().join("deep/er"), &[]).code, 0);
}

#[test]
fn chk_19_fingerprint() {
    let p = Project::new();
    p.script("true\n");
    p.write(".gitignore", "built/\n");
    p.write("a.txt", "one");
    p.commit_all();
    p.write("new.txt", "new");
    let first = p.run(&[]).print();
    assert_eq!(first.len(), 16, "{first}");
    p.write("built/out.txt", "ignored");
    assert_eq!(p.run(&[]).print(), first, "the same files give the same fingerprint");
    p.write("a.txt", "onf");
    let tracked = p.run(&[]).print();
    assert_ne!(tracked, first);
    p.write("a.txt", "one");
    p.write("new.txt", "nex");
    let new = p.run(&[]).print();
    assert!(new != first && new != tracked);
    p.write("new.txt", "new");
    assert_eq!(p.run(&[]).print(), first);
}

#[test]
fn chk_19_changed_command_is_said() {
    let p = Project::new();
    p.script("true\n");
    p.commit_all();
    p.git(&["checkout", "-qb", "work"]);
    let r = p.run(&[]);
    assert!(!r.out.contains("changed the test command") && !r.out.contains("cannot be told"), "an unchanged command is not mentioned: {}", r.out);
    p.write("spec/change.toml", "test = [\"true\"]\n");
    let r = p.run(&[]);
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.out.contains("This branch changed the test command") && r.out.contains("on main: sh check.sh") && r.out.contains("here: true"), "{}", r.out);
    // Held against the branch the file names; one that is not here is said.
    p.commit_all();
    p.git(&["branch", "trunk"]);
    p.write("spec/change.toml", "base = \"trunk\"\ntest = [\"true\"]\n");
    assert!(!p.run(&[]).out.contains("test command\n"));
    p.write("spec/change.toml", "base = \"gone\"\ntest = [\"true\"]\n");
    let r = p.run(&[]);
    assert!(r.out.contains("cannot be told: there is no branch `gone`"), "{}", r.out);
}

#[test]
fn chk_19_files_changed_during_run() {
    let p = Project::new();
    p.script("echo more >> notes.txt\n");
    p.write("notes.txt", "first\n");
    p.commit_all();
    let r = p.run(&[]);
    assert_eq!(r.code, 0, "{}", r.out);
    assert!(r.out.contains("Files changed during the run (notes.txt), so the result belongs to no single state."), "{}", r.out);
    assert!(!r.out.contains("Files tested:"), "{}", r.out);
}

#[test]
fn chk_19_none_named() {
    let p = Project::new();
    let r = p.run(&[]);
    assert_eq!(r.code, 2, "{}{}", r.out, r.err);
    let said = r.out + &r.err;
    assert!(said.contains("names no test command, and none is guessed") && said.contains("test = [\"cargo\", \"test\"]") && said.contains("spec/change.toml"), "{said}");
    p.write("spec/change.toml", "test = [\"no-such-program-here\"]\n");
    let r = p.run(&[]);
    assert_eq!(r.code, 2, "{}{}", r.out, r.err);
    assert!((r.out + &r.err).contains("could not start"));
    p.write("spec/change.toml", "test = \"cargo test\"\n");
    assert_eq!(p.run(&[]).code, 2);
}

#[test]
fn chk_19_arguments_reach_the_program_whole() {
    let p = Project::new();
    p.write("say.sh", "echo \"$#:$1\"\n");
    p.write("spec/change.toml", "test = [\"sh\", \"say.sh\", \"a b; touch made\"]\n");
    let r = p.run(&[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert_eq!(std::fs::read_to_string(r.output_path()).unwrap(), "1:a b; touch made\n");
    assert!(!p.dir().join("made").exists());
}

#[test]
fn chk_19_time_limit_leaves_no_process() {
    let p = Project::new();
    p.script("sleep 300 & echo $! > ../child; echo $$ > ../own; echo begun; wait\n");
    let r = p.run(&["--timeout", "0.03"]);
    assert_eq!(r.code, 2, "{}{}", r.out, r.err);
    assert!(r.out.contains("time limit") && !r.out.contains("verdict: failed"), "{}", r.out);
    assert_eq!(std::fs::read_to_string(r.output_path()).unwrap(), "begun\n", "what it wrote is kept");
    for file in ["child", "own"] {
        let pid = std::fs::read_to_string(p.t.path().join(file)).unwrap();
        let gone = (0..50).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(100));
            !Command::new("kill").args(["-0", pid.trim()]).output().unwrap().status.success()
        });
        assert!(gone, "{file} {pid} still runs");
    }
    assert_eq!(p.run(&["--timeout", "soon"]).code, 2);
}

#[test]
fn chk_19_without_git() {
    let p = Project::new();
    p.script("echo fine\n");
    let r = p.run(&[]);
    assert_eq!(r.code, 0, "{}{}", r.out, r.err);
    assert!(r.out.contains("Whether this command was changed cannot be told") && r.out.contains("Which files were tested cannot be told"), "{}", r.out);
}

#[test]
fn arch_5_test_is_a_command() {
    let p = Project::new();
    p.script("true\n");
    p.commit_all();
    let r = p.run(&["--json"]);
    let v: serde_json::Value = serde_json::from_str(&r.out).unwrap_or_else(|e| panic!("{e}: {}", r.out));
    assert_eq!((v["verdict"].as_str(), v["exit"].as_i64()), (Some("ok"), Some(0)), "{v}");
    assert_eq!(v["command"], serde_json::json!(["sh", "check.sh"]));
    assert!(v["fingerprint"].as_str().is_some_and(|f| f.len() == 16) && !v["next"].as_str().unwrap().is_empty(), "{v}");
    assert!(r.err.contains("Command: sh check.sh"), "{}", r.err);
    // Nothing else starts it: no hook and no MCP tool.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mcp = std::fs::read_to_string(root.join("src/mcp.rs")).unwrap();
    assert!(!mcp.contains("run_tests"));
}

fn gone(pid: &str) -> bool {
    (0..50).any(|_| {
        std::thread::sleep(std::time::Duration::from_millis(100));
        !Command::new("kill").args(["-0", pid.trim()]).output().unwrap().status.success()
    })
}

#[test]
fn chk_19_a_child_of_the_command_is_stopped_at_the_limit() {
    let p = Project::new();
    // The child will not go when asked, and the command itself has long ended the wait for it.
    p.write("child.sh", "trap '' TERM\necho $$ > ../child\nwhile :; do sleep 1; done\n");
    p.script("sh child.sh & echo $$ > ../own; while :; do sleep 1; done\n");
    let r = p.run(&["--timeout", "0.03"]);
    assert_eq!(r.code, 2, "{}{}", r.out, r.err);
    for file in ["child", "own"] {
        let pid = std::fs::read_to_string(p.t.path().join(file)).unwrap();
        assert!(gone(&pid), "{file} {pid} still runs");
    }
}

#[test]
fn chk_19_a_signal_is_named_and_exits_1() {
    let p = Project::new();
    p.script("echo begun; kill -9 $$\n");
    let r = p.run(&[]);
    assert_eq!(r.code, 1, "{}{}", r.out, r.err);
    assert!(r.out.contains("begun") && r.out.contains("stopped by signal 9"), "{}", r.out);
}
