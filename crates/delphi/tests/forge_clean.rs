//! `delphi forge clean` through the built binary (spec 135 §24.9 AC-A10-2, AC-A10-6b; erratum E1 item 6): the printed lines,
//! run as a host shell runs them, remove exactly what the report named, and nothing once something changed. Real git in a
//! fixture repository, a fake `gh` on `PATH`, and a fixture `HOME`, `DELPHI_HOME` and machine directory, so no real worktree,
//! cache or store of this machine is read or touched.

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const SIG: &str = "Signature: 8a477f597d28d172789f06886806bc55";

struct Fx {
    _t: tempfile::TempDir,
    root: PathBuf,
    main: PathBuf,
    bin: PathBuf,
}

fn write_exec(p: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::write(p, body).unwrap();
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

impl Fx {
    fn new() -> Fx {
        let t = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(t.path()).unwrap();
        let bin = root.join("bin");
        for d in ["bin", "home/.cache", "dhome", "machine", "ghdata"] {
            std::fs::create_dir_all(root.join(d)).unwrap();
        }
        std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_delphi"), bin.join("delphi")).unwrap();
        std::fs::write(root.join("gitconfig"), "[user]\n\tname = t\n\temail = t@example.com\n[init]\n\tdefaultBranch = main\n[commit]\n\tgpgsign = false\n").unwrap();
        let bare = root.join("origin.git");
        write_exec(&root.join("fake-ssh"), &format!("#!/bin/sh\nfor a; do last=$a; done\nprog=${{last%% *}}\nexec git ${{prog#git-}} '{}'\n", bare.display()));
        write_exec(&bin.join("gh"), &format!("#!/bin/sh\nb=''\nwhile [ $# -gt 0 ]; do [ \"$1\" = --head ] && b=$2; shift; done\nif [ -f '{0}'/\"$b.json\" ]; then cat '{0}'/\"$b.json\"; else echo '[]'; fi\n", root.join("ghdata").display()));
        let fx = Fx { _t: t, root: root.clone(), main: root.join("main"), bin };
        fx.git(&root, &["init", "-q", "--bare", "-b", "main", "origin.git"]);
        fx.git(&root, &["init", "-q", "-b", "main", "main"]);
        fx.git(&fx.main, &["config", "core.sshCommand", &root.join("fake-ssh").display().to_string()]);
        fx.git(&fx.main, &["remote", "add", "origin", "ssh://git@github.com/o/n.git"]);
        std::fs::write(fx.main.join(".gitignore"), "target/\n.env\n").unwrap();
        fx.git(&fx.main, &["add", "-A"]);
        fx.git(&fx.main, &["commit", "-q", "-m", "init"]);
        fx.git(&fx.main, &["push", "-q", "-u", "origin", "main"]);
        fx.git(&fx.main, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"]);
        fx
    }

    fn git(&self, dir: &Path, args: &[&str]) -> String {
        let o = Command::new("git").arg("-C").arg(dir).args(args).env("GIT_CONFIG_GLOBAL", self.root.join("gitconfig")).env("GIT_CONFIG_NOSYSTEM", "1").output().unwrap();
        assert!(o.status.success(), "git {:?}: {}", args, String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    }

    /// A worktree on branch `name` with one commit, squash-merged into main, with a merged pull request in the fake `gh`.
    fn merged(&self, name: &str) -> PathBuf {
        let p = self.root.join(format!("wt-{}", name));
        self.git(&self.main, &["worktree", "add", "-q", "-b", name, &p.display().to_string(), "main"]);
        std::fs::write(p.join(format!("{}.txt", name)), "x\n").unwrap();
        self.git(&p, &["add", "-A"]);
        self.git(&p, &["commit", "-q", "-m", name]);
        let tip = self.git(&p, &["rev-parse", "HEAD"]);
        self.git(&self.main, &["merge", "-q", "--squash", name]);
        self.git(&self.main, &["commit", "-q", "-m", &format!("squash {}", name)]);
        self.git(&self.main, &["push", "-q", "origin", "main"]);
        let mc = self.git(&self.main, &["rev-parse", "HEAD"]);
        let rows = format!(r#"[{{"number":1,"state":"MERGED","headRefOid":"{}","baseRefName":"main","mergeCommit":{{"oid":"{}"}},"isCrossRepository":false}}]"#, tip, mc);
        std::fs::write(self.root.join("ghdata").join(format!("{}.json", name)), rows).unwrap();
        p
    }

    /// A shell with the host's view: `delphi` and the fake `gh` on `PATH`, the fixture's homes, run from the fixture root.
    fn sh(&self, line: &str) -> Output {
        let path = format!("{}:{}", self.bin.display(), std::env::var("PATH").unwrap_or_default());
        Command::new("sh")
            .arg("-c")
            .arg(line)
            .current_dir(&self.root)
            .env("PATH", path)
            .env("HOME", self.root.join("home"))
            .env("DELPHI_HOME", self.root.join("dhome"))
            .env("DELPHI_MACHINE_DIR", self.root.join("machine"))
            .env("GIT_CONFIG_GLOBAL", self.root.join("gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env_remove("DELPHI_WORKSPACE")
            .output()
            .unwrap()
    }

    fn report(&self) -> Value {
        let o = self.sh(&format!("delphi forge clean --project '{}' --json", self.main.display()));
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        serde_json::from_slice(&o.stdout).unwrap()
    }
}

/// The printed line of a row, or `None` when this machine's own process table cannot be fully read. Then the rule "a failed read
/// keeps" must have kept the row with no command (a Linux host with a non-dumpable `systemd --user` of the same user is one: its
/// `/proc/<pid>/cwd` cannot be read), and the rest of the test, which needs a line, is skipped and said so.
fn line_of(v: &Value, key: &str, p: &Path) -> Option<String> {
    let r = v[key].as_array().unwrap().iter().find(|r| r["path"] == p.to_string_lossy().as_ref()).unwrap_or_else(|| panic!("no row for {} in {v}", p.display()));
    if let Some(c) = r["commands"][0].as_str() {
        return Some(c.to_string());
    }
    let reason = r["reason"].as_str().unwrap_or("");
    let machine_unreadable = reason.starts_with("ownership unknown (process ") || reason.starts_with("ownership unknown (open files ") || (key == "caches" && reason == "unreadable");
    assert!(machine_unreadable, "no command for {}: {r}", p.display());
    assert!(r["commands"].as_array().unwrap().is_empty() && r["verdict"].as_str().unwrap().starts_with("keep"), "{r}");
    eprintln!("skipped the printed-line part: this machine's process table is not fully readable ({reason}), so the row is kept, as the rule says");
    None
}

/// specs/135 AC-A10-2: the printed line, run as the host runs it, removes the directory and its registration, ignored files
/// included, and deletes no branch.
#[test]
fn printed_commands_remove_the_worktree() {
    let fx = Fx::new();
    let p = fx.merged("sq");
    std::fs::create_dir_all(p.join("target/debug")).unwrap();
    std::fs::write(p.join("target/debug/big"), "x").unwrap();
    std::fs::write(p.join(".env"), "SECRET=1").unwrap();
    std::fs::write(p.join("notes.txt"), "mine").unwrap();
    let v = fx.report();
    let Some(line) = line_of(&v, "rows", &p) else { return };
    let o = fx.sh(&line);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(!p.exists(), "the worktree directory is gone, ignored files included");
    assert!(!fx.git(&fx.main, &["worktree", "list"]).contains("wt-sq"));
    assert!(!fx.git(&fx.main, &["branch", "--list", "sq"]).is_empty(), "no branch is deleted");
}

/// specs/135 AC-A10-6b: a tracked edit after the report makes the printed line remove nothing.
#[test]
fn printed_line_refuses_after_a_tracked_edit() {
    let fx = Fx::new();
    let p = fx.merged("ed");
    let v = fx.report();
    let Some(line) = line_of(&v, "rows", &p) else { return };
    std::fs::write(p.join("ed.txt"), "changed\n").unwrap();
    let o = fx.sh(&line);
    assert_eq!(o.status.code(), Some(1), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(String::from_utf8_lossy(&o.stderr).contains("uncommitted tracked change"));
    assert!(p.join("ed.txt").exists(), "the worktree stays");
}

/// specs/135 AC-A10-14 (erratum E1): a stale cache with an apostrophe in its name: its printed line, through the binary, removes
/// exactly it; a touch after the report makes it remove nothing.
#[test]
fn printed_cache_line_removes_only_it() {
    let fx = Fx::new();
    let cache = fx.root.join("home/.cache");
    let (q, sib, touched) = (cache.join("delphi-target-o'k"), cache.join("delphi-target-o"), cache.join("delphi-target-t"));
    for d in [&q, &sib, &touched] {
        std::fs::create_dir_all(d.join("debug")).unwrap();
        std::fs::write(d.join("CACHEDIR.TAG"), format!("{}\n", SIG)).unwrap();
        std::fs::write(d.join("debug/x"), "x").unwrap();
        let o = Command::new("find").arg(d).arg("-exec").arg("touch").arg("-h").arg("-t").arg("202001010000").arg("{}").arg("+").output().unwrap();
        assert!(o.status.success());
    }
    let v = fx.report();
    let Some(line) = line_of(&v, "caches", &q) else { return };
    let Some(tline) = line_of(&v, "caches", &touched) else { return };
    let o = fx.sh(&line);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(!q.exists() && sib.exists() && touched.exists());
    std::fs::write(touched.join("debug/new"), "x").unwrap();
    assert_eq!(fx.sh(&tline).status.code(), Some(1));
    assert!(touched.exists());
}
